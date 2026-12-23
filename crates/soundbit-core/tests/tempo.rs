//! Tempo points: validation, and how they change the length of a song.

#![allow(
    clippy::expect_used,
    reason = "test helpers panic on invalid test data by design"
)]

mod common;

use common::demo_song;
use soundbit_core::{
    BeatsPerBar, Bpm, ModelError, SongPosition, TempoChange, TempoPoint, TimeSettings,
};

fn point(bar: u16, step: u16, bpm: u16, change: TempoChange) -> TempoPoint {
    TempoPoint {
        at: SongPosition::new(bar, step),
        bpm: Bpm::new(bpm).expect("in range"),
        change,
    }
}

#[test]
fn the_length_follows_the_tempo() {
    // Four bars at 120 bpm: 2 s each.
    let mut song = demo_song().song;
    assert!((song.length_seconds() - 8.0).abs() < 1e-9);
    song.set_tempo_points(vec![point(2, 0, 60, TempoChange::Jump)])
        .expect("valid");
    assert!((song.length_seconds() - 12.0).abs() < 1e-9);

    // Bar 3 slows down from 120 to 60 bpm in 16 steps: 15 / tempo seconds each.
    let slower = [
        point(3, 0, 120, TempoChange::Jump),
        point(4, 0, 60, TempoChange::Glide),
    ];
    let old = song.set_tempo_points(slower.to_vec()).expect("valid");
    assert_eq!(old.len(), 1);
    let last_bar: f64 = (0..16)
        .map(|step| 15.0 / (120.0 - 60.0 * f64::from(step) / 16.0))
        .sum();
    assert!((song.length_seconds() - 6.0 - last_bar).abs() < 1e-9);
}

#[test]
fn rejected_points_change_nothing() {
    let mut song = demo_song().song;
    song.set_tempo_points(vec![point(1, 14, 90, TempoChange::Jump)])
        .expect("valid");
    let before = song.clone();
    let twice = vec![point(1, 0, 90, TempoChange::Jump); 2];
    assert!(matches!(
        song.set_tempo_points(twice),
        Err(ModelError::DuplicatePoint { .. })
    ));
    let error = song
        .set_tempo_points(vec![point(1, 16, 90, TempoChange::Jump)])
        .expect_err("no such step");
    assert_eq!(
        error.to_string(),
        "bar 1 step 16 does not exist: a bar has 16 steps, numbered from 0"
    );
    let three_four = TimeSettings {
        beats_per_bar: BeatsPerBar::new(3).expect("in range"),
        ..song.timing()
    };
    assert!(matches!(
        song.set_timing(three_four),
        Err(ModelError::PositionOutsideBar { .. })
    ));
    assert_eq!(song, before);
}
