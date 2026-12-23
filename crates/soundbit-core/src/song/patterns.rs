//! Pattern operations on [`Song`].

use super::{Song, check_capacity};
use crate::limits::{MAX_HOLD_BARS, MAX_NOTES_PER_PATTERN, MAX_PATTERNS, MAX_PEDAL_BARS};
use crate::{ModelError, Pattern, PatternId, Removed};

impl Song {
    /// Patterns in display order.
    pub fn patterns(&self) -> impl Iterator<Item = (PatternId, &Pattern)> {
        self.patterns.iter()
    }

    /// The pattern with this id.
    pub fn pattern(&self, id: PatternId) -> Option<&Pattern> {
        self.patterns.get(id)
    }

    /// Adds a pattern and returns its new id.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::LimitReached`] if the song is full, or any error from
    /// [`Song::check_pattern`].
    pub fn add_pattern(&mut self, pattern: Pattern) -> Result<PatternId, ModelError> {
        check_capacity(self.patterns.len(), MAX_PATTERNS, "patterns")?;
        self.check_pattern(&pattern)?;
        Ok(self.patterns.push(pattern))
    }

    /// Replaces a pattern and returns the old one. This is how notes are edited: take a copy,
    /// change it, and store it back.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::UnknownPattern`] if there is no such pattern, or any error from
    /// [`Song::check_pattern`].
    pub fn replace_pattern(
        &mut self,
        id: PatternId,
        pattern: Pattern,
    ) -> Result<Pattern, ModelError> {
        if !self.patterns.contains(id) {
            return Err(ModelError::UnknownPattern(id));
        }
        self.check_pattern(&pattern)?;
        self.patterns
            .replace(id, pattern)
            .ok_or(ModelError::UnknownPattern(id))
    }

    /// Removes a pattern that is not placed in the arrangement.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::UnknownPattern`] if there is no such pattern and
    /// [`ModelError::PatternInUse`] if a track still plays it.
    pub fn remove_pattern(
        &mut self,
        id: PatternId,
    ) -> Result<Removed<PatternId, Pattern>, ModelError> {
        let usage = self
            .tracks
            .iter()
            .find_map(|(track, t)| t.first_use_of(id).map(|bar| (track, bar)));
        if let Some((track, bar)) = usage {
            return Err(ModelError::PatternInUse {
                pattern: id,
                track,
                bar,
            });
        }
        self.patterns
            .remove(id)
            .ok_or(ModelError::UnknownPattern(id))
    }

    /// Puts a removed pattern back under its old id and position.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::DuplicateId`] if the id is taken again,
    /// [`ModelError::LimitReached`] if the song is full, or any error from
    /// [`Song::check_pattern`].
    pub fn restore_pattern(
        &mut self,
        removed: Removed<PatternId, Pattern>,
    ) -> Result<(), ModelError> {
        check_capacity(self.patterns.len(), MAX_PATTERNS, "patterns")?;
        self.check_pattern(&removed.value)?;
        self.patterns
            .restore(removed)
            .map_err(|id| ModelError::DuplicateId(id.to_string()))
    }

    /// Checks that a pattern could be stored in this song as it is now.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::UnknownInstrument`] if its instrument does not exist,
    /// [`ModelError::LimitReached`] if it has too many notes,
    /// [`ModelError::NoteOutsideBar`] or [`ModelError::PedalOutsideBar`] if a note or a pedal span
    /// does not start in the bar, and [`ModelError::NoteTooLong`] if a note is held for more than
    /// [`MAX_HOLD_BARS`](crate::limits::MAX_HOLD_BARS).
    pub fn check_pattern(&self, pattern: &Pattern) -> Result<(), ModelError> {
        if !self.instruments.contains(pattern.instrument) {
            return Err(ModelError::UnknownInstrument(pattern.instrument));
        }
        if pattern.notes().len() > MAX_NOTES_PER_PATTERN {
            return Err(ModelError::LimitReached {
                what: "notes per pattern",
                max: MAX_NOTES_PER_PATTERN,
            });
        }
        let steps_per_bar = self.timing.steps_per_bar();
        check_pedal(pattern, steps_per_bar)?;
        check_notes(pattern, steps_per_bar)
    }
}

/// Checks that every note starts in a bar of `steps_per_bar` steps and is not held for too long.
pub(super) fn check_notes(pattern: &Pattern, steps_per_bar: u16) -> Result<(), ModelError> {
    let max = u32::from(steps_per_bar) * u32::from(MAX_HOLD_BARS);
    for note in pattern.notes() {
        if note.start >= steps_per_bar {
            return Err(ModelError::NoteOutsideBar {
                start: note.start,
                steps_per_bar,
            });
        }
        if u32::from(note.length.get()) > max {
            return Err(ModelError::NoteTooLong {
                start: note.start,
                length: note.length.get(),
                max,
            });
        }
    }
    Ok(())
}

/// Checks that every pedal span starts in a bar of `steps_per_bar` steps and is not too long.
pub(super) fn check_pedal(pattern: &Pattern, steps_per_bar: u16) -> Result<(), ModelError> {
    let max = u32::from(steps_per_bar) * u32::from(MAX_PEDAL_BARS);
    match pattern
        .pedal()
        .iter()
        .find(|span| span.start >= steps_per_bar || u32::from(span.length.get()) > max)
    {
        Some(span) => Err(ModelError::PedalOutsideBar {
            start: span.start,
            length: span.length.get(),
            steps_per_bar,
        }),
        None => Ok(()),
    }
}
