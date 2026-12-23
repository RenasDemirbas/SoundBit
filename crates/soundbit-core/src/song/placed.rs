//! Where the notes of a track end up in the song.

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
    /// Step at which the note ends. This is earlier than written if the same pitch starts again
    /// on the track in the meantime.
    pub end: u32,
    /// Whether the note sounds beyond the end of its bar.
    pub held: bool,
}

impl Song {
    /// Everything a track plays, muted or not, sorted by start step, then pitch. Empty if there
    /// is no such track.
    ///
    /// Notes held over the bar line sound along with the following clips. Where the same pitch
    /// starts again, the held note ends.
    pub fn placed_notes(&self, track: TrackId) -> Vec<PlacedNote> {
        let steps_per_bar = u32::from(self.timing.steps_per_bar());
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
                let key = usize::from(note.pitch.get());
                if let Some(earlier) = latest[key].and_then(|index: usize| placed.get_mut(index)) {
                    earlier.end = earlier.end.min(start);
                }
                latest[key] = Some(placed.len());
                placed.push(PlacedNote {
                    bar,
                    pattern: pattern_id,
                    instrument: pattern.instrument,
                    note: *note,
                    start,
                    end: bar_start + note.end(),
                    held: false,
                });
            }
        }
        for note in &mut placed {
            note.held = note.end > (u32::from(note.bar) + 1) * steps_per_bar;
        }
        placed
    }

    /// The step at which the last note of all audible tracks ends.
    pub(super) fn last_note_end(&self) -> u32 {
        self.tracks()
            .filter(|(_, track)| !track.settings().muted)
            .flat_map(|(id, _)| self.placed_notes(id))
            .map(|note| note.end)
            .max()
            .unwrap_or(0)
    }
}
