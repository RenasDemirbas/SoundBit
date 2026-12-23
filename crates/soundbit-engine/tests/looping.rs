//! Seamless loop rendering: exact length, no jump at the seam, bounded work.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod common;

use common::{shaped_song, showcase_song};
use soundbit_core::{
    BeatsPerBar, Bpm, FmOperator, FmReleaseRate, FmVoice, Instrument, LoopRange, Note, Pattern,
    Reverb, ReverbSend, RoomSize, Song, TimeSettings, TrackSettings, Voice,
};
use soundbit_engine::{Engine, RenderMode, RenderOptions, Rendered, Schedule, render};

fn render_as(song: &Song, mode: RenderMode, sample_rate: u32) -> Rendered {
    let options = RenderOptions {
        mode,
        sample_rate,
        ..RenderOptions::default()
    };
    render(song, &options).expect("valid options")
}

/// One held note per bar, with `beats` beats at 60 bpm, so a bar lasts that many seconds.
fn held_note(voice: Voice, beats: u8, reverb_send: u8) -> Song {
    let mut song = Song::new("Held");
    let timing = TimeSettings {
        bpm: Bpm::new(60).expect("in range"),
        beats_per_bar: BeatsPerBar::new(beats).expect("in range"),
        ..TimeSettings::default()
    };
    song.set_timing(timing).expect("empty song");
    song.set_reverb(Reverb {
        size: RoomSize::MAX,
        ..Reverb::default()
    });
    let mut instrument = Instrument::new("Held", voice);
    instrument.reverb_send = ReverbSend::new(reverb_send).expect("in range");
    let instrument = song.add_instrument(instrument).expect("room");
    let mut pattern = Pattern::new("A", instrument);
    let steps = u16::from(beats) * 4;
    let note = Note::new("A4".parse().expect("valid"), steps / 2, steps - steps / 2);
    pattern.insert_note(note.expect("valid")).expect("empty");
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    song.place_clip(track, 0, pattern).expect("valid");
    song
}

/// Largest jump between neighbouring frames of the left channel, inside and across the seam.
fn jumps(samples: &[f32]) -> (f32, f32) {
    let left: Vec<f32> = samples.iter().step_by(2).copied().collect();
    let inside = left
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    (inside, (left[0] - left[left.len() - 1]).abs())
}

#[test]
fn loops_are_exactly_as_long_as_the_region() {
    let mut song = showcase_song();
    song.set_timing(TimeSettings {
        bpm: Bpm::new(137).expect("in range"),
        ..TimeSettings::default()
    })
    .expect("same grid");
    song.set_loop_range(Some(LoopRange::new(1, 2).expect("ordered")));
    for sample_rate in [44_100, 48_000] {
        let schedule = Schedule::compile(&song, sample_rate).expect("valid rate");
        let (start, end) = schedule.loop_region().expect("has a loop");
        let rendered = render_as(&song, RenderMode::Loop, sample_rate);
        assert_eq!(rendered.frames() as u64, end - start);
        let points = rendered.loop_points.expect("has a loop");
        assert_eq!((points.start, points.end), (0, end - start));
    }
}

#[test]
fn the_whole_song_loops_without_a_region() {
    let song = shaped_song();
    let end = Schedule::compile(&song, 48_000)
        .expect("valid rate")
        .end_sample();
    let rendered = render_as(&song, RenderMode::Loop, 48_000);
    assert_eq!(rendered.frames() as u64, end);
}

#[test]
fn a_loop_matches_endless_live_playback() {
    let song = shaped_song();
    let rendered = render_as(&song, RenderMode::Loop, 48_000);
    let mut engine = Engine::new(Schedule::compile(&song, 48_000).expect("valid rate"));
    engine.set_looping(true);
    let mut live = vec![0.0; rendered.samples.len()];
    for _ in 0..12 {
        engine.process(&mut live);
    }
    let error = rendered
        .samples
        .iter()
        .zip(&live)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(error < 1e-4, "differs from playback by {error}");
}

#[test]
fn short_reverberant_loops_have_no_seam() {
    for beats in [1, 2] {
        let song = held_note(Voice::Sine, beats, 100);
        let rendered = render_as(&song, RenderMode::Loop, 48_000);
        assert_eq!(rendered.frames(), usize::from(beats) * 48_000);
        let (inside, seam) = jumps(&rendered.samples);
        assert!(seam <= inside, "seam {seam}, inside {inside}");
        // The tail of the note is there from the first sample.
        let start = &rendered.samples[..2_000];
        assert!(start.iter().any(|sample| sample.abs() > 0.01));
    }
}

#[test]
fn endless_sounds_are_blended_instead() {
    let mut fm = FmVoice::default();
    fm.operators[0] = FmOperator {
        release_rate: FmReleaseRate::MIN,
        ..FmOperator::default()
    };
    let song = held_note(Voice::Fm(fm), 1, 0);
    let rendered = render_as(&song, RenderMode::Loop, 8_000);
    assert_eq!(rendered.frames(), 8_000);
    let (inside, seam) = jumps(&rendered.samples);
    assert!(seam <= inside, "seam {seam}, inside {inside}");
}

#[test]
fn an_intro_leads_into_the_loop() {
    let mut song = shaped_song();
    song.set_loop_range(Some(LoopRange::new(1, 2).expect("ordered")));
    let schedule = Schedule::compile(&song, 48_000).expect("valid rate");
    let (start, end) = schedule.loop_region().expect("has a loop");
    let length = end - start;

    let rendered = render_as(&song, RenderMode::IntroAndLoop, 48_000);
    let points = rendered.loop_points.expect("has a loop");
    assert_eq!(points.end - points.start, length);
    assert_eq!(points.end, rendered.frames() as u64);
    assert_eq!(
        (points.start - start) % length,
        0,
        "whole rounds in between"
    );

    // Up to the first loop jump the file is the song as it plays normally.
    let once = render_as(&song, RenderMode::Song, 48_000);
    let head = usize::try_from(end * 2).expect("fits");
    assert_eq!(rendered.samples[..head], once.samples[..head]);

    let first = usize::try_from(points.start * 2).expect("fits");
    let (inside, seam) = jumps(&rendered.samples[first..]);
    assert!(seam <= inside, "seam {seam}, inside {inside}");
}

#[test]
fn empty_songs_have_no_loop() {
    let rendered = render_as(&Song::new("Empty"), RenderMode::Loop, 48_000);
    assert_eq!(rendered.samples, []);
    assert_eq!(rendered.loop_points, None);
}
