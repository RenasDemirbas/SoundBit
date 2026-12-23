//! The flute voice: tuning, spectrum, dynamics and determinism, measured on rendered notes.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod analysis;
mod common;

use analysis::{cents, decibels, frequency, level, note, note_song, rms, slice};
use common::audio_hash;
use soundbit_core::{
    EnvelopeTime, FluteBreath, FluteBrightness, FlutePuff, FluteVoice, Instrument, Level, Vibrato,
    VibratoDepth, VibratoLoudness, Voice,
};
use soundbit_dsp::math::note_frequency;
use soundbit_engine::{RenderOptions, render};

/// Hash of [`golden_flute`]; see `SHOWCASE_HASH` in `render.rs` for when to change it.
const FLUTE_HASH: u64 = 0x701d_6558_de5d_11d5;

fn flute(brightness: u8, breath: u8, puff: u8) -> Instrument {
    let mut flute = Instrument::new(
        "Flute",
        Voice::Flute(FluteVoice {
            brightness: FluteBrightness::new(brightness).expect("in range"),
            breath: FluteBreath::new(breath).expect("in range"),
            puff: FlutePuff::new(puff).expect("in range"),
        }),
    );
    flute.envelope.sustain = Level::MAX;
    flute
}

fn golden_flute() -> Instrument {
    let mut flute = flute(50, 35, 40);
    flute.vibrato = Vibrato {
        depth: VibratoDepth::new(12).expect("in range"),
        delay: EnvelopeTime::new(250).expect("in range"),
        fade: EnvelopeTime::new(500).expect("in range"),
        loudness: VibratoLoudness::new(8).expect("in range"),
        ..Vibrato::default()
    };
    flute
}

#[test]
fn flute_matches_golden_hash() {
    let song = note_song(&golden_flute(), 72, 100, 1.5);
    let rendered = render(&song, &RenderOptions::default()).expect("renders");
    let hash = audio_hash(&rendered.samples);
    assert_eq!(
        hash, FLUTE_HASH,
        "golden audio changed: new hash is {hash:#018x}"
    );
}

#[test]
fn is_in_tune_at_both_common_rates() {
    for sample_rate in [44_100, 48_000] {
        for pitch in [60, 72, 84, 96] {
            let target = note_frequency(pitch);
            let samples = note(&flute(50, 35, 40), pitch, 100, 1.5, sample_rate);
            let steady = slice(&samples, 0.4, 1.0, sample_rate);
            let found = frequency(steady, target, 30.0, sample_rate);
            let error = cents(found, target);
            println!("pitch {pitch} at {sample_rate}: {error:+.2} cents");
            assert!(error.abs() < 2.0, "pitch {pitch}: {error} cents");
        }
    }
}

#[test]
fn louder_notes_are_brighter_and_high_notes_purer() {
    let second = |pitch, velocity| {
        let samples = note(&flute(100, 0, 0), pitch, velocity, 1.5, 48_000);
        let steady = slice(&samples, 0.4, 1.0, 48_000);
        let hz = note_frequency(pitch);
        decibels(level(steady, 2.0 * hz, 48_000) / level(steady, hz, 48_000))
    };
    let (soft, loud, high) = (second(72, 40), second(72, 127), second(84, 127));
    println!("second harmonic: soft {soft:.1} dB, loud {loud:.1} dB, octave up {high:.1} dB");
    // Fletcher 1975: within 10 dB in the middle octave, more than 10 dB below in the third.
    assert!(loud > -10.0 && loud < 0.0);
    assert!(soft < loud - 3.0);
    assert!(high < -10.0);
}

#[test]
fn breath_and_puff_add_air_only_where_they_should() {
    // Everything that is not the tone: compare against a render without air.
    let air = |breath, puff| -> (f64, f64) {
        let clean = note(&flute(30, 0, 0), 72, 100, 1.5, 48_000);
        let blown = note(&flute(30, breath, puff), 72, 100, 1.5, 48_000);
        let difference: Vec<f64> = clean.iter().zip(&blown).map(|(a, b)| b - a).collect();
        let tone = rms(slice(&clean, 0.5, 0.8, 48_000));
        (
            decibels(rms(slice(&difference, 0.0, 0.08, 48_000)) / tone),
            decibels(rms(slice(&difference, 0.5, 0.8, 48_000)) / tone),
        )
    };
    let (_, breath) = air(100, 0);
    let (start, later) = air(0, 100);
    println!("breath {breath:.1} dB, puff {start:.1} dB, puff later {later:.1} dB");
    assert!((-18.0..-8.0).contains(&breath));
    assert!((-24.0..-6.0).contains(&start));
    assert!(later < -80.0);
}

#[test]
fn never_clips_or_breaks() {
    for pitch in [48, 72, 96, 108, 127] {
        let samples = note(&flute(100, 100, 100), pitch, 127, 0.5, 44_100);
        assert!(samples.iter().all(|s| s.is_finite() && s.abs() < 1.0));
    }
}
