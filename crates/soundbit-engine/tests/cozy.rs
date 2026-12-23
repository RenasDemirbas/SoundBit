//! Acoustic voices, `let_ring` and `humanize` together in a seamless loop.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

use soundbit_core::{
    FluteVoice, Humanize, HumanizePitch, HumanizeTiming, HumanizeVolume, Instrument, LoopRange,
    ModalModel, ModalVoice, Note, Pattern, Pitch, ReverbSend, Song, TrackSettings, Voice,
};
use soundbit_engine::{RenderMode, RenderOptions, render};

fn acoustic_song() -> Song {
    let mut song = Song::new("Cozy");
    let voices = [
        Voice::Flute(FluteVoice::default()),
        Voice::Modal(ModalVoice::new(ModalModel::Kalimba)),
        Voice::Modal(ModalVoice::new(ModalModel::Guitar)),
        Voice::Modal(ModalVoice::new(ModalModel::Piano)),
    ];
    for (index, voice) in (0_u8..).zip(voices) {
        let mut instrument = Instrument::new(format!("I{index}"), voice);
        instrument.let_ring = index > 0;
        instrument.reverb_send = ReverbSend::new(30).expect("in range");
        instrument.humanize = Humanize {
            pitch: HumanizePitch::new(4).expect("in range"),
            volume: HumanizeVolume::new(15).expect("in range"),
            timing: HumanizeTiming::new(20).expect("in range"),
        };
        let id = song.add_instrument(instrument).expect("room");
        let mut pattern = Pattern::new("A", id);
        for step in 0..8 {
            let pitch = Pitch::new(72 - 12 * index.min(2) + 2 * step).expect("valid");
            let note = Note::new(pitch, 2 * u16::from(step), 2).expect("valid");
            pattern.insert_note(note).expect("fits");
        }
        let pattern = song.add_pattern(pattern).expect("valid");
        let track = song
            .add_track(TrackSettings::new(format!("T{index}")))
            .expect("room");
        for bar in 0..4 {
            song.place_clip(track, bar, pattern).expect("valid");
        }
    }
    song.set_loop_range(Some(LoopRange::new(1, 4).expect("valid")));
    song
}

#[test]
fn ringing_humanized_song_loops_without_a_seam() {
    let options = RenderOptions {
        mode: RenderMode::Loop,
        ..RenderOptions::default()
    };
    let rendered = render(&acoustic_song(), &options).expect("renders");
    let points = rendered.loop_points.expect("a loop");
    assert_eq!(points.end - points.start, rendered.frames() as u64);

    let left: Vec<f32> = rendered.samples.iter().copied().step_by(2).collect();
    let step = |a: f32, b: f32| (b - a).abs();
    let seam = step(left[left.len() - 1], left[0]);
    let largest = left
        .windows(2)
        .map(|w| step(w[0], w[1]))
        .fold(0.0, f32::max);
    println!("step at the seam {seam:.5}, largest inside {largest:.5}");
    assert!(seam <= largest);
    // What rings from the end is already there at the start.
    assert!(left[..480].iter().any(|sample| sample.abs() > 1e-3));
}

#[test]
fn acoustic_song_renders_the_same_every_time() {
    let once = || render(&acoustic_song(), &RenderOptions::default()).expect("renders");
    let first = once();
    assert_eq!(first, once());
    assert!(first.peak() < 1.0);
}
