//! Tempo changes move notes, bars and loops to exact positions.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod common;

use common::{audio_hash, showcase_song, tempo_song};
use soundbit_core::{
    Bpm, Envelope, EnvelopeTime, Instrument, Level, LoopRange, Note, Pattern, Song, SongPosition,
    TempoChange, TempoPoint, TrackSettings, Voice,
};
use soundbit_engine::{Engine, RenderOptions, Schedule, render};

/// Hash of [`tempo_song`] at 48 kHz; see `SHOWCASE_HASH` in `render.rs` for when to change it.
const TEMPO_HASH: u64 = 0x4131_7dee_f90e_c859;

fn point(bar: u16, step: u16, bpm: u16, change: TempoChange) -> TempoPoint {
    TempoPoint {
        at: SongPosition::new(bar, step),
        bpm: Bpm::new(bpm).expect("in range"),
        change,
    }
}

/// Bars with a short click on every fourth step, at 120 bpm.
fn clicks(bars: u16) -> Song {
    let mut song = Song::new("Clicks");
    let mut click = Instrument::new(
        "Click",
        Voice::Pulse {
            duty: soundbit_core::DutyCycle::Half,
        },
    );
    click.envelope = Envelope {
        attack: EnvelopeTime::MIN,
        decay: EnvelopeTime::new(5).expect("in range"),
        sustain: Level::MIN,
        release: EnvelopeTime::MIN,
    };
    let click = song.add_instrument(click).expect("room");
    let mut pattern = Pattern::new("P", click);
    for start in [0, 4, 8, 12] {
        let note = Note::new("C6".parse().expect("valid"), start, 1).expect("valid");
        pattern.insert_note(note).expect("no overlap");
    }
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    for bar in 0..bars {
        song.place_clip(track, bar, pattern).expect("valid");
    }
    song
}

/// First frames of every sound after at least 1000 frames of silence.
fn onsets(samples: &[f32]) -> Vec<usize> {
    let mut quiet = 1_000;
    let mut found = Vec::new();
    for (frame, pair) in samples.chunks_exact(2).enumerate() {
        if pair[0].abs() > 0.0 {
            if quiet >= 1_000 {
                found.push(frame);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    found
}

#[test]
fn matches_golden_hash() {
    let rendered = render(&tempo_song(), &RenderOptions::default()).expect("renders");
    let hash = audio_hash(&rendered.samples);
    assert_eq!(hash, TEMPO_HASH, "golden audio changed: {hash:#018x}");
}

#[test]
fn a_constant_tempo_sounds_the_same_with_and_without_points() {
    let plain = showcase_song();
    let bpm = plain.timing().bpm.get();
    let mut pointed = plain.clone();
    pointed
        .set_tempo_points(vec![
            point(0, 3, bpm, TempoChange::Glide),
            point(1, 1, bpm, TempoChange::Jump),
        ])
        .expect("valid");
    let samples = |song: &Song| {
        let rendered = render(song, &RenderOptions::default()).expect("renders");
        rendered.samples
    };
    assert_eq!(samples(&plain), samples(&pointed));
}

#[test]
fn notes_start_exactly_where_the_tempo_puts_them() {
    let mut song = clicks(2);
    let plain = render(&song, &RenderOptions::default()).expect("renders");
    let first = onsets(&plain.samples)[0];
    song.set_tempo_points(vec![
        point(1, 0, 60, TempoChange::Jump),
        point(1, 8, 240, TempoChange::Jump),
    ])
    .expect("valid");
    let rendered = render(&song, &RenderOptions::default()).expect("renders");
    let starts: Vec<_> = onsets(&rendered.samples)
        .iter()
        .map(|s| s - first)
        .collect();
    // Beats last 24000 samples, then twice as long, then half as long.
    let expected = [0, 24_000, 48_000, 72_000, 96_000, 144_000, 192_000, 204_000];
    assert_eq!(starts, expected);
    let map = Schedule::compile(&song, 48_000)
        .expect("valid rate")
        .position_map();
    assert_eq!([map.bar_start(1), map.bar_start(2)], [96_000, 216_000]);
    assert!((map.bars_at(192_000) - 1.5).abs() < 1e-9);
}

#[test]
fn loops_follow_the_tempo() {
    let mut song = clicks(3);
    song.set_tempo_points(vec![
        point(1, 0, 60, TempoChange::Jump),
        point(2, 0, 120, TempoChange::Jump),
    ])
    .expect("valid");
    song.set_loop_range(Some(LoopRange::new(1, 3).expect("valid")));
    let schedule = Schedule::compile(&song, 48_000).expect("valid rate");
    assert_eq!(schedule.loop_region(), Some((96_000, 384_000)));
    let mut engine = Engine::new(schedule);
    engine.set_looping(true);
    engine.seek(96_000);
    let mut out = vec![0.0; 2 * 2 * 288_000];
    engine.process(&mut out);
    let starts = onsets(&out);
    let (round, next) = starts.split_at(8);
    let moved: Vec<_> = next.iter().map(|start| start - 288_000).collect();
    assert_eq!(round, moved);
}
