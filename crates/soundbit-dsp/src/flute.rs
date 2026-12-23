//! A flute: a few harmonics that grow with the playing strength, breath noise around the pitch
//! and a puff of air at the start of the note.
//!
//! The spectrum follows Fletcher's measurements (see `docs/references/flute.md`): the level of
//! harmonic `n` goes with the `(n - 1)`-th power of a single "drive", which falls towards high
//! notes and rises with the playing strength.

use crate::Phase;
use crate::filter::{FilterResponse, Svf};
use crate::math::{decay_per_sample, sine, sqrt};
use crate::random::WhiteNoise;

/// Harmonics of the tone. Those above are inaudible at any setting.
const HARMONICS: usize = 6;

/// Pitch at which the drive has fallen to half, in hertz.
const REGISTER_HZ: f64 = 700.0;

/// Drive of the softest note relative to the loudest.
const SOFT_DRIVE: f64 = 0.35;

/// RMS level of the breath noise at full breath, relative to the fundamental's peak.
const BREATH_LEVEL: f64 = 0.15;

/// RMS level of the puff of air at full strength.
const PUFF_LEVEL: f64 = 0.3;

/// Time in which the puff fades by 60 dB, in seconds.
const PUFF_SECONDS: f64 = 0.16;

/// Extra second harmonic while the puff lasts: the tone nearly jumps to the octave.
const PUFF_OCTAVE: f64 = 0.25;

/// The puff is centred this far above the pitch, up to a limit in hertz.
const PUFF_RATIO: f64 = 3.0;
const PUFF_MAX_HZ: f64 = 5_000.0;

/// Width of the noise bands (see [`Svf::set_shape`]).
const NOISE_RESONANCE: f64 = 0.4;

/// Character of a flute. Every value is in `[0, 1]`.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FluteParams {
    /// Strength of the harmonics; 1 matches a concert flute played loudly.
    pub brightness: f64,
    /// Breath noise while the note sounds.
    pub breath: f64,
    /// Puff of air at the start of the note.
    pub puff: f64,
}

/// One sounding flute note.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FluteOsc {
    phase: Phase,
    levels: [f64; HARMONICS],
    noise: WhiteNoise,
    breath: Svf,
    breath_gain: f64,
    puff: Svf,
    puff_gain: f64,
    puff_level: f64,
    puff_decay: f64,
    gain: f64,
}

impl FluteOsc {
    /// Starts a note at `hz`. `strength` in `(0, 1]` is how hard it is blown.
    pub fn new(
        params: &FluteParams,
        hz: f64,
        sample_rate: f64,
        strength: f64,
        noise_seed: u32,
    ) -> Self {
        let mut flute = Self {
            levels: harmonic_levels(params, hz, strength),
            noise: WhiteNoise::new(noise_seed),
            puff_level: if params.puff > 0.0 { 1.0 } else { 0.0 },
            puff_decay: decay_per_sample(PUFF_SECONDS, sample_rate),
            ..Self::default()
        };
        flute.phase.set_frequency(hz, sample_rate);
        flute.gain = 1.0 / flute.levels.iter().sum::<f64>();

        // Soft notes are quieter as a whole, but not their share of air.
        let air = 1.4 - 0.4 * strength;
        flute.breath_gain = BREATH_LEVEL
            * params.breath
            * params.breath
            * air
            * tune_noise(&mut flute.breath, hz, sample_rate);
        let puff_hz = (hz * PUFF_RATIO).min(PUFF_MAX_HZ).max(hz);
        flute.puff_gain =
            PUFF_LEVEL * params.puff * tune_noise(&mut flute.puff, puff_hz, sample_rate);
        flute
    }

    /// Bends the pitch of the sounding note.
    pub fn set_frequency(&mut self, hz: f64, sample_rate: f64) {
        self.phase.set_frequency(hz, sample_rate);
    }

    /// Jumps to a position in the cycle, in `[0, 1)`.
    pub fn set_phase(&mut self, phase: f64) {
        self.phase.set_value(phase);
    }

    /// Produces the next sample.
    pub fn next_sample(&mut self) -> f32 {
        let step = self.phase.increment();
        let phase = self.phase.tick();
        let mut tone = 0.0;
        let mut number = 1.0;
        for (index, level) in self.levels.iter().enumerate() {
            // Harmonics beyond Nyquist would fold back as false tones.
            if index > 0 && step * number >= 0.5 {
                break;
            }
            let extra = if index == 1 {
                PUFF_OCTAVE * self.puff_level * level
            } else {
                0.0
            };
            tone += (level + extra) * sine(phase * number);
            number += 1.0;
        }

        let white = self.noise.next_sample() as f32;
        let mut air = f64::from(self.breath.process(white)) * self.breath_gain;
        if self.puff_level > 0.0 {
            air += f64::from(self.puff.process(white)) * self.puff_gain * self.puff_level;
            self.puff_level *= self.puff_decay;
            if self.puff_level < 1e-5 {
                self.puff_level = 0.0;
            }
        }
        ((tone + air) * self.gain) as f32
    }
}

/// Level of each harmonic relative to the fundamental.
fn harmonic_levels(params: &FluteParams, hz: f64, strength: f64) -> [f64; HARMONICS] {
    let octave = hz / REGISTER_HZ;
    let register = 1.0 / (1.0 + octave * octave);
    let drive = params.brightness * register * (SOFT_DRIVE + (1.0 - SOFT_DRIVE) * strength);
    let mut level = 1.0;
    [(); HARMONICS].map(|()| {
        let current = level;
        level *= drive;
        current
    })
}

/// Tunes `filter` to a band around `hz` and returns the gain that gives filtered white noise an
/// RMS level of 1 at any pitch and sample rate.
fn tune_noise(filter: &mut Svf, hz: f64, sample_rate: f64) -> f64 {
    filter.set_shape(FilterResponse::BandPass, NOISE_RESONANCE);
    filter.set_cutoff(hz, sample_rate);
    // White noise in [-1, 1) has power 1/3; the band passes pi * hz / (damping * rate) of it.
    sqrt(3.0 * filter.damping() * sample_rate / (core::f64::consts::PI * hz.max(1.0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: f64 = 48_000.0;

    fn params(brightness: f64, breath: f64, puff: f64) -> FluteParams {
        FluteParams {
            brightness,
            breath,
            puff,
        }
    }

    #[test]
    fn harmonics_follow_register_and_strength() {
        let full = params(1.0, 0.0, 0.0);
        let decibels = |hz, strength| {
            harmonic_levels(&full, hz, strength).map(|level: f64| 20.0 * level.log10())
        };
        // Fletcher 1975, middle octave: harmonics 2 and 3 within 10 dB of the fundamental.
        let c5 = decibels(523.25, 1.0);
        assert!(c5[1] < 0.0 && c5[2] > -10.0, "{c5:?}");
        // Third octave: every harmonic more than 10 dB below.
        let c6 = decibels(1_046.5, 1.0);
        assert!(c6[1] < -10.0, "{c6:?}");
        // Softer playing loses more of the higher harmonics.
        let soft = decibels(523.25, 0.3);
        assert!(c5[2] - soft[2] > c5[1] - soft[1] && soft[1] < c5[1]);
    }

    #[test]
    fn pure_settings_give_a_sine() {
        let mut flute = FluteOsc::new(&params(0.0, 0.0, 0.0), 1_000.0, RATE, 1.0, 7);
        for n in 0..1_000 {
            let expected = sine(f64::from(n) / 48.0) as f32;
            assert!((flute.next_sample() - expected).abs() < 1e-5);
        }
    }

    #[test]
    fn breath_level_does_not_depend_on_pitch_or_rate() {
        for rate in [44_100.0, 48_000.0, 96_000.0] {
            for hz in [262.0, 1_000.0, 2_000.0] {
                let mut filter = Svf::default();
                let gain = tune_noise(&mut filter, hz, rate);
                let mut noise = WhiteNoise::new(3);
                let power: f64 = (0..200_000)
                    .map(|_| f64::from(filter.process(noise.next_sample() as f32)) * gain)
                    .map(|sample| sample * sample)
                    .sum::<f64>()
                    / 200_000.0;
                assert!((power - 1.0).abs() < 0.25, "{hz} Hz at {rate}: {power}");
            }
        }
    }

    #[test]
    fn stays_bounded_at_every_setting() {
        for hz in [30.0, 440.0, 4_000.0, 12_000.0] {
            let mut flute = FluteOsc::new(&params(1.0, 1.0, 1.0), hz, RATE, 1.0, 1);
            for _ in 0..48_000 {
                let sample = flute.next_sample();
                assert!(sample.is_finite() && sample.abs() < 2.5, "{hz}: {sample}");
            }
        }
    }
}
