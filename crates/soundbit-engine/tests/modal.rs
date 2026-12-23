//! Kalimba and guitar, measured on rendered notes: tuning, partials, decay and dynamics.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod analysis;
mod common;

use analysis::{cents, decay_time, decibels, frequency, level, note, note_song, slice};
use common::audio_hash;
use soundbit_core::{
    Instrument, ModalBody, ModalBrightness, ModalModel, ModalStrike, ModalVoice, Voice,
};
use soundbit_dsp::math::note_frequency;
use soundbit_engine::{RenderOptions, render};

/// Hashes of a natural C4 (kalimba) and E3 (guitar); see `SHOWCASE_HASH` in `render.rs` for
/// when to change them.
const KALIMBA_HASH: u64 = 0x4acd_d1a4_f9d7_ba99;
const GUITAR_HASH: u64 = 0x1fe7_0c31_6942_8219;

fn natural(model: ModalModel) -> Instrument {
    Instrument::new("Modal", Voice::Modal(ModalVoice::new(model)))
}

/// Only the string or tine: no noise, no body.
fn bare(model: ModalModel, brightness: u8) -> Instrument {
    Instrument::new(
        "Bare",
        Voice::Modal(ModalVoice {
            brightness: ModalBrightness::new(brightness).expect("in range"),
            strike: ModalStrike::MIN,
            body: ModalBody::MIN,
            ..ModalVoice::new(model)
        }),
    )
}

#[test]
fn modal_voices_match_golden_hashes() {
    for (model, pitch, expected) in [
        (ModalModel::Kalimba, 60, KALIMBA_HASH),
        (ModalModel::Guitar, 52, GUITAR_HASH),
    ] {
        let song = note_song(&natural(model), pitch, 100, 1.0);
        let rendered = render(&song, &RenderOptions::default()).expect("renders");
        let hash = audio_hash(&rendered.samples);
        assert_eq!(
            hash, expected,
            "golden audio changed: new hash for {model} is {hash:#018x}"
        );
    }
}

#[test]
fn fundamentals_are_in_tune() {
    for (model, pitches) in [
        (ModalModel::Kalimba, [55, 60, 72, 84, 91]),
        (ModalModel::Guitar, [40, 45, 55, 64, 76]),
    ] {
        for sample_rate in [44_100, 48_000] {
            for pitch in pitches {
                let target = note_frequency(pitch);
                let samples = note(&natural(model), pitch, 100, 1.6, sample_rate);
                let steady = slice(&samples, 0.4, 1.0, sample_rate);
                let error = cents(frequency(steady, target, 20.0, sample_rate), target);
                println!("{model} {pitch} at {sample_rate}: {error:+.2} cents");
                assert!(error.abs() < 2.0);
            }
        }
    }
}

#[test]
fn kalimba_overtone_matches_the_measured_tines() {
    // Chapman 2006, table 1: fundamental and first overtone in hertz, with the nearest pitch.
    for (fundamental, overtone, pitch) in [
        (304.0, 1_780.0, 63),
        (336.0, 1_890.0, 64),
        (415.0, 2_390.0, 68),
        (462.0, 2_590.0, 70),
        (581.0, 3_080.0, 74),
    ] {
        let hz = note_frequency(pitch);
        let samples = note(&bare(ModalModel::Kalimba, 100), pitch, 127, 1.0, 48_000);
        let start = slice(&samples, 0.0, 0.25, 48_000);
        let expected = overtone / fundamental;
        let found = frequency(start, hz * expected, 200.0, 48_000) / hz;
        println!("{fundamental} Hz: overtone ratio {found:.2}, measured {expected:.2}");
        assert!((found / expected - 1.0).abs() < 0.1);
    }
}

#[test]
fn guitar_partials_follow_the_plucked_string() {
    for pitch in [40, 52, 64, 76] {
        let hz = note_frequency(pitch);
        let samples = note(&bare(ModalModel::Guitar, 0), pitch, 100, 2.0, 48_000);
        let octaves = hz / 660.0;
        let stiffness = 3e-5 + 6e-5 * octaves * octaves;
        let ring = 7.0 / (1.0 + hz / 400.0);
        for number in 1..=5 {
            let n = f64::from(number);
            let target = n * hz * (1.0 + stiffness * n * n).sqrt();
            let steady = slice(&samples, 0.05, 1.0, 48_000);
            let found = frequency(steady, target, 20.0, 48_000);
            assert!((found / target - 1.0).abs() < 1e-3, "{pitch}/{number}");

            let model = 1.0 / (1.0 / ring + target / 1_000.0);
            let from = 0.05 + 0.1 * model;
            let seconds = decay_time(&samples, target, (from, from + 0.3 * model), 0.1, 48_000);
            println!(
                "{pitch} partial {number}: decay {seconds:.2} s, model {model:.2} s, level {:.1} dB",
                decibels(level(steady, target, 48_000))
            );
            assert!((seconds / model - 1.0).abs() < 0.1);
        }
    }
}

#[test]
fn harder_notes_are_brighter() {
    for (model, pitch, overtone) in [
        (ModalModel::Kalimba, 60, 5.9),
        (ModalModel::Guitar, 52, 6.0),
    ] {
        let hz = note_frequency(pitch);
        let share = |velocity| {
            let samples = note(&bare(model, 50), pitch, velocity, 0.6, 48_000);
            let start = slice(&samples, 0.0, 0.3, 48_000);
            let high = frequency(start, overtone * hz, 100.0, 48_000);
            decibels(level(start, high, 48_000) / level(start, hz, 48_000))
        };
        let (soft, loud) = (share(40), share(127));
        println!("{model}: overtone {soft:.1} dB soft, {loud:.1} dB loud");
        assert!(loud > soft + 3.0);
    }
}

#[test]
fn never_clips_at_any_pitch() {
    for model in ModalModel::ALL {
        for pitch in [0, 28, 40, 60, 88, 108, 127] {
            let samples = note(&natural(model), pitch, 127, 0.4, 44_100);
            assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 1.0));
        }
    }
}
