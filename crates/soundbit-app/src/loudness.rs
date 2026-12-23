//! Loudness after ITU-R BS.1770-4.
//!
//! The signal is weighted like human hearing and measured in overlapping blocks of 400 ms.
//! Blocks that are silent, or much quieter than the rest, do not count.

use std::f64::consts::PI;

/// Parts of a block: they start a quarter of a block apart.
const HOPS_PER_BLOCK: usize = 4;
const HOPS_PER_SECOND: usize = 10;

/// Blocks below this loudness are silence.
const ABSOLUTE_GATE: f64 = -70.0;
/// Blocks this much below the loudness of the others do not count either.
const RELATIVE_GATE: f64 = -10.0;

/// A second-order filter: feed-forward and feedback coefficients.
#[derive(Debug, Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
}

impl Biquad {
    /// The shelf that models the head: more treble above about 1.7 kHz.
    ///
    /// BS.1770 only lists coefficients for 48 kHz. These parameters reproduce them and give the
    /// same curve at other rates (B. De Man, "Evaluation of implementations of the EBU R128
    /// loudness measurement", 2018).
    fn head(sample_rate: f64) -> Self {
        let (frequency, gain, q) = (
            1_681.974_450_955_533,
            3.999_843_853_973_347,
            0.707_175_236_955_419_6,
        );
        let k = (PI * frequency / sample_rate).tan();
        let high = 10.0_f64.powf(gain / 20.0);
        let band = high.powf(0.499_666_774_154_541_6);
        let scale = 1.0 + k / q + k * k;
        Self {
            b: [
                (high + band * k / q + k * k) / scale,
                2.0 * (k * k - high) / scale,
                (high - band * k / q + k * k) / scale,
            ],
            a: [2.0 * (k * k - 1.0) / scale, (1.0 - k / q + k * k) / scale],
        }
    }

    /// The high-pass that makes low bass count less.
    fn low_cut(sample_rate: f64) -> Self {
        let (frequency, q) = (38.135_470_876_024_44, 0.500_327_037_323_877_3);
        let k = (PI * frequency / sample_rate).tan();
        let scale = 1.0 + k / q + k * k;
        Self {
            b: [1.0, -2.0, 1.0],
            a: [2.0 * (k * k - 1.0) / scale, (1.0 - k / q + k * k) / scale],
        }
    }

    fn process(&self, state: &mut [f64; 2], input: f64) -> f64 {
        let output = self.b[0] * input + state[0];
        state[0] = self.b[1] * input - self.a[0] * output + state[1];
        state[1] = self.b[2] * input - self.a[1] * output;
        output
    }
}

/// Weights interleaved samples in place for [`loudness`].
#[allow(
    clippy::cast_possible_truncation,
    reason = "a measurement does not need more than f32 precision"
)]
pub(crate) fn weight(samples: &mut [f32], channels: usize, sample_rate: u32) {
    let rate = f64::from(sample_rate);
    let filters = [Biquad::head(rate), Biquad::low_cut(rate)];
    for channel in 0..channels {
        let mut states = [[0.0; 2]; 2];
        for sample in samples.iter_mut().skip(channel).step_by(channels) {
            let mut value = f64::from(*sample);
            for (filter, state) in filters.iter().zip(&mut states) {
                value = filter.process(state, value);
            }
            *sample = value as f32;
        }
    }
}

/// Integrated loudness in LUFS of samples prepared by [`weight`], or `None` for silence. Audio
/// shorter than a block is measured as a single one.
pub(crate) fn loudness(weighted: &[f32], channels: usize, sample_rate: u32) -> Option<f64> {
    let hop = sample_rate as usize / HOPS_PER_SECOND * channels;
    let hops: Vec<f64> = weighted.chunks_exact(hop.max(1)).map(energy).collect();
    let mut blocks: Vec<f64> = hops
        .windows(HOPS_PER_BLOCK)
        .map(|hops| hops.iter().sum::<f64>() / count(hop * HOPS_PER_BLOCK / channels))
        .collect();
    if blocks.is_empty() {
        blocks.push(energy(weighted) / count(weighted.len() / channels).max(1.0));
    }
    let audible = mean_above(&blocks, ABSOLUTE_GATE)?;
    mean_above(&blocks, ABSOLUTE_GATE.max(in_lufs(audible) + RELATIVE_GATE)).map(in_lufs)
}

/// Mean power of the blocks louder than `gate`.
fn mean_above(blocks: &[f64], gate: f64) -> Option<f64> {
    let loud: Vec<f64> = blocks
        .iter()
        .copied()
        .filter(|&power| in_lufs(power) > gate)
        .collect();
    (!loud.is_empty()).then(|| loud.iter().sum::<f64>() / count(loud.len()))
}

fn energy(samples: &[f32]) -> f64 {
    samples
        .iter()
        .map(|&sample| f64::from(sample) * f64::from(sample))
        .sum()
}

fn in_lufs(power: f64) -> f64 {
    -0.691 + 10.0 * power.log10()
}

#[allow(
    clippy::cast_precision_loss,
    reason = "sample counts are far below 2^52"
)]
fn count(items: usize) -> f64 {
    items as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stereo sine wave with this peak level in dBFS.
    fn sine(frequency: f64, level: f64, seconds: usize, rate: u32) -> Vec<f32> {
        let peak = 10.0_f64.powf(level / 20.0);
        (0..seconds * rate as usize)
            .flat_map(|index| {
                let phase = count(index) * frequency / f64::from(rate);
                #[allow(clippy::cast_possible_truncation, reason = "test signal")]
                let sample = (peak * (2.0 * PI * phase).sin()) as f32;
                [sample; 2]
            })
            .collect()
    }

    fn measured(mut samples: Vec<f32>, rate: u32) -> Option<f64> {
        weight(&mut samples, 2, rate);
        loudness(&samples, 2, rate)
    }

    #[test]
    fn reference_tones_have_their_nominal_loudness() {
        // EBU Tech 3341, cases 1 and 2: a 1 kHz stereo tone at -23 and -33 dBFS.
        for rate in [44_100, 48_000, 96_000] {
            for level in [-23.0, -33.0] {
                let found = measured(sine(1_000.0, level, 20, rate), rate).expect("audible");
                assert!((found - level).abs() < 0.1, "{found} at {rate} Hz");
            }
        }
    }

    #[test]
    fn quiet_parts_do_not_count() {
        // EBU Tech 3341, case 3.
        let mut samples = sine(1_000.0, -36.0, 10, 48_000);
        samples.extend(sine(1_000.0, -23.0, 60, 48_000));
        samples.extend(sine(1_000.0, -36.0, 10, 48_000));
        let found = measured(samples, 48_000).expect("audible");
        assert!((found + 23.0).abs() < 0.1, "{found}");
    }

    #[test]
    fn silence_has_no_loudness_and_short_sounds_do() {
        assert_eq!(measured(vec![0.0; 96_000], 48_000), None);
        assert_eq!(measured(Vec::new(), 48_000), None);
        let mut short = sine(1_000.0, -23.0, 1, 48_000);
        short.truncate(2 * 4_800);
        let found = measured(short, 48_000).expect("audible");
        assert!((found + 23.0).abs() < 0.5, "{found}");
    }
}
