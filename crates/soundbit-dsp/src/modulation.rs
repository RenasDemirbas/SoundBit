//! Pitch modulation: a sweep at the start of a note plus vibrato.

use crate::Phase;
use crate::math::sine;

/// Pitch modulation settings for one sample rate.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PitchModParams {
    /// Offset in semitones at the start of the note.
    pub sweep_semitones: f64,
    /// Length of the glide from the offset to the note's pitch, in samples.
    pub sweep_samples: u32,
    /// Vibrato depth in semitones either side of the note.
    pub vibrato_semitones: f64,
    /// Vibrato frequency in hertz.
    pub vibrato_hz: f64,
    /// Samples before the vibrato starts.
    pub vibrato_delay: u32,
    /// Samples over which the vibrato grows to its full depth.
    pub vibrato_fade: u32,
    /// How far the vibrato moves the loudness: 0.1 is 10 % up and down.
    pub vibrato_loudness: f64,
}

impl PitchModParams {
    /// Converts musical units: `sweep_ms` and `delay_ms` in milliseconds, `depth_cents` in
    /// hundredths of a semitone.
    pub fn new(
        sweep_semitones: f64,
        sweep_ms: u16,
        depth_cents: f64,
        vibrato_hz: f64,
        delay_ms: u16,
        sample_rate: u32,
    ) -> Self {
        let samples = |ms: u16| {
            let total = u64::from(ms) * u64::from(sample_rate) / 1_000;
            u32::try_from(total).unwrap_or(u32::MAX)
        };
        let sweep_samples = samples(sweep_ms);
        Self {
            sweep_semitones: if sweep_samples == 0 {
                0.0
            } else {
                sweep_semitones
            },
            sweep_samples,
            vibrato_semitones: depth_cents / 100.0,
            vibrato_hz,
            vibrato_delay: samples(delay_ms),
            vibrato_fade: 0,
            vibrato_loudness: 0.0,
        }
    }

    /// Lets the vibrato grow over `fade_ms` and move the loudness by `loudness` (0.1 is 10 %).
    #[must_use]
    pub fn with_swell(self, fade_ms: u16, loudness: f64, sample_rate: u32) -> Self {
        let fade = u64::from(fade_ms) * u64::from(sample_rate) / 1_000;
        Self {
            vibrato_fade: u32::try_from(fade).unwrap_or(u32::MAX),
            vibrato_loudness: loudness,
            ..self
        }
    }

    fn has_vibrato(&self) -> bool {
        self.vibrato_semitones != 0.0 || self.vibrato_loudness != 0.0
    }

    /// Whether neither pitch nor loudness ever move, so the oscillator frequency can be set
    /// once.
    pub fn is_static(&self) -> bool {
        self.sweep_semitones == 0.0 && !self.has_vibrato()
    }
}

/// The running modulation of one note.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PitchMod {
    params: PitchModParams,
    elapsed: u32,
    lfo: Phase,
    /// Where the vibrato is right now, in `[-1, 1]`.
    swing: f64,
}

impl PitchMod {
    /// Starts modulating a new note.
    pub fn start(&mut self, params: PitchModParams, sample_rate: f64) {
        self.params = params;
        self.elapsed = 0;
        self.lfo.set_frequency(params.vibrato_hz, sample_rate);
        self.lfo.reset();
        self.swing = 0.0;
    }

    /// Returns the current pitch offset in semitones and advances by one sample.
    pub fn next_offset(&mut self) -> f64 {
        let params = &self.params;
        let mut offset = 0.0;
        if self.elapsed < params.sweep_samples {
            let remaining = 1.0 - f64::from(self.elapsed) / f64::from(params.sweep_samples);
            offset += params.sweep_semitones * remaining;
        }
        if params.has_vibrato() && self.elapsed >= params.vibrato_delay {
            // The LFO starts at a zero crossing, so the vibrato sets in without a jump.
            self.swing = sine(self.lfo.tick());
            let sounding = self.elapsed - params.vibrato_delay;
            if sounding < params.vibrato_fade {
                self.swing *= f64::from(sounding) / f64::from(params.vibrato_fade);
            }
            offset += params.vibrato_semitones * self.swing;
        }
        self.elapsed = self.elapsed.saturating_add(1);
        offset
    }

    /// Loudness factor that belongs to the last offset; 1 without vibrato.
    pub fn gain(&self) -> f32 {
        (1.0 + self.params.vibrato_loudness * self.swing) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RATE: u32 = 48_000;

    fn modulator(params: PitchModParams) -> PitchMod {
        let mut pitch = PitchMod::default();
        pitch.start(params, f64::from(SAMPLE_RATE));
        pitch
    }

    #[test]
    fn sweep_glides_linearly_to_the_note() {
        let mut pitch = modulator(PitchModParams::new(24.0, 1, 0.0, 5.0, 0, SAMPLE_RATE));
        let offsets: std::vec::Vec<f64> = (0..50).map(|_| pitch.next_offset()).collect();
        assert_eq!(offsets[0], 24.0);
        assert!((offsets[24] - 12.0).abs() < 1e-9);
        assert_eq!(offsets[48], 0.0);
    }

    #[test]
    fn vibrato_waits_then_wobbles_symmetrically() {
        let mut pitch = modulator(PitchModParams::new(0.0, 0, 50.0, 6.0, 100, SAMPLE_RATE));
        let offsets: std::vec::Vec<f64> = (0..48_000).map(|_| pitch.next_offset()).collect();
        assert!(offsets[..4_800].iter().all(|&o| o == 0.0));
        let max = offsets.iter().copied().fold(f64::MIN, f64::max);
        let min = offsets.iter().copied().fold(f64::MAX, f64::min);
        assert!(
            (max - 0.5).abs() < 1e-3 && (min + 0.5).abs() < 1e-3,
            "{min}..{max}"
        );
    }

    #[test]
    fn vibrato_can_grow_and_move_the_loudness() {
        let params = PitchModParams::new(0.0, 0, 50.0, 5.0, 100, SAMPLE_RATE);
        let mut pitch = modulator(params.with_swell(1_000, 0.1, SAMPLE_RATE));
        let depth = |pitch: &mut PitchMod, samples: usize| {
            (0..samples)
                .map(|_| {
                    let offset = pitch.next_offset();
                    assert!((f64::from(pitch.gain()) - (1.0 + offset / 5.0)).abs() < 1e-6);
                    offset
                })
                .fold(0.0, f64::max)
        };
        assert_eq!(depth(&mut pitch, 4_800), 0.0, "delay");
        let early = depth(&mut pitch, 9_600);
        assert!(early > 0.0 && early < 0.1, "{early}");
        depth(&mut pitch, 48_000);
        assert!((depth(&mut pitch, 48_000) - 0.5).abs() < 1e-3);
        assert!(
            !PitchModParams::default()
                .with_swell(0, 0.1, 48_000)
                .is_static()
        );
    }

    #[test]
    fn zero_length_sweep_is_static() {
        assert!(PitchModParams::new(12.0, 0, 0.0, 5.0, 0, SAMPLE_RATE).is_static());
        assert!(!PitchModParams::new(0.0, 0, 10.0, 5.0, 0, SAMPLE_RATE).is_static());
    }
}
