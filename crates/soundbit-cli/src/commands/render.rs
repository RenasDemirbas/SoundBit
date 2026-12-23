//! `soundbit render`: export a project to WAV.

use std::path::Path;

use soundbit_app::{RenderOptions, Session};

/// Which files to write.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Files {
    /// Only the mix.
    Mix,
    /// The mix and all tracks, unless one of the files exists.
    NewStems,
    /// The mix and all tracks, replacing what exists.
    ReplacedStems,
}

pub(crate) fn run(
    input: &Path,
    output: Option<&Path>,
    options: &RenderOptions,
    files: Files,
) -> anyhow::Result<()> {
    let session = Session::open(input)?;
    let output = output.map_or_else(|| input.with_extension("wav"), Path::to_path_buf);
    let report = match files {
        Files::Mix => session.export_wav(&output, options)?,
        _ => session.export_stems(&output, options, files == Files::ReplacedStems)?,
    };
    println!(
        "Rendered {} ({:.1} s, peak {})",
        output.display(),
        report.duration_seconds,
        decibels(report.peak)
    );
    if let Some(points) = report.loop_points {
        println!("Loop: frames {} to {}", points.start, points.end);
    }
    for stem in &report.stems {
        println!("Track: {}", stem.display());
    }
    Ok(())
}

fn decibels(peak: f32) -> String {
    if peak > 0.0 {
        format!("{:.1} dBFS", 20.0 * peak.log10())
    } else {
        "silent".to_owned()
    }
}
