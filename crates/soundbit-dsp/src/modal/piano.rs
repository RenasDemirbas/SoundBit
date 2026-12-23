//! The piano: one to three stiff strings per note, struck by a felt hammer, on a soundboard.
//!
//! Inharmonicity, decay rates and the hammer's position follow published measurements; see
//! `docs/references/piano.md`.

use super::{ModalOsc, ModalParams};
use crate::math::{exp2, sine, sqrt};

/// Highest partial of a string, and the highest frequency worth computing.
const STRING_PARTIALS: usize = 72;
const HIGHEST_HZ: f64 = 16_000.0;

/// Partials up to this number have an audible aftersound.
const AFTERSOUND_PARTIALS: usize = 10;

/// Inharmonicity: the bass part falls and the treble part rises with the frequency to the power
/// of 1.5.
const BASS_STIFFNESS: f64 = 3e-4;
const BASS_HZ: f64 = 27.5;
const TREBLE_STIFFNESS: f64 = 1.9e-4;
const TREBLE_HZ: f64 = 200.0;

/// Where the hammer hits, as a share of the string, and the frequency at which it has moved to
/// half of that.
const HAMMER_POSITION: f64 = 0.115;
const HAMMER_POSITION_HZ: f64 = 9_000.0;

/// Partial number at which the string's own losses have halved the level.
const WARMTH: f64 = 8.0;

/// Below this frequency the soundboard radiates less and less.
const RADIATION_HZ: f64 = 70.0;

/// Notes below these frequencies have one and two strings, the others three.
const TWO_STRINGS_HZ: f64 = 58.0;
const THREE_STRINGS_HZ: f64 = 120.0;

/// How far the strings of a note are out of tune with each other (0.7 cents).
const MISTUNING: f64 = 0.000_4;

/// Share of the aftersound in the start of a note.
const AFTERSOUND: f64 = 0.18;

/// The first, fast stage of the decay relative to the average rate.
const PROMPT_RATE: f64 = 1.5;

/// Knock of the soundboard: frequency in hertz and level.
const SOUNDBOARD: [(f64, f64); 3] = [(92.0, 0.10), (165.0, 0.08), (280.0, 0.05)];

/// A ratio to the power of 1.5.
fn power_1_5(ratio: f64) -> f64 {
    ratio * sqrt(ratio)
}

/// Inharmonicity of the bass and the treble part at `hz`; the string has the sum of both.
fn stiffness(hz: f64) -> (f64, f64) {
    (
        BASS_STIFFNESS * power_1_5(BASS_HZ / hz),
        TREBLE_STIFFNESS * power_1_5(hz / TREBLE_HZ),
    )
}

/// How far a tuner moves the note `hz` away from equal temperament, in cents.
///
/// Octaves are tuned until partials agree: the fourth of the lower with the second of the upper
/// note in the bass, the second with the first in the treble. Both sums over all octaves have a
/// closed form because the inharmonicity follows a power of the frequency. A4 stays at 440 Hz.
pub fn piano_stretch(hz: f64) -> f64 {
    let deviation = |hz| {
        let (bass, treble) = stiffness(hz);
        1_420.0 * treble - 18_680.0 * bass
    };
    deviation(hz) - deviation(440.0)
}

/// Average decay of a partial at `hz` in dB per second.
fn decay_rate(hz: f64) -> f64 {
    let high = hz / 1_000.0;
    1.2 + 6.0 * hz / (hz + 150.0) + 1.1 * high * high
}

pub(super) fn strike(note: &mut ModalOsc, params: &ModalParams, strength: f64) {
    let time = params.time_scale();
    let hardness = params.hardness(strength);
    for (centre, level) in SOUNDBOARD {
        note.add(centre, level * params.body * (0.3 + 0.7 * strength), 0.22);
    }
    note.add_noise(
        350.0 + 2_600.0 * hardness,
        0.14 * params.strike * (0.4 + 0.6 * strength),
        0.07,
    );

    let (bass, treble) = stiffness(note.hz);
    let stiffness = bass + treble;
    // The tuner listens to the first partial, which the stiffness raises as well.
    let hz = note.hz * exp2(piano_stretch(note.hz) / 1_200.0);
    let string_hz = hz / sqrt(1.0 + stiffness);
    let position = HAMMER_POSITION / (1.0 + hz / HAMMER_POSITION_HZ);
    let felt_hz = (450.0 + 1.3 * hz) * exp2(5.0 * hardness - 1.6);

    let mut number = 1.0;
    for index in 0..STRING_PARTIALS {
        let partial = number * string_hz * sqrt(1.0 + stiffness * number * number);
        if partial > HIGHEST_HZ {
            break;
        }
        let felt = partial / felt_hz;
        let radiation = partial / RADIATION_HZ;
        let level = sine(0.5 * number * position) / ((1.0 + felt * felt) * (1.0 + number / WARMTH))
            * (radiation * radiation / (1.0 + radiation * radiation));
        add_strings(note, partial, level, index < AFTERSOUND_PARTIALS, time);
        number += 1.0;
    }
}

/// Adds one partial of all strings of the note. Coupled through the bridge, they first move
/// together and lose energy fast; what remains is a quieter, longer aftersound in which they
/// drift against each other.
fn add_strings(note: &mut ModalOsc, hz: f64, level: f64, aftersound: bool, time: f64) {
    let rate = decay_rate(hz) / time;
    let seconds = 60.0 / rate;
    if !aftersound {
        note.add(hz, level, seconds / PROMPT_RATE);
        return;
    }
    // In the treble the two stages approach each other.
    let after_seconds = seconds / (0.35 + 0.65 * hz / (hz + 1_500.0));
    let after = level * AFTERSOUND;
    note.add(hz, level - after, seconds / PROMPT_RATE);
    if note.hz < TWO_STRINGS_HZ {
        note.add(hz, after, after_seconds);
    } else if note.hz < THREE_STRINGS_HZ {
        note.add(hz * (1.0 + MISTUNING), after, after_seconds);
    } else {
        note.add(hz * (1.0 + MISTUNING), 0.7 * after, after_seconds);
        note.add(hz * (1.0 - 0.7 * MISTUNING), 0.3 * after, after_seconds);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stiffness_matches_the_measured_piano() {
        // Hinrichsen 2012, figure 4a, treble section, read off the plot.
        for (hz, measured) in [
            (200.0, 2.2e-4),
            (400.0, 5e-4),
            (1_000.0, 2e-3),
            (4_000.0, 1.5e-2),
        ] {
            let (bass, treble) = stiffness(hz);
            let ratio = (bass + treble) / measured;
            assert!((0.75..1.25).contains(&ratio), "{hz} Hz: {ratio}");
        }
    }

    #[test]
    fn stretch_makes_partials_of_octaves_agree() {
        assert!(piano_stretch(440.0).abs() <= 0.0);
        let first = |hz: f64| hz * exp2(piano_stretch(hz) / 1_200.0);
        let partial = |hz: f64, n: f64| {
            let (bass, treble) = stiffness(hz);
            let b = bass + treble;
            first(hz) / (1.0 + b).sqrt() * n * (1.0 + b * n * n).sqrt()
        };
        let cents = |a: f64, b: f64| 1_200.0 * (a / b).log2();
        for hz in [1_046.5, 2_093.0] {
            let error = cents(partial(hz, 2.0), partial(2.0 * hz, 1.0));
            assert!(error.abs() < 1.0, "{hz} Hz 2:1 {error}");
        }
        for hz in [27.5, 36.7] {
            let error = cents(partial(hz, 4.0), partial(2.0 * hz, 2.0));
            assert!(error.abs() < 1.5, "{hz} Hz 4:2 {error}");
        }
        assert!((20.0..40.0).contains(&piano_stretch(4_186.0)));
        assert!((-15.0..-3.0).contains(&piano_stretch(27.5)));
    }

    #[test]
    fn decay_rates_match_the_measured_piano() {
        // Cheng, Dixon and Mauch 2015, figure 8, centre of the points read off the plot.
        for (hz, measured) in [
            (440.0, 6.0),
            (1_000.0, 7.0),
            (2_000.0, 10.0),
            (4_186.0, 25.0),
            (7_000.0, 60.0),
        ] {
            let ratio = decay_rate(hz) / measured;
            assert!((0.8..1.25).contains(&ratio), "{hz} Hz: {ratio}");
        }
    }
}
