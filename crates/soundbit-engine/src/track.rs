//! Per-track playback: triggering events and managing the voice pool.

use crate::curve::CurvePlayer;
use crate::patch::Patch;
use crate::schedule::TrackPlan;
use crate::voice::{Voice, VoiceFrame};

/// Notes a single track can sound at once. When all are busy, the quietest note that rings by
/// itself or by the pedal fades out; if there is none, the oldest note is cut.
pub(crate) const VOICES_PER_TRACK: usize = 8;

/// Extra voices for ringing notes that are fading out to make room.
const FADING_VOICES: usize = 4;

/// Time in which a ringing note makes room for another one, in seconds. Short enough to go
/// unnoticed under the new note, long enough not to click.
const FADE_SECONDS: f64 = 0.015;

// RT-SAFE
#[allow(
    clippy::cast_possible_truncation,
    reason = "a few thousand samples fit an f32"
)]
fn fade_samples(sample_rate: f64) -> f32 {
    (FADE_SECONDS * sample_rate) as f32
}

/// Playback state of one track. Holds a voice pool of fixed size, so playing never allocates.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct TrackPlayer {
    /// Allocated once, up front.
    voices: Vec<Voice>,
    next_event: usize,
    /// Samples played so far. Unlike the position in the song it never jumps back, so it tells
    /// which note is older even across a loop.
    clock: u64,
    curve: CurvePlayer,
}

impl TrackPlayer {
    pub(crate) fn new() -> Self {
        Self {
            voices: vec![Voice::default(); VOICES_PER_TRACK + FADING_VOICES],
            next_event: 0,
            clock: 0,
            curve: CurvePlayer::default(),
        }
    }

    // RT-SAFE
    /// Moves to `position` in `plan`: the next note to start is the first one at or after it.
    /// Sounding notes keep playing.
    pub(crate) fn seek(&mut self, position: u64, plan: &TrackPlan) {
        self.next_event = plan.events.partition_point(|event| event.on < position);
        self.curve.jump(position, &plan.curve);
    }

    // RT-SAFE
    /// Starts the notes that are held over a bar line and already sound at `position`, after
    /// playback has jumped there.
    pub(crate) fn resume_held(
        &mut self,
        position: u64,
        plan: &TrackPlan,
        patches: &[Patch],
        sample_rate: f64,
    ) {
        for index in plan.held.sounding_at(position).take(VOICES_PER_TRACK) {
            let Some(event) = plan.events.get(index) else {
                continue;
            };
            // Notes that ring carry on across a loop by themselves.
            if let Some(patch) = patches.get(event.patch)
                && !patch.rings_at(event.pitch)
            {
                let clock = self.clock;
                self.free_voice(position, fade_samples(sample_rate)).start(
                    patch,
                    event,
                    sample_rate,
                    clock,
                );
            }
        }
    }

    // RT-SAFE
    /// Releases every sounding note at `now`, letting it ring out.
    pub(crate) fn release_all(&mut self, now: u64) {
        for voice in &mut self.voices {
            voice.release_by(now);
        }
    }

    // RT-SAFE
    /// Releases every sounding note at `now` except those that ring on by themselves, for the
    /// jump back at the end of a loop.
    pub(crate) fn release_held(&mut self, now: u64) {
        for voice in self.voices.iter_mut().filter(|voice| !voice.rings()) {
            voice.release_by(now);
        }
    }

    // RT-SAFE
    /// Silences every voice immediately and forgets the event position.
    pub(crate) fn reset(&mut self) {
        self.voices.iter_mut().for_each(Voice::stop);
        self.next_event = 0;
    }

    /// Whether every event has been played and every voice has finished.
    pub(crate) fn is_idle(&self, plan: &TrackPlan) -> bool {
        self.next_event >= plan.events.len() && self.voices.iter().all(|voice| !voice.is_active())
    }

    // RT-SAFE
    /// Starts any notes due at `now` and renders one frame: stereo output plus reverb send.
    pub(crate) fn render(
        &mut self,
        now: u64,
        plan: &TrackPlan,
        patches: &[Patch],
        sample_rate: f64,
    ) -> VoiceFrame {
        while let Some(event) = plan.events.get(self.next_event) {
            if event.on > now {
                break;
            }
            if let Some(patch) = patches.get(event.patch) {
                let fade = fade_samples(sample_rate);
                let clock = self.clock;
                self.damp(event.pitch, patch.rings_at(event.pitch), now, fade);
                self.free_voice(now, fade)
                    .start(patch, event, sample_rate, clock);
            }
            self.next_event += 1;
        }
        self.clock += 1;

        let (mut left, mut right, mut send) = (0.0, 0.0, 0.0);
        for voice in &mut self.voices {
            let frame = voice.render(now);
            left += frame.left;
            right += frame.right;
            send += frame.send;
        }
        let gain = plan.gain * self.curve.level(now, &plan.curve, sample_rate);
        VoiceFrame {
            left: left * gain,
            right: right * gain,
            send: send * gain,
        }
    }

    // RT-SAFE
    /// Stops notes at `pitch` that the pedal holds, and with `ringing` also those that ring by
    /// themselves: striking a string again ends its old sound.
    fn damp(&mut self, pitch: u8, ringing: bool, now: u64, fade: f32) {
        for voice in &mut self.voices {
            let let_go = voice.is_let_go(now) && (ringing || !voice.rings());
            if voice.is_active() && let_go && voice.pitch_key() == pitch {
                voice.fade_out(fade);
            }
        }
    }

    // RT-SAFE
    /// A voice for a new note. If all are busy, the quietest note that has been let go but still
    /// rings fades out, or the oldest one is cut if there is none.
    fn free_voice(&mut self, now: u64, fade: f32) -> &mut Voice {
        let sounding = |voice: &Voice| voice.is_active() && !voice.is_fading();
        let busy = self.voices.iter().filter(|voice| sounding(voice)).count();
        if busy >= VOICES_PER_TRACK {
            match self.quietest(|voice| sounding(voice) && voice.is_let_go(now)) {
                Some(index) => self.voices[index].fade_out(fade),
                None => return self.oldest(),
            }
        }
        let index = self
            .voices
            .iter()
            .position(|voice| !voice.is_active())
            .or_else(|| self.quietest(Voice::is_fading))
            .unwrap_or(0);
        &mut self.voices[index]
    }

    // RT-SAFE
    /// The quietest of the voices that `eligible` accepts.
    fn quietest(&self, eligible: impl Fn(&Voice) -> bool) -> Option<usize> {
        self.voices
            .iter()
            .enumerate()
            .filter(|(_, voice)| eligible(voice))
            .min_by(|(_, a), (_, b)| a.power().total_cmp(&b.power()))
            .map(|(index, _)| index)
    }

    // RT-SAFE
    /// The sounding note that started first.
    fn oldest(&mut self) -> &mut Voice {
        let index = self
            .voices
            .iter()
            .enumerate()
            .filter(|(_, voice)| voice.is_active() && !voice.is_fading())
            .min_by_key(|(_, voice)| voice.started_at())
            .map_or(0, |(index, _)| index);
        &mut self.voices[index]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voices_stay_small_enough_to_preallocate() {
        let pool = size_of::<Voice>() * (VOICES_PER_TRACK + FADING_VOICES);
        println!("{} bytes per voice, {pool} per track", size_of::<Voice>());
        assert!(pool <= 80 * 1024, "{pool} bytes per track");
    }
}
