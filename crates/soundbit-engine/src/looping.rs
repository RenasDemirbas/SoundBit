//! Offline rendering of seamless loops.
//!
//! A loop only repeats without a seam if its beginning already contains what still rings from
//! its end: releases, reverb and delays of the previous round. The loop is therefore played
//! over and over, exactly as live playback does, until two rounds in a row sound the same.

use crate::engine::{CHANNELS, Engine};
use crate::render::process_into;

/// Two rounds count as identical when no sample differs by more than half a 16-bit step.
const SETTLED: f32 = 1.0 / 65_536.0;

/// Sound that is still building up after this long (an endless FM release, for example) will
/// not settle. Bounds the work for very short loops.
const MAX_SETTLE_SECONDS: u64 = 60;

/// Rounds always allowed, so that even long loops can be played once, settle and be verified.
const MIN_ROUNDS: u64 = 3;

/// Length of the cross-fade that hides the seam of a loop that did not settle: 1/100 s.
const BLEND_FRACTION: u64 = 100;

/// The part of a rendering to repeat, in frames: from `start` up to, but not including, `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoopPoints {
    /// First frame of the loop.
    pub start: u64,
    /// Frame right after the last one of the loop.
    pub end: u64,
}

/// Renders the loop region (or the whole song) until it settles and returns the samples with
/// the loop in them. Without `intro` the loop is all there is.
///
/// With `intro`, everything from the start of the song is kept, including rounds that had not
/// settled yet: the first round follows the intro, not its own end, so repeating that one
/// would click. An empty song has no loop.
pub(crate) fn render_loop(engine: &mut Engine, intro: bool) -> (Vec<f32>, Option<LoopPoints>) {
    let mut samples = Vec::new();
    let Some((start, end)) = engine.schedule().repeated_region() else {
        return (samples, None);
    };
    let length = end - start;
    let rate = u64::from(engine.schedule().sample_rate());
    let max_rounds = (MAX_SETTLE_SECONDS * rate).div_ceil(length).max(MIN_ROUNDS);

    engine.set_looping(true);
    if intro {
        process_into(engine, start, &mut samples);
    } else {
        engine.seek(start);
    }

    let mut previous = Vec::new();
    let mut round = play_round(engine, length);
    let mut settled = false;
    for _ in 1..max_rounds {
        let next = play_round(engine, length);
        settled = is_settled(&round, &next);
        if settled {
            break;
        }
        if intro {
            samples.extend_from_slice(&round);
        }
        previous = std::mem::replace(&mut round, next);
    }
    if !settled {
        blend_end(&mut round, &previous, rate / BLEND_FRACTION);
    }

    let loop_start = (samples.len() / usize::from(CHANNELS)) as u64;
    samples.append(&mut round);
    let points = LoopPoints {
        start: loop_start,
        end: loop_start + length,
    };
    (samples, Some(points))
}

fn play_round(engine: &mut Engine, frames: u64) -> Vec<f32> {
    let mut round = Vec::new();
    process_into(engine, frames, &mut round);
    round
}

fn is_settled(a: &[f32], b: &[f32]) -> bool {
    a.iter().zip(b).all(|(a, b)| (a - b).abs() <= SETTLED)
}

/// Fades the last `frames` of `round` into those of the round before it. That one led
/// into the start of `round`, so the loop closes without a jump; both play the same notes, so
/// the fade itself is not audible.
fn blend_end(round: &mut [f32], previous: &[f32], frames: u64) {
    let channels = usize::from(CHANNELS);
    let total = round.len() / channels;
    let frames = usize::try_from(frames).unwrap_or(total).min(total);
    let first = (total - frames) * channels;
    let faded = round[first..].chunks_exact_mut(channels);
    for (index, (frame, before)) in faded
        .zip(previous[first..].chunks_exact(channels))
        .enumerate()
    {
        let weight = (index + 1) as f32 / frames as f32;
        for (sample, before) in frame.iter_mut().zip(before) {
            *sample += (before - *sample) * weight;
        }
    }
}
