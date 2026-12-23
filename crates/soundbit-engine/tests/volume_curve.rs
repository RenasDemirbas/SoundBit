//! Volume curves shape notes that already sound, dry and in the reverb, without clicks.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod common;

use common::{audio_hash, curve_song};
use soundbit_core::{
    Instrument, Level, LoopRange, Note, Pattern, ReverbSend, Song, SongPosition, TrackSettings,
    Voice, VolumePoint,
};
use soundbit_engine::{Engine, RenderOptions, Schedule, render};

/// Hash of [`curve_song`] at 48 kHz; see `SHOWCASE_HASH` in `render.rs` for when to change it.
const CURVE_HASH: u64 = 0x7619_8f88_1afd_9857;

/// Samples per step at 120 bpm and 48 kHz.
const STEP: usize = 6_000;

fn curve(points: &[(u16, u16, u8)]) -> Vec<VolumePoint> {
    points
        .iter()
        .map(|&(bar, step, percent)| VolumePoint {
            at: SongPosition::new(bar, step),
            percent: Level::new(percent).expect("in range"),
        })
        .collect()
}

/// Two bars of whole notes with this reverb send and volume curve.
fn drone(reverb: u8, points: &[(u16, u16, u8)]) -> Song {
    let mut song = Song::new("Drone");
    let mut sine = Instrument::new("Sine", Voice::Sine);
    sine.reverb_send = ReverbSend::new(reverb).expect("in range");
    let sine = song.add_instrument(sine).expect("room");
    let mut pattern = Pattern::new("P", sine);
    let note = Note::new("B4".parse().expect("valid"), 0, 16).expect("valid");
    pattern.insert_note(note).expect("empty pattern");
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    for bar in 0..2 {
        song.place_clip(track, bar, pattern).expect("valid");
    }
    song.set_volume_curve(track, curve(points)).expect("valid");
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

/// Peak over half a step from `step` on.
fn peak_at(samples: &[f32], step: usize) -> f32 {
    peak(&samples[2 * step * STEP..(2 * step + 1) * STEP])
}

/// Undoes the master soft clipper for quiet signals, where it is almost linear.
fn ratio(quiet: f32, loud: f32) -> f32 {
    quiet / loud
}

fn largest_step(samples: &[f32]) -> f32 {
    let left: Vec<_> = samples.iter().step_by(2).collect();
    let steps = left.windows(2).map(|pair| (pair[1] - pair[0]).abs());
    steps.fold(0.0, f32::max)
}

#[test]
fn matches_golden_hash() {
    let hash = audio_hash(&samples(&curve_song()));
    assert_eq!(hash, CURVE_HASH, "golden audio changed: {hash:#018x}");
}

#[test]
fn full_level_changes_nothing() {
    let flat = drone(40, &[(0, 3, 100), (1, 5, 100)]);
    assert_eq!(samples(&flat), samples(&drone(40, &[])));
}

#[test]
fn a_held_note_swells() {
    let plain = samples(&drone(0, &[]));
    let swell = samples(&drone(0, &[(0, 0, 0), (1, 0, 100)]));
    // The level grows evenly over the 16 steps of a single note.
    for (step, expected) in [(4, 4.5 / 16.0), (8, 8.5 / 16.0), (12, 12.5 / 16.0)] {
        let level = ratio(peak_at(&swell, step), peak_at(&plain, step));
        println!("step {step}: {level:.3}, curve {expected:.3}");
        assert!((level - expected).abs() < 0.02);
    }
    let louder = largest_step(&swell);
    assert!(louder <= largest_step(&plain) * 1.01, "no clicks");
    // The same after the last point.
    assert_eq!(
        swell[2 * 17 * STEP..2 * 30 * STEP],
        plain[2 * 17 * STEP..2 * 30 * STEP]
    );
}

#[test]
fn the_reverb_follows_the_curve() {
    // Silent from the start: nothing may reach the reverb either.
    let silent = samples(&drone(100, &[(0, 0, 0)]));
    assert!(peak(&silent) <= 0.0);
    // Half the level halves the dry sound and the room.
    let (half, full) = (
        samples(&drone(100, &[(0, 0, 50)])),
        samples(&drone(100, &[])),
    );
    let tail = 2 * 33 * STEP;
    let quieter = ratio(peak(&half[tail..]), peak(&full[tail..]));
    assert!((quieter - 0.5).abs() < 0.01, "{quieter}");
}

#[test]
fn the_level_at_a_loop_seam_is_smoothed() {
    // A bar holds 987.77 periods of B4, so the old tone is cut near its largest value.
    let three_rounds = |points: &[(u16, u16, u8)]| {
        let mut song = drone(0, points);
        song.set_loop_range(Some(LoopRange::new(0, 2).expect("valid")));
        let mut engine = Engine::new(Schedule::compile(&song, 48_000).expect("valid rate"));
        engine.set_looping(true);
        let mut rounds = vec![vec![0.0_f32; 2 * 32 * STEP]; 3];
        for round in &mut rounds {
            engine.process(round);
        }
        rounds
    };
    let rounds = three_rounds(&[(0, 0, 0), (2, 0, 100)]);
    // Every round starts at the level of the loop start again.
    let late = |round: &[f32]| round[2 * STEP..].to_vec();
    assert_eq!(late(&rounds[0]), late(&rounds[1]));
    assert_eq!(rounds[1], rounds[2]);
    assert!(peak_at(&rounds[1], 1) < 0.1 * peak_at(&rounds[1], 30));
    // The seam is as smooth as without a curve, where only the note is released and restarted.
    let seam = |rounds: &[Vec<f32>]| {
        let around = rounds[0][2 * 31 * STEP..]
            .iter()
            .chain(&rounds[1][..2 * STEP]);
        largest_step(&around.copied().collect::<Vec<_>>())
    };
    let plain = seam(&three_rounds(&[]));
    println!("seam {:.4}, without a curve {plain:.4}", seam(&rounds));
    assert!(seam(&rounds) <= 1.05 * plain);
}

#[test]
fn editing_the_curve_during_playback_does_not_click() {
    let compile = |points: &[(u16, u16, u8)]| {
        Schedule::compile(&drone(0, points), 48_000).expect("valid rate")
    };
    let mut engine = Engine::new(compile(&[]));
    let mut before = vec![0.0; 2 * 4 * STEP];
    engine.process(&mut before);
    drop(engine.replace_schedule(compile(&[(0, 0, 20)])));
    let mut after = vec![0.0; 2 * 4 * STEP];
    engine.process(&mut after);
    let tone = largest_step(&before[2 * STEP..]);
    let all: Vec<f32> = before.iter().chain(&after).copied().collect();
    assert!(largest_step(&all[2 * STEP..]) <= 1.05 * tone);
    let level = ratio(peak(&after[2 * STEP..]), peak(&before[2 * STEP..]));
    assert!((level - 0.2).abs() < 0.02, "{level}");
}
