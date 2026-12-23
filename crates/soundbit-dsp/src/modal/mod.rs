//! Struck and plucked instruments as a sum of decaying partials (modal synthesis).
//!
//! Every partial is a sine with its own level and decay time. It is computed by turning and
//! shrinking a vector once per sample, which takes four multiplications and two additions and
//! needs no sine function while the note sounds. The models ([`ModalModel`]) decide which
//! partials a note has.

mod guitar;
mod kalimba;

use crate::filter::Svf;
use crate::math::{decay_per_sample, exp2, sine, sqrt};
use crate::random::WhiteNoise;

/// Most partials a note can have.
pub const MAX_PARTIALS: usize = 64;

/// Partials computed together; divides [`MAX_PARTIALS`].
const LANES: usize = 4;

/// Partials above this share of the sample rate are left out, so nothing folds back.
const HIGHEST_STEP: f64 = 0.45;

/// Samples between two updates of the pitch and the list of audible partials.
const CONTROL_PERIOD: u32 = 64;

/// A partial is dropped once its squared level falls below this (-100 dB).
const INAUDIBLE: f64 = 1e-10;

/// Output level of a note: the root of the summed squared partial levels.
const NOTE_LEVEL: f64 = 0.7;

/// Which instrument a [`ModalOsc`] models.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModalModel {
    /// Thumb piano: plucked metal tines on a wooden box.
    Kalimba,
    /// Classical guitar: plucked nylon strings.
    Guitar,
}

/// Settings of a modal voice. Every value is in `[0, 1]`; 0.5 is the natural instrument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModalParams {
    /// The modelled instrument.
    pub model: ModalModel,
    /// Strength of the high partials.
    pub brightness: f64,
    /// How long notes ring: every quarter doubles or halves the time.
    pub decay: f64,
    /// Noise of the finger or hammer.
    pub strike: f64,
    /// Resonance of the instrument's body.
    pub body: f64,
}

impl ModalParams {
    /// Factor for every decay time.
    fn time_scale(&self) -> f64 {
        exp2((self.decay - 0.5) * 4.0)
    }

    /// How hard the note is played: brightness and playing strength together, in `[0, 1]`.
    fn hardness(&self, strength: f64) -> f64 {
        self.brightness * (0.35 + 0.65 * strength)
    }
}

/// One sounding note of a modal instrument.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModalOsc {
    count: usize,
    re: [f64; MAX_PARTIALS],
    im: [f64; MAX_PARTIALS],
    turn_re: [f64; MAX_PARTIALS],
    turn_im: [f64; MAX_PARTIALS],
    /// Cycles per sample at the note's own pitch.
    step: [f64; MAX_PARTIALS],
    /// Level kept per sample.
    keep: [f64; MAX_PARTIALS],
    /// Sum of the squared levels of all partials the model asked for.
    energy: f64,
    hz: f64,
    sample_rate: f64,
    bend: f64,
    next_bend: f64,
    until_control: u32,
    noise: WhiteNoise,
    noise_filter: Svf,
    noise_level: f64,
    noise_keep: f64,
}

impl Default for ModalOsc {
    fn default() -> Self {
        let none = [0.0; MAX_PARTIALS];
        Self {
            count: 0,
            re: none,
            im: none,
            turn_re: none,
            turn_im: none,
            step: none,
            keep: none,
            energy: 0.0,
            hz: 0.0,
            sample_rate: 1.0,
            bend: 1.0,
            next_bend: 1.0,
            until_control: CONTROL_PERIOD,
            noise: WhiteNoise::default(),
            noise_filter: Svf::default(),
            noise_level: 0.0,
            noise_keep: 0.0,
        }
    }
}

impl ModalOsc {
    /// Strikes a note at `hz`. `strength` in `(0, 1]` is how hard.
    pub fn new(
        params: &ModalParams,
        hz: f64,
        sample_rate: f64,
        strength: f64,
        noise_seed: u32,
    ) -> Self {
        let mut note = Self {
            hz,
            sample_rate,
            noise: WhiteNoise::new(noise_seed),
            ..Self::default()
        };
        match params.model {
            ModalModel::Kalimba => kalimba::strike(&mut note, params, strength),
            ModalModel::Guitar => guitar::strike(&mut note, params, strength),
        }
        note.normalize();
        note
    }

    /// Adds a partial that starts at `level` and fades by 60 dB within `seconds`. Partials that
    /// cannot be heard, or that no longer fit, only count towards the note's level.
    fn add(&mut self, hz: f64, level: f64, seconds: f64) {
        self.energy += level * level;
        let step = hz / self.sample_rate;
        if self.count == MAX_PARTIALS || step >= HIGHEST_STEP || level * level < INAUDIBLE {
            return;
        }
        let index = self.count;
        self.re[index] = level;
        self.step[index] = step;
        self.keep[index] = decay_per_sample(seconds, self.sample_rate);
        self.tune(index);
        self.count += 1;
    }

    /// Adds the noise of the strike: a band around `hz` that fades within `seconds`.
    fn add_noise(&mut self, hz: f64, level: f64, seconds: f64) {
        let hz = hz.min(0.4 * self.sample_rate);
        self.noise_level = level * self.noise_filter.tune_noise_band(hz, self.sample_rate);
        self.noise_keep = decay_per_sample(seconds, self.sample_rate);
    }

    /// Brings every note to the same level, whatever its spectrum.
    fn normalize(&mut self) {
        if self.energy <= 0.0 {
            return;
        }
        let gain = NOTE_LEVEL / sqrt(self.energy);
        for level in &mut self.re[..self.count] {
            *level *= gain;
        }
        self.noise_level *= gain;
    }

    /// Sets how far partial `index` turns per sample at the current bend.
    fn tune(&mut self, index: usize) {
        let step = self.step[index] * self.bend;
        // A partial bent beyond the limit would fold back; it is silenced instead.
        let keep = if step < HIGHEST_STEP {
            self.keep[index]
        } else {
            0.0
        };
        self.turn_re[index] = keep * sine(step + 0.25);
        self.turn_im[index] = keep * sine(step);
    }

    /// Whether the next sample takes over a changed pitch. Pitches set at other times are
    /// ignored, so callers can save the work of computing them.
    pub fn takes_pitch(&self) -> bool {
        self.until_control == 0
    }

    /// Bends the pitch of the sounding note. Takes effect within 64 samples.
    pub fn set_frequency(&mut self, hz: f64) {
        self.next_bend = if self.hz > 0.0 { hz / self.hz } else { 1.0 };
    }

    /// Whether everything has died away.
    pub fn is_silent(&self) -> bool {
        self.count == 0 && self.noise_level == 0.0
    }

    /// Sum of the squared levels of the sounding partials.
    pub fn power(&self) -> f64 {
        (0..self.count).map(|index| self.power_of(index)).sum()
    }

    fn power_of(&self, index: usize) -> f64 {
        self.re[index] * self.re[index] + self.im[index] * self.im[index]
    }

    /// Produces the next sample.
    pub fn next_sample(&mut self) -> f32 {
        if self.until_control == 0 {
            self.control();
        }
        self.until_control -= 1;

        let mut out = self.turn_partials();
        if self.noise_level > 0.0 {
            let white = self.noise.next_sample() as f32;
            out += f64::from(self.noise_filter.process(white)) * self.noise_level;
            self.noise_level *= self.noise_keep;
        }
        out as f32
    }

    /// Advances every partial by one sample and returns their sum. Working in fixed groups lets
    /// the compiler use vector instructions; the order of the sum stays the same everywhere.
    fn turn_partials(&mut self) -> f64 {
        let groups = self.count.div_ceil(LANES);
        let turns = self
            .turn_re
            .chunks_exact(LANES)
            .zip(self.turn_im.chunks_exact(LANES));
        let partials = self
            .re
            .chunks_exact_mut(LANES)
            .zip(self.im.chunks_exact_mut(LANES));
        let mut sums = [0.0; LANES];
        for ((re, im), (turn_re, turn_im)) in partials.zip(turns).take(groups) {
            for lane in 0..LANES {
                let (x, y) = (re[lane], im[lane]);
                sums[lane] += y;
                re[lane] = x * turn_re[lane] - y * turn_im[lane];
                im[lane] = x * turn_im[lane] + y * turn_re[lane];
            }
        }
        (sums[0] + sums[1]) + (sums[2] + sums[3])
    }

    /// Applies a changed pitch and drops what can no longer be heard.
    fn control(&mut self) {
        self.until_control = CONTROL_PERIOD;
        if self.noise_level * self.noise_level < INAUDIBLE {
            self.noise_level = 0.0;
        }
        let mut index = 0;
        while index < self.count {
            if self.power_of(index) < INAUDIBLE {
                self.remove(index);
            } else {
                index += 1;
            }
        }
        if (self.next_bend - self.bend).abs() > 0.0 {
            self.bend = self.next_bend;
            for index in 0..self.count {
                self.tune(index);
            }
        }
    }

    /// Moves the last partial into the place of partial `index` and clears the last place.
    fn remove(&mut self, index: usize) {
        self.count -= 1;
        let last = self.count;
        for values in [
            &mut self.re,
            &mut self.im,
            &mut self.turn_re,
            &mut self.turn_im,
            &mut self.step,
            &mut self.keep,
        ] {
            values[index] = values[last];
            values[last] = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    const RATE: f64 = 48_000.0;

    fn params(model: ModalModel) -> ModalParams {
        ModalParams {
            model,
            brightness: 0.5,
            decay: 0.5,
            strike: 0.5,
            body: 0.5,
        }
    }

    fn single(hz: f64, seconds: f64) -> ModalOsc {
        let mut note = ModalOsc {
            hz,
            sample_rate: RATE,
            ..ModalOsc::default()
        };
        note.add(hz, 1.0, seconds);
        note
    }

    #[test]
    fn a_partial_is_a_decaying_sine() {
        let mut note = single(480.0, 0.5);
        for n in 0..24_000 {
            let time = f64::from(n);
            let expected = (time / 100.0 * std::f64::consts::TAU).sin()
                * 10.0_f64.powf(-3.0 * time / 24_000.0);
            let sample = f64::from(note.next_sample());
            assert!((sample - expected).abs() < 1e-5, "{n}: {sample} {expected}");
        }
    }

    #[test]
    fn partials_near_nyquist_are_left_out() {
        assert_eq!(single(0.46 * RATE, 1.0).count, 0);
        assert_eq!(single(0.44 * RATE, 1.0).count, 1);
    }

    #[test]
    fn bending_moves_every_partial() {
        let mut note = single(1_000.0, 10.0);
        note.set_frequency(1_500.0);
        for _ in 0..CONTROL_PERIOD {
            note.next_sample();
        }
        let samples: Vec<f32> = (0..48_000).map(|_| note.next_sample()).collect();
        let rises = samples
            .windows(2)
            .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
            .count();
        assert!((1_499..=1_501).contains(&rises), "{rises} cycles");
        note.set_frequency(1_000_000.0);
        for _ in 0..2 * CONTROL_PERIOD {
            assert!(note.next_sample().is_finite());
        }
    }

    #[test]
    fn notes_end_and_stay_silent() {
        for model in [ModalModel::Kalimba, ModalModel::Guitar] {
            let mut note = ModalOsc::new(&params(model), 440.0, RATE, 1.0, 1);
            assert!(!note.is_silent() && note.power() > 0.1);
            let mut samples = 0;
            while !note.is_silent() {
                assert!(note.next_sample().is_finite());
                samples += 1;
                assert!(samples < 20 * 48_000, "{model:?} never ends");
            }
            assert!(note.next_sample().abs() <= 0.0);
        }
    }

    #[test]
    fn stays_bounded_at_every_setting() {
        for model in [ModalModel::Kalimba, ModalModel::Guitar] {
            for hz in [8.2, 82.0, 440.0, 4_000.0, 12_500.0] {
                for value in [0.0, 1.0] {
                    let extreme = ModalParams {
                        model,
                        brightness: value,
                        decay: value,
                        strike: value,
                        body: value,
                    };
                    let mut note = ModalOsc::new(&extreme, hz, RATE, 1.0, 1);
                    for _ in 0..24_000 {
                        let sample = note.next_sample();
                        assert!(sample.is_finite() && sample.abs() < 4.0, "{hz}: {sample}");
                    }
                }
            }
        }
    }
}
