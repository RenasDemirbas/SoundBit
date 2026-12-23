//! Volume curves of tracks: validation and (de)serialization.

#![allow(
    clippy::expect_used,
    reason = "test helpers panic on invalid test data by design"
)]

mod common;

use common::demo_song;
use soundbit_core::{
    BeatsPerBar, Level, ModelError, Song, SongPosition, TimeSettings, TrackId, VolumePoint,
};

fn point(bar: u16, step: u16, percent: u8) -> VolumePoint {
    VolumePoint {
        at: SongPosition::new(bar, step),
        percent: Level::new(percent).expect("in range"),
    }
}

#[test]
fn curves_are_sorted_and_replaced_as_a_whole() {
    let demo = demo_song();
    let mut song = demo.song;
    let (first, second) = (point(0, 14, 20), point(4, 0, 100));
    song.set_volume_curve(demo.lead_track, vec![second, first])
        .expect("valid");
    let curve = |song: &Song, id: TrackId| song.track(id).expect("exists").volume_curve().to_vec();
    assert_eq!(curve(&song, demo.lead_track), [first, second]);
    assert!(curve(&song, demo.bass_track).is_empty());

    let before = song.clone();
    assert!(matches!(
        song.set_volume_curve(demo.lead_track, vec![first, first]),
        Err(ModelError::DuplicatePoint { .. })
    ));
    assert!(matches!(
        song.set_volume_curve(demo.lead_track, vec![point(0, 16, 1)]),
        Err(ModelError::PositionOutsideBar { .. })
    ));
    assert!(matches!(
        song.set_volume_curve(TrackId::new(99), vec![]),
        Err(ModelError::UnknownTrack(_))
    ));
    let three_four = TimeSettings {
        beats_per_bar: BeatsPerBar::new(3).expect("in range"),
        ..song.timing()
    };
    assert!(matches!(
        song.set_timing(three_four),
        Err(ModelError::PositionOutsideBar { .. })
    ));
    assert_eq!(song, before);

    let old = song.set_volume_curve(demo.lead_track, vec![]);
    assert_eq!(old, Ok(vec![first, second]));
}

#[test]
fn a_removed_track_keeps_its_curve() {
    let demo = demo_song();
    let mut song = demo.song;
    song.set_volume_curve(demo.lead_track, vec![point(1, 0, 50)])
        .expect("valid");
    let before = song.clone();
    let removed = song.remove_track(demo.lead_track).expect("exists");
    song.restore_track(removed).expect("fits");
    assert_eq!(song, before);
}

#[test]
fn json_is_readable_and_validated() {
    let demo = demo_song();
    let mut song = demo.song;
    song.set_volume_curve(demo.lead_track, vec![point(1, 4, 50), point(2, 0, 90)])
        .expect("valid");
    let mut json = serde_json::to_value(&song).expect("serializes");
    let points = &mut json["tracks"][0]["volume_curve"];
    assert_eq!(
        points[0],
        serde_json::json!({"bar": 1, "step": 4, "percent": 50})
    );
    points.as_array_mut().expect("a list").reverse();
    let restored: Song = serde_json::from_value(json.clone()).expect("sorted again");
    assert_eq!(restored, song);
    json["tracks"][0]["volume_curve"][0]["percent"] = serde_json::json!(101);
    assert!(serde_json::from_value::<Song>(json).is_err());
}
