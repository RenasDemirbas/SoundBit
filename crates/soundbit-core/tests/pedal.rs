//! The sustain pedal decides when notes are released.

#![allow(
    clippy::expect_used,
    reason = "test helpers panic on invalid test data by design"
)]

mod common;

use common::{Demo, demo_song, note, pattern};
use soundbit_core::{
    BeatsPerBar, ChipProfile, ModelError, PedalSpan, ProfileViolation, TimeSettings,
};

fn span(start: u16, length: u16) -> PedalSpan {
    PedalSpan::new(start, length).expect("not empty")
}

/// `(pitch, start, end, release)` of everything on the lead track.
fn placed(demo: &Demo) -> Vec<(String, u32, u32, u32)> {
    demo.song
        .placed_notes(demo.lead_track)
        .iter()
        .map(|n| (n.note.pitch.to_string(), n.start, n.end, n.release))
        .collect()
}

/// The demo song with only this pattern on the lead track, at the given bars.
fn with_lead(notes: &[(&str, u16, u16)], pedal: Vec<PedalSpan>, bars: &[u16]) -> Demo {
    let mut demo = demo_song();
    let notes: Vec<_> = notes.iter().map(|&(p, s, l)| note(p, s, l)).collect();
    let mut lead = pattern("Lead", demo.lead, &notes);
    lead.set_pedal(pedal).expect("no overlap");
    demo.song.replace_pattern(demo.melody, lead).expect("valid");
    for bar in [1, 3] {
        demo.song.clear_clip(demo.lead_track, bar).expect("exists");
    }
    for &bar in bars {
        demo.song
            .place_clip(demo.lead_track, bar, demo.melody)
            .expect("valid");
    }
    demo
}

#[test]
fn notes_ring_until_the_pedal_is_lifted() {
    let notes = [("C4", 0, 2), ("E4", 2, 2), ("G4", 6, 6), ("C5", 13, 1)];
    let demo = with_lead(&notes, vec![span(1, 7)], &[0]);
    assert_eq!(
        placed(&demo),
        [
            ("C4".into(), 0, 2, 8),
            ("E4".into(), 2, 4, 8),
            // Still held by its key when the pedal is lifted.
            ("G4".into(), 6, 12, 12),
            ("C5".into(), 13, 14, 14),
        ]
    );
}

#[test]
fn a_pedal_change_ends_old_notes_but_not_new_ones() {
    let notes = [("C4", 0, 8), ("E4", 0, 9), ("D4", 8, 1)];
    let demo = with_lead(&notes, vec![span(0, 8), span(8, 8)], &[0]);
    assert_eq!(
        placed(&demo),
        [
            // Let go exactly at the change.
            ("C4".into(), 0, 8, 8),
            // A key still down at the change is caught by the new pedal.
            ("E4".into(), 0, 9, 16),
            ("D4".into(), 8, 9, 16),
        ]
    );
}

#[test]
fn the_pedal_reaches_over_bar_lines_until_it_changes() {
    let notes = [("C4", 0, 1), ("E4", 8, 1)];
    let demo = with_lead(&notes, vec![span(4, 40)], &[0, 1]);
    assert_eq!(
        placed(&demo),
        [
            ("C4".into(), 0, 1, 1),
            ("E4".into(), 8, 9, 20),
            ("C4".into(), 16, 17, 20),
            ("E4".into(), 24, 25, 60),
        ]
    );
    // Four bars of the bass come to 8 s; the pedal ends before that.
    assert!((demo.song.playing_seconds() - 8.0).abs() < 1e-9);
    let demo = with_lead(&notes, vec![span(4, 40)], &[3]);
    assert!((demo.song.playing_seconds() - 11.5).abs() < 1e-9);
}

#[test]
fn striking_a_pitch_again_releases_its_old_sound() {
    let demo = with_lead(&[("C4", 0, 1), ("C4", 4, 1)], vec![span(0, 16)], &[0]);
    assert_eq!(
        placed(&demo),
        [("C4".into(), 0, 1, 4), ("C4".into(), 4, 5, 16)]
    );
}

#[test]
fn instruments_that_ring_ignore_the_pedal() {
    let mut demo = with_lead(&[("C4", 0, 1)], vec![span(0, 16)], &[0]);
    let mut lead = demo.song.instrument(demo.lead).expect("exists").clone();
    lead.let_ring = true;
    demo.song
        .replace_instrument(demo.lead, lead)
        .expect("exists");
    assert_eq!(placed(&demo), [("C4".into(), 0, 1, 1)]);
}

#[test]
fn spans_must_start_in_the_bar() {
    let demo = demo_song();
    let mut song = demo.song;
    let mut lead = pattern("Lead", demo.lead, &[]);
    for wrong in [span(16, 1), span(0, 257)] {
        lead.set_pedal(vec![wrong]).expect("no overlap");
        let result = song.add_pattern(lead.clone());
        assert!(matches!(result, Err(ModelError::PedalOutsideBar { .. })));
    }
    lead.set_pedal(vec![span(14, 256)]).expect("no overlap");
    song.add_pattern(lead).expect("starts in the bar");
    let three_four = TimeSettings {
        beats_per_bar: BeatsPerBar::new(3).expect("in range"),
        ..song.timing()
    };
    assert!(matches!(
        song.set_timing(three_four),
        Err(ModelError::PedalOutsideBar { start: 14, .. })
    ));
}

#[test]
fn chip_profiles_count_notes_held_by_the_pedal() {
    let mut demo = with_lead(&[("C4", 0, 2), ("E4", 2, 2)], vec![], &[0]);
    demo.song.set_chip_profile(ChipProfile::C64);
    assert_eq!(demo.song.profile_violations(), []);
    let mut demo = with_lead(&[("C4", 0, 2), ("E4", 2, 2)], vec![span(0, 4)], &[0]);
    demo.song.set_chip_profile(ChipProfile::C64);
    assert!(matches!(
        demo.song.profile_violations()[..],
        [ProfileViolation::TooManyNotes {
            needed: 2,
            held: 0,
            ..
        }]
    ));
}
