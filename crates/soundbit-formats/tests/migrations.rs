//! Older project files load into the current model, and are written back in the current
//! format.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

use soundbit_core::{
    Bpm, Filter, Instrument, Level, PedalSpan, PitchEnvelope, Reverb, ReverbSend, SongPosition,
    TempoChange, TempoPoint, Unison, Vibrato, VolumePoint,
};
use soundbit_formats::{FORMAT_VERSION, from_project_json, to_project_json};

const V1: &str = include_str!("fixtures/v1-two-voices.sbproj");
const V2: &str = include_str!("fixtures/v2-shaped-lead.sbproj");
const V3: &str = include_str!("fixtures/v3-two-pianos.sbproj");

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
fn version_2_keeps_its_shaping() {
    let song = from_project_json(V2).expect("version 2 loads");
    let (_, lead) = song.instruments().next().expect("has an instrument");
    assert_eq!(lead.vibrato.depth.get(), 18);
    assert_eq!(lead.unison.voices.get(), 2);
    assert_eq!(lead.reverb_send.get(), 40);
    let text = to_project_json(&song).expect("serializes");
    assert!(text.contains(&format!("\"format_version\": {FORMAT_VERSION}")));
    assert_eq!(from_project_json(&text).expect("reloads"), song);
}

#[test]
fn version_3_loads_with_everything_new_turned_off() {
    let song = from_project_json(V3).expect("version 3 loads");
    let ringing: Vec<_> = song.instruments().map(|(_, i)| i.let_ring).collect();
    assert_eq!(ringing, [false, true]);
    assert!(song.tempo_points().is_empty());
    assert!(
        song.patterns()
            .all(|(_, pattern)| pattern.pedal().is_empty())
    );
    for (track, settings) in song.tracks() {
        assert!(settings.volume_curve().is_empty());
        assert!(song.placed_notes(track).iter().all(|n| n.release == n.end));
    }
    let text = to_project_json(&song).expect("serializes");
    assert!(text.contains(&format!("\"format_version\": {FORMAT_VERSION}")));
    assert_eq!(from_project_json(&text).expect("reloads"), song);
}

#[test]
fn the_pedal_survives_a_round_trip() {
    let mut song = from_project_json(V3).expect("version 3 loads");
    let (id, pattern) = song.patterns().next().expect("has patterns");
    let mut pattern = pattern.clone();
    let spans = [(0, 8), (8, 24)].map(|(start, length)| PedalSpan::new(start, length));
    let spans = spans.into_iter().collect::<Result<_, _>>().expect("valid");
    pattern.set_pedal(spans).expect("no overlap");
    song.replace_pattern(id, pattern).expect("valid");
    let text = to_project_json(&song).expect("serializes");
    assert_eq!(from_project_json(&text).expect("reloads"), song);
    let overlapping = text
        .replacen("\"length\": 24", "\"length\": 9", 1)
        .replacen(
            "\"start\": 8,\n            \"length\": 9",
            "\"start\": 7,\n            \"length\": 9",
            1,
        );
    assert_ne!(overlapping, text);
    assert!(from_project_json(&overlapping).is_err());
}

#[test]
fn tempo_points_survive_a_round_trip() {
    let mut song = from_project_json(V3).expect("version 3 loads");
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

#[test]
fn volume_curves_survive_a_round_trip() {
    let mut song = from_project_json(V3).expect("version 3 loads");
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
