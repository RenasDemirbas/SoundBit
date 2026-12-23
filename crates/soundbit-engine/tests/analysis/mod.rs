//! Measuring rendered notes: partial levels, exact frequencies and decay times.

#![allow(
    dead_code,
    reason = "each test binary uses a different subset of the helpers"
)]
#![allow(
    clippy::expect_used,
    reason = "fixtures panic on invalid test data by design"
)]
#![allow(
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "measurements convert between sample counts and seconds"
)]

use std::f64::consts::TAU;

use soundbit_core::{
    Bpm, Instrument, Note, Pattern, Pitch, Song, StepsPerBeat, TimeSettings, TrackSettings,
    Velocity,
};
use soundbit_engine::{RenderOptions, render};

/// Steps per second of [`note_song`].
const STEPS_PER_SECOND: f64 = 20.0 * 16.0 / 60.0;

/// A song of one 12-second bar with a single note of about `seconds`.
pub(crate) fn note_song(instrument: &Instrument, pitch: u8, velocity: u8, seconds: f64) -> Song {
    let mut song = Song::new("Note");
    song.set_timing(TimeSettings {
        bpm: Bpm::new(20).expect("in range"),
        steps_per_beat: StepsPerBeat::new(16).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song");
    let id = song.add_instrument(instrument.clone()).expect("room");
    let mut pattern = Pattern::new("A", id);
    let length = (seconds * STEPS_PER_SECOND).round().max(1.0) as u16;
    let mut note = Note::new(Pitch::new(pitch).expect("valid"), 0, length).expect("valid");
    note.velocity = Velocity::new(velocity).expect("in range");
    pattern.insert_note(note).expect("empty");
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    song.place_clip(track, 0, pattern).expect("valid");
    song
}

/// The left channel of a single rendered note.
pub(crate) fn note(
    instrument: &Instrument,
    pitch: u8,
    velocity: u8,
    seconds: f64,
    sample_rate: u32,
) -> Vec<f64> {
    let options = RenderOptions {
        sample_rate,
        ..RenderOptions::default()
    };
    render(&note_song(instrument, pitch, velocity, seconds), &options)
        .expect("renders")
        .samples
        .iter()
        .step_by(2)
        .map(|&sample| f64::from(sample))
        .collect()
}

/// Amplitude of the component at `hz`, through a Hann window over all `samples`.
pub(crate) fn level(samples: &[f64], hz: f64, sample_rate: u32) -> f64 {
    // Turning vectors instead of calling `sin` for every sample keeps debug builds quick.
    let (step_im, step_re) = (TAU * hz / f64::from(sample_rate)).sin_cos();
    let (window_im, window_re) = (TAU / samples.len() as f64).sin_cos();
    let (mut x, mut y) = (1.0, 0.0);
    let (mut u, mut v) = (1.0, 0.0);
    let (mut re, mut im) = (0.0, 0.0);
    for sample in samples {
        let weighted = sample * (0.5 - 0.5 * u);
        re += weighted * x;
        im += weighted * y;
        (x, y) = (x * step_re - y * step_im, x * step_im + y * step_re);
        (u, v) = (u * window_re - v * window_im, u * window_im + v * window_re);
    }
    4.0 * re.hypot(im) / samples.len() as f64
}

/// Frequency of the strongest component within `cents` of `hz`.
pub(crate) fn frequency(samples: &[f64], hz: f64, cents: f64, sample_rate: u32) -> f64 {
    let at = |offset: f64| hz * (offset / 1_200.0).exp2();
    let (mut low, mut high) = (-cents, cents);
    let steps = 12;
    while high - low > 0.05 {
        let width = (high - low) / f64::from(steps);
        let best = (0..=steps)
            .map(|step| low + width * f64::from(step))
            .max_by(|a, b| {
                level(samples, at(*a), sample_rate).total_cmp(&level(samples, at(*b), sample_rate))
            })
            .expect("not empty");
        (low, high) = (best - width, best + width);
    }
    at(f64::midpoint(low, high))
}

/// Interval from `reference` to `hz` in cents.
pub(crate) fn cents(hz: f64, reference: f64) -> f64 {
    1_200.0 * (hz / reference).log2()
}

/// Amplitude ratio in decibels.
pub(crate) fn decibels(ratio: f64) -> f64 {
    20.0 * ratio.log10()
}

/// The part of `samples` from `start` lasting `length`, both in seconds.
pub(crate) fn slice(samples: &[f64], start: f64, length: f64, sample_rate: u32) -> &[f64] {
    let rate = f64::from(sample_rate);
    let first = (start * rate) as usize;
    &samples[first..first + (length * rate) as usize]
}

/// Time in which the component at `hz` fades by 60 dB, from its level in two windows of
/// `length` seconds that start at `from` and `to`.
pub(crate) fn decay_time(
    samples: &[f64],
    hz: f64,
    (from, to): (f64, f64),
    length: f64,
    sample_rate: u32,
) -> f64 {
    let at = |start| level(slice(samples, start, length, sample_rate), hz, sample_rate);
    60.0 * (to - from) / -decibels(at(to) / at(from))
}

/// Root mean square.
pub(crate) fn rms(samples: &[f64]) -> f64 {
    (samples.iter().map(|sample| sample * sample).sum::<f64>() / samples.len() as f64).sqrt()
}
