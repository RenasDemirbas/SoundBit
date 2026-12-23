//! The sustain pedal: lifting, changing, and striking a note again.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod analysis;
mod common;

use analysis::{level, rms, slice};
use common::{audio_hash, pedal_song};
use soundbit_core::{
    EnvelopeTime, Instrument, ModalModel, ModalVoice, Note, Pattern, PedalSpan, Pitch, Song,
    TrackSettings, Voice,
};
use soundbit_dsp::math::note_frequency;
use soundbit_engine::{RenderOptions, render};

/// Hash of [`pedal_song`] at 48 kHz; see `SHOWCASE_HASH` in `render.rs` for when to change it.
const PEDAL_HASH: u64 = 0x51d0_3845_341f_6ef3;

const RATE: u32 = 48_000;
/// Seconds per step at 120 bpm.
const STEP: f64 = 0.125;

fn piano() -> Instrument {
    let mut piano = Instrument::new("Piano", Voice::Modal(ModalVoice::new(ModalModel::Piano)));
    piano.envelope.release = EnvelopeTime::new(60).expect("in range");
    piano
}

/// Two bars of the same instrument; notes are (pitch, start step, length), pedal spans (start,
/// length).
type Bar<'a> = (&'a [(u8, u16, u16)], &'a [(u16, u16)]);

fn song(instrument: Instrument, bars: &[Bar]) -> Song {
    let mut song = Song::new("Pedal");
    let id = song.add_instrument(instrument).expect("room");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    for (bar, (notes, pedal)) in (0..).zip(bars) {
        let mut pattern = Pattern::new("A", id);
        for &(pitch, start, length) in *notes {
            let pitch = Pitch::new(pitch).expect("valid");
            let note = Note::new(pitch, start, length).expect("valid");
            pattern.insert_note(note).expect("no overlap");
        }
        let spans = pedal
            .iter()
            .map(|&(start, length)| PedalSpan::new(start, length));
        pattern
            .set_pedal(spans.collect::<Result<_, _>>().expect("valid"))
            .expect("no overlap");
        let pattern = song.add_pattern(pattern).expect("valid");
        song.place_clip(track, bar, pattern).expect("valid");
    }
    song
}

fn left(song: &Song) -> Vec<f64> {
    let rendered = render(song, &RenderOptions::default()).expect("renders");
    let samples = rendered.samples.iter().step_by(2);
    samples.map(|&sample| f64::from(sample)).collect()
}

/// Level of one pitch over a quarter of a second from `step` on.
fn level_of(samples: &[f64], pitch: u8, step: f64) -> f64 {
    level(
        slice(samples, step * STEP, 0.25, RATE),
        note_frequency(pitch),
        RATE,
    )
}

#[test]
fn matches_golden_hash() {
    let rendered = render(&pedal_song(), &RenderOptions::default()).expect("renders");
    let hash = audio_hash(&rendered.samples);
    assert_eq!(hash, PEDAL_HASH, "golden audio changed: {hash:#018x}");
}

#[test]
fn released_notes_ring_until_the_pedal_is_lifted() {
    let samples = left(&song(piano(), &[(&[(60, 0, 2)], &[(0, 8)])]));
    assert!(rms(slice(&samples, 6.0 * STEP, 0.2, RATE)) > 0.01);
    // Lifted at step 8, with a release of 60 ms.
    assert!(rms(slice(&samples, 8.0 * STEP + 0.07, 0.2, RATE)) <= 0.0);
}

#[test]
fn the_pedal_is_the_same_as_holding_the_keys() {
    let pedalled = song(
        piano(),
        &[(&[(60, 0, 2), (64, 2, 1), (67, 5, 9)], &[(0, 12)])],
    );
    let held = song(piano(), &[(&[(60, 0, 12), (64, 2, 10), (67, 5, 9)], &[])]);
    assert_eq!(left(&pedalled), left(&held));
}

#[test]
fn changing_the_pedal_silences_only_the_old_chord() {
    // C major, then at the same step the pedal changes and D minor starts.
    let old = [(48, 0, 8), (60, 0, 8), (64, 2, 1)];
    let new = [(50, 8, 1), (62, 8, 1), (65, 8, 1)];
    let notes: Vec<_> = old.into_iter().chain(new).collect();
    let samples = left(&song(piano(), &[(&notes, &[(0, 8), (8, 8)])]));
    let blurred = left(&song(piano(), &[(&notes, &[(0, 16)])]));
    for (pitch, ..) in old {
        let (before, after) = (
            level_of(&samples, pitch, 6.0),
            level_of(&samples, pitch, 9.0),
        );
        println!("old {pitch}: {before:.4} -> {after:.4}");
        assert!(after < 0.03 * before, "{pitch} is damped");
    }
    assert!(level_of(&blurred, 64, 9.0) > 0.2 * level_of(&blurred, 64, 6.0));
    for (pitch, ..) in new {
        assert!(level_of(&samples, pitch, 12.0) > 0.01, "{pitch} rings on");
    }
}

#[test]
fn a_span_reaches_over_the_bar_line() {
    let bars: [Bar; 2] = [(&[(60, 12, 2)], &[(12, 12)]), (&[(72, 0, 1)], &[])];
    let samples = left(&song(piano(), &bars));
    assert!(level_of(&samples, 60, 20.0) > 0.01);
    assert!(level_of(&samples, 72, 20.0) > 0.001);
    assert!(rms(slice(&samples, 24.0 * STEP + 0.07, 0.5, RATE)) <= 0.0);
}

#[test]
fn striking_a_note_again_damps_its_old_sound() {
    let strikes: Vec<_> = (0..8).map(|index| (52, 2 * index, 1)).collect();
    let samples = left(&song(piano(), &[(&strikes, &[(0, 16)])]));
    let strike = |index: f64| rms(slice(&samples, 2.0 * index * STEP + 0.02, 0.15, RATE));
    println!("first {:.3}, eighth {:.3}", strike(0.0), strike(7.0));
    assert!((strike(7.0) / strike(0.0) - 1.0).abs() < 0.15);
}

#[test]
fn a_long_pedal_never_cuts_notes_with_a_click() {
    // Twelve notes need more than eight voices.
    let notes: Vec<_> = (0..12)
        .map(|index| (40 + 3 * index, u16::from(index), 1))
        .collect();
    let samples = left(&song(piano(), &[(&notes, &[(0, 16)])]));
    let single = left(&song(piano(), &[(&notes[11..], &[(0, 16)])]));
    let largest_step = |samples: &[f64]| {
        let steps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        steps.fold(0.0, f64::max)
    };
    let steps = (largest_step(&samples), largest_step(&single));
    println!("largest step {:.4}, of one note {:.4}", steps.0, steps.1);
    assert!(steps.0 < 2.0 * steps.1);
}

#[test]
fn the_pedal_does_nothing_for_instruments_that_ring() {
    let mut ringing = piano();
    ringing.let_ring = true;
    let notes = [(60, 0, 2), (64, 4, 2), (60, 8, 2)];
    let with = song(ringing.clone(), &[(&notes, &[(0, 6), (6, 4)])]);
    let without = song(ringing, &[(&notes, &[])]);
    assert_eq!(left(&with), left(&without));
}

#[test]
fn the_pedal_at_the_end_of_the_song_is_complete() {
    let mut organ = Instrument::new("Organ", Voice::Sine);
    organ.envelope.release = EnvelopeTime::new(50).expect("in range");
    // Lifted after 10 s, 8 s after the only bar and longer than the tail an export allows.
    let song = song(organ, &[(&[(60, 0, 1)], &[(0, 80)])]);
    let rendered = render(&song, &RenderOptions::default()).expect("renders");
    assert!((10.0..10.2).contains(&rendered.duration_seconds()));
    assert!(rms(slice(&left(&song), 9.7, 0.2, RATE)) > 0.05);
}
