//! New, open, save and export. Paths come from the user's file dialogs.

use std::path::PathBuf;

use serde::Deserialize;
use serde_json::Value;
use soundbit_app::model::Song;
use soundbit_app::{RenderMode, RenderOptions, Session, split};
use tauri::State;

use super::{CommandResult, describe, snapshot};
use crate::dto::LevelsDto;
use crate::state::AppState;

#[tauri::command]
pub(crate) fn new_song(state: State<'_, AppState>, title: String) -> CommandResult<Value> {
    let mut session = state.session();
    *session = Session::new(Song::new(title));
    snapshot(&session)
}

#[tauri::command]
pub(crate) fn open_project(state: State<'_, AppState>, path: PathBuf) -> CommandResult<Value> {
    let opened = Session::open(&path).map_err(|error| describe(&error))?;
    let mut session = state.session();
    *session = opened;
    snapshot(&session)
}

#[tauri::command]
pub(crate) fn save_project(
    state: State<'_, AppState>,
    path: Option<PathBuf>,
) -> CommandResult<Value> {
    let mut session = state.session();
    let path = path
        .or_else(|| session.path().map(ToOwned::to_owned))
        .ok_or("choose where to save the song")?;
    session.save_as(&path).map_err(|error| describe(&error))?;
    snapshot(&session)
}

/// What the export menu offers. Mirrored by `ExportMode` in `src/lib/ipc/types.ts`.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ExportMode {
    Song,
    Loop,
    IntroAndLoop,
}

impl From<ExportMode> for RenderMode {
    fn from(mode: ExportMode) -> Self {
        match mode {
            ExportMode::Song => Self::Song,
            ExportMode::Loop => Self::Loop,
            ExportMode::IntroAndLoop => Self::IntroAndLoop,
        }
    }
}

/// Exports the mix, and with `stems` every track as a file of its own. Replaces existing files:
/// the save dialog asks about the mix, and the front end about [`existing_stems`].
#[tauri::command(async)]
pub(crate) fn export_wav(
    state: State<'_, AppState>,
    path: PathBuf,
    mode: ExportMode,
    stems: bool,
) -> CommandResult<String> {
    // A copy, so that editing and playback go on during the export.
    let session = state.session().clone();
    let options = RenderOptions {
        mode: mode.into(),
        ..RenderOptions::default()
    };
    let report = if stems {
        session.export_stems(&path, &options, true)
    } else {
        session.export_wav(&path, &options)
    };
    let report = report.map_err(|error| describe(&error))?;
    let tracks = match report.stems.len() {
        0 => String::new(),
        1 => " and 1 track".to_owned(),
        count => format!(" and {count} tracks"),
    };
    Ok(format!(
        "Exported {}{tracks} ({:.1} s)",
        path.display(),
        report.duration_seconds
    ))
}

/// Names of files that exporting single tracks to `path` would replace.
#[tauri::command]
pub(crate) fn existing_stems(state: State<'_, AppState>, path: PathBuf) -> Vec<String> {
    let stems = state.session().stem_paths(path);
    stems
        .iter()
        .filter(|path| path.exists())
        .filter_map(|path| path.file_name())
        .map(|name| name.to_string_lossy().into_owned())
        .collect()
}

/// Measures the mix and every track in sections of `section_bars` bars.
#[tauri::command(async)]
pub(crate) fn measure_levels(
    state: State<'_, AppState>,
    section_bars: u16,
) -> CommandResult<LevelsDto> {
    let session = state.session().clone();
    let sections = split(session.song().length_bars(), section_bars);
    let measured = session
        .measure(&sections)
        .map_err(|error| describe(&error))?;
    Ok(LevelsDto::new(session.song(), &measured))
}
