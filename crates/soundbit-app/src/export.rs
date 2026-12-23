//! WAV export of the mix and of single tracks.

use std::fs::File;
use std::io::BufWriter;
use std::num::TryFromIntError;
use std::path::{Path, PathBuf};

use soundbit_core::Song;
use soundbit_engine::{CHANNELS, LoopPoints, RenderOptions, Rendered, render, render_stem};
use soundbit_formats::{FormatError, SampleFormat, WavOptions, write_wav};

use crate::session::format_error;
use crate::{AppError, Session};

/// Summary of a finished WAV export.
#[derive(Debug, Clone, PartialEq)]
pub struct ExportReport {
    /// Length of the exported audio in seconds.
    pub duration_seconds: f64,
    /// Largest absolute sample value, in `[0, 1]`.
    pub peak: f32,
    /// Root-mean-square level of the whole mix, in `[0, 1]`.
    pub rms: f32,
    /// Level of every track's contribution, in track order.
    pub tracks: Vec<TrackLevel>,
    /// The part of the file to repeat, if a loop was exported.
    pub loop_points: Option<LoopPoints>,
    /// Files with single tracks, if they were asked for.
    pub stems: Vec<PathBuf>,
}

/// How loud one track is in an export, measured before the master limiter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackLevel {
    /// Largest absolute sample value.
    pub peak: f32,
    /// Root-mean-square level over the whole export.
    pub rms: f32,
}

/// A track to export and its file.
struct Stem {
    /// Position in the arrangement.
    index: usize,
    path: PathBuf,
}

impl Session {
    /// Renders the song and writes it as a 16-bit WAV file. Loops are marked in the file, so
    /// game engines and samplers know which part to repeat.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::Engine`] for invalid render options and [`AppError::Write`] or
    /// [`AppError::Format`] if the file cannot be written.
    pub fn export_wav(
        &self,
        path: impl AsRef<Path>,
        options: &RenderOptions,
    ) -> Result<ExportReport, AppError> {
        let path = path.as_ref();
        let mix = render(self.song(), options)?;
        write(path, &mix.samples, &mix, SampleFormat::Pcm16)?;
        Ok(report(&mix, Vec::new()))
    }

    /// Like [`Session::export_wav`], and also writes every track that is not muted as a file of
    /// its own, named after `path` (see [`Session::stem_paths`]).
    ///
    /// These files are exactly as long as the mix, carry the same loop and contain the track's
    /// share of the reverb. Added together they are the mix before the master soft clipper. They
    /// are stored as 32-bit floating point, so nothing is clipped or rounded.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::FilesExist`] before writing anything if a file exists and `overwrite`
    /// is false, and otherwise the errors of [`Session::export_wav`].
    pub fn export_stems(
        &self,
        path: impl AsRef<Path>,
        options: &RenderOptions,
        overwrite: bool,
    ) -> Result<ExportReport, AppError> {
        let path = path.as_ref();
        let stems = stems(self.song(), path);
        if !overwrite {
            let files = std::iter::once(path).chain(stems.iter().map(|stem| stem.path.as_path()));
            let existing: Vec<_> = files.filter(|path| path.exists()).collect();
            if !existing.is_empty() {
                let paths = existing.into_iter().map(ToOwned::to_owned).collect();
                return Err(AppError::FilesExist { paths });
            }
        }
        let mix = render(self.song(), options)?;
        write(path, &mix.samples, &mix, SampleFormat::Pcm16)?;
        for stem in &stems {
            // One at a time: all tracks of a long song together would need gigabytes.
            let samples = render_stem(self.song(), options, &mix, stem.index)?;
            write(&stem.path, &samples, &mix, SampleFormat::Float32)?;
        }
        Ok(report(
            &mix,
            stems.into_iter().map(|stem| stem.path).collect(),
        ))
    }

    /// The files [`Session::export_stems`] writes next to `path`: `theme.wav` is joined by
    /// `theme-1-Bass.wav`, `theme-2-Lead.wav` and so on. Muted tracks are left out.
    pub fn stem_paths(&self, path: impl AsRef<Path>) -> Vec<PathBuf> {
        let stems = stems(self.song(), path.as_ref());
        stems.into_iter().map(|stem| stem.path).collect()
    }
}

fn stems(song: &Song, path: &Path) -> Vec<Stem> {
    let base = path.file_stem().unwrap_or_default().to_string_lossy();
    song.tracks()
        .enumerate()
        .filter(|(_, (_, track))| !track.settings().muted)
        .map(|(index, (_, track))| {
            let name = file_name_part(&track.settings().name);
            let separator = if name.is_empty() { "" } else { "-" };
            Stem {
                index,
                path: path.with_file_name(format!("{base}-{}{separator}{name}.wav", index + 1)),
            }
        })
        .collect()
}

/// Letters and digits of a track name, everything else joined to single dashes, so it is a
/// valid part of a file name on every system.
fn file_name_part(name: &str) -> String {
    const MAX_CHARS: usize = 40;
    let short: String = name.chars().take(MAX_CHARS).collect();
    short
        .split(|c: char| !c.is_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-")
}

/// Writes samples with the sample rate and loop of `mix`.
fn write(
    path: &Path,
    samples: &[f32],
    mix: &Rendered,
    format: SampleFormat,
) -> Result<(), AppError> {
    let loop_frames = mix
        .loop_points
        .map(|points| Ok(u32::try_from(points.start)?..u32::try_from(points.end)?))
        .transpose()
        .map_err(|_: TryFromIntError| format_error(path, FormatError::AudioTooLong))?;
    let options = WavOptions {
        channels: CHANNELS,
        sample_rate: mix.sample_rate,
        format,
        loop_frames,
    };
    let file = File::create(path).map_err(|source| AppError::Write {
        path: path.to_owned(),
        source,
    })?;
    write_wav(BufWriter::new(file), samples, &options).map_err(|source| format_error(path, source))
}

fn report(mix: &Rendered, stems: Vec<PathBuf>) -> ExportReport {
    ExportReport {
        duration_seconds: mix.duration_seconds(),
        peak: mix.peak(),
        rms: root(mix.mean_square()),
        tracks: mix
            .tracks
            .iter()
            .map(|track| TrackLevel {
                peak: track.peak,
                rms: root(track.mean_square),
            })
            .collect(),
        loop_points: mix.loop_points,
        stems,
    }
}

/// Square root of a mean square. Reports are not audio, so they may use `sqrt`.
#[allow(
    clippy::cast_possible_truncation,
    reason = "levels are in [0, 1], far inside f32 range"
)]
fn root(mean_square: f64) -> f32 {
    mean_square.sqrt() as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_names_become_valid_file_names() {
        assert_eq!(file_name_part("Klavier tief"), "Klavier-tief");
        assert_eq!(file_name_part("  a/b\\..:c?  "), "a-b-c");
        assert_eq!(file_name_part("Flöte"), "Flöte");
        assert_eq!(file_name_part("***"), "");
    }
}
