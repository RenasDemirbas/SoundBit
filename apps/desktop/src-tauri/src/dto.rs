//! Data sent to the front end. Mirrored by `src/lib/ipc/types.ts`.

use serde::Serialize;
use soundbit_app::model::{Pitch, Song};
use soundbit_app::{Levels, Loudness, Measurement, Session};

use crate::state::AppState;

/// The whole editor state: the song in its project-file JSON shape plus derived information.
#[derive(Debug, Serialize)]
pub(crate) struct StateDto<'a> {
    editor_id: u64,
    revision: u64,
    song: &'a Song,
    steps_per_bar: u16,
    length_bars: u16,
    /// Arrangement length in seconds, without release tails.
    length_seconds: f64,
    /// Pitch classes (0 = C ... 11 = B) in the song's scale, for highlighting.
    scale_classes: Vec<u8>,
    /// Chip-profile channel name of each track, or `null` without a profile.
    channels: Vec<Option<&'static str>>,
    problems: Vec<String>,
    /// Notes that sound beyond their bar, to show how far they reach.
    held_notes: Vec<HeldNoteDto>,
    undo: Option<&'a str>,
    redo: Option<&'a str>,
    file: Option<String>,
    modified: bool,
}

impl<'a> StateDto<'a> {
    pub(crate) fn new(session: &'a Session) -> Self {
        let song = session.song();
        let editor = session.editor();
        let channels = (0..song.track_count())
            .map(|index| {
                song.chip_profile()
                    .channels()
                    .and_then(|channels| channels.get(index))
                    .map(|channel| channel.name)
            })
            .collect();
        Self {
            editor_id: editor.id(),
            revision: editor.revision(),
            song,
            steps_per_bar: song.timing().steps_per_bar(),
            length_bars: song.length_bars(),
            length_seconds: song.length_seconds(),
            scale_classes: (0..12)
                .filter(|&class| song.scale().contains(Pitch::saturating(60 + class)))
                .collect(),
            channels,
            problems: song
                .profile_violations()
                .iter()
                .map(ToString::to_string)
                .collect(),
            held_notes: held_notes(song),
            undo: editor.undo_label(),
            redo: editor.redo_label(),
            file: session.path().map(|path| path.display().to_string()),
            modified: session.is_modified(),
        }
    }
}

/// A note that is held over a bar line.
#[derive(Debug, Serialize)]
pub(crate) struct HeldNoteDto {
    track: u32,
    /// Bar of the clip the note belongs to.
    bar: u16,
    pattern: u32,
    pitch: u8,
    /// Where the note ends, in bars from the start of the song.
    end: f64,
}

fn held_notes(song: &Song) -> Vec<HeldNoteDto> {
    let steps_per_bar = f64::from(song.timing().steps_per_bar());
    let mut held = Vec::new();
    for (track, _) in song.tracks() {
        let notes = song.placed_notes(track);
        held.extend(
            notes
                .iter()
                .filter(|note| note.held)
                .map(|note| HeldNoteDto {
                    track: track.get(),
                    bar: note.bar,
                    pattern: note.pattern.get(),
                    pitch: note.note.pitch.get(),
                    end: f64::from(note.end) / steps_per_bar,
                }),
        );
    }
    held
}

/// Audio device and MCP endpoint status.
#[derive(Debug, Serialize)]
pub(crate) struct EnvironmentDto {
    audio_device: Option<String>,
    audio_error: Option<String>,
    mcp_url: Option<String>,
    mcp_error: Option<String>,
    workspace: String,
}

impl EnvironmentDto {
    pub(crate) fn new(state: &AppState) -> Self {
        Self {
            audio_device: state.audio.device.clone(),
            audio_error: state.audio.error.clone(),
            mcp_url: state.mcp.url.clone(),
            mcp_error: state.mcp.error.clone(),
            workspace: state.workspace.display().to_string(),
        }
    }
}

/// Transport state for the play head.
#[derive(Debug, Serialize)]
pub(crate) struct PlaybackDto {
    pub(crate) playing: bool,
    pub(crate) position_bars: Option<f64>,
    pub(crate) position_seconds: Option<f64>,
}

/// Loudness of the mix and its tracks. Mirrored by `LevelReport` in `src/lib/ipc/types.ts`.
#[derive(Debug, Serialize)]
pub(crate) struct LevelsDto {
    /// Start and end bar of every section.
    sections: Vec<(u16, u16)>,
    /// The mix first, then the tracks.
    rows: Vec<LevelRowDto>,
}

#[derive(Debug, Serialize)]
struct LevelRowDto {
    name: String,
    song: LevelDto,
    sections: Vec<LevelDto>,
}

#[derive(Debug, Serialize)]
struct LevelDto {
    lufs: Option<f64>,
    peak: Option<f64>,
    /// From 0 to 1.
    sounding: f64,
}

impl LevelsDto {
    pub(crate) fn new(song: &Song, measured: &Measurement) -> Self {
        let mix = LevelRowDto::new("Mix", &measured.mix);
        let tracks = measured.tracks.iter().map(|(id, levels)| {
            let name = song.track(*id).map(|track| track.settings().name.as_str());
            LevelRowDto::new(name.unwrap_or_default(), levels)
        });
        Self {
            sections: measured
                .sections
                .iter()
                .map(|bars| (bars.start, bars.end))
                .collect(),
            rows: std::iter::once(mix).chain(tracks).collect(),
        }
    }
}

impl LevelRowDto {
    fn new(name: &str, levels: &Levels) -> Self {
        Self {
            name: name.to_owned(),
            song: levels.song.into(),
            sections: levels.sections.iter().copied().map(Into::into).collect(),
        }
    }
}

impl From<Loudness> for LevelDto {
    fn from(level: Loudness) -> Self {
        Self {
            lufs: level.lufs,
            peak: level.peak_dbfs(),
            sounding: level.sounding,
        }
    }
}
