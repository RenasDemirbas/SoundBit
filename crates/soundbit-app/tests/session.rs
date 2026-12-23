//! Sessions open, save and export real files.

#![allow(
    clippy::expect_used,
    reason = "tests panic on unexpected errors by design"
)]

use std::error::Error;
use std::fs;
use std::path::Path;

use soundbit_app::model::{Instrument, Note, Pattern, Song, TrackSettings, Voice};
use soundbit_app::{AppError, RenderMode, RenderOptions, Session};

/// The error and all its causes, joined like `anyhow`'s `{:#}`.
fn chain(error: &dyn Error) -> String {
    let mut message = error.to_string();
    let mut cause = error.source();
    while let Some(next) = cause {
        message = format!("{message}: {next}");
        cause = next.source();
    }
    message
}

fn one_note_song() -> Song {
    let mut song = Song::new("One note");
    let instrument = song
        .add_instrument(Instrument::new("Lead", Voice::default()))
        .expect("room");
    let mut pattern = Pattern::new("A", instrument);
    let pitch = "A4".parse().expect("valid pitch");
    pattern
        .insert_note(Note::new(pitch, 0, 4).expect("valid"))
        .expect("empty pattern");
    let pattern = song.add_pattern(pattern).expect("valid");
    let track = song.add_track(TrackSettings::new("Lead")).expect("room");
    song.place_clip(track, 0, pattern).expect("valid");
    song
}

#[test]
fn save_then_open_restores_the_song() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("song.sbproj");

    let mut session = Session::new(one_note_song());
    session.save_as(&path).expect("writable");
    assert_eq!(session.path(), Some(path.as_path()));

    let reopened = Session::open(&path).expect("valid project");
    assert_eq!(reopened.song(), session.song());
}

#[test]
fn export_writes_a_wav_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("song.wav");

    let report = Session::new(one_note_song())
        .export_wav(&path, &RenderOptions::default())
        .expect("exports");
    let bytes = fs::read(&path).expect("file exists");

    assert_eq!(&bytes[0..4], b"RIFF");
    // One bar at 120 bpm is two seconds, plus a short release.
    assert!(report.duration_seconds > 2.0 && report.duration_seconds < 2.5);
    assert!(report.peak > 0.0);
}

#[test]
fn loop_export_is_exact_and_marks_the_loop() {
    let dir = tempfile::tempdir().expect("temp dir");
    let path = dir.path().join("loop.wav");
    let options = RenderOptions {
        mode: RenderMode::Loop,
        ..RenderOptions::default()
    };
    let report = Session::new(one_note_song())
        .export_wav(&path, &options)
        .expect("exports");
    let bytes = fs::read(&path).expect("file exists");

    // One bar at 120 bpm: exactly 96000 stereo frames of 4 bytes, then the loop chunk.
    let audio_end = 44 + 96_000 * 4;
    assert_eq!(bytes.len(), audio_end + 68);
    assert_eq!(&bytes[audio_end..audio_end + 4], b"smpl");
    assert_eq!(report.loop_points.map(|points| points.end), Some(96_000));
}

#[test]
fn errors_name_the_file() {
    let dir = tempfile::tempdir().expect("temp dir");
    let missing = dir.path().join("missing.sbproj");
    let error = Session::open(&missing).expect_err("file does not exist");
    assert!(matches!(error, AppError::Read { .. }));
    assert!(
        chain(&error).starts_with("cannot read "),
        "{}",
        chain(&error)
    );
    assert!(chain(&error).contains("missing.sbproj"));

    let invalid = dir.path().join("invalid.sbproj");
    fs::write(&invalid, "{}").expect("writable");
    let error = Session::open(&invalid).expect_err("not a project");
    assert!(matches!(error, AppError::Format { .. }));
    assert!(
        chain(&error).ends_with(
            "invalid.sbproj: not a SoundBit project: expected \"format\": \"soundbit-project\""
        ),
        "{}",
        chain(&error)
    );
}

/// The one-note song with a second track that only plays in the last of four bars, and a muted
/// third one.
fn three_tracks() -> Song {
    let mut song = one_note_song();
    let first = song.tracks().next().expect("has a track");
    let pattern = first.1.clips().next().expect("has a clip").1;
    let first = first.0;
    for bar in 1..4 {
        song.place_clip(first, bar, pattern).expect("valid");
    }
    let rare = song
        .add_track(TrackSettings::new("Rare / bell"))
        .expect("room");
    song.place_clip(rare, 3, pattern).expect("valid");
    let mut muted = TrackSettings::new("Muted");
    muted.muted = true;
    let muted = song.add_track(muted).expect("room");
    song.place_clip(muted, 0, pattern).expect("valid");
    song
}

#[test]
fn stems_are_written_next_to_the_mix() {
    let dir = tempfile::tempdir().expect("temp dir");
    let session = Session::new(three_tracks());
    let before = session.clone();
    let path = dir.path().join("mix.wav");
    let options = RenderOptions {
        mode: RenderMode::Loop,
        ..RenderOptions::default()
    };
    let report = session
        .export_stems(&path, &options, false)
        .expect("exports");
    assert_eq!(report.stems, session.stem_paths(&path));
    assert_eq!(report.stems.len(), 2, "the muted track is left out");
    assert_eq!(report.stems[1], dir.path().join("mix-2-Rare-bell.wav"));

    let frames = |path: &Path, sample_bytes: usize, header: usize| {
        let bytes = fs::read(path).expect("written");
        let field: [u8; 4] = bytes[header - 4..header].try_into().expect("4 bytes");
        assert_eq!(&bytes[bytes.len() - 68..bytes.len() - 64], b"smpl");
        u32::from_le_bytes(field) as usize / sample_bytes / 2
    };
    let length = frames(&path, 2, 44);
    assert!(length > 0);
    for stem in &report.stems {
        assert_eq!(frames(stem, 4, 58), length);
    }

    // Nothing is replaced without asking, and nothing is written in that case.
    fs::remove_file(&path).expect("exists");
    let error = session
        .export_stems(&path, &options, false)
        .expect_err("stems exist");
    assert!(matches!(&error, AppError::FilesExist { paths } if paths.len() == 2));
    assert!(!path.exists());
    session
        .export_stems(&path, &options, true)
        .expect("overwrites");
    assert_eq!(session, before);
    assert!(!session.is_modified());
}

#[test]
fn measuring_tells_rare_tracks_from_quiet_ones() {
    let session = Session::new(three_tracks());
    let before = session.clone();
    let measured = session.measure(&[0..3, 3..4]).expect("valid");
    assert_eq!(session, before);
    assert_eq!(measured.sections, [0..3, 3..4]);
    let [(_, steady), (_, rare)] = measured.tracks.as_slice() else {
        panic!("the muted track is left out: {measured:?}");
    };
    assert_eq!(rare.sections[0].lufs, None);
    assert_eq!(rare.sections[0].peak, None);
    assert!(rare.sections[0].sounding <= 0.0);
    // Both are equally loud when they play, but one plays a quarter of the time.
    let lufs = |level: &soundbit_app::Loudness| level.lufs.expect("audible");
    let difference = lufs(&steady.song) - lufs(&rare.song);
    println!("steady {:?}, rare {:?}", steady.song, rare.song);
    assert!(difference.abs() < 1.0);
    assert!((steady.song.sounding / rare.song.sounding - 4.0).abs() < 0.5);
    assert!(lufs(&measured.mix.sections[1]) > lufs(&measured.mix.sections[0]) + 4.0);

    assert_eq!(session.measure(&[]).expect("valid").sections.len(), 1);
    for wrong in [2..2, 3..5] {
        let error = session.measure(&[wrong]).expect_err("not in the song");
        assert!(error.to_string().contains("4 bars"), "{error}");
    }
}
