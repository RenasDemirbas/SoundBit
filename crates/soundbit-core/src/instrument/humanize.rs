//! Small deviations from note to note, as a player makes them.

use serde::{Deserialize, Serialize};

use crate::ranged::ranged;

ranged! {
    /// Largest deviation of the pitch in cents, up or down.
    HumanizePitch(u8): 0..=50, default 0, "humanize pitch (cents)"
}

ranged! {
    /// Largest deviation of the velocity in percent, up or down.
    HumanizeVolume(u8): 0..=50, default 0, "humanize volume (percent)"
}

ranged! {
    /// Longest delay of a note in milliseconds.
    HumanizeTiming(u8): 0..=50, default 0, "humanize timing (ms)"
}

/// Deviations in pitch, volume and timing that differ from note to note.
///
/// They are not random: they follow from the note's place in the song, so a song sounds the same
/// every time it is played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Humanize {
    /// Deviation of the pitch.
    pub pitch: HumanizePitch,
    /// Deviation of the velocity.
    pub volume: HumanizeVolume,
    /// Delay of the start. Notes are never early, so none is lost when playback starts at a bar.
    pub timing: HumanizeTiming,
}

impl Humanize {
    /// Whether every note plays exactly as written.
    pub fn is_off(&self) -> bool {
        *self == Self::default()
    }
}
