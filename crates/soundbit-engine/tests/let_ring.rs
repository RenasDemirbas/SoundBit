//! Notes that ring on: past their end, across a loop, and when the voices run out.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod analysis;

use analysis::{level, note, note_song, rms, slice};
use soundbit_core::{
    Bpm, EnvelopeTime, Instrument, ModalModel, ModalVoice, Note, Pattern, Pitch, Song,
    StepsPerBeat, TimeSettings, TrackSettings, Voice,
};
use soundbit_dsp::math::note_frequency;
use soundbit_engine::{Engine, RenderOptions, Schedule, render};

const RATE: u32 = 48_000;

fn guitar(let_ring: bool) -> Instrument {
    let mut guitar = Instrument::new("Guitar", Voice::Modal(ModalVoice::new(ModalModel::Guitar)));
    guitar.envelope.release = EnvelopeTime::new(80).expect("in range");
    guitar.let_ring = let_ring;
    guitar
}

/// One bar of 2 seconds with 32 steps; notes are (pitch, start step, length).
fn bar(instrument: Instrument, notes: &[(u8, u16, u16)]) -> Song {
    let mut song = Song::new("Ring");
    song.set_timing(TimeSettings {
        bpm: Bpm::new(120).expect("in range"),
        steps_per_beat: StepsPerBeat::new(8).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song");
    let id = song.add_instrument(instrument).expect("room");
    let mut pattern = Pattern::new("A", id);
    for &(pitch, start, length) in notes {
        let note = Note::new(Pitch::new(pitch).expect("valid"), start, length).expect("valid");
        pattern.insert_note(note).expect("fits");
    }
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    song.place_clip(track, 0, pattern).expect("valid");
    song
}

fn left(song: &Song) -> Vec<f64> {
    let rendered = render(song, &RenderOptions::default()).expect("renders");
    let samples = rendered.samples.iter().step_by(2);
    samples.map(|&sample| f64::from(sample)).collect()
}

/// Plays `seconds` of `song` in a loop and returns the left channel.
fn looped(song: &Song, seconds: u32) -> Vec<f64> {
    let mut engine = Engine::new(Schedule::compile(song, RATE).expect("valid rate"));
    engine.set_looping(true);
    let mut out = vec![0.0; (2 * seconds * RATE) as usize];
    engine.process(&mut out);
    out.iter().step_by(2).map(|&s| f64::from(s)).collect()
}

/// Largest step between neighbouring samples: a click stands out.
fn largest_step(samples: &[f64]) -> f64 {
    let steps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    steps.fold(0.0, f64::max)
}

#[test]
fn note_end_damps_only_without_let_ring() {
    let late = |ring| {
        rms(slice(
            &left(&bar(guitar(ring), &[(52, 0, 4)])),
            0.6,
            0.3,
            RATE,
        ))
    };
    assert!(late(true) > 0.01);
    assert_eq!(late(false), 0.0);
}

#[test]
fn decaying_envelopes_ring_too_but_sustained_ones_still_end() {
    let mut pluck = Instrument::new("Pluck", Voice::Triangle);
    pluck.envelope.decay = EnvelopeTime::new(1_000).expect("in range");
    pluck.envelope.sustain = soundbit_core::Level::MIN;
    pluck.let_ring = true;
    let samples = left(&bar(pluck.clone(), &[(60, 0, 1)]));
    assert!(rms(slice(&samples, 0.6, 0.2, RATE)) > 0.01);
    assert_eq!(rms(slice(&samples, 1.2, 0.5, RATE)), 0.0);

    let mut organ = pluck;
    organ.envelope.sustain = soundbit_core::Level::MAX;
    let samples = left(&bar(organ, &[(60, 0, 1)]));
    assert_eq!(rms(slice(&samples, 1.0, 0.5, RATE)), 0.0);
}

#[test]
fn striking_a_string_again_damps_its_old_sound() {
    // 16 strikes of the same note must not add up.
    let strikes: Vec<_> = (0..16).map(|index| (52, 2 * index, 1)).collect();
    let samples = left(&bar(guitar(true), &strikes));
    let first = rms(slice(&samples, 0.02, 0.1, RATE));
    let last = rms(slice(&samples, 1.895, 0.1, RATE));
    println!("first strike {first:.3}, sixteenth {last:.3}");
    assert!((last / first - 1.0).abs() < 0.15);
}

#[test]
fn ringing_notes_survive_the_loop_but_not_a_seek() {
    let song = bar(guitar(true), &[(52, 28, 4)]);
    let ringing = looped(&song, 3);
    assert!(rms(slice(&ringing, 2.3, 0.3, RATE)) > 0.01);
    assert!(largest_step(slice(&ringing, 1.99, 0.02, RATE)) < 0.02);
    let held = looped(&bar(guitar(false), &[(52, 28, 4)]), 3);
    assert_eq!(rms(slice(&held, 2.3, 0.3, RATE)), 0.0);

    let mut engine = Engine::new(Schedule::compile(&song, RATE).expect("valid rate"));
    let mut out = vec![0.0_f32; 2 * 90_000];
    engine.process(&mut out);
    assert!(out.iter().any(|&sample| sample.abs() > 0.01));
    engine.seek(0);
    engine.process(&mut out[..2 * 8_000]);
    engine.process(&mut out[..2 * 8_000]);
    assert!(out[..2 * 8_000].iter().all(|&sample| sample == 0.0));
}

#[test]
fn a_full_track_drops_the_quietest_note_without_a_click() {
    // Nine strings need more than eight voices. The bass is the oldest note, but the high note
    // after it dies away much faster.
    let pitches = [40, 76, 43, 46, 49, 52, 55, 58, 61];
    let notes: Vec<_> = (0..)
        .step_by(2)
        .zip(pitches)
        .map(|(start, pitch)| (pitch, start, 1))
        .collect();
    let samples = left(&bar(guitar(true), &notes));
    let bass = |samples: &[f64]| level(slice(samples, 1.3, 0.5, RATE), note_frequency(40), RATE);
    let alone = left(&bar(guitar(true), &notes[..1]));
    println!("bass {:.4}, alone {:.4}", bass(&samples), bass(&alone));
    assert!(bass(&samples) > 0.5 * bass(&alone));

    let single = note(&guitar(true), 67, 100, 0.5, RATE);
    let steps = (largest_step(&samples), largest_step(&single));
    println!(
        "largest step {:.4}, of a single note {:.4}",
        steps.0, steps.1
    );
    assert!(steps.0 < 2.0 * steps.1);
}

#[test]
fn long_tails_are_kept_and_end_in_a_fade() {
    let mut low = guitar(true);
    let Voice::Modal(voice) = &mut low.voice else {
        panic!("a modal voice");
    };
    voice.decay = soundbit_core::ModalDecay::MAX;
    let song = note_song(&low, 40, 127, 1.0);
    let rendered = render(&song, &RenderOptions::default()).expect("renders");
    let after = rendered.duration_seconds() - 12.0;
    println!("tail {after:.1} s");
    assert!(after > 5.0 && after <= 20.0 + 1e-6);
    let last = &rendered.samples[rendered.samples.len() - 200..];
    assert!(last.iter().all(|sample| sample.abs() < 1e-4));
}
