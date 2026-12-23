//! Humanized notes: small, repeatable deviations that never leave the loop.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod analysis;
mod common;

use analysis::{cents, frequency, slice};
use common::audio_hash;
use soundbit_core::{
    Bpm, EnvelopeTime, Humanize, HumanizePitch, HumanizeTiming, HumanizeVolume, Instrument,
    LoopRange, Note, Pattern, Pitch, Song, StepsPerBeat, TimeSettings, TrackSettings, Voice,
};
use soundbit_engine::{Engine, RenderOptions, Schedule, render};

const RATE: u32 = 48_000;

/// Hash of [`melody`] with all deviations; see `SHOWCASE_HASH` in `render.rs` for when to change
/// it.
const HUMANIZED_HASH: u64 = 0x12b3_e2fb_99af_212d;

fn humanize(pitch: u8, volume: u8, timing: u8) -> Humanize {
    Humanize {
        pitch: HumanizePitch::new(pitch).expect("in range"),
        volume: HumanizeVolume::new(volume).expect("in range"),
        timing: HumanizeTiming::new(timing).expect("in range"),
    }
}

/// Four bars of 2 seconds, with the same note every half second.
fn melody(voice: Voice, humanize: Humanize) -> Song {
    let mut song = Song::new("Melody");
    song.set_timing(TimeSettings {
        bpm: Bpm::new(120).expect("in range"),
        steps_per_beat: StepsPerBeat::new(4).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song");
    let mut instrument = Instrument::new("Lead", voice);
    instrument.envelope.attack = EnvelopeTime::MIN;
    instrument.envelope.release = EnvelopeTime::new(20).expect("in range");
    instrument.humanize = humanize;
    let id = song.add_instrument(instrument).expect("room");
    let mut pattern = Pattern::new("A", id);
    for start in [0, 4, 8, 12] {
        let note = Note::new(Pitch::new(69).expect("valid"), start, 3).expect("valid");
        pattern.insert_note(note).expect("fits");
    }
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    for bar in 0..4 {
        song.place_clip(track, bar, pattern).expect("valid");
    }
    song
}

fn left(song: &Song) -> Vec<f64> {
    let rendered = render(song, &RenderOptions::default()).expect("renders");
    let samples = rendered.samples.iter().step_by(2);
    samples.map(|&sample| f64::from(sample)).collect()
}

/// Start and peak level of the notes written every half second.
fn starts(samples: &[f64]) -> Vec<(usize, f64)> {
    let half = RATE as usize / 2;
    let notes = samples.chunks(half).take(16);
    notes
        .map(|note| {
            let start = note.iter().position(|sample| sample.abs() > 1e-9);
            (
                start.expect("a note in every half second"),
                note.iter().fold(0.0, |peak: f64, s| peak.max(s.abs())),
            )
        })
        .collect()
}

#[test]
fn humanized_song_matches_golden_hash_every_time() {
    let song = melody(Voice::Triangle, humanize(10, 20, 20));
    let hash = || {
        audio_hash(
            &render(&song, &RenderOptions::default())
                .expect("renders")
                .samples,
        )
    };
    assert_eq!(hash(), hash());
    assert_eq!(
        hash(),
        HUMANIZED_HASH,
        "golden audio changed: new hash is {:#018x}",
        hash()
    );
}

#[test]
fn off_plays_exactly_what_is_written() {
    let mut plain = melody(Voice::Sine, Humanize::default());
    assert!(starts(&left(&plain)).iter().all(|&(start, _)| start <= 1));
    let before = left(&plain);
    plain.set_loop_range(Some(LoopRange::new(1, 3).expect("valid")));
    assert_eq!(left(&plain), before);
}

#[test]
fn deviations_stay_within_the_settings_and_differ() {
    let samples = left(&melody(Voice::Sine, humanize(20, 30, 40)));
    let notes = starts(&samples);
    let longest = 40 * RATE as usize / 1_000;
    assert!(notes.iter().all(|&(start, _)| start <= longest + 1));
    let earliest = notes.iter().map(|note| note.0).min().expect("notes");
    let latest = notes.iter().map(|note| note.0).max().expect("notes");
    println!("delays from {earliest} to {latest} samples");
    assert!(latest - earliest > 400);

    let plain = left(&melody(Voice::Sine, Humanize::default()));
    let written = starts(&plain)[0].1;
    let peaks: Vec<f64> = notes.iter().map(|note| note.1 / written).collect();
    println!("levels {peaks:.2?}");
    assert!(peaks.iter().all(|level| (0.68..1.32).contains(level)));
    assert!(peaks.iter().any(|&level| level < 0.95) && peaks.iter().any(|&level| level > 1.05));

    let tunings: Vec<f64> = (0..8)
        .map(|index| {
            let note = slice(&samples, 0.5 * f64::from(index) + 0.06, 0.28, RATE);
            cents(frequency(note, 440.0, 40.0, RATE), 440.0)
        })
        .collect();
    println!("tunings {tunings:.1?}");
    assert!(tunings.iter().all(|cents| cents.abs() <= 20.5));
    assert!(tunings.iter().any(|cents| cents.abs() > 3.0));
}

#[test]
fn every_voice_kind_can_be_humanized() {
    for voice in [
        Voice::Triangle,
        Voice::Sawtooth,
        Voice::Noise {
            mode: soundbit_core::NoiseMode::Long,
        },
        Voice::Fm(soundbit_core::FmVoice::default()),
    ] {
        let written = left(&melody(voice, Humanize::default()));
        let played = left(&melody(voice, humanize(10, 20, 20)));
        assert_ne!(written, played, "{:?}", voice.kind());
        assert!(
            played
                .iter()
                .all(|sample| sample.is_finite() && sample.abs() < 1.0)
        );
    }
}

#[test]
fn a_loop_plays_the_same_notes_in_every_round() {
    // Steps of 12.5 ms make the last notes of the region start less than the longest delay before the
    // end of the loop.
    let mut song = Song::new("Dense");
    song.set_timing(TimeSettings {
        bpm: Bpm::new(300).expect("in range"),
        steps_per_beat: StepsPerBeat::new(16).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song");
    let mut lead = Instrument::new("Lead", Voice::Sine);
    lead.envelope.release = EnvelopeTime::MIN;
    lead.humanize = humanize(20, 30, 50);
    let id = song.add_instrument(lead).expect("room");
    let mut pattern = Pattern::new("A", id);
    for start in 0..64 {
        let pitch = Pitch::new(48 + (start % 12) as u8).expect("valid");
        pattern
            .insert_note(Note::new(pitch, start, 1).expect("valid"))
            .expect("fits");
    }
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    for bar in 0..4 {
        song.place_clip(track, bar, pattern).expect("valid");
    }
    song.set_loop_range(Some(LoopRange::new(1, 3).expect("valid")));

    let schedule = Schedule::compile(&song, RATE).expect("valid rate");
    let (start, end) = schedule.loop_region().expect("has a loop");
    let round = 2 * usize::try_from(end - start).expect("fits");
    let mut engine = Engine::new(schedule);
    engine.set_looping(true);
    engine.seek(start);
    let mut rounds = vec![0.0_f32; 3 * round];
    engine.process(&mut rounds);
    let (second, third) = rounds[round..].split_at(round);
    assert!(second.iter().any(|&sample| sample != 0.0));
    assert_eq!(second, third);
}
