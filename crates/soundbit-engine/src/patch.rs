//! Instruments converted into ready-to-play DSP parameters.

use soundbit_core::{
    Envelope, FluteVoice, FmOperator, FmVoice, Instrument, ModalVoice, NoiseMode, Pan, Voice,
    Wavetable,
};
use soundbit_dsp::{
    AdsrParams, FluteParams, FmParams, ModalModel, ModalParams, PitchModParams, WAVETABLE_LEN,
    YmOperator,
};

use crate::shaping::{FilterPatch, UnisonPatch, pitch_params, reverb_send};

/// Above every MIDI pitch.
const NEVER: u8 = 128;

/// Lowest piano key without a damper: F#6. The short strings above die away quickly anyway.
const PIANO_UNDAMPED: u8 = 90;

/// Highest value of a 4-bit wavetable sample.
const WAVE_LEVEL_MAX: f32 = 15.0;

/// How a voice's sound is generated, with parameters for one sample rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SourcePatch {
    Pulse { duty: f64 },
    Triangle,
    Sawtooth,
    Sine,
    Noise { short: bool },
    Wavetable([f32; WAVETABLE_LEN]),
    Fm(FmParams),
    Flute(FluteParams),
    Modal(ModalParams),
}

/// Left and right gain factors.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct StereoGain {
    pub(crate) left: f32,
    pub(crate) right: f32,
}

impl StereoGain {
    /// Balance panning: the centre plays at full level on both sides, and panning attenuates
    /// only the opposite side.
    fn from_pan(pan: Pan) -> Self {
        let position = f32::from(pan.get()) / 100.0;
        Self {
            left: (1.0 - position).min(1.0),
            right: (1.0 + position).min(1.0),
        }
    }

    pub(crate) fn scaled(self, gain: f32) -> Self {
        Self {
            left: self.left * gain,
            right: self.right * gain,
        }
    }
}

/// An instrument compiled for one sample rate.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Patch {
    pub(crate) source: SourcePatch,
    pub(crate) envelope: AdsrParams,
    /// Per-channel gain from the instrument's volume and pan.
    pub(crate) gain: StereoGain,
    pub(crate) pitch: PitchModParams,
    pub(crate) unison: UnisonPatch,
    pub(crate) filter: Option<FilterPatch>,
    /// Mono gain into the reverb, including the instrument's volume.
    pub(crate) reverb_send: f32,
    /// Lowest pitch whose notes ring until they have died away by themselves.
    rings_from: u8,
}

impl Patch {
    pub(crate) fn compile(instrument: &Instrument, sample_rate: u32) -> Self {
        let volume = f32::from(instrument.volume.get()) / 100.0;
        Self {
            source: source_patch(&instrument.voice, sample_rate),
            envelope: envelope(instrument.envelope, &instrument.voice, sample_rate),
            gain: StereoGain::from_pan(instrument.pan).scaled(volume),
            pitch: pitch_params(instrument.pitch_envelope, instrument.vibrato, sample_rate),
            unison: UnisonPatch::compile(instrument.unison, &instrument.voice),
            filter: FilterPatch::compile(instrument.filter),
            reverb_send: reverb_send(instrument),
            rings_from: rings_from(instrument),
        }
    }

    // RT-SAFE
    /// Whether a note at `pitch` ignores its written end.
    pub(crate) fn rings_at(&self, pitch: u8) -> bool {
        pitch >= self.rings_from
    }

    /// Whether any note can ignore its written end.
    pub(crate) fn rings(&self) -> bool {
        self.rings_from < NEVER
    }
}

/// With `let_ring` every note rings, and on a piano always the highest ones.
fn rings_from(instrument: &Instrument) -> u8 {
    let is_piano = matches!(
        instrument.voice,
        Voice::Modal(ModalVoice {
            model: soundbit_core::ModalModel::Piano,
            ..
        })
    );
    if instrument.let_ring && dies_away(instrument) {
        0
    } else if is_piano {
        PIANO_UNDAMPED
    } else {
        NEVER
    }
}

/// Modal voices bring their own attack and decay. Of the envelope they use only the release,
/// which is how quickly a note is damped when it ends.
fn envelope(envelope: Envelope, voice: &Voice, sample_rate: u32) -> AdsrParams {
    let release = envelope.release.get();
    if matches!(voice, Voice::Modal(_)) {
        return AdsrParams::from_millis(0, 0, 1.0, release, sample_rate);
    }
    AdsrParams::from_millis(
        envelope.attack.get(),
        envelope.decay.get(),
        f32::from(envelope.sustain.get()) / 100.0,
        release,
        sample_rate,
    )
}

/// Whether a held note ends by itself. Others would sound forever if nothing released them.
fn dies_away(instrument: &Instrument) -> bool {
    match instrument.voice {
        Voice::Modal(_) => true,
        // FM operators have their own envelopes, which may never reach silence.
        Voice::Fm(_) => false,
        _ => instrument.envelope.sustain.get() == 0,
    }
}

fn source_patch(voice: &Voice, sample_rate: u32) -> SourcePatch {
    match voice {
        Voice::Pulse { duty } => SourcePatch::Pulse {
            duty: f64::from(duty.fraction()),
        },
        Voice::Triangle => SourcePatch::Triangle,
        Voice::Sawtooth => SourcePatch::Sawtooth,
        Voice::Sine => SourcePatch::Sine,
        Voice::Noise { mode } => SourcePatch::Noise {
            short: *mode == NoiseMode::Short,
        },
        Voice::Wavetable(table) => SourcePatch::Wavetable(normalized(table)),
        Voice::Fm(fm) => SourcePatch::Fm(fm_params(fm, sample_rate)),
        Voice::Flute(flute) => SourcePatch::Flute(flute_params(*flute)),
        Voice::Modal(modal) => SourcePatch::Modal(modal_params(*modal)),
    }
}

/// Maps 4-bit samples to `[-1, 1]` and removes the table's DC offset, so notes start and stop
/// without clicks.
fn normalized(table: &Wavetable) -> [f32; WAVETABLE_LEN] {
    let scaled = table
        .samples
        .map(|level| f32::from(level.get()) / WAVE_LEVEL_MAX * 2.0 - 1.0);
    let mean = scaled.iter().sum::<f32>() / WAVETABLE_LEN as f32;
    scaled.map(|sample| (sample - mean).clamp(-1.0, 1.0))
}

fn fm_params(voice: &FmVoice, sample_rate: u32) -> FmParams {
    FmParams::from_ym(
        voice.algorithm.get(),
        voice.feedback.get(),
        &voice.operators.map(ym_operator),
        f64::from(sample_rate),
    )
}

fn flute_params(voice: FluteVoice) -> FluteParams {
    FluteParams {
        brightness: f64::from(voice.brightness.get()) / 100.0,
        breath: f64::from(voice.breath.get()) / 100.0,
        puff: f64::from(voice.puff.get()) / 100.0,
    }
}

fn modal_params(voice: ModalVoice) -> ModalParams {
    let share = |percent: u8| f64::from(percent) / 100.0;
    ModalParams {
        model: match voice.model {
            soundbit_core::ModalModel::Kalimba => ModalModel::Kalimba,
            soundbit_core::ModalModel::Guitar => ModalModel::Guitar,
            soundbit_core::ModalModel::Piano => ModalModel::Piano,
        },
        brightness: share(voice.brightness.get()),
        decay: share(voice.decay.get()),
        strike: share(voice.strike.get()),
        body: share(voice.body.get()),
    }
}

fn ym_operator(op: FmOperator) -> YmOperator {
    YmOperator {
        multiple: op.multiple.get(),
        detune: op.detune.get(),
        total_level: op.total_level.get(),
        attack_rate: op.attack_rate.get(),
        decay_rate: op.decay_rate.get(),
        sustain_rate: op.sustain_rate.get(),
        sustain_level: op.sustain_level.get(),
        release_rate: op.release_rate.get(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pan_attenuates_the_opposite_side() {
        let centre = StereoGain::from_pan(Pan::default());
        assert_eq!((centre.left, centre.right), (1.0, 1.0));
        let left = StereoGain::from_pan(Pan::MIN);
        assert_eq!((left.left, left.right), (1.0, 0.0));
    }

    #[test]
    fn wavetables_are_centred() {
        let table = normalized(&Wavetable::triangle());
        let mean: f32 = table.iter().sum::<f32>() / WAVETABLE_LEN as f32;
        assert!(mean.abs() < 1e-6);
        assert!(table.iter().all(|sample| (-1.0..=1.0).contains(sample)));
    }
}
