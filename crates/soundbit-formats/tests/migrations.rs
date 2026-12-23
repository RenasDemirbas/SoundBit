//! Older project files load into the current model, and are written back in the current
//! format.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

use soundbit_core::{Filter, Instrument, PitchEnvelope, Reverb, ReverbSend, Unison, Vibrato};
use soundbit_formats::{FORMAT_VERSION, from_project_json, to_project_json};

const V1: &str = include_str!("fixtures/v1-two-voices.sbproj");
const V2: &str = include_str!("fixtures/v2-full-bars.sbproj");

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
fn version_2_loads_with_every_note_inside_its_bar() {
    let song = from_project_json(V2).expect("version 2 loads");
    let track = song.tracks().next().expect("one track").0;
    let notes = song.placed_notes(track);
    let spans: Vec<_> = notes.iter().map(|n| (n.start, n.end, n.held)).collect();
    assert_eq!(
        spans,
        [
            (0, 16, false),
            (8, 16, false),
            (16, 32, false),
            (24, 32, false)
        ]
    );
    let text = to_project_json(&song).expect("serializes");
    assert!(text.contains(&format!("\"format_version\": {FORMAT_VERSION}")));
    assert_eq!(from_project_json(&text).expect("reloads"), song);
}

#[test]
fn held_notes_survive_a_round_trip() {
    let text = V2
        .replace("\"format_version\": 2", "\"format_version\": 3")
        .replace("\"length\": 8", "\"length\": 40");
    let song = from_project_json(&text).expect("version 3 loads");
    let track = song.tracks().next().expect("one track").0;
    assert!(song.placed_notes(track)[3].held);
    let saved = to_project_json(&song).expect("serializes");
    assert_eq!(from_project_json(&saved).expect("reloads"), song);
}
