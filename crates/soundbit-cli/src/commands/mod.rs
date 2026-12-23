//! Subcommand implementations.

mod info;
mod mcp;
mod measure;
mod play;
mod render;

use soundbit_app::{RenderMode, RenderOptions};

use self::render::Files;
use crate::cli::Command;

pub(crate) fn run(command: Command) -> anyhow::Result<()> {
    match command {
        Command::Render {
            input,
            output,
            sample_rate,
            looping,
            intro,
            stems,
            overwrite,
        } => {
            let mode = match (looping, intro) {
                (false, _) => RenderMode::Song,
                (true, false) => RenderMode::Loop,
                (true, true) => RenderMode::IntroAndLoop,
            };
            let options = RenderOptions {
                sample_rate,
                mode,
                ..RenderOptions::default()
            };
            let files = match (stems, overwrite) {
                (false, _) => Files::Mix,
                (true, false) => Files::NewStems,
                (true, true) => Files::ReplacedStems,
            };
            render::run(&input, output.as_deref(), &options, files)
        }
        Command::Measure { input, bars } => measure::run(&input, &bars),
        Command::Info { input } => info::run(&input),
        Command::Play {
            input,
            from_bar,
            looping,
        } => play::run(&input, from_bar, looping),
        Command::Mcp { root, open, http } => mcp::run(root, open, http),
    }
}
