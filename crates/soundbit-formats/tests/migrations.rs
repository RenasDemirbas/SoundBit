//! Older project files load into the current model, and are written back in the current
//! format.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

use soundbit_core::{
    Bpm, Filter, Instrument, PitchEnvelope, Reverb, ReverbSend, SongPosition, TempoChange,
    TempoPoint, Unison, Vibrato,
};
use soundbit_formats::{FORMAT_VERSION, from_project_json, to_project_json};

const V1: &str = include_str!("fixtures/v1-two-voices.sbproj");
const V2: &str = include_str!("fixtures/v2-steady.sbproj");

fn has_no_sound_shaping(instrument: &Instrument) -> bool {
    instrument.pitch_envelope == PitchEnvelope::default()
        && instrument.vibrato == Vibrato::default()
        && instrument.unison == Unison::default()
        && instrument.filter == Filter::default()
        && instrument.reverb_send == ReverbSend::default()
}

#[test]
fn version_1_loads_with_shaping_off() {
    let song = from_project_json(V1).expect("version 1 loads");
    assert_eq!(song.meta().title, "Two Voices");
    assert_eq!(song.instruments().count(), 2);
    assert!(song.instruments().all(|(_, i)| has_no_sound_shaping(i)));
    assert_eq!(song.reverb(), Reverb::default());
}

#[test]
fn version_1_is_saved_as_the_current_version() {
    let song = from_project_json(V1).expect("version 1 loads");
    let text = to_project_json(&song).expect("serializes");
    assert!(text.contains(&format!("\"format_version\": {FORMAT_VERSION}")));
    assert_eq!(from_project_json(&text).expect("reloads"), song);
}

#[test]
fn version_2_loads_with_a_constant_tempo() {
    let song = from_project_json(V2).expect("version 2 loads");
    assert_eq!(song.timing().bpm.get(), 97);
    assert!(song.tempo_points().is_empty());
    // Three bars of four beats.
    assert!((song.length_seconds() - 12.0 * 60.0 / 97.0).abs() < 1e-9);
    let text = to_project_json(&song).expect("serializes");
    assert!(text.contains(&format!("\"format_version\": {FORMAT_VERSION}")));
    assert_eq!(from_project_json(&text).expect("reloads"), song);
}

#[test]
fn tempo_points_survive_a_round_trip() {
    let mut song = from_project_json(V2).expect("version 2 loads");
    let point = |bar, step, bpm, change| TempoPoint {
        at: SongPosition::new(bar, step),
        bpm: Bpm::new(bpm).expect("in range"),
        change,
    };
    song.set_tempo_points(vec![
        point(1, 8, 97, TempoChange::Jump),
        point(3, 0, 60, TempoChange::Glide),
    ])
    .expect("valid");
    let text = to_project_json(&song).expect("serializes");
    assert_eq!(from_project_json(&text).expect("reloads"), song);
    let outside = text.replace("\"step\": 8", "\"step\": 16");
    assert_ne!(outside, text);
    assert!(from_project_json(&outside).is_err());
}
