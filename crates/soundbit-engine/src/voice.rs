//! A single sounding note.

use soundbit_dsp::math::{note_frequency, semitone_ratio};
use soundbit_dsp::{Adsr, ModalOsc, PitchMod};

use crate::patch::{Patch, SourcePatch, StereoGain};
use crate::schedule::NoteEvent;
use crate::shaping::{MAX_UNISON, VoiceFilter};
use crate::source::{NoteStart, Source};

/// Seed for a note's own noise: different for every note, the same whenever it is played again.
#[allow(
    clippy::cast_possible_truncation,
    reason = "only the varying low bits matter"
)]
fn noise_seed(event: &NoteEvent, layer: usize) -> u32 {
    (event.on as u32) ^ (u32::from(event.pitch) << 24) ^ ((layer as u32) << 22)
}

/// One rendered frame of a voice: the stereo signal plus its mono reverb send.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct VoiceFrame {
    pub(crate) left: f32,
    pub(crate) right: f32,
    pub(crate) send: f32,
}

/// One playing note: its unison layers, envelope, modulation, filter and gains.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Voice {
    layers: [Source; MAX_UNISON],
    /// Plays instead of the layers for modal instruments. It is large, so there is only one.
    modal: Option<ModalOsc>,
    layer_count: usize,
    layer_ratios: [f64; MAX_UNISON],
    layer_gain: f32,
    hz: f64,
    sample_rate: f64,
    /// Whether the pitch moves, so the layers must be retuned every sample.
    modulated: bool,
    pitch: PitchMod,
    filter: VoiceFilter,
    envelope: Adsr,
    gain: StereoGain,
    send: f32,
    started_at: u64,
    release_at: u64,
    /// From here on only the pedal keeps the note sounding; `u64::MAX` if it never does.
    pedal_from: u64,
    released: bool,
    pitch_key: u8,
    /// Level lost per sample while the note makes room for another one; 0 if it does not.
    fade_step: f32,
    fade: f32,
    active: bool,
}

impl Voice {
    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    /// When the note started, on the clock passed to [`Voice::start`].
    pub(crate) fn started_at(&self) -> u64 {
        self.started_at
    }

    /// Whether the note rings on regardless of its written end.
    pub(crate) fn rings(&self) -> bool {
        self.release_at == u64::MAX
    }

    /// Whether nothing but its own nature or the pedal keeps the note sounding at `now`. Such a
    /// note makes room for others first.
    pub(crate) fn is_let_go(&self, now: u64) -> bool {
        self.rings() || self.pedal_from <= now
    }

    /// Whether the note is making room for another one.
    pub(crate) fn is_fading(&self) -> bool {
        self.fade_step > 0.0
    }

    /// MIDI pitch of the note.
    pub(crate) fn pitch_key(&self) -> u8 {
        self.pitch_key
    }

    // RT-SAFE
    /// Rough loudness, to find the quietest note.
    pub(crate) fn power(&self) -> f64 {
        let level =
            f64::from(self.envelope.level() * self.fade * self.gain.left.max(self.gain.right));
        level * level * self.modal.as_ref().map_or(1.0, ModalOsc::power)
    }

    // RT-SAFE
    /// Starts a note. `clock` only ever moves forward, unlike the position in the song.
    pub(crate) fn start(&mut self, patch: &Patch, event: &NoteEvent, sample_rate: f64, clock: u64) {
        let unison = &patch.unison;
        self.hz = note_frequency(event.pitch);
        if event.detune != 0.0 {
            self.hz *= semitone_ratio(event.detune);
        }
        self.sample_rate = sample_rate;
        self.layer_count = unison.layers.clamp(1, MAX_UNISON);
        self.layer_ratios = unison.ratios;
        self.layer_gain = unison.gain;
        self.start_sources(patch, event);
        self.modulated = !patch.pitch.is_static();
        self.pitch.start(patch.pitch, sample_rate);
        self.filter.start(patch.filter, sample_rate);
        self.envelope.set_params(patch.envelope);
        self.envelope.note_on();
        self.gain = patch.gain.scaled(event.velocity);
        self.send = patch.reverb_send * event.velocity;
        self.started_at = clock;
        self.release_at = if patch.rings_at(event.pitch) {
            u64::MAX
        } else {
            event.off
        };
        self.pedal_from = if event.off > event.key_off {
            event.key_off
        } else {
            u64::MAX
        };
        self.pitch_key = event.pitch;
        self.fade_step = 0.0;
        self.fade = 1.0;
        self.released = false;
        self.active = true;
    }

    // RT-SAFE
    /// Starts the unison layers, or the modal oscillator, at the pitch set before.
    fn start_sources(&mut self, patch: &Patch, event: &NoteEvent) {
        let unison = &patch.unison;
        for (index, layer) in self.layers.iter_mut().take(self.layer_count).enumerate() {
            let note = NoteStart {
                hz: self.hz * unison.ratios[index],
                sample_rate: self.sample_rate,
                velocity: event.velocity,
                phase: unison.phases[index],
                seed: noise_seed(event, index),
            };
            layer.start(&patch.source, &note);
        }
        self.modal = match &patch.source {
            SourcePatch::Modal(params) => Some(ModalOsc::new(
                params,
                self.hz,
                self.sample_rate,
                f64::from(event.velocity),
                noise_seed(event, 0),
            )),
            _ => None,
        };
    }

    // RT-SAFE
    /// Makes the note release no later than `now`.
    pub(crate) fn release_by(&mut self, now: u64) {
        self.release_at = self.release_at.min(now);
    }

    // RT-SAFE
    /// Silences the note immediately.
    pub(crate) fn stop(&mut self) {
        self.active = false;
    }

    // RT-SAFE
    /// Fades the note out over `samples` without a click.
    pub(crate) fn fade_out(&mut self, samples: f32) {
        if !self.is_fading() {
            self.fade_step = 1.0 / samples.max(1.0);
        }
    }

    // RT-SAFE
    /// Renders one frame at sample position `now`.
    pub(crate) fn render(&mut self, now: u64) -> VoiceFrame {
        if !self.active {
            return VoiceFrame::default();
        }
        if !self.released && now >= self.release_at {
            self.released = true;
            self.envelope.note_off();
            for layer in self.layers.iter_mut().take(self.layer_count) {
                layer.release();
            }
        }

        if self.modulated {
            self.retune();
        }
        let sample = self.layers_sample();
        let envelope = self.envelope.next_level();
        let sample = self.filter.process(sample, envelope);
        let first = &self.layers[0];
        let (level, finished) = if first.has_own_envelope() {
            (1.0, first.is_silent())
        } else {
            (envelope, self.envelope.is_idle() || self.has_died_away())
        };
        if finished {
            self.active = false;
        }
        let mut out = sample * level * self.pitch.gain();
        if self.is_fading() {
            out *= self.fade;
            self.fade -= self.fade_step;
            if self.fade <= 0.0 {
                self.active = false;
            }
        }
        VoiceFrame {
            left: out * self.gain.left,
            right: out * self.gain.right,
            send: out * self.send,
        }
    }

    // RT-SAFE
    /// Whether a note that nothing releases has come to its natural end.
    fn has_died_away(&self) -> bool {
        match &self.modal {
            Some(modal) => modal.is_silent(),
            None => self.rings() && self.envelope.has_faded(),
        }
    }

    // RT-SAFE
    fn retune(&mut self) {
        let offset = self.pitch.next_offset();
        if let Some(modal) = &mut self.modal {
            if modal.takes_pitch() {
                modal.set_frequency(self.hz * semitone_ratio(offset));
            }
            return;
        }
        let hz = self.hz * semitone_ratio(offset);
        for (layer, ratio) in self
            .layers
            .iter_mut()
            .zip(self.layer_ratios)
            .take(self.layer_count)
        {
            layer.set_frequency(hz * ratio, self.sample_rate);
        }
    }

    // RT-SAFE
    fn layers_sample(&mut self) -> f32 {
        if let Some(modal) = &mut self.modal {
            return modal.next_sample();
        }
        if self.layer_count == 1 {
            return self.layers[0].next_sample();
        }
        let sum: f32 = self
            .layers
            .iter_mut()
            .take(self.layer_count)
            .map(Source::next_sample)
            .sum();
        sum * self.layer_gain
    }
}
