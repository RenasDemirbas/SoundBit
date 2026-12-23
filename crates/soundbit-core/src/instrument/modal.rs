//! Struck and plucked acoustic instruments.

use core::fmt;

use serde::{Deserialize, Serialize};

use crate::ranged::ranged;

ranged! {
    /// Strength of the high partials in percent; harder notes are brighter as well. 50 is
    /// natural.
    ModalBrightness(u8): 0..=100, default 50, "modal brightness"
}

ranged! {
    /// How long notes ring, in percent. 50 is natural; every 25 more doubles the time.
    ModalDecay(u8): 0..=100, default 50, "modal decay"
}

ranged! {
    /// Noise of the finger or hammer at the start, in percent. 50 is natural.
    ModalStrike(u8): 0..=100, default 50, "modal strike"
}

ranged! {
    /// Resonance of the wooden body, in percent. 50 is natural.
    ModalBody(u8): 0..=100, default 50, "modal body"
}

/// The acoustic instrument a [`ModalVoice`] models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModalModel {
    /// Thumb piano: soft, nearly pure tones with a short metallic ping.
    Kalimba,
    /// Classical guitar with nylon strings.
    Guitar,
    /// Piano, from a soft felt upright to a concert grand.
    Piano,
}

impl ModalModel {
    /// Every model.
    pub const ALL: [Self; 3] = [Self::Kalimba, Self::Guitar, Self::Piano];
}

impl fmt::Display for ModalModel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Kalimba => "kalimba",
            Self::Guitar => "guitar",
            Self::Piano => "piano",
        })
    }
}

/// An instrument that is struck or plucked once and then rings by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ModalVoice {
    /// The instrument.
    pub model: ModalModel,
    /// Strength of the high partials.
    #[serde(default)]
    pub brightness: ModalBrightness,
    /// How long notes ring.
    #[serde(default)]
    pub decay: ModalDecay,
    /// Noise of the finger or hammer.
    #[serde(default)]
    pub strike: ModalStrike,
    /// Resonance of the body.
    #[serde(default)]
    pub body: ModalBody,
}

impl ModalVoice {
    /// The natural instrument: every setting at 50.
    pub fn new(model: ModalModel) -> Self {
        Self {
            model,
            brightness: ModalBrightness::default(),
            decay: ModalDecay::default(),
            strike: ModalStrike::default(),
            body: ModalBody::default(),
        }
    }
}
