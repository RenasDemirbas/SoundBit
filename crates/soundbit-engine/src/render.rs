//! Offline rendering of a whole song.

use soundbit_core::Song;

use crate::engine::{CHANNELS, Engine};
use crate::error::EngineError;
use crate::meter::TrackPower;
use crate::schedule::Schedule;

/// Frames rendered per engine call; matches a typical real-time buffer size.
const BLOCK_FRAMES: usize = 512;

/// Longest tail of a song with ringing notes. Low strings need far longer to die away than a
/// release; what is left after this time is faded out.
const RINGING_TAIL_SECONDS: u32 = 20;

/// Length of that fade.
const FADE_SECONDS: u32 = 2;

/// Settings for [`render`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    /// Output sample rate in hertz.
    pub sample_rate: u32,
    /// Longest time notes may keep releasing after the arrangement ends. Songs with ringing
    /// notes (`let_ring`) get at least 20 seconds and end with a fade if they need more.
    pub max_tail_seconds: u32,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            max_tail_seconds: 5,
        }
    }
}

/// Rendered audio: interleaved stereo samples in `[-1, 1]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Rendered {
    /// Sample rate in hertz.
    pub sample_rate: u32,
    /// Interleaved samples, [`CHANNELS`] per frame.
    pub samples: Vec<f32>,
    /// Level of each track's contribution, in track order.
    pub tracks: Vec<TrackPower>,
}

impl Rendered {
    /// Number of stereo frames.
    pub fn frames(&self) -> usize {
        self.samples.len() / usize::from(CHANNELS)
    }

    /// Duration in seconds.
    pub fn duration_seconds(&self) -> f64 {
        self.frames() as f64 / f64::from(self.sample_rate)
    }

    /// Mean of the squared samples; its square root is the RMS level.
    pub fn mean_square(&self) -> f64 {
        let sum: f64 = self
            .samples
            .iter()
            .map(|&sample| f64::from(sample) * f64::from(sample))
            .sum();
        sum / self.samples.len().max(1) as f64
    }

    /// Largest absolute sample value.
    pub fn peak(&self) -> f32 {
        self.samples
            .iter()
            .fold(0.0, |peak, sample| peak.max(sample.abs()))
    }
}

/// Renders `song` from start to finish, including release and reverb tails.
///
/// The output is bit-exact for the same song and options on every platform.
///
/// # Errors
///
/// Returns [`EngineError::InvalidSampleRate`] for unsupported sample rates.
pub fn render(song: &Song, options: &RenderOptions) -> Result<Rendered, EngineError> {
    let schedule = Schedule::compile(song, options.sample_rate)?;
    let rings = schedule.rings();
    let tail_seconds = if rings {
        options.max_tail_seconds.max(RINGING_TAIL_SECONDS)
    } else {
        options.max_tail_seconds
    };
    let limit = schedule.last_release() + u64::from(tail_seconds) * u64::from(options.sample_rate);
    let mut engine = Engine::new(schedule);
    engine.enable_metering();

    let mut samples = Vec::new();
    let mut block = [0.0; BLOCK_FRAMES * CHANNELS as usize];
    while !engine.is_finished() && engine.position() < limit {
        let remaining = usize::try_from(limit - engine.position()).unwrap_or(usize::MAX);
        let frames = remaining.min(BLOCK_FRAMES);
        let out = &mut block[..frames * usize::from(CHANNELS)];
        engine.process(out);
        samples.extend_from_slice(out);
    }
    if rings && !engine.is_finished() {
        fade_out(&mut samples, options.sample_rate);
    }
    Ok(Rendered {
        sample_rate: options.sample_rate,
        samples,
        tracks: engine.track_power(),
    })
}

/// Fades the last seconds of interleaved `samples` to silence.
fn fade_out(samples: &mut [f32], sample_rate: u32) {
    let length = (FADE_SECONDS * sample_rate) as usize * usize::from(CHANNELS);
    let start = samples.len().saturating_sub(length);
    let tail = &mut samples[start..];
    let frames = tail.len() / usize::from(CHANNELS);
    for (index, frame) in tail.chunks_exact_mut(usize::from(CHANNELS)).enumerate() {
        let gain = (frames - 1 - index) as f32 / frames as f32;
        for sample in frame {
            *sample *= gain * gain;
        }
    }
}
