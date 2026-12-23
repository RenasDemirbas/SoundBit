//! Loudness of the mix and its tracks, without writing files.

use rmcp::handler::server::wrapper::Parameters;
use rmcp::{tool, tool_router};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use soundbit_app::model::Song;
use soundbit_app::{Levels, Loudness, Measurement};

use super::files::{check_length, describe};
use super::{ToolResult, attempt, refuse, reply};
use crate::SoundBitServer;

/// Most sections one call measures.
const MAX_SECTIONS: usize = 128;

/// Bars to measure together.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct SectionInput {
    /// First bar, counted from 0.
    start_bar: u16,
    /// Bar after the last one.
    end_bar: u16,
}

/// What to measure.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct MixMeasureInput {
    /// Sections of the song, at most 128. Defaults to sections of 8 bars.
    #[serde(default)]
    sections: Vec<SectionInput>,
}

#[tool_router(router = measure_tools, vis = "pub(crate)")]
impl SoundBitServer {
    #[tool(
        description = "Measures how loud the mix and every unmuted track are, for the whole song \
                       and per section, without writing a file. `lufs` is the loudness people \
                       hear (ITU-R BS.1770) while something plays, so compare tracks by it. \
                       `sounding_percent` is the share of the time in which the track is heard: \
                       a low value means it plays rarely, not that it is quiet. `null` is silence.",
        annotations(read_only_hint = true)
    )]
    fn mix_measure(&self, Parameters(input): Parameters<MixMeasureInput>) -> ToolResult {
        if input.sections.len() > MAX_SECTIONS {
            return refuse(format!(
                "{} sections are too many: at most {MAX_SECTIONS} are measured at once",
                input.sections.len()
            ));
        }
        // A copy, so that others can go on editing the song meanwhile.
        let session = self.session().clone();
        attempt!(check_length(session.song()));
        let sections: Vec<_> = input
            .sections
            .iter()
            .map(|section| section.start_bar..section.end_bar)
            .collect();
        match session.measure(&sections) {
            Ok(measured) => reply(&measurement_view(session.song(), &measured)),
            Err(error) => refuse(describe(&error)),
        }
    }
}

fn measurement_view(song: &Song, measured: &Measurement) -> Value {
    let part = |pick: &dyn Fn(&Levels) -> Option<Loudness>| {
        let tracks = measured.tracks.iter().map(|(id, levels)| {
            let mut view = loudness_view(pick(levels));
            view["track_id"] = json!(id.get());
            view["name"] = json!(song.track(*id).map(|track| &track.settings().name));
            view
        });
        json!({
            "mix": loudness_view(pick(&measured.mix)),
            "tracks": tracks.collect::<Vec<_>>(),
        })
    };
    let sections = measured.sections.iter().enumerate().map(|(index, bars)| {
        let mut view = part(&|levels| levels.sections.get(index).copied());
        view["start_bar"] = json!(bars.start);
        view["end_bar"] = json!(bars.end);
        view
    });
    json!({
        "song": part(&|levels| Some(levels.song)),
        "sections": sections.collect::<Vec<_>>(),
    })
}

fn loudness_view(level: Option<Loudness>) -> Value {
    let tenths = |value: f64| (value * 10.0).round() / 10.0;
    json!({
        "lufs": level.and_then(|level| level.lufs).map(tenths),
        "peak_dbfs": level.and_then(|level| level.peak_dbfs()).map(tenths),
        "sounding_percent": level.map_or(0.0, |level| tenths(100.0 * level.sounding)),
    })
}
