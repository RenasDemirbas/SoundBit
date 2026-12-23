//! Flute voices.

use serde::{Deserialize, Serialize};

use crate::ranged::ranged;

ranged! {
    /// Strength of the overtones in percent. They also grow with the velocity and shrink
    /// towards high notes. 0 is a pure tone.
    FluteBrightness(u8): 0..=100, default 45, "flute brightness"
}

ranged! {
    /// Breath noise around the pitch while the note sounds, in percent.
    FluteBreath(u8): 0..=100, default 35, "flute breath"
}

ranged! {
    /// Puff of air at the start of each note, in percent.
    FlutePuff(u8): 0..=100, default 40, "flute puff"
}

/// A blown flute, from ocarina to concert flute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FluteVoice {
    /// Strength of the overtones.
    pub brightness: FluteBrightness,
    /// Breath noise.
    pub breath: FluteBreath,
    /// Puff of air at the start.
    pub puff: FlutePuff,
}
