//! Tempo changes and the time they make a song last.

use super::Song;
use crate::limits::MAX_TEMPO_POINTS;
use crate::position::sorted_points;
use crate::{ModelError, TempoMap, TempoPoint};

impl Song {
    /// Where the tempo changes, sorted by position. Without points the song keeps the tempo of
    /// its [`Song::timing`].
    pub fn tempo_points(&self) -> &[TempoPoint] {
        &self.tempo_points
    }

    /// Replaces all tempo points and returns the old ones. Nothing changes on error.
    ///
    /// # Errors
    ///
    /// Returns [`ModelError::LimitReached`] for too many points,
    /// [`ModelError::DuplicatePoint`] if two share a position, and
    /// [`ModelError::BarOutOfRange`] or [`ModelError::PositionOutsideBar`] if one lies outside
    /// the arrangement or its bar.
    pub fn set_tempo_points(
        &mut self,
        points: Vec<TempoPoint>,
    ) -> Result<Vec<TempoPoint>, ModelError> {
        let points = sorted_points(
            points,
            |point| point.at,
            self.timing.steps_per_bar(),
            ("tempo points", MAX_TEMPO_POINTS),
        )?;
        Ok(std::mem::replace(&mut self.tempo_points, points))
    }

    /// The tempo of every step.
    pub fn tempo_map(&self) -> TempoMap {
        TempoMap::new(self.timing, &self.tempo_points)
    }

    /// Arrangement length in seconds, without release tails.
    pub fn length_seconds(&self) -> f64 {
        self.seconds_at(u32::from(self.length_bars()) * u32::from(self.timing.steps_per_bar()))
    }

    /// Time from the start of the song to a step, in seconds.
    fn seconds_at(&self, step: u32) -> f64 {
        let tempo = self.tempo_map();
        let steps_per_beat = f64::from(self.timing.steps_per_beat.get());
        let changing = step.min(tempo.settled_at());
        let seconds: f64 = (0..changing)
            .map(|step| 60.0 / (tempo.at(step).bpm() * steps_per_beat))
            .sum();
        let settled = tempo.at(tempo.settled_at()).bpm() * steps_per_beat;
        seconds + f64::from(step - changing) * 60.0 / settled
    }
}
