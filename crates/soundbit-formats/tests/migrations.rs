//! Older project files load into the current model, and are written back in the current
//! format.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

use soundbit_core::{
    Filter, Instrument, Level, PitchEnvelope, Reverb, ReverbSend, SongPosition, Unison, Vibrato,
    VolumePoint,
};
use soundbit_formats::{FORMAT_VERSION, from_project_json, to_project_json};

const V1: &str = include_str!("fixtures/v1-two-voices.sbproj");
const V2: &str = include_str!("fixtures/v2-two-tracks.sbproj");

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
fn version_2_loads_without_volume_curves() {
    let song = from_project_json(V2).expect("version 2 loads");
    let tracks: Vec<_> = song.tracks().map(|(_, track)| track).collect();
    assert_eq!(tracks[1].settings().volume.get(), 35);
    assert!(tracks[1].settings().muted);
    assert!(tracks.iter().all(|track| track.volume_curve().is_empty()));
    let text = to_project_json(&song).expect("serializes");
    assert!(text.contains(&format!("\"format_version\": {FORMAT_VERSION}")));
    assert_eq!(from_project_json(&text).expect("reloads"), song);
}

#[test]
fn volume_curves_survive_a_round_trip() {
    let mut song = from_project_json(V2).expect("version 2 loads");
    let track = song.tracks().next().expect("has tracks").0;
    let points = [(0, 0, 40), (1, 8, 100)].map(|(bar, step, percent)| VolumePoint {
        at: SongPosition::new(bar, step),
        percent: Level::new(percent).expect("in range"),
    });
    song.set_volume_curve(track, points.to_vec())
        .expect("valid");
    let text = to_project_json(&song).expect("serializes");
    assert_eq!(from_project_json(&text).expect("reloads"), song);
}
