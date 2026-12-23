//! Offline rendering of a whole song.

use soundbit_core::Song;

use crate::engine::{CHANNELS, Engine};
use crate::error::EngineError;
use crate::looping::{LoopPoints, LoopTake, render_loop, repeat_take};
use crate::meter::TrackPower;
use crate::schedule::Schedule;

/// Frames rendered per engine call; matches a typical real-time buffer size.
const BLOCK_FRAMES: usize = 512;

/// Which part of the song [`render`] produces.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum RenderMode {
    /// The song once, followed by its release and reverb tails.
    #[default]
    Song,
    /// Only the loop region (or the whole song without one), exactly as long as the loop. What
    /// rings on after its end is heard at its beginning, so it repeats without a seam.
    Loop,
    /// Everything from the start of the song, ending with a seamless loop.
    IntroAndLoop,
}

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
    /// Longest time notes may keep releasing after the last one has ended. Songs with ringing
    /// notes (`let_ring`) get at least 20 seconds and end with a fade if they need more. Loops
    /// have no tail.
    pub max_tail_seconds: u32,
    /// What to render.
    pub mode: RenderMode,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            sample_rate: 48_000,
            max_tail_seconds: 5,
            mode: RenderMode::Song,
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
    /// The part to repeat, when a loop was rendered.
    pub loop_points: Option<LoopPoints>,
    /// How the loop was found, for [`render_stem`].
    take: Option<LoopTake>,
    /// Whether the end was faded out because notes still rang.
    faded: bool,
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

/// Renders `song`: once from start to finish including release and reverb tails, or as a
/// seamless loop (see [`RenderMode`]).
///
/// The output is bit-exact for the same song and options on every platform.
///
/// # Errors
///
/// Returns [`EngineError::InvalidSampleRate`] for unsupported sample rates.
pub fn render(song: &Song, options: &RenderOptions) -> Result<Rendered, EngineError> {
    let schedule = Schedule::compile(song, options.sample_rate)?;
    let mut engine = Engine::new(schedule);
    engine.enable_metering();
    let mut faded = false;
    let (mut samples, looped) = match options.mode {
        RenderMode::Song => {
            let samples = render_once(&mut engine, options);
            faded = engine.schedule().rings() && !engine.is_finished();
            (samples, None)
        }
        RenderMode::Loop => render_loop(&mut engine, false),
        RenderMode::IntroAndLoop => render_loop(&mut engine, true),
    };
    if faded {
        fade_out(&mut samples, options.sample_rate);
    }
    Ok(Rendered {
        sample_rate: options.sample_rate,
        samples,
        tracks: engine.track_power(),
        loop_points: looped.map(|(points, _)| points),
        take: looped.map(|(_, take)| take),
        faded,
    })
}

/// Renders one track alone, exactly as long as `mix`, which [`render`] made from the same song
/// and options. It has its own share of the reverb and does not pass the master soft clipper,
/// so all stems added together are the mix as it was before that. Values can exceed `[-1, 1]`.
///
/// `track` counts from 0 in arrangement order.
///
/// # Errors
///
/// Returns [`EngineError::InvalidSampleRate`] for unsupported sample rates.
pub fn render_stem(
    song: &Song,
    options: &RenderOptions,
    mix: &Rendered,
    track: usize,
) -> Result<Vec<f32>, EngineError> {
    let mut schedule = Schedule::compile(song, options.sample_rate)?;
    schedule.keep_only(track);
    let mut engine = Engine::new(schedule);
    engine.bypass_clipper();
    if let Some(take) = mix.take {
        let intro = options.mode == RenderMode::IntroAndLoop;
        return Ok(repeat_take(&mut engine, intro, take));
    }
    let mut samples = Vec::with_capacity(mix.samples.len());
    process_into(&mut engine, mix.frames() as u64, &mut samples);
    if mix.faded {
        fade_out(&mut samples, options.sample_rate);
    }
    Ok(samples)
}

fn render_once(engine: &mut Engine, options: &RenderOptions) -> Vec<f32> {
    let rings = engine.schedule().rings();
    let tail_seconds = if rings {
        options.max_tail_seconds.max(RINGING_TAIL_SECONDS)
    } else {
        options.max_tail_seconds
    };
    let limit =
        engine.schedule().last_release() + u64::from(tail_seconds) * u64::from(options.sample_rate);
    let mut samples = Vec::new();
    while !engine.is_finished() && engine.position() < limit {
        let frames = (limit - engine.position()).min(BLOCK_FRAMES as u64);
        process_into(engine, frames, &mut samples);
    }
    samples
}

/// Appends the next `frames` frames of `engine` to `samples`.
pub(crate) fn process_into(engine: &mut Engine, frames: u64, samples: &mut Vec<f32>) {
    let mut block = [0.0; BLOCK_FRAMES * CHANNELS as usize];
    let mut left = frames;
    while left > 0 {
        let count = usize::try_from(left).map_or(BLOCK_FRAMES, |left| left.min(BLOCK_FRAMES));
        let out = &mut block[..count * usize::from(CHANNELS)];
        engine.process(out);
        samples.extend_from_slice(out);
        left -= count as u64;
    }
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
