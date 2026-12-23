//! 16-bit PCM WAV export.

use std::io::Write;
use std::ops::Range;

use crate::FormatError;

const BITS_PER_SAMPLE: u16 = 16;
const BYTES_PER_SAMPLE: u16 = BITS_PER_SAMPLE / 8;
const PCM_FORMAT: u16 = 1;
/// Size of the RIFF header fields that precede the sample data.
const HEADER_LEN: u32 = 36;
/// Size of a `smpl` chunk describing one loop, including its 8-byte chunk header.
const LOOP_CHUNK_LEN: u32 = 8 + 36 + 24;
/// MIDI note the recording is said to have; players that transpose samples start from it.
const UNITY_NOTE: u32 = 60;
const NANOSECONDS: u32 = 1_000_000_000;

/// Writes interleaved samples in `[-1, 1]` as a 16-bit PCM WAV file. Values outside the range
/// are clipped.
///
/// `loop_frames` is stored as a forward loop in a `smpl` chunk, which game engines and samplers
/// read to repeat that part. It follows the audio, where players that ignore it do not trip
/// over it.
///
/// # Errors
///
/// Returns [`FormatError::AudioTooLong`] if the data exceeds the 4 GiB WAV limit and
/// [`FormatError::Io`] if writing fails.
pub fn write_wav<W: Write>(
    mut writer: W,
    samples: &[f32],
    channels: u16,
    sample_rate: u32,
    loop_frames: Option<Range<u32>>,
) -> Result<(), FormatError> {
    let loop_len = loop_frames.as_ref().map_or(0, |_| LOOP_CHUNK_LEN);
    let data_len = samples
        .len()
        .checked_mul(usize::from(BYTES_PER_SAMPLE))
        .and_then(|len| u32::try_from(len).ok())
        .filter(|len| len.checked_add(HEADER_LEN + loop_len).is_some())
        .ok_or(FormatError::AudioTooLong)?;
    let block_align = channels * BYTES_PER_SAMPLE;
    let byte_rate = sample_rate * u32::from(block_align);

    let mut bytes = Vec::with_capacity(44 + 68 + samples.len() * usize::from(BYTES_PER_SAMPLE));
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(HEADER_LEN + data_len + loop_len).to_le_bytes());
    bytes.extend_from_slice(b"WAVEfmt ");
    bytes.extend_from_slice(&16_u32.to_le_bytes());
    bytes.extend_from_slice(&PCM_FORMAT.to_le_bytes());
    bytes.extend_from_slice(&channels.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&byte_rate.to_le_bytes());
    bytes.extend_from_slice(&block_align.to_le_bytes());
    bytes.extend_from_slice(&BITS_PER_SAMPLE.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        bytes.extend_from_slice(&to_pcm16(*sample).to_le_bytes());
    }
    if let Some(frames) = loop_frames {
        push_loop_chunk(&mut bytes, &frames, sample_rate);
    }
    writer.write_all(&bytes)?;
    writer.flush()?;
    Ok(())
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

    fn wav(samples: &[f32]) -> Vec<u8> {
        let mut bytes = Vec::new();
        write_wav(&mut bytes, samples, 2, 48_000, None).expect("writes to memory");
        bytes
    }

    fn u32_at(bytes: &[u8], offset: usize) -> u32 {
        u32::from_le_bytes(bytes[offset..offset + 4].try_into().expect("4 bytes"))
    }

    #[test]
    fn writes_a_valid_header() {
        let bytes = wav(&[0.0, 0.5, -0.5, 1.0]);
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
        let mut bytes = Vec::new();
        write_wav(&mut bytes, &[0.1; 200], 2, 48_000, Some(20..100)).expect("writes to memory");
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
    fn quantizes_and_clips_samples() {
        assert_eq!(to_pcm16(0.0), 0);
        assert_eq!(to_pcm16(1.0), i16::MAX);
        assert_eq!(to_pcm16(-1.0), -i16::MAX);
        assert_eq!(to_pcm16(2.0), i16::MAX);
        assert_eq!(to_pcm16(0.5), 16_384);
    }
}
