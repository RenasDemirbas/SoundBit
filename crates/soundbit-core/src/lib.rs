//! Pure domain model for SoundBit songs.
//!
//! Songs, instruments, patterns, tracks, the arrangement and chip profiles live here as plain
//! data plus validation. This crate has no I/O, no audio and no async, and depends on no other
//! workspace crate.
//!
//! [`Song`] is the aggregate root: all changes go through its methods, which keep the song
//! consistent (every reference resolves, every note starts in its bar, every value is in range).
//! Musical time is measured in steps; seconds and samples only exist in the engine.

#![forbid(unsafe_code)]

mod arrangement;
mod chip;
mod collection;
mod error;
mod id;
mod instrument;
mod levels;
pub mod limits;
mod note;
mod pattern;
mod pedal;
mod pitch;
mod position;
mod ranged;
mod reverb;
mod scale;
mod song;
mod tempo;
mod timing;

pub use arrangement::{LoopRange, Track, TrackSettings, VolumePoint};
pub use chip::{Channel, ChipProfile, ProfileViolation};
pub use collection::Removed;
pub use error::ModelError;
pub use id::{InstrumentId, PatternId, TrackId};
pub use instrument::{
    DutyCycle, Envelope, EnvelopeTime, FM_OPERATORS, Filter, FilterCutoff, FilterEnvelopeDepth,
    FilterMode, FilterResonance, FluteBreath, FluteBrightness, FlutePuff, FluteVoice, FmAlgorithm,
    FmDetune, FmFeedback, FmMultiple, FmOperator, FmRate, FmReleaseRate, FmSustainLevel,
    FmTotalLevel, FmVoice, Humanize, HumanizePitch, HumanizeTiming, HumanizeVolume, Instrument,
    ModalBody, ModalBrightness, ModalDecay, ModalModel, ModalStrike, ModalVoice, NoiseMode,
    PitchEnvelope, PitchSweep, Unison, UnisonDetune, UnisonVoices, Vibrato, VibratoDepth,
    VibratoLoudness, VibratoRate, Voice, VoiceKind, WAVETABLE_LEN, WaveLevel, Wavetable,
};
pub use levels::{Level, Pan, Volume};
pub use note::{Note, Velocity};
pub use pattern::Pattern;
pub use pedal::PedalSpan;
pub use pitch::{Pitch, PitchClass};
pub use position::SongPosition;
pub use reverb::{Reverb, ReverbDamping, ReverbSend, RoomSize};
pub use scale::{Scale, ScaleKind};
pub use song::{PlacedNote, Song, SongMeta};
pub use tempo::{StepTempo, TempoChange, TempoMap, TempoPoint};
pub use timing::{BeatsPerBar, Bpm, StepsPerBeat, Swing, TimeSettings};
