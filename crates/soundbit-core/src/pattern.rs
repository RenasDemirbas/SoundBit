//! Patterns: the notes that start within one bar, for one instrument, with its sustain pedal.

use std::num::NonZeroU16;

use serde::{Deserialize, Serialize};

use crate::{InstrumentId, ModelError, Note, PedalSpan, Pitch, pedal};

/// The notes of one bar, played by a single instrument.
///
/// Notes are kept sorted by start step, then pitch. Two notes with the same pitch never
/// overlap; notes with different pitches may (chords). A note may be held beyond the end of the
/// bar. Whether the notes start in the bar and whether the instrument exists is checked by
/// [`Song`](crate::Song) when the pattern is stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "PatternData")]
pub struct Pattern {
    /// Display name.
    pub name: String,
    /// Instrument that plays the notes.
    pub instrument: InstrumentId,
    notes: Vec<Note>,
    pedal: Vec<PedalSpan>,
}

#[derive(Deserialize)]
struct PatternData {
    name: String,
    instrument: InstrumentId,
    #[serde(default)]
    notes: Vec<Note>,
    #[serde(default)]
    pedal: Vec<PedalSpan>,
}

impl TryFrom<PatternData> for Pattern {
    type Error = ModelError;

    fn try_from(data: PatternData) -> Result<Self, Self::Error> {
        let mut pattern = Self::new(data.name, data.instrument);
        pattern.set_notes(data.notes)?;
        pattern.set_pedal(data.pedal)?;
        Ok(pattern)
    }
}

impl Pattern {
    /// Creates an empty pattern.
    pub fn new(name: impl Into<String>, instrument: InstrumentId) -> Self {
        Self {
            name: name.into(),
            instrument,
            notes: Vec::new(),
            pedal: Vec::new(),
        }
    }

    /// Notes sorted by start step, then pitch.
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Adds a note.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::OverlappingNote`] if a note with the same pitch overlaps it.
    pub fn insert_note(&mut self, note: Note) -> Result<(), ModelError> {
        insert_sorted(&mut self.notes, note)
    }

    /// Removes the note with this start step and pitch, if there is one.
    pub fn remove_note(&mut self, start: u16, pitch: Pitch) -> Option<Note> {
        let index = self
            .notes
            .iter()
            .position(|n| n.start == start && n.pitch == pitch)?;
        Some(self.notes.remove(index))
    }

    /// Changes how long the note with this start step and pitch lasts and returns its old length,
    /// or `None` if there is no such note. Nothing changes on error.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::OverlappingNote`] if it would reach into another note of the same
    /// pitch.
    pub fn resize_note(
        &mut self,
        start: u16,
        pitch: Pitch,
        length: NonZeroU16,
    ) -> Result<Option<NonZeroU16>, ModelError> {
        let Some(old) = self.remove_note(start, pitch) else {
            return Ok(None);
        };
        let resized = insert_sorted(&mut self.notes, Note { length, ..old });
        if resized.is_err() {
            insert_sorted(&mut self.notes, old)?;
        }
        resized.map(|()| Some(old.length))
    }

    /// Replaces all notes at once and returns the previous ones. Nothing changes on error.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::OverlappingNote`] if two notes with the same pitch overlap.
    pub fn set_notes(&mut self, notes: Vec<Note>) -> Result<Vec<Note>, ModelError> {
        let mut staged = Vec::with_capacity(notes.len());
        for note in notes {
            insert_sorted(&mut staged, note)?;
        }
        Ok(std::mem::replace(&mut self.notes, staged))
    }

    /// When the sustain pedal is down, sorted by start. Spans never overlap.
    pub fn pedal(&self) -> &[PedalSpan] {
        &self.pedal
    }

    /// Replaces the pedal spans and returns the previous ones. Nothing changes on error.
    ///
    /// Where one span ends and the next begins at the same step, the pedal is lifted and pressed
    /// again: the old notes end, and those struck at that step ring on.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::OverlappingPedal`] if two spans overlap.
    pub fn set_pedal(&mut self, spans: Vec<PedalSpan>) -> Result<Vec<PedalSpan>, ModelError> {
        Ok(std::mem::replace(&mut self.pedal, pedal::sorted(spans)?))
    }

    /// Removes all notes and returns them.
    pub fn clear_notes(&mut self) -> Vec<Note> {
        std::mem::take(&mut self.notes)
    }

    /// The step right after the last note ends, or 0 for an empty pattern.
    pub fn end_step(&self) -> u32 {
        self.notes.iter().map(Note::end).max().unwrap_or(0)
    }

    /// The largest number of notes sounding at the same time.
    pub fn polyphony(&self) -> usize {
        most_at_once(self.notes.iter().map(|n| (u32::from(n.start), n.end())))
    }
}

/// The largest number of overlapping `(start, end)` spans.
pub(crate) fn most_at_once(spans: impl Iterator<Item = (u32, u32)>) -> usize {
    let mut events: Vec<(u32, isize)> = spans
        .flat_map(|(start, end)| [(start, 1), (end, -1)])
        .collect();
    // At equal times, note-offs (-1) sort before note-ons, so touching notes don't stack.
    events.sort_unstable();
    let mut active: isize = 0;
    let mut peak: isize = 0;
    for (_, delta) in events {
        active += delta;
        peak = peak.max(active);
    }
    peak.unsigned_abs()
}

fn insert_sorted(notes: &mut Vec<Note>, note: Note) -> Result<(), ModelError> {
    if notes
        .iter()
        .any(|n| n.pitch == note.pitch && n.overlaps_in_time(&note))
    {
        return Err(ModelError::OverlappingNote {
            pitch: note.pitch,
            start: note.start,
        });
    }
    let key = |n: &Note| (n.start, n.pitch);
    let index = notes.partition_point(|n| key(n) < key(&note));
    notes.insert(index, note);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(pitch: &str, start: u16, length: u16) -> Note {
        Note::new(pitch.parse().expect("valid pitch"), start, length).expect("valid note")
    }

    fn pattern() -> Pattern {
        Pattern::new("lead", InstrumentId::new(1))
    }

    #[test]
    fn keeps_notes_sorted() {
        let mut pattern = pattern();
        for n in [note("E4", 4, 1), note("C4", 0, 1), note("G4", 0, 1)] {
            pattern.insert_note(n).expect("no overlap");
        }
        let order: Vec<_> = pattern
            .notes()
            .iter()
            .map(|n| (n.start, n.pitch.to_string()))
            .collect();
        assert_eq!(
            order,
            [(0, "C4".into()), (0, "G4".into()), (4, "E4".into())]
        );
    }

    #[test]
    fn rejects_overlapping_same_pitch() {
        let mut pattern = pattern();
        pattern.insert_note(note("C4", 0, 4)).expect("first note");
        assert!(matches!(
            pattern.insert_note(note("C4", 2, 1)),
            Err(ModelError::OverlappingNote { start: 2, .. })
        ));
        pattern
            .insert_note(note("C4", 4, 1))
            .expect("touching notes are fine");
    }

    #[test]
    fn set_notes_is_atomic() {
        let mut pattern = pattern();
        pattern.insert_note(note("A4", 0, 1)).expect("first note");
        let result = pattern.set_notes(vec![note("C4", 0, 2), note("C4", 1, 1)]);
        assert!(result.is_err());
        assert_eq!(pattern.notes(), [note("A4", 0, 1)]);
    }

    #[test]
    fn measures_polyphony_and_end() {
        let mut pattern = pattern();
        assert_eq!((pattern.polyphony(), pattern.end_step()), (0, 0));
        for n in [
            note("C4", 0, 4),
            note("E4", 0, 4),
            note("G4", 2, 4),
            note("C5", 4, 2),
        ] {
            pattern.insert_note(n).expect("no overlap");
        }
        assert_eq!(pattern.polyphony(), 3);
        assert_eq!(pattern.end_step(), 6);
    }

    #[test]
    fn resizing_a_note_is_atomic() {
        let mut pattern = pattern();
        pattern
            .set_notes(vec![note("C4", 0, 2), note("C4", 8, 2)])
            .expect("no overlap");
        let c4 = "C4".parse().expect("valid");
        let steps = |length| NonZeroU16::new(length).expect("not zero");
        assert_eq!(pattern.resize_note(8, c4, steps(40)), Ok(Some(steps(2))));
        assert_eq!(pattern.end_step(), 48);
        assert!(pattern.resize_note(0, c4, steps(9)).is_err());
        assert_eq!(pattern.notes(), [note("C4", 0, 2), note("C4", 8, 40)]);
        assert_eq!(pattern.resize_note(4, c4, steps(1)), Ok(None));
    }

    #[test]
    fn pedal_spans_may_touch_but_not_overlap() {
        let span = |start, length| PedalSpan::new(start, length).expect("not empty");
        let mut pattern = pattern();
        pattern
            .set_pedal(vec![span(8, 24), span(0, 8)])
            .expect("touching is fine");
        assert_eq!(pattern.pedal(), [span(0, 8), span(8, 24)]);
        assert_eq!(
            pattern.set_pedal(vec![span(0, 8), span(7, 1)]),
            Err(ModelError::OverlappingPedal {
                start: 7,
                previous: 0
            })
        );
        assert_eq!(pattern.pedal().len(), 2);
        assert!(PedalSpan::new(0, 0).is_err());
    }

    #[test]
    fn removes_by_start_and_pitch() {
        let mut pattern = pattern();
        pattern.insert_note(note("C4", 0, 1)).expect("first note");
        assert!(
            pattern
                .remove_note(0, "D4".parse().expect("valid"))
                .is_none()
        );
        assert!(
            pattern
                .remove_note(0, "C4".parse().expect("valid"))
                .is_some()
        );
        assert_eq!(pattern.notes(), []);
    }
}
