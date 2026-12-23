//! Repeatable deviations of single notes in pitch, volume and timing.

use soundbit_core::Humanize;

use crate::schedule::NoteEvent;

/// Changes every deviation at once. Fixed, so songs always sound the same.
const SEED: u64 = 0x5EED_0F50_4C1D_B175;

/// Where a note stands in the song. Equal places give equal deviations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NotePlace {
    /// Step in the song at which the note is written.
    pub(crate) step: u64,
    /// Id of the track.
    pub(crate) track: u32,
    /// MIDI pitch.
    pub(crate) pitch: u8,
}

/// The stretch of the song that a note must not leave, in samples: `[start, end)`. Its ends are
/// the ends of the song and of its loop region.
pub(crate) type Section = (u64, u64);

/// Finds the section that contains `position`.
pub(crate) fn section(position: u64, loop_region: Option<(u64, u64)>, end: u64) -> Section {
    match loop_region {
        Some((start, _)) if position < start => (0, start),
        Some((start, stop)) if position < stop => (start, stop),
        Some((_, stop)) => (stop, end.max(stop)),
        None => (0, end),
    }
}

/// Moves `event` away from what is written, by up to the amounts in `humanize`.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a velocity fits an f32, and the delay is neither negative nor long"
)]
pub(crate) fn apply(
    event: &mut NoteEvent,
    humanize: Humanize,
    place: NotePlace,
    section: Section,
    sample_rate: u32,
) {
    if humanize.is_off() {
        return;
    }
    let mut numbers = Numbers::new(place);
    let (pitch, volume, timing) = (numbers.balanced(), numbers.balanced(), numbers.balanced());

    event.detune = f64::from(humanize.pitch.get()) / 100.0 * pitch;
    let change = f64::from(humanize.volume.get()) / 100.0 * volume;
    event.velocity = (f64::from(event.velocity) * (1.0 + change)).clamp(1.0 / 127.0, 1.0) as f32;

    // From 0 to the full delay, mostly near the middle.
    let longest = u64::from(humanize.timing.get()) * u64::from(sample_rate) / 1_000;
    let delay = (longest as f64 * 0.5 * (1.0 + timing)) as u64;
    let length = event.off - event.on;
    let key_length = event.key_off - event.on;
    let latest = section.1.saturating_sub(1).max(event.on);
    let written_off = event.off;
    event.on = (event.on + delay).min(latest);
    event.off = event.on + length;
    if written_off <= section.1 {
        event.off = event.off.min(section.1).max(event.on);
    }
    event.key_off = (event.on + key_length).min(event.off);
}

/// A short sequence of numbers that belongs to one note: Steele, Lea and Flood's `SplitMix64`.
struct Numbers {
    state: u64,
}

impl Numbers {
    fn new(place: NotePlace) -> Self {
        let mut numbers = Self {
            state: SEED ^ place.step,
        };
        // Mixing after each part keeps places apart that differ in one part only.
        numbers.state = numbers.next() ^ u64::from(place.track);
        numbers.state = numbers.next() ^ u64::from(place.pitch);
        numbers
    }

    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mixed = (self.state ^ (self.state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// Evenly distributed in `[0, 1)`.
    fn even(&mut self) -> f64 {
        (self.next() >> 32) as f64 / 4_294_967_296.0
    }

    /// Between -1 and 1, small values more often than large ones, like a player's deviations.
    fn balanced(&mut self) -> f64 {
        self.even() - self.even()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(step: u64, track: u32, pitch: u8) -> NotePlace {
        NotePlace { step, track, pitch }
    }

    #[test]
    fn deviations_are_balanced_and_differ_between_places() {
        let first = |place| Numbers::new(place).balanced();
        let values: Vec<f64> = (0..10_000).map(|step| first(place(step, 1, 60))).collect();
        let mean = values.iter().sum::<f64>() / 10_000.0;
        assert!(mean.abs() < 0.02, "{mean}");
        assert!(values.iter().all(|value| value.abs() < 1.0));
        assert!(values.iter().any(|value| *value > 0.8) && values.iter().any(|v| *v < -0.8));

        let reference = place(16, 1, 60);
        assert_eq!(first(reference).to_bits(), first(reference).to_bits());
        for other in [place(17, 1, 60), place(16, 2, 60), place(16, 1, 61)] {
            assert_ne!(first(reference).to_bits(), first(other).to_bits());
        }
    }

    #[test]
    fn sections_end_at_the_loop_and_the_song() {
        let region = Some((100, 200));
        assert_eq!(section(99, region, 300), (0, 100));
        assert_eq!(section(100, region, 300), (100, 200));
        assert_eq!(section(200, region, 300), (200, 300));
        assert_eq!(section(150, None, 300), (0, 300));
    }
}
