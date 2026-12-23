//! Tempo changes in the course of a song.

use serde::{Deserialize, Serialize};

use crate::{Bpm, SongPosition, TimeSettings};

/// How the tempo gets to a [`TempoPoint`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TempoChange {
    /// The old tempo lasts until the point, then the new one starts at once.
    #[default]
    Jump,
    /// The tempo moves evenly, step by step, from the previous point to this one. If there is no
    /// previous point, it moves from the start of the song.
    Glide,
}

impl TempoChange {
    /// Every kind of change.
    pub const ALL: [Self; 2] = [Self::Jump, Self::Glide];
}

/// From this position on the song has a new tempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TempoPoint {
    /// Where the tempo is reached.
    #[serde(flatten)]
    pub at: SongPosition,
    /// The tempo.
    pub bpm: Bpm,
    /// How the tempo gets there.
    #[serde(default)]
    pub change: TempoChange,
}

/// The tempo of one step in beats per minute, as an exact fraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepTempo {
    /// Numerator.
    pub numerator: u32,
    /// Denominator, never 0.
    pub denominator: u32,
}

impl StepTempo {
    /// The tempo as a decimal number, for display.
    pub fn bpm(self) -> f64 {
        f64::from(self.numerator) / f64::from(self.denominator)
    }
}

impl From<Bpm> for StepTempo {
    fn from(bpm: Bpm) -> Self {
        Self {
            numerator: u32::from(bpm.get()),
            denominator: 1,
        }
    }
}

/// The tempo of every step of a song. Within a step the tempo is constant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMap {
    initial: Bpm,
    /// `(step, tempo, change)`, sorted by step.
    points: Vec<(u32, Bpm, TempoChange)>,
}

impl TempoMap {
    /// The tempo of a song with these time settings and points, which are sorted by position.
    pub(crate) fn new(timing: TimeSettings, points: &[TempoPoint]) -> Self {
        let steps_per_bar = timing.steps_per_bar();
        Self {
            initial: timing.bpm,
            points: points
                .iter()
                .map(|point| (point.at.to_steps(steps_per_bar), point.bpm, point.change))
                .collect(),
        }
    }

    /// The step from which on the tempo no longer changes.
    pub fn settled_at(&self) -> u32 {
        self.points.last().map_or(0, |&(step, ..)| step)
    }

    /// The tempo of `step`, counted from the start of the song.
    pub fn at(&self, step: u32) -> StepTempo {
        let next = self.points.partition_point(|&(start, ..)| start <= step);
        let (start, bpm) = match next.checked_sub(1).and_then(|index| self.points.get(index)) {
            Some(&(start, bpm, _)) => (start, bpm),
            None => (0, self.initial),
        };
        match self.points.get(next) {
            Some(&(end, target, TempoChange::Glide)) => {
                let (length, passed) = (end - start, step - start);
                let (from, to) = (u32::from(bpm.get()), u32::from(target.get()));
                StepTempo {
                    numerator: from * (length - passed) + to * passed,
                    denominator: length,
                }
            }
            _ => bpm.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(points: &[(u16, u16, u16, TempoChange)]) -> TempoMap {
        let points: Vec<_> = points
            .iter()
            .map(|&(bar, step, bpm, change)| TempoPoint {
                at: SongPosition::new(bar, step),
                bpm: Bpm::new(bpm).expect("in range"),
                change,
            })
            .collect();
        TempoMap::new(TimeSettings::default(), &points)
    }

    fn bpm(map: &TempoMap, step: u32) -> f64 {
        map.at(step).bpm()
    }

    #[test]
    fn jumps_hold_until_the_next_point() {
        let map = map(&[(1, 0, 90, TempoChange::Jump), (1, 8, 60, TempoChange::Jump)]);
        let tempos = [0, 15, 16, 23, 24, 9_999].map(|step| bpm(&map, step));
        assert!((tempos[0] - 120.0).abs() < 1e-12);
        let expected = [120.0, 120.0, 90.0, 90.0, 60.0, 60.0];
        assert!(
            tempos
                .iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 1e-12)
        );
        assert_eq!(map.settled_at(), 24);
    }

    #[test]
    fn glides_change_evenly_from_step_to_step() {
        let map = map(&[
            (0, 8, 100, TempoChange::Jump),
            (1, 8, 60, TempoChange::Glide),
        ]);
        assert_eq!(map.at(7), Bpm::default().into());
        for (step, expected) in [(8, 100.0), (9, 97.5), (16, 80.0), (23, 62.5), (24, 60.0)] {
            assert!((bpm(&map, step) - expected).abs() < 1e-12, "step {step}");
        }
    }

    #[test]
    fn a_first_glide_starts_with_the_song() {
        let map = map(&[(1, 0, 60, TempoChange::Glide)]);
        assert!((bpm(&map, 0) - 120.0).abs() < 1e-12);
        assert!((bpm(&map, 8) - 90.0).abs() < 1e-12);
        assert!((bpm(&map, 16) - 60.0).abs() < 1e-12);
    }
}
