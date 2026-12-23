//! WAV export.

use std::io::Write;
use std::ops::Range;

use crate::FormatError;

const PCM_FORMAT: u16 = 1;
const FLOAT_FORMAT: u16 = 3;
/// Size of a `smpl` chunk describing one loop, including its 8-byte chunk header.
const LOOP_CHUNK_LEN: u32 = 8 + 36 + 24;
/// MIDI note the recording is said to have; players that transpose samples start from it.
const UNITY_NOTE: u32 = 60;
const NANOSECONDS: u32 = 1_000_000_000;

/// How samples are stored in a WAV file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleFormat {
    /// 16-bit integers. Values outside `[-1, 1]` are clipped.
    Pcm16,
    /// 32-bit floating point, without any loss or clipping.
    Float32,
}

/// Properties of a WAV file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WavOptions {
    /// Number of interleaved channels.
    pub channels: u16,
    /// Sample rate in hertz.
    pub sample_rate: u32,
    /// How samples are stored.
    pub format: SampleFormat,
    /// Stored as a forward loop in a `smpl` chunk, which game engines and samplers read to
    /// repeat that part. It follows the audio, where players that ignore it do not trip over it.
    pub loop_frames: Option<Range<u32>>,
}

/// Writes interleaved samples as a WAV file.
///
/// # Errors
///
/// Returns [`FormatError::AudioTooLong`] if the data exceeds the 4 GiB WAV limit and
/// [`FormatError::Io`] if writing fails.
pub fn write_wav<W: Write>(
    mut writer: W,
    samples: &[f32],
    options: &WavOptions,
) -> Result<(), FormatError> {
    let sample_bytes: u16 = match options.format {
        SampleFormat::Pcm16 => 2,
        SampleFormat::Float32 => 4,
    };
    let format = format_chunks(options, sample_bytes, samples.len());
    let loop_len = options.loop_frames.as_ref().map_or(0, |_| LOOP_CHUNK_LEN);
    // Everything after the RIFF chunk's own header, except the samples.
    let overhead = 4 + format.len() + 8 + loop_len as usize;
    let data_len = samples
        .len()
        .checked_mul(usize::from(sample_bytes))
        .filter(|len| {
            len.checked_add(overhead)
                .is_some_and(|len| u32::try_from(len).is_ok())
        })
        .ok_or(FormatError::AudioTooLong)?;
    let size = |len: usize| u32::try_from(len).map_err(|_| FormatError::AudioTooLong);

    let mut bytes = Vec::with_capacity(8 + overhead + data_len);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&size(overhead + data_len)?.to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(&format);
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&size(data_len)?.to_le_bytes());
    for sample in samples {
        match options.format {
            SampleFormat::Pcm16 => bytes.extend_from_slice(&to_pcm16(*sample).to_le_bytes()),
            SampleFormat::Float32 => bytes.extend_from_slice(&sample.to_le_bytes()),
        }
    }
    if let Some(frames) = &options.loop_frames {
        push_loop_chunk(&mut bytes, frames, options.sample_rate);
    }
    writer.write_all(&bytes)?;
    writer.flush()?;
    Ok(())
}

/// The `fmt ` chunk, and for formats other than PCM the `fact` chunk they require.
fn format_chunks(options: &WavOptions, sample_bytes: u16, samples: usize) -> Vec<u8> {
    let float = options.format == SampleFormat::Float32;
    let block_align = options.channels * sample_bytes;
    let mut bytes = b"fmt ".to_vec();
    bytes.extend_from_slice(&if float { 18_u32 } else { 16 }.to_le_bytes());
    bytes.extend_from_slice(&if float { FLOAT_FORMAT } else { PCM_FORMAT }.to_le_bytes());
    bytes.extend_from_slice(&options.channels.to_le_bytes());
    bytes.extend_from_slice(&options.sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(options.sample_rate * u32::from(block_align)).to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&(8 * sample_bytes).to_le_bytes());
    if float {
        let frames = samples / usize::from(options.channels.max(1));
        bytes.extend_from_slice(&0_u16.to_le_bytes()); // no extra format fields
        bytes.extend_from_slice(b"fact");
        bytes.extend_from_slice(&4_u32.to_le_bytes());
        bytes.extend_from_slice(&u32::try_from(frames).unwrap_or(u32::MAX).to_le_bytes());
    }
    bytes
}

/// Appends a `smpl` chunk with one endless forward loop. Its end is inclusive: the RIFF
/// specification (Multimedia Data Standards Update, 1994) says the sample at that offset is
/// still played.
fn push_loop_chunk(bytes: &mut Vec<u8>, frames: &Range<u32>, sample_rate: u32) {
    let sampler = [
        0, // manufacturer
        0, // product
        NANOSECONDS / sample_rate.max(1),
        UNITY_NOTE,
        0, // pitch fraction
        0, // SMPTE format
        0, // SMPTE offset
        1, // number of loops
        0, // extra sampler data
    ];
    let region = [
        0, // identifier
        0, // forward
        frames.start,
        frames.end.saturating_sub(1),
        0, // fraction
        0, // repeat for ever
    ];
    bytes.extend_from_slice(b"smpl");
    bytes.extend_from_slice(&(LOOP_CHUNK_LEN - 8).to_le_bytes());
    for field in sampler.into_iter().chain(region) {
        bytes.extend_from_slice(&field.to_le_bytes());
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is clamped to the i16 range first"
)]
fn to_pcm16(sample: f32) -> i16 {
    (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wav(samples: &[f32], format: SampleFormat, loop_frames: Option<Range<u32>>) -> Vec<u8> {
        let options = WavOptions {
            channels: 2,
            sample_rate: 48_000,
            format,
            loop_frames,
        };
        let mut bytes = Vec::new();
        write_wav(&mut bytes, samples, &options).expect("writes to memory");
        bytes
    }

    fn u32_at(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("4 bytes"))
    }

    #[test]
    fn writes_a_valid_header() {
        let bytes = wav(&[0.0, 0.5, -0.5, 1.0], SampleFormat::Pcm16, None);
        assert_eq!(bytes.len(), 44 + 8);
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(u32_at(&bytes, 4), 36 + 8);
        assert_eq!(&bytes[8..16], b"WAVEfmt ");
        assert_eq!(u32_at(&bytes, 24), 48_000);
        assert_eq!(u32_at(&bytes, 28), 48_000 * 4);
        assert_eq!(&bytes[36..40], b"data");
        assert_eq!(u32_at(&bytes, 40), 8);
    }

    #[test]
    fn loops_are_stored_with_an_inclusive_end() {
        let bytes = wav(&[0.1; 200], SampleFormat::Pcm16, Some(20..100));
        let chunk = 44 + 400;
        assert_eq!(bytes.len(), chunk + 68);
        assert_eq!(
            u32_at(&bytes, 4),
            u32::try_from(bytes.len()).expect("fits") - 8
        );
        assert_eq!(u32_at(&bytes, 40), 400, "the audio itself is unchanged");
        assert_eq!(&bytes[chunk..chunk + 4], b"smpl");
        assert_eq!(u32_at(&bytes, chunk + 4), 60);
        assert_eq!(u32_at(&bytes, chunk + 16), 20_833, "sample period in ns");
        assert_eq!(u32_at(&bytes, chunk + 36), 1, "one loop");
        assert_eq!(u32_at(&bytes, chunk + 48), 0, "forward");
        assert_eq!(u32_at(&bytes, chunk + 52), 20);
        assert_eq!(u32_at(&bytes, chunk + 56), 99, "last frame that is played");
        assert_eq!(u32_at(&bytes, chunk + 64), 0, "endless");
    }

    #[test]
    fn floats_are_stored_exactly() {
        let samples = [0.1, -1.75, 3.5e-7, 0.0];
        let bytes = wav(&samples, SampleFormat::Float32, None);
        assert_eq!(
            u32_at(&bytes, 4),
            u32::try_from(bytes.len()).expect("fits") - 8
        );
        assert_eq!(u32_at(&bytes, 16), 18);
        assert_eq!(&bytes[20..22], &3_u16.to_le_bytes());
        assert_eq!(&bytes[34..36], &32_u16.to_le_bytes());
        assert_eq!(&bytes[38..42], b"fact");
        assert_eq!(u32_at(&bytes, 46), 2, "frames");
        assert_eq!(&bytes[50..54], b"data");
        assert_eq!(u32_at(&bytes, 54), 16);
        for (index, sample) in samples.iter().enumerate() {
            assert_eq!(u32_at(&bytes, 58 + 4 * index), sample.to_bits());
        }
    }

    #[test]
    fn quantizes_and_clips_samples() {
        assert_eq!(to_pcm16(0.0), 0);
        assert_eq!(to_pcm16(1.0), i16::MAX);
        assert_eq!(to_pcm16(-1.0), -i16::MAX);
        assert_eq!(to_pcm16(2.0), i16::MAX);
        assert_eq!(to_pcm16(0.5), 16_384);
    }
}
