//! Held notes, pedal, tempo changes, volume curves, stems and `humanize` in the same song.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod common;

use common::{audio_hash, everything_song};
use soundbit_core::{
    Instrument, ModalModel, ModalVoice, Note, Pattern, PedalSpan, Song, TrackSettings, Voice,
};
use soundbit_dsp::math::soft_clip;
use soundbit_engine::{Engine, RenderMode, RenderOptions, Rendered, Schedule, render, render_stem};

/// Hash of [`everything_song`] at 48 kHz; see `SHOWCASE_HASH` in `render.rs` for when to change it.
const EVERYTHING_HASH: u64 = 0xe6e9_864a_c697_4fd6;

fn render_as(song: &Song, mode: RenderMode) -> Rendered {
    let options = RenderOptions {
        mode,
        ..RenderOptions::default()
    };
    render(song, &options).expect("valid options")
}

/// A piano note from step 8 on, and a second bar with the pedal down in `pedal`.
fn tied_piano(length: u16, pedal: Option<(u16, u16)>) -> Song {
    let mut song = Song::new("Tied");
    let mut piano = Instrument::new("Piano", Voice::Modal(ModalVoice::new(ModalModel::Piano)));
    piano.reverb_send = soundbit_core::ReverbSend::new(20).expect("in range");
    let id = song.add_instrument(piano).expect("room");
    let track = song.add_track(TrackSettings::new("T")).expect("room");
    let mut first = Pattern::new("A", id);
    let note = Note::new("C4".parse().expect("valid"), 8, length).expect("valid");
    first.insert_note(note).expect("empty");
    let mut second = Pattern::new("B", id);
    let spans = pedal.map(|(start, length)| PedalSpan::new(start, length).expect("not empty"));
    second
        .set_pedal(spans.into_iter().collect())
        .expect("no overlap");
    for (bar, pattern) in (0..).zip([first, second]) {
        let pattern = song.add_pattern(pattern).expect("valid");
        song.place_clip(track, bar, pattern).expect("valid");
    }
    song
}

#[test]
fn everything_matches_golden_hash() {
    let rendered = render_as(&everything_song(), RenderMode::Song);
    assert!(rendered.peak() < 1.0);
    let hash = audio_hash(&rendered.samples);
    assert_eq!(hash, EVERYTHING_HASH, "golden audio changed: {hash:#018x}");
}

#[test]
fn the_pedal_of_a_later_bar_catches_a_held_note() {
    let options = RenderOptions::default();
    let samples = |song: &Song| render(song, &options).expect("renders").samples;
    // Let go at step 8 of the second bar while the pedal is down until step 12, the note sounds
    // exactly like one held until then.
    let caught = samples(&tied_piano(16, Some((4, 8))));
    assert!(caught == samples(&tied_piano(20, None)));
    assert!(caught != samples(&tied_piano(16, None)));
    // Lifted before the note ends, the pedal changes nothing.
    assert!(samples(&tied_piano(16, Some((0, 8)))) == samples(&tied_piano(16, None)));
}

#[test]
fn a_jump_into_a_held_note_ends_it_with_its_key() {
    let song = tied_piano(16, None);
    let schedule = Schedule::compile(&song, 48_000).expect("valid rate");
    let bar = schedule.end_sample() / 2;
    let mut engine = Engine::new(schedule);
    engine.seek(bar);
    let mut half = vec![0.0; usize::try_from(bar).expect("small")];
    engine.process(&mut half);
    let loudest = |part: &[f32]| part.iter().fold(0.0_f32, |max, s| max.max(s.abs()));
    assert!(loudest(&half) > 0.01);
    engine.process(&mut half);
    let end = half.len() - 4_800;
    assert!(loudest(&half[end..]) < 0.1 * loudest(&half[..4_800]));
}

#[test]
fn a_loop_with_tempo_changes_and_curves_has_no_seam() {
    let song = everything_song();
    let schedule = Schedule::compile(&song, 48_000).expect("valid rate");
    let (start, end) = schedule.loop_region().expect("has a loop");
    let rendered = render_as(&song, RenderMode::Loop);
    assert_eq!(rendered.frames() as u64, end - start);
    for channel in 0..2 {
        let samples: Vec<f32> = rendered.samples[channel..]
            .iter()
            .step_by(2)
            .copied()
            .collect();
        let steps = samples.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        let inside = steps.fold(0.0, f32::max);
        let seam = (samples[0] - samples[samples.len() - 1]).abs();
        println!("step at the seam {seam:.5}, largest inside {inside:.5}");
        assert!(seam <= inside);
    }

    // Live playback settles into the same loop.
    let mut engine = Engine::new(schedule);
    engine.set_looping(true);
    engine.seek(start);
    let mut live = vec![0.0; rendered.samples.len()];
    for _ in 0..8 {
        engine.process(&mut live);
    }
    let pairs = rendered.samples.iter().zip(&live);
    let error = pairs.fold(0.0_f32, |max, (a, b)| max.max((a - b).abs()));
    assert!(error < 1e-4, "differs from playback by {error}");
}

#[test]
fn stems_add_up_with_everything_in_use() {
    let song = everything_song();
    for mode in [RenderMode::Song, RenderMode::Loop, RenderMode::IntroAndLoop] {
        // Half the usual rate, because this renders the song fifteen times.
        let options = RenderOptions {
            mode,
            sample_rate: 24_000,
            ..RenderOptions::default()
        };
        let mix = render(&song, &options).expect("renders");
        let mut sum = vec![0.0; mix.samples.len()];
        for track in 0..song.track_count() {
            let stem = render_stem(&song, &options, &mix, track).expect("renders");
            assert_eq!(stem.len(), mix.samples.len());
            for (sum, sample) in sum.iter_mut().zip(stem) {
                *sum += sample;
            }
        }
        let pairs = sum.iter().zip(&mix.samples);
        let error = pairs.fold(0.0_f32, |max, (sum, mixed)| {
            max.max((soft_clip(*sum) - mixed).abs())
        });
        println!("{mode:?}: largest difference {error:.2e}");
        assert!(error < 3e-6);
    }
}
