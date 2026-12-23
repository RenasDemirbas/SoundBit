//! Single tracks add up to the mix.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

mod common;

use common::{shaped_song, showcase_song};
use soundbit_core::{LoopRange, Song, TrackSettings};
use soundbit_dsp::math::soft_clip;
use soundbit_engine::{RenderMode, RenderOptions, render, render_stem};

const MODES: [RenderMode; 3] = [RenderMode::Song, RenderMode::Loop, RenderMode::IntroAndLoop];

/// Renders the mix and all stems, checks their lengths and returns the largest difference
/// between the mix and the clipped sum of the stems.
fn largest_error(song: &Song, mode: RenderMode) -> f32 {
    let options = RenderOptions {
        mode,
        ..RenderOptions::default()
    };
    let mix = render(song, &options).expect("renders");
    let mut sum = vec![0.0; mix.samples.len()];
    for track in 0..song.track_count() {
        let stem = render_stem(song, &options, &mix, track).expect("renders");
        assert_eq!(stem.len(), mix.samples.len(), "{mode:?}, track {track}");
        for (sum, sample) in sum.iter_mut().zip(stem) {
            *sum += sample;
        }
    }
    let errors = sum.iter().zip(&mix.samples);
    errors.fold(0.0, |max, (sum, mixed)| {
        max.max((soft_clip(*sum) - mixed).abs())
    })
}

#[test]
fn stems_add_up_to_the_mix() {
    let mut looped = shaped_song();
    looped.set_loop_range(Some(LoopRange::new(1, 2).expect("ordered")));
    for song in [showcase_song(), shaped_song(), looped] {
        for mode in MODES {
            let error = largest_error(&song, mode);
            println!("{mode:?}: largest difference {error:.2e}");
            // Less than a tenth of a 16-bit step: only rounding is left.
            assert!(error < 3e-6);
        }
    }
}

#[test]
fn a_stem_contains_only_its_track_and_its_reverb() {
    let mut song = shaped_song();
    song.add_track(TrackSettings::new("Empty")).expect("room");
    let options = RenderOptions::default();
    let mix = render(&song, &options).expect("renders");
    let empty = render_stem(&song, &options, &mix, song.track_count() - 1).expect("renders");
    assert!(empty.iter().all(|sample| sample.abs() <= 0.0));

    // Removing the other tracks from the song leaves the same sound.
    let mut solo = song.clone();
    let others: Vec<_> = song.tracks().map(|(id, _)| id).skip(1).collect();
    for track in others {
        solo.remove_track(track).expect("exists");
    }
    let stem = render_stem(&song, &options, &mix, 0).expect("renders");
    let alone = render(&solo, &options).expect("renders");
    let shorter = alone.samples.len().min(stem.len());
    for (stem, alone) in stem[..shorter].iter().zip(&alone.samples) {
        assert!((soft_clip(*stem) - alone).abs() < 3e-6);
    }
}
