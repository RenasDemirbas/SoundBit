//! The heaviest song must play faster than real time.
//!
//! Timing depends on the machine, so this is not part of the normal test run:
//! `cargo test --release -p soundbit-engine --test load -- --ignored --nocapture`

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

use std::time::Instant;

use soundbit_core::{
    Bpm, Instrument, Level, ModalModel, ModalVoice, Note, Pattern, Pitch, Song, SongPosition,
    TempoChange, TempoPoint, TrackSettings, Voice, VolumePoint,
};
use soundbit_engine::{Engine, Schedule};

/// Every track plays eight ringing notes at once, with vibrato and a volume curve, while the tempo
/// glides.
fn full_song(model: ModalModel) -> Song {
    let mut song = Song::new("Load");
    let mut instrument = Instrument::new("Modal", Voice::Modal(ModalVoice::new(model)));
    instrument.let_ring = true;
    instrument.vibrato.depth = soundbit_core::VibratoDepth::new(10).expect("in range");
    instrument.reverb_send = soundbit_core::ReverbSend::new(30).expect("in range");
    let id = song.add_instrument(instrument).expect("room");
    let mut pattern = Pattern::new("A", id);
    for index in 0..8 {
        let pitch = Pitch::new(28 + 3 * index).expect("valid");
        pattern
            .insert_note(Note::new(pitch, 0, 16).expect("valid"))
            .expect("fits");
    }
    let pattern = song.add_pattern(pattern).expect("valid");
    for index in 0..16 {
        let track = song
            .add_track(TrackSettings::new(format!("T{index}")))
            .expect("room");
        song.place_clip(track, 0, pattern).expect("valid");
        let curve = [(0, 40), (8, 100)].map(|(step, percent)| VolumePoint {
            at: SongPosition::new(0, step),
            percent: Level::new(percent).expect("in range"),
        });
        song.set_volume_curve(track, curve.to_vec())
            .expect("valid points");
    }
    song.set_tempo_points(vec![TempoPoint {
        at: SongPosition::new(1, 0),
        bpm: Bpm::new(60).expect("in range"),
        change: TempoChange::Glide,
    }])
    .expect("valid point");
    song
}

#[test]
#[ignore = "measures time; run it in a release build"]
fn sixteen_tracks_of_eight_voices_run_in_real_time() {
    for model in ModalModel::ALL {
        let schedule = Schedule::compile(&full_song(model), 48_000).expect("valid rate");
        let mut engine = Engine::new(schedule);
        let mut block = vec![0.0_f32; 2 * 256];
        let budget = 256.0 / 48_000.0;
        let mut slowest = 0.0_f64;
        let start = Instant::now();
        // One second: later the partials die away and the load falls.
        for _ in 0..187 {
            let block_start = Instant::now();
            engine.process(&mut block);
            slowest = slowest.max(block_start.elapsed().as_secs_f64());
        }
        let load = start.elapsed().as_secs_f64() / (187.0 * budget);
        println!(
            "{model}: {:.0} % of one core, slowest block {:.0} %",
            100.0 * load,
            100.0 * slowest / budget
        );
        assert!(load < 1.0 && slowest < budget);
    }
}
