//! The piano, measured on rendered notes over its whole range.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod analysis;
mod common;

use analysis::{cents, decay_time, decibels, frequency, level, note, note_song, rms, slice};
use common::audio_hash;
use soundbit_core::{
    Instrument, ModalBody, ModalBrightness, ModalModel, ModalStrike, ModalVoice, Voice,
};
use soundbit_dsp::math::note_frequency;
use soundbit_dsp::modal::piano_stretch;
use soundbit_engine::{RenderOptions, render};

/// Hash of a natural C4; see `SHOWCASE_HASH` in `render.rs` for when to change it.
const PIANO_HASH: u64 = 0xace8_64fd_cd69_a845;

/// First partial of a key on a piano with stretched tuning.
fn tuned(pitch: u8) -> f64 {
    let hz = note_frequency(pitch);
    hz * (piano_stretch(hz) / 1_200.0).exp2()
}

fn natural() -> Instrument {
    let mut piano = Instrument::new("Piano", Voice::Modal(ModalVoice::new(ModalModel::Piano)));
    piano.let_ring = true;
    piano
}

fn strings_only() -> Instrument {
    let mut piano = natural();
    piano.voice = Voice::Modal(ModalVoice {
        brightness: ModalBrightness::new(60).expect("in range"),
        strike: ModalStrike::MIN,
        body: ModalBody::MIN,
        ..ModalVoice::new(ModalModel::Piano)
    });
    piano
}

#[test]
fn piano_matches_golden_hash() {
    let song = note_song(&natural(), 60, 100, 1.0);
    let rendered = render(&song, &RenderOptions::default()).expect("renders");
    let hash = audio_hash(&rendered.samples);
    assert_eq!(
        hash, PIANO_HASH,
        "golden audio changed: new hash is {hash:#018x}"
    );
}

#[test]
fn every_register_follows_the_stretched_tuning() {
    let keys: [&[u8]; 2] = [&[21, 28, 36, 48, 60, 72, 84, 96, 108], &[21, 60, 108]];
    for (sample_rate, pitches) in [44_100, 48_000].into_iter().zip(keys) {
        for &pitch in pitches {
            let target = tuned(pitch);
            let samples = note(&strings_only(), pitch, 100, 1.4, sample_rate);
            let start = slice(&samples, 0.02, 1.2, sample_rate);
            let error = cents(frequency(start, target, 20.0, sample_rate), target);
            let stretch = cents(target, note_frequency(pitch));
            println!("key {pitch} at {sample_rate}: {error:+.2} cents, stretch {stretch:+.1}");
            assert!(error.abs() < 2.0);
        }
    }
}

#[test]
fn partials_are_those_of_a_stiff_string() {
    for (pitch, stiffness) in [(33, 1.38e-4), (45, 9.7e-5), (60, 2.88e-4), (72, 8.04e-4)] {
        let first = tuned(pitch);
        let string = first / (1.0_f64 + stiffness).sqrt();
        let samples = note(&strings_only(), pitch, 127, 1.4, 48_000);
        let start = slice(&samples, 0.02, 1.0, 48_000);
        for number in 2..=8 {
            let n = f64::from(number);
            let target = n * string * (1.0 + stiffness * n * n).sqrt();
            let error = cents(frequency(start, target, 20.0, 48_000), target);
            assert!(error.abs() < 3.0, "key {pitch} partial {number}: {error}");
        }
    }
}

#[test]
fn notes_decay_in_two_stages() {
    for (pitch, late) in [(40, 6.0), (63, 5.0), (72, 4.0)] {
        let hz = tuned(pitch);
        let samples = note(&strings_only(), pitch, 127, 11.0, 48_000);
        // Rate in dB per second.
        let rate = |from, to| 60.0 / decay_time(&samples, hz, (from, to), 0.5, 48_000);
        let (prompt, after) = (rate(0.0, 0.5), rate(late, late + 4.0));
        println!("key {pitch}: {prompt:.1} dB/s, then {after:.1} dB/s");
        assert!(after < 0.45 * prompt);
        if pitch == 63 {
            // Weinreich measured about 8 dB/s, then less than a quarter, on this note.
            assert!((5.5..9.0).contains(&prompt) && (1.0..2.6).contains(&after));
        }
    }
}

#[test]
fn hard_strokes_are_clearly_brighter() {
    for (pitch, number) in [(36, 12.0), (60, 6.0), (84, 4.0)] {
        let share = |velocity| {
            let samples = note(&strings_only(), pitch, velocity, 0.5, 48_000);
            let start = slice(&samples, 0.0, 0.4, 48_000);
            let hz = tuned(pitch);
            let high = frequency(start, 1.02 * number * hz, 60.0, 48_000);
            decibels(level(start, high, 48_000) / level(start, hz, 48_000))
        };
        let (soft, loud) = (share(30), share(127));
        println!("key {pitch}: partial {number} {soft:.1} dB soft, {loud:.1} dB loud");
        assert!(loud > soft + 6.0);
    }
}

#[test]
fn dampers_stop_all_but_the_highest_notes() {
    let mut damped = natural();
    damped.let_ring = false;
    let after_end = |pitch| {
        let samples = note(&damped, pitch, 100, 0.375, 48_000);
        rms(slice(&samples, 0.9, 0.2, 48_000))
    };
    assert_eq!(after_end(60), 0.0);
    assert_eq!(after_end(88), 0.0);
    assert!(after_end(91) > 1e-3);
}

#[test]
fn both_sample_rates_sound_the_same() {
    for pitch in [28, 60, 96] {
        let power = |rate| {
            rms(slice(
                &note(&strings_only(), pitch, 110, 0.5, rate),
                0.0,
                0.4,
                rate,
            ))
        };
        let difference = decibels(power(44_100) / power(48_000));
        println!("key {pitch}: {difference:+.3} dB between the rates");
        assert!(difference.abs() < 0.1);
    }
}

#[test]
fn never_clips_at_any_pitch() {
    for pitch in [0, 21, 45, 69, 93, 108, 127] {
        let samples = note(&natural(), pitch, 127, 0.4, 44_100);
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 1.0));
    }
}
