//! Measures how loud the mix and every track are in each part of the song.

use std::ops::Range;

use soundbit_core::TrackId;
use soundbit_engine::{CHANNELS, RenderOptions, Schedule, render, render_stem};

use crate::loudness::{loudness, weight};
use crate::{AppError, Session};

/// Length of a section in bars when none are given.
pub const DEFAULT_SECTION_BARS: u16 = 8;

/// A track sounds while its peaks exceed this level: -60 dBFS.
const AUDIBLE: f32 = 0.001;

/// Windows per second in which peaks are looked for.
const WINDOWS_PER_SECOND: usize = 20;

/// How loud something is during a section.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Loudness {
    /// Integrated loudness in LUFS after ITU-R BS.1770. `None` for silence.
    pub lufs: Option<f64>,
    /// Largest absolute sample value. `None` for silence.
    pub peak: Option<f32>,
    /// Share of the time in which it sounds, in `[0, 1]`.
    pub sounding: f64,
}

impl Loudness {
    /// The peak in decibels relative to full scale. `None` for silence.
    pub fn peak_dbfs(&self) -> Option<f64> {
        self.peak.map(|peak| 20.0 * f64::from(peak).log10())
    }
}

/// Loudness of the mix or a track.
#[derive(Debug, Clone, PartialEq)]
pub struct Levels {
    /// From the first to the last bar of the song.
    pub song: Loudness,
    /// One for every section.
    pub sections: Vec<Loudness>,
}

/// The result of [`Session::measure`].
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    /// The measured sections in bars. The end is exclusive.
    pub sections: Vec<Range<u16>>,
    /// The finished mix.
    pub mix: Levels,
    /// Every track that is not muted, with its share of the reverb, before the master soft
    /// clipper.
    pub tracks: Vec<(TrackId, Levels)>,
}

impl Session {
    /// Measures the mix and every track that is not muted, without writing a file. An empty
    /// `sections` list means sections of [`DEFAULT_SECTION_BARS`] bars.
    ///
    /// # Errors
    ///
    /// Returns [`AppError::InvalidSection`] for a section that is empty or not in the song.
    pub fn measure(&self, sections: &[Range<u16>]) -> Result<Measurement, AppError> {
        let song = self.song();
        let bars = song.length_bars();
        let sections = if sections.is_empty() {
            split(bars, DEFAULT_SECTION_BARS)
        } else {
            sections.to_vec()
        };
        if let Some(wrong) = sections
            .iter()
            .find(|section| section.is_empty() || section.end > bars)
        {
            return Err(AppError::InvalidSection {
                start: wrong.start,
                end: wrong.end,
                bars,
            });
        }

        let options = RenderOptions::default();
        let map = Schedule::compile(song, options.sample_rate)?.position_map();
        let frames: Vec<_> = std::iter::once(&(0..bars))
            .chain(&sections)
            .map(|section| map.bar_start(section.start)..map.bar_start(section.end))
            .collect();
        let mut mix = render(song, &options)?;
        let mut tracks = Vec::new();
        for (index, (id, track)) in song.tracks().enumerate() {
            if !track.settings().muted {
                let stem = render_stem(song, &options, &mix, index)?;
                tracks.push((id, levels(stem, options.sample_rate, &frames)));
            }
        }
        let samples = std::mem::take(&mut mix.samples);
        Ok(Measurement {
            sections,
            mix: levels(samples, options.sample_rate, &frames),
            tracks,
        })
    }
}

/// Divides a song into sections of `length` bars; the last one may be shorter.
pub fn split(bars: u16, length: u16) -> Vec<Range<u16>> {
    (0..bars)
        .step_by(usize::from(length.max(1)))
        .map(|start| start..bars.min(start.saturating_add(length)))
        .collect()
}

/// Measures ranges of frames. The first is the whole song.
fn levels(mut samples: Vec<f32>, sample_rate: u32, frames: &[Range<u64>]) -> Levels {
    let channels = usize::from(CHANNELS);
    let bounds: Vec<Range<usize>> = frames
        .iter()
        .map(|range| {
            let at = |frame: u64| {
                usize::try_from(frame).map_or(samples.len(), |f| (f * channels).min(samples.len()))
            };
            at(range.start)..at(range.end)
        })
        .collect();
    let window = sample_rate as usize / WINDOWS_PER_SECOND * channels;
    let mut found: Vec<Loudness> = bounds
        .iter()
        .map(|range| {
            let part = &samples[range.clone()];
            let peak = peak(part);
            Loudness {
                lufs: None,
                peak: (peak > 0.0).then_some(peak),
                sounding: sounding(part, window),
            }
        })
        .collect();
    weight(&mut samples, channels, sample_rate);
    for (level, range) in found.iter_mut().zip(bounds) {
        level.lufs = loudness(&samples[range], channels, sample_rate);
    }
    let sections = found.split_off(1);
    Levels {
        song: found[0],
        sections,
    }
}

fn peak(samples: &[f32]) -> f32 {
    samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
}

/// Share of the windows that contain an audible peak.
#[allow(
    clippy::cast_precision_loss,
    reason = "a song has far fewer than 2^52 windows"
)]
fn sounding(samples: &[f32], window: usize) -> f64 {
    let windows = samples.chunks(window.max(1));
    let total = windows.len().max(1) as f64;
    windows.filter(|part| peak(part) > AUDIBLE).count() as f64 / total
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_are_split_into_equal_sections() {
        assert_eq!(split(20, 8), [0..8, 8..16, 16..20]);
        assert_eq!(split(8, 8).len(), 1);
        assert_eq!(split(0, 8), []);
    }

    #[test]
    fn sections_are_measured_on_their_own() {
        // One second of silence, then one with a loud first half.
        let mut samples = vec![0.0; 2 * 96_000];
        for (index, sample) in samples[96_000..144_000].iter_mut().enumerate() {
            *sample = if index / 100 % 2 == 0 { 0.5 } else { -0.5 };
        }
        let found = levels(samples, 48_000, &[0..96_000, 0..48_000, 48_000..96_000]);
        let silence = Loudness {
            lufs: None,
            peak: None,
            sounding: 0.0,
        };
        assert_eq!(found.sections[0], silence);
        assert_eq!(found.sections[1].peak, Some(0.5));
        assert!((found.sections[1].sounding - 0.5).abs() < 1e-9);
        assert!((found.song.sounding - 0.25).abs() < 1e-9);
        assert!(found.sections[1].lufs > Some(-12.0));
    }
}
