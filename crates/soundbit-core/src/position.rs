//! Places in the song, for points that change something over time.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::ModelError;
use crate::limits::MAX_BARS;

/// A step of a bar of the arrangement.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub struct SongPosition {
    /// Bar, counted from 0.
    pub bar: u16,
    /// Step within the bar, counted from 0.
    #[serde(default)]
    pub step: u16,
}

impl SongPosition {
    /// A step of a bar.
    pub fn new(bar: u16, step: u16) -> Self {
        Self { bar, step }
    }

    /// Steps from the start of the song.
    pub fn to_steps(self, steps_per_bar: u16) -> u32 {
        u32::from(self.bar) * u32::from(steps_per_bar) + u32::from(self.step)
    }

    /// Checks that the position exists. The end of the longest arrangement counts too, so that a
    /// change can finish there.
    pub(crate) fn check(self, steps_per_bar: u16) -> Result<(), ModelError> {
        if self.bar > MAX_BARS {
            return Err(ModelError::BarOutOfRange {
                bar: self.bar,
                max: MAX_BARS,
            });
        }
        if self.step >= steps_per_bar {
            return Err(ModelError::PositionOutsideBar {
                position: self,
                steps_per_bar,
            });
        }
        Ok(())
    }
}

impl fmt::Display for SongPosition {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bar {} step {}", self.bar, self.step)
    }
}

/// Sorts points by position and checks each one. No two may share a position.
pub(crate) fn sorted_points<T>(
    mut points: Vec<T>,
    position: impl Fn(&T) -> SongPosition,
    steps_per_bar: u16,
    (what, max): (&'static str, usize),
) -> Result<Vec<T>, ModelError> {
    if points.len() > max {
        return Err(ModelError::LimitReached { what, max });
    }
    points.sort_by_key(&position);
    for point in &points {
        position(point).check(steps_per_bar)?;
    }
    match points
        .windows(2)
        .find(|pair| position(&pair[0]) == position(&pair[1]))
    {
        Some(pair) => Err(ModelError::DuplicatePoint {
            what,
            position: position(&pair[0]),
        }),
        None => Ok(points),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(points: &[(u16, u16)]) -> Result<Vec<SongPosition>, ModelError> {
        let points = points
            .iter()
            .map(|&(bar, step)| SongPosition::new(bar, step));
        sorted_points(points.collect(), |&point| point, 16, ("points", 3))
    }

    #[test]
    fn points_are_sorted_and_checked() {
        let points = sorted(&[(2, 0), (0, 5), (0, 4)]).expect("valid");
        let steps: Vec<_> = points.iter().map(|point| point.to_steps(16)).collect();
        assert_eq!(steps, [4, 5, 32]);
        assert!(sorted(&[(MAX_BARS, 0)]).is_ok());
        assert!(matches!(
            sorted(&[(MAX_BARS + 1, 0)]),
            Err(ModelError::BarOutOfRange { .. })
        ));
        assert!(matches!(
            sorted(&[(0, 16)]),
            Err(ModelError::PositionOutsideBar { .. })
        ));
        assert!(matches!(
            sorted(&[(1, 1), (0, 0), (1, 1)]),
            Err(ModelError::DuplicatePoint { .. })
        ));
        assert!(matches!(
            sorted(&[(0, 0), (0, 1), (0, 2), (0, 3)]),
            Err(ModelError::LimitReached { max: 3, .. })
        ));
    }
}
