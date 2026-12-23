//! Notes held over the bar line: no new attack, jumps into them, and the end of the song.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod common;

use common::{audio_hash, held_song};
use soundbit_core::{
    BeatsPerBar, Envelope, EnvelopeTime, Instrument, Level, LoopRange, Note, Pattern, Song,
    TimeSettings, TrackSettings, Vibrato, VibratoDepth, Voice,
};
use soundbit_engine::{Engine, RenderOptions, Schedule, render};

/// Hash of [`held_song`] at 48 kHz: pins held notes the way the hashes in `render.rs` pin the rest.
const HELD_HASH: u64 = 0x980f_884c_b90e_d6ee;

/// Samples per step at 120 bpm and 48 kHz.
const STEP: usize = 6_000;

/// A sound whose level and pitch keep moving, so a new attack anywhere would show.
fn moving() -> Instrument {
    let ms = |value| EnvelopeTime::new(value).expect("in range");
    let mut instrument = Instrument::new("Moving", Voice::Sawtooth);
    instrument.envelope = Envelope {
        attack: ms(300),
        decay: ms(2_500),
        sustain: Level::new(30).expect("in range"),
        release: ms(100),
    };
    instrument.vibrato = Vibrato {
        depth: VibratoDepth::new(40).expect("in range"),
        delay: ms(500),
        ..Vibrato::default()
    };
    instrument
}

/// One track that plays the given bars; notes are `(name, start, length)`.
fn song(beats_per_bar: u8, bars: &[&[(&str, u16, u16)]]) -> Song {
    let mut song = Song::new("Held");
    song.set_timing(TimeSettings {
        beats_per_bar: BeatsPerBar::new(beats_per_bar).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("empty song");
    let instrument = song.add_instrument(moving()).expect("room");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    for (bar, notes) in (0..).zip(bars) {
        let mut pattern = Pattern::new("P", instrument);
        for &(name, start, length) in *notes {
            let note = Note::new(name.parse().expect("valid"), start, length).expect("valid");
            pattern.insert_note(note).expect("no overlap");
        }
        let pattern = song.add_pattern(pattern).expect("valid");
        song.place_clip(track, bar, pattern).expect("valid");
    }
    song
}

fn samples(song: &Song) -> Vec<f32> {
    render(song, &RenderOptions::default())
        .expect("renders")
        .samples
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

#[test]
fn matches_golden_hash() {
    let hash = audio_hash(&samples(&held_song()));
    assert_eq!(hash, HELD_HASH, "golden audio changed: {hash:#018x}");
}

#[test]
fn nothing_happens_at_the_bar_line() {
    // The same two notes in two bars of four beats and in one bar of eight.
    let short_bars = song(4, &[&[("C4", 4, 28)], &[("G4", 4, 4)]]);
    let long_bar = song(8, &[&[("C4", 4, 28), ("G4", 20, 4)]]);
    assert_eq!(samples(&short_bars), samples(&long_bar));
}

#[test]
fn a_held_note_ends_where_the_same_pitch_starts_again() {
    let held = song(4, &[&[("C4", 0, 40)], &[("C4", 2, 4)]]);
    let written = song(4, &[&[("C4", 0, 18)], &[("C4", 2, 4)]]);
    assert_eq!(samples(&held), samples(&written));
}

#[test]
fn notes_held_past_the_end_are_not_cut() {
    // One bar of 2 s, then 10 s more: longer than the 5 s allowed for tails.
    let song = song(4, &[&[("C4", 0, 96)]]);
    let rendered = render(&song, &RenderOptions::default()).expect("renders");
    let seconds = rendered.duration_seconds();
    assert!((12.1..12.2).contains(&seconds), "{seconds} s");
    assert!(peak(&rendered.samples[2 * 95 * STEP..2 * 96 * STEP]) > 0.02);
}

#[test]
fn a_loop_that_starts_inside_a_held_note_plays_it_in_every_round() {
    let mut song = song(4, &[&[("C4", 0, 24)], &[("G4", 12, 20)]]);
    song.set_loop_range(Some(LoopRange::new(1, 2).expect("valid")));
    let mut engine = Engine::new(Schedule::compile(&song, 48_000).expect("valid rate"));
    engine.set_looping(true);
    engine.seek(16 * STEP as u64);
    let mut rounds = vec![vec![0.0_f32; 2 * 16 * STEP]; 4];
    for round in &mut rounds {
        engine.process(round);
    }
    for round in &rounds {
        assert!(peak(&round[2 * 2 * STEP..2 * 8 * STEP]) > 0.02, "C4 sounds");
        // It ends at step 8 of the bar and has faded one step later.
        assert!(peak(&round[2 * 9 * STEP..2 * 12 * STEP]) <= 0.0);
        assert!(peak(&round[2 * 13 * STEP..]) > 0.02, "G4 sounds");
    }
    // G4 ends with the loop, so only its release differs from the first round.
    assert_eq!(rounds[1], rounds[2]);
    assert_eq!(rounds[2], rounds[3]);
    assert_eq!(rounds[0][2 * STEP..], rounds[1][2 * STEP..]);
}

#[test]
fn seeking_starts_only_notes_that_are_held_there() {
    let song = song(4, &[&[("C4", 0, 24), ("E4", 8, 8)], &[]]);
    let start = |bar: usize| {
        let mut engine = Engine::new(Schedule::compile(&song, 48_000).expect("valid rate"));
        engine.seek((16 * bar * STEP) as u64);
        let mut out = vec![0.0; 2 * 4 * STEP];
        engine.process(&mut out);
        out
    };
    // Both start with C4 alone, so they are the same.
    assert_eq!(start(0), start(1));
    assert!(peak(&start(2)) <= 0.0);
}
