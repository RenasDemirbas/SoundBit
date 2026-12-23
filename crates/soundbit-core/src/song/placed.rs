//! Where the notes of a track end up in the song, and how long they sound.

use super::Song;
use crate::{InstrumentId, Note, PatternId, Track, TrackId};

/// A note of a clip at its place in the song. Its times are in steps from the start of the song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlacedNote {
    /// Bar of the clip.
    pub bar: u16,
    /// Pattern of the clip.
    pub pattern: PatternId,
    /// Instrument that plays the note.
    pub instrument: InstrumentId,
    /// The note as written in the pattern.
    pub note: Note,
    /// Step at which the note starts.
    pub start: u32,
    /// Step at which the note ends, as if a key was let go. This is earlier than written if the
    /// same pitch starts again on the track in the meantime.
    pub end: u32,
    /// Step at which its sound is released: the end, or later if the pedal is down then.
    pub release: u32,
    /// Whether the note itself, not only the pedal, lasts beyond the end of its bar.
    pub held: bool,
}

/// The pedal of one instrument on a track is down between two steps of the song.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PedalDown {
    instrument: InstrumentId,
    start: u32,
    end: u32,
}

impl Song {
    /// Everything a track plays, muted or not, sorted by start step, then pitch. Empty if there
    /// is no such track.
    ///
    /// Notes held over the bar line sound along with the following clips. Where the same pitch
    /// starts again, the held note ends.
    ///
    /// Notes that end while the pedal is down are released when it is lifted, or where the same
    /// pitch starts again. Each instrument on the track has a pedal of its own. A span that
    /// starts ends the one before it, also across clips. Instruments with `let_ring` ignore the
    /// pedal.
    pub fn placed_notes(&self, track: TrackId) -> Vec<PlacedNote> {
        let steps_per_bar = u32::from(self.timing.steps_per_bar());
        let pedal = self.placed_pedal(track);
        let mut placed: Vec<PlacedNote> = Vec::new();
        // Index of the latest note of every MIDI pitch.
        let mut latest = [None; 128];
        let clips = self.track(track).into_iter().flat_map(Track::clips);
        for (bar, pattern_id) in clips {
            let Some(pattern) = self.pattern(pattern_id) else {
                continue;
            };
            let bar_start = u32::from(bar) * steps_per_bar;
            for note in pattern.notes() {
                let start = bar_start + u32::from(note.start);
                let end = bar_start + note.end();
                let key = usize::from(note.pitch.get());
                if let Some(earlier) = latest[key].and_then(|index: usize| placed.get_mut(index)) {
                    earlier.end = earlier.end.min(start);
                    earlier.release = earlier.release.min(start);
                }
                latest[key] = Some(placed.len());
                placed.push(PlacedNote {
                    bar,
                    pattern: pattern_id,
                    instrument: pattern.instrument,
                    note: *note,
                    start,
                    end,
                    release: release_step(&pedal, pattern.instrument, end),
                    held: false,
                });
            }
        }
        for note in &mut placed {
            note.held = note.end > (u32::from(note.bar) + 1) * steps_per_bar;
        }
        placed
    }

    /// When the pedal is down on a track, sorted by start.
    fn placed_pedal(&self, track: TrackId) -> Vec<PedalDown> {
        let steps_per_bar = u32::from(self.timing.steps_per_bar());
        let mut spans: Vec<PedalDown> = Vec::new();
        let clips = self.track(track).into_iter().flat_map(Track::clips);
        for (bar, pattern_id) in clips {
            let Some(pattern) = self.pattern(pattern_id) else {
                continue;
            };
            let instrument = pattern.instrument;
            if self.instrument(instrument).is_none_or(|i| i.let_ring) {
                continue;
            }
            let bar_start = u32::from(bar) * steps_per_bar;
            for span in pattern.pedal() {
                let start = bar_start + u32::from(span.start);
                let previous = spans.iter_mut().rfind(|down| down.instrument == instrument);
                if let Some(previous) = previous {
                    previous.end = previous.end.min(start);
                }
                spans.push(PedalDown {
                    instrument,
                    start,
                    end: bar_start + span.end(),
                });
            }
        }
        spans
    }

    /// The step at which the last note of all audible tracks is released.
    pub(super) fn last_note_end(&self) -> u32 {
        self.tracks()
            .filter(|(_, track)| !track.settings().muted)
            .flat_map(|(id, _)| self.placed_notes(id))
            .map(|note| note.release)
            .max()
            .unwrap_or(0)
    }
}

/// When a note that ends at `end` is released.
///
/// A note that ends at the very step at which the pedal goes down is not caught: there the pedal
/// is lifted for the old notes and pressed for those that start.
fn release_step(pedal: &[PedalDown], instrument: InstrumentId, end: u32) -> u32 {
    let before = pedal.partition_point(|down| down.start < end);
    pedal[..before]
        .iter()
        .rfind(|down| down.instrument == instrument)
        .map_or(end, |down| down.end.max(end))
}
