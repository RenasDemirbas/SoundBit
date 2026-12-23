//! Editing sessions: one open song and where it is stored.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use soundbit_core::Song;
use soundbit_formats::{FormatError, from_project_json, to_project_json};

use crate::{AppError, Editor};

/// A session shared between adapters, e.g. the GUI and an MCP endpoint editing the same song.
pub type SharedSession = Arc<Mutex<Session>>;

/// An open song being edited, and the project file it belongs to, if any.
#[derive(Debug, Clone, PartialEq)]
pub struct Session {
    editor: Editor,
    path: Option<PathBuf>,
    saved_revision: Option<u64>,
}

impl Session {
    /// Starts a session for an unsaved song.
    pub fn new(song: Song) -> Self {
        Self {
            editor: Editor::new(song),
            path: None,
            saved_revision: None,
        }
    }

    /// Opens a project file.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Read`] if the file cannot be read and [`AppError::Format`] if it is
    /// not a valid project.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, AppError> {
        let path = path.as_ref();
        let text = fs::read_to_string(path).map_err(|source| AppError::Read {
            path: path.to_owned(),
            source,
        })?;
        let song = from_project_json(&text).map_err(|source| format_error(path, source))?;
        Ok(Self {
            editor: Editor::new(song),
            path: Some(path.to_owned()),
            saved_revision: Some(0),
        })
    }

    /// The open song.
    pub fn song(&self) -> &Song {
        self.editor.song()
    }

    /// The editor, for reading history and revision.
    pub fn editor(&self) -> &Editor {
        &self.editor
    }

    /// The editor, for executing commands and undo/redo.
    pub fn editor_mut(&mut self) -> &mut Editor {
        &mut self.editor
    }

    /// Whether the song changed since it was opened or last saved. A new, never-saved song
    /// counts as modified once it has been edited.
    pub fn is_modified(&self) -> bool {
        match self.saved_revision {
            Some(saved) => saved != self.editor.revision(),
            None => self.editor.revision() > 0,
        }
    }

    /// The project file, if the song has been opened or saved.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Saves the song to `path` and remembers it as the project file.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Write`] if the file cannot be written.
    pub fn save_as(&mut self, path: impl AsRef<Path>) -> Result<(), AppError> {
        let path = path.as_ref();
        let text = to_project_json(self.song()).map_err(|source| format_error(path, source))?;
        fs::write(path, text).map_err(|source| AppError::Write {
            path: path.to_owned(),
            source,
        })?;
        self.path = Some(path.to_owned());
        self.saved_revision = Some(self.editor.revision());
        Ok(())
    }
}

pub(crate) fn format_error(path: &Path, source: FormatError) -> AppError {
    match source {
        FormatError::Io(source) => AppError::Write {
            path: path.to_owned(),
            source,
        },
        source => AppError::Format {
            path: path.to_owned(),
            source,
        },
    }
}
