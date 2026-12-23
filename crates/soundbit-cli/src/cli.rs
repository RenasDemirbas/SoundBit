//! Command-line arguments.

use std::ops::Range;
use std::path::PathBuf;

use clap::{Parser, Subcommand};

/// SoundBit: 8- and 16-bit music for humans and AI agents.
#[derive(Debug, Parser)]
#[command(name = "soundbit", version)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Render a project to a 16-bit WAV file.
    Render {
        /// Project file (.sbproj).
        input: PathBuf,
        /// Output WAV file. Defaults to the input path with a .wav extension.
        #[arg(short, long)]
        output: Option<PathBuf>,
        /// Sample rate in hertz.
        #[arg(long, default_value_t = 48_000)]
        sample_rate: u32,
        /// Render the loop region (or the whole song) as a seamless loop with loop points.
        #[arg(long = "loop")]
        looping: bool,
        /// Keep everything before the loop in the file, so it starts with the intro.
        #[arg(long, requires = "looping")]
        intro: bool,
        /// Also write every track that is not muted as a WAV file of its own (32-bit float,
        /// before the master limiter), next to the output and exactly as long.
        #[arg(long)]
        stems: bool,
        /// With --stems: replace files that exist already.
        #[arg(long, requires = "stems")]
        overwrite: bool,
    },
    /// Measure how loud the mix and every track are, per section. Writes no file.
    Measure {
        /// Project file (.sbproj).
        input: PathBuf,
        /// Section to measure: first bar and the bar after the last one, counted from 0, e.g.
        /// 0-8. Repeat for more. Defaults to sections of 8 bars.
        #[arg(long, value_name = "START-END", value_parser = bar_range)]
        bars: Vec<Range<u16>>,
    },
    /// Play a project through the default audio device.
    Play {
        /// Project file (.sbproj).
        input: PathBuf,
        /// Bar to start from (counted from 0).
        #[arg(long, default_value_t = 0)]
        from_bar: u16,
        /// Repeat the loop region (or the whole song) until interrupted.
        #[arg(long = "loop")]
        looping: bool,
    },
    /// Show a summary of a project and any chip-profile problems.
    Info {
        /// Project file (.sbproj).
        input: PathBuf,
    },
    /// Run the MCP server on standard input/output, so AI agents can compose music.
    Mcp {
        /// Directory the agent may read and write projects and exports in.
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// Project to open at start-up. Defaults to a new, empty song.
        #[arg(long)]
        open: Option<PathBuf>,
        /// Serve streamable HTTP on 127.0.0.1 at this port instead of stdio.
        #[arg(long, value_name = "PORT")]
        http: Option<u16>,
    },
}

fn bar_range(text: &str) -> Result<Range<u16>, String> {
    text.split_once('-')
        .and_then(|(start, end)| Some(start.trim().parse().ok()?..end.trim().parse().ok()?))
        .ok_or_else(|| "expected two bar numbers, e.g. 0-8".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bar_ranges_are_parsed() {
        assert_eq!(bar_range("0-8"), Ok(0..8));
        for wrong in ["8", "a-b", "-1-4", ""] {
            assert!(bar_range(wrong).is_err(), "{wrong}");
        }
    }
}
