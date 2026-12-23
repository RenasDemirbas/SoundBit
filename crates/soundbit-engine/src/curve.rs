//! Volume curves: the level of a track at every sample.

/// Time in which the level catches up after a jump, in seconds.
const SMOOTH_SECONDS: f64 = 0.01;

/// Where a curve reaches a level.
#[derive(Debug, Clone, Copy, PartialEq)]
struct CurvePoint {
    sample: u64,
    level: f64,
    /// Change per sample until the next point; 0 after the last one.
    slope: f64,
}

/// A volume curve with positions in samples. Without points the level is always 1.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Curve(Vec<CurvePoint>);

impl Curve {
    /// A curve through `(sample, level)` points in ascending order.
    pub(crate) fn new(points: impl Iterator<Item = (u64, f64)>) -> Self {
        let mut curve: Vec<CurvePoint> = Vec::new();
        for (sample, level) in points {
            if let Some(last) = curve.last_mut() {
                let samples = sample.saturating_sub(last.sample).max(1);
                last.slope = (level - last.level) / samples as f64;
            }
            curve.push(CurvePoint {
                sample,
                level,
                slope: 0.0,
            });
        }
        Self(curve)
    }

    // RT-SAFE
    /// The level at `position`. `next` is the index of the first point after it, which only has
    /// to be looked up again after a jump.
    fn level_at(&self, position: u64, next: usize) -> f64 {
        match next.checked_sub(1).and_then(|index| self.0.get(index)) {
            Some(point) => point.level + point.slope * (position - point.sample) as f64,
            None => self.0.first().map_or(1.0, |point| point.level),
        }
    }

    // RT-SAFE
    fn next_after(&self, position: u64) -> usize {
        self.0.partition_point(|point| point.sample <= position)
    }
}

/// Follows a curve during playback and evens out jumps.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct CurvePlayer {
    next: usize,
    /// Level of the last sample; `None` before the first one.
    level: Option<f64>,
    /// What is left of the difference to the level before a jump, and its change per sample.
    offset: f64,
    offset_step: f64,
    /// Set by a jump until the next sample shows how large it was.
    jumped: bool,
}

impl CurvePlayer {
    // RT-SAFE
    /// Playback continues at another position, or with another curve.
    pub(crate) fn jump(&mut self, position: u64, curve: &Curve) {
        self.next = curve.next_after(position);
        self.jumped = true;
    }

    // RT-SAFE
    /// The level at `position`, which moves on by one sample between two jumps.
    pub(crate) fn level(&mut self, position: u64, curve: &Curve, sample_rate: f64) -> f32 {
        while curve
            .0
            .get(self.next)
            .is_some_and(|point| point.sample <= position)
        {
            self.next += 1;
        }
        let target = curve.level_at(position, self.next);
        if self.jumped {
            self.jumped = false;
            self.offset = self.level.map_or(0.0, |level| level - target);
            self.offset_step = self.offset / (SMOOTH_SECONDS * sample_rate).max(1.0);
        }
        let level = target + self.offset;
        self.level = Some(level);
        // Stop at the target instead of moving past it.
        if self.offset.abs() > self.offset_step.abs() {
            self.offset -= self.offset_step;
        } else {
            self.offset = 0.0;
        }
        to_gain(level)
    }
}

// RT-SAFE
#[allow(
    clippy::cast_possible_truncation,
    reason = "samples are computed as f32"
)]
fn to_gain(level: f64) -> f32 {
    level as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(player: &mut CurvePlayer, curve: &Curve, from: u64, count: u64) -> Vec<f32> {
        (from..from + count)
            .map(|position| player.level(position, curve, 1_000.0))
            .collect()
    }

    fn close(levels: &[f32], expected: &[f32]) -> bool {
        levels.len() == expected.len()
            && levels
                .iter()
                .zip(expected)
                .all(|(a, b)| (a - b).abs() < 1e-6)
    }

    #[test]
    fn moves_evenly_between_points_and_holds_outside() {
        let curve = Curve::new([(2, 0.5), (6, 1.0), (8, 0.0)].into_iter());
        let mut player = CurvePlayer::default();
        let found = levels(&mut player, &curve, 0, 10);
        let expected = [0.5, 0.5, 0.5, 0.625, 0.75, 0.875, 1.0, 0.5, 0.0, 0.0];
        assert!(close(&found, &expected), "{found:?}");
    }

    #[test]
    fn no_points_mean_exactly_full_level() {
        let mut player = CurvePlayer::default();
        let found = levels(&mut player, &Curve::default(), 0, 3);
        assert!(
            found
                .iter()
                .all(|level| level.to_bits() == 1.0_f32.to_bits())
        );
    }

    #[test]
    fn jumps_are_smoothed_over_ten_milliseconds() {
        // At 1000 samples per second that is ten samples.
        let curve = Curve::new([(0, 0.0), (100, 1.0)].into_iter());
        let mut player = CurvePlayer::default();
        player.jump(0, &curve);
        let start = levels(&mut player, &curve, 0, 101);
        assert!(
            close(&start[..2], &[0.0, 0.01]),
            "no smoothing at the start"
        );
        player.jump(0, &curve);
        let again = levels(&mut player, &curve, 0, 101);
        let steps = again.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        assert!((again[0] - 1.0).abs() < 1e-6);
        assert!(steps.fold(0.0, f32::max) < 0.11);
        assert!(close(&again[10..], &start[10..]));
    }
}
