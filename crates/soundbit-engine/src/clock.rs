//! Conversion from musical steps to sample positions.

use std::sync::Arc;

use soundbit_core::{StepTempo, TempoMap, TimeSettings};

/// Fractional bits of a position between two samples.
const FRACTION_BITS: u32 = 64;

/// Added before a position is cut to a whole sample. Every step of a song that changes its tempo
/// is rounded down by less than 2^-64 samples, so even the longest song stays far below this.
/// Without it, a position that is a whole number could end up one sample early.
const TOLERANCE: u128 = 1 << (FRACTION_BITS - 32);

/// Maps step positions to sample positions with exact integer arithmetic, so timing never
/// drifts and is identical on every platform.
///
/// With a constant tempo each position is computed from the start of the song. If the tempo
/// changes, the lengths of all steps up to the last change are added up once, with 64 fractional
/// bits, and rounded only when a whole sample is needed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StepClock {
    /// `sample_rate * 60`: samples per minute.
    samples_per_minute: u64,
    /// `bpm * steps_per_beat`: steps per minute, once the tempo no longer changes.
    steps_per_minute: u64,
    /// Delay applied to every odd step.
    swing_delay: u64,
    /// The part of the song in which the tempo changes.
    changes: Option<Arc<Changes>>,
}

/// Positions of the steps before the tempo settles.
#[derive(Debug, PartialEq, Eq)]
struct Changes {
    steps: Vec<StepStart>,
    /// Where the first step after them starts, in samples with [`FRACTION_BITS`].
    end: u128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StepStart {
    /// First sample of the step without swing.
    straight: u64,
    /// Delay by swing if the step is odd.
    swing_delay: u64,
}

impl StepClock {
    pub(crate) fn new(timing: TimeSettings, tempo: &TempoMap, sample_rate: u32) -> Self {
        let samples_per_minute = u64::from(sample_rate) * 60;
        let steps_per_beat = u64::from(timing.steps_per_beat.get());
        let swing = u64::from(timing.swing.get());
        let settled = tempo.at(tempo.settled_at());
        let steps_per_minute =
            u64::from(settled.numerator) * steps_per_beat / u64::from(settled.denominator);
        let changes = (tempo.settled_at() > 0).then(|| {
            let step_length = |tempo: StepTempo| {
                let samples =
                    u128::from(samples_per_minute * u64::from(tempo.denominator)) << FRACTION_BITS;
                samples / u128::from(u64::from(tempo.numerator) * steps_per_beat)
            };
            let mut end = 0;
            let steps = (0..tempo.settled_at()).map(|step| {
                let length = step_length(tempo.at(step));
                let start = StepStart {
                    straight: whole_samples(end),
                    swing_delay: whole_samples(length * u128::from(swing) / 200),
                };
                end += length;
                start
            });
            let steps = steps.collect();
            Arc::new(Changes { steps, end })
        });
        Self {
            samples_per_minute,
            steps_per_minute,
            // Full swing (100 %) delays odd steps by half a step.
            swing_delay: samples_per_minute * swing / (steps_per_minute * 200),
            changes,
        }
    }

    /// The step playing at `sample`, ignoring swing. Used to show the playback position.
    pub(crate) fn step_at(&self, sample: u64) -> u64 {
        let Some(changes) = &self.changes else {
            return sample * self.steps_per_minute / self.samples_per_minute;
        };
        let end = whole_samples(changes.end);
        if sample >= end {
            let after = (sample - end) * self.steps_per_minute / self.samples_per_minute;
            return changes.steps.len() as u64 + after;
        }
        let started = changes
            .steps
            .partition_point(|step| step.straight <= sample);
        started.saturating_sub(1) as u64
    }

    /// The sample at which `step` begins, ignoring swing.
    pub(crate) fn straight_at(&self, step: u64) -> u64 {
        self.step_start(step).0
    }

    /// The sample at which `step` begins.
    pub(crate) fn sample_at(&self, step: u64) -> u64 {
        let (straight, swing_delay) = self.step_start(step);
        if step % 2 == 1 {
            straight + swing_delay
        } else {
            straight
        }
    }

    /// Start of a step without swing, and its delay if it is odd.
    fn step_start(&self, step: u64) -> (u64, u64) {
        let Some(changes) = &self.changes else {
            let straight = step * self.samples_per_minute / self.steps_per_minute;
            return (straight, self.swing_delay);
        };
        let index = usize::try_from(step).unwrap_or(usize::MAX);
        if let Some(start) = changes.steps.get(index) {
            return (start.straight, start.swing_delay);
        }
        let after = u128::from(step - changes.steps.len() as u64);
        let samples = (after * u128::from(self.samples_per_minute)) << FRACTION_BITS;
        let straight = changes.end + samples / u128::from(self.steps_per_minute);
        (whole_samples(straight), self.swing_delay)
    }
}

/// Cuts a position with [`FRACTION_BITS`] to a whole sample.
fn whole_samples(position: u128) -> u64 {
    u64::try_from((position + TOLERANCE) >> FRACTION_BITS).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundbit_core::{Bpm, Song, SongPosition, StepsPerBeat, Swing, TempoChange, TempoPoint};

    fn timing(bpm: u16, swing: u8) -> TimeSettings {
        TimeSettings {
            bpm: Bpm::new(bpm).expect("valid bpm"),
            swing: Swing::new(swing).expect("valid swing"),
            ..TimeSettings::default()
        }
    }

    /// Points are `(step, bpm, change)`; the bar does not matter for the clock.
    fn clock_for(
        timing: TimeSettings,
        points: &[(u16, u16, TempoChange)],
        sample_rate: u32,
    ) -> StepClock {
        let mut song = Song::new("Clock");
        song.set_timing(timing).expect("empty song");
        let steps_per_bar = timing.steps_per_bar();
        let points = points.iter().map(|&(step, bpm, change)| TempoPoint {
            at: SongPosition::new(step / steps_per_bar, step % steps_per_bar),
            bpm: Bpm::new(bpm).expect("valid bpm"),
            change,
        });
        song.set_tempo_points(points.collect()).expect("valid");
        StepClock::new(timing, &song.tempo_map(), sample_rate)
    }

    #[test]
    fn points_with_the_same_tempo_change_nothing() {
        for (bpm, steps_per_beat, swing) in [(140, 4, 0), (97, 3, 33), (401 / 3, 7, 100)] {
            let timing = TimeSettings {
                steps_per_beat: StepsPerBeat::new(steps_per_beat).expect("valid"),
                ..timing(bpm, swing)
            };
            let points = [
                (1, bpm, TempoChange::Glide),
                (77, bpm, TempoChange::Jump),
                (1_500, bpm, TempoChange::Glide),
            ];
            for rate in [44_100, 48_000] {
                let plain = clock_for(timing, &[], rate);
                let changing = clock_for(timing, &points, rate);
                for step in 0..6_000 {
                    let start = plain.sample_at(step);
                    assert_eq!(start, changing.sample_at(step), "step {step}");
                    // At the first sample of a step the two may round differently.
                    assert_eq!(plain.step_at(start + 1), changing.step_at(start + 1));
                }
            }
        }
    }

    #[test]
    fn a_jump_is_exact() {
        // 120 bpm for 10 steps of 6000 samples, then 140 bpm.
        let jump = clock_for(timing(120, 0), &[(10, 140, TempoChange::Jump)], 48_000);
        let after = clock_for(timing(140, 0), &[], 48_000);
        for step in 0..10 {
            assert_eq!(jump.sample_at(step), step * 6_000);
        }
        for step in 0..5_000 {
            assert_eq!(jump.sample_at(10 + step), 60_000 + after.sample_at(step));
        }
    }

    /// `a / b` in lowest terms.
    fn reduced(a: u128, b: u128) -> (u128, u128) {
        let (mut x, mut y) = (a, b);
        while y > 0 {
            (x, y) = (y, x % y);
        }
        (a / x, b / x)
    }

    #[test]
    fn glides_match_exact_fractions() {
        // From 90 to 60 bpm in 15 steps: 88, 86, ... bpm. The sum of the step lengths is added
        // up as an exact fraction for comparison.
        let points = [(5, 90, TempoChange::Jump), (20, 60, TempoChange::Glide)];
        let clock = clock_for(timing(120, 0), &points, 44_100);
        let samples_per_minute = 44_100 * 60;
        let mut exact = (0, 1);
        for step in 0..60 {
            assert_eq!(u128::from(clock.sample_at(step)), exact.0 / exact.1);
            let bpm = match step {
                0..5 => 120,
                5..20 => 90 - 2 * u128::from(step - 5),
                _ => 60,
            };
            let steps_per_minute = bpm * 4;
            exact = reduced(
                exact.0 * steps_per_minute + samples_per_minute * exact.1,
                exact.1 * steps_per_minute,
            );
        }
    }

    #[test]
    fn swing_follows_the_tempo() {
        let points = [(4, 60, TempoChange::Jump)];
        let clock = clock_for(timing(120, 50), &points, 48_000);
        assert_eq!(clock.sample_at(1), 6_000 + 1_500);
        assert_eq!(clock.sample_at(4), 24_000);
        assert_eq!(clock.sample_at(5), 24_000 + 12_000 + 3_000);
    }

    #[test]
    fn positions_convert_both_ways() {
        let points = [(16, 200, TempoChange::Glide), (40, 45, TempoChange::Glide)];
        let clock = clock_for(timing(100, 0), &points, 44_100);
        for step in 0..100 {
            let start = clock.sample_at(step);
            assert_eq!(clock.step_at(start), step);
            assert_eq!(clock.step_at(clock.sample_at(step + 1) - 1), step);
        }
    }

    #[test]
    fn straight_steps_are_evenly_spaced() {
        // 120 bpm, 4 steps per beat: 8 steps per second, 6000 samples per step at 48 kHz.
        let clock = clock_for(timing(120, 0), &[], 48_000);
        let starts: Vec<u64> = (0..4).map(|step| clock.sample_at(step)).collect();
        assert_eq!(starts, [0, 6_000, 12_000, 18_000]);
    }

    #[test]
    fn fractional_steps_do_not_drift() {
        // 140 bpm: 5142.857... samples per step. Rounding each step and summing would drift to
        // 35994 after seven steps; computing from the start gives exactly 36000.
        let clock = clock_for(timing(140, 0), &[], 48_000);
        assert_eq!(clock.sample_at(1), 5_142);
        assert_eq!(clock.sample_at(7), 36_000);
    }

    #[test]
    fn swing_delays_odd_steps() {
        let clock = clock_for(timing(120, 50), &[], 48_000);
        assert_eq!(clock.sample_at(1), 6_000 + 1_500);
        assert_eq!(clock.sample_at(2), 12_000);
    }
}
