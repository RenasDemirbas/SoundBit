//! Repeatable pseudo-random numbers for noise that is shaped by filters.

/// Spreads the bits of a seed, so that neighbouring seeds give unrelated sequences.
const SEED_MULTIPLIER: u32 = 0x9E37_79B9;

/// White noise from Marsaglia's 32-bit xorshift generator. The same seed always gives the same
/// sequence, on every platform.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WhiteNoise {
    state: u32,
}

impl Default for WhiteNoise {
    fn default() -> Self {
        Self::new(0)
    }
}

impl WhiteNoise {
    /// Starts the sequence that belongs to `seed`.
    pub fn new(seed: u32) -> Self {
        let mixed = (seed ^ (seed >> 15)).wrapping_mul(SEED_MULTIPLIER);
        let mixed = mixed ^ (mixed >> 13);
        // Zero is the one state the generator cannot leave.
        Self {
            state: if mixed == 0 { SEED_MULTIPLIER } else { mixed },
        }
    }

    /// The next value, evenly distributed in `[-1, 1)`.
    pub fn next_sample(&mut self) -> f64 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        f64::from(self.state) / 2_147_483_648.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn is_balanced_and_repeatable() {
        for seed in [0, 1, 2, u32::MAX] {
            let mut noise = WhiteNoise::new(seed);
            let values: std::vec::Vec<f64> = (0..100_000).map(|_| noise.next_sample()).collect();
            assert!(values.iter().all(|value| (-1.0..1.0).contains(value)));
            let mean = values.iter().sum::<f64>() / 100_000.0;
            let power = values.iter().map(|value| value * value).sum::<f64>() / 100_000.0;
            assert!(mean.abs() < 0.01, "seed {seed}: mean {mean}");
            assert!(
                (power - 1.0 / 3.0).abs() < 0.01,
                "seed {seed}: power {power}"
            );
            let mut again = WhiteNoise::new(seed);
            let repeated: std::vec::Vec<f64> = (0..100_000).map(|_| again.next_sample()).collect();
            assert!(values == repeated, "seed {seed}");
        }
    }

    #[test]
    fn neighbouring_seeds_are_unrelated() {
        let (mut a, mut b) = (WhiteNoise::new(1_000), WhiteNoise::new(1_001));
        let product: f64 = (0..50_000).map(|_| a.next_sample() * b.next_sample()).sum();
        assert!((product / 50_000.0).abs() < 0.01);
    }
}
