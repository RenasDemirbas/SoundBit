//! The classical guitar: a stiff string plucked near the sound hole, and the body's lowest
//! resonances. See `docs/references/guitar.md`.

use super::{ModalOsc, ModalParams};
use crate::math::{exp2, sine, sqrt};

/// Partials of the string: up to 4 kHz for the lowest note, where the rest is inaudible.
const STRING_PARTIALS: usize = 48;

/// Where the string is plucked, as a share of its length.
const PLUCK_POSITION: f64 = 0.23;

/// Inharmonicity of an open treble string, and its growth on short, high notes.
const STIFFNESS: f64 = 3e-5;
const STIFFNESS_GROWTH: f64 = 6e-5;

/// Body resonances: frequency in hertz and quality factor.
const BODY: [(f64, f64); 2] = [(98.0, 20.0), (200.0, 25.0)];

/// How sharply the body lifts partials near its resonances.
const BODY_SHARPNESS: f64 = 3.0;

/// Ringing time of the partials: long for low notes, limited by losses that grow with the
/// frequency.
const RING_SECONDS: f64 = 7.0;
const RING_HALF_HZ: f64 = 400.0;
const LOSS_HZ_SECONDS: f64 = 1_000.0;

pub(super) fn strike(note: &mut ModalOsc, params: &ModalParams, strength: f64) {
    let hz = note.hz;
    let time = params.time_scale();
    let hardness = params.hardness(strength);

    for (centre, quality) in BODY {
        // A resonance fades by 60 dB within 2.2 * quality / frequency.
        note.add(centre, 0.16 * params.body, 2.2 * quality / centre);
    }

    let octaves = hz / 660.0;
    let stiffness = STIFFNESS + STIFFNESS_GROWTH * octaves * octaves;
    let ring = RING_SECONDS / (1.0 + hz / RING_HALF_HZ);
    // A soft fingertip rounds the kink that the pluck leaves in the string.
    let edge = 2.0 * hardness * hardness;
    let softness_hz = 1_200.0 * exp2(3.5 * hardness);
    let mut number = 1.0;
    for _ in 0..STRING_PARTIALS {
        let partial = number * hz * sqrt(1.0 + stiffness * number * number);
        let kink = sine(0.5 * number * PLUCK_POSITION) / (number * number);
        let rounding = partial / softness_hz;
        let tilt = (1.0 + edge * number) / ((1.0 + edge) * (1.0 + rounding * rounding));
        let lift: f64 = BODY
            .iter()
            .map(|&(centre, _)| resonance(partial, centre, BODY_SHARPNESS))
            .sum();
        note.add(
            partial,
            kink * tilt * (1.0 + 0.8 * params.body * lift),
            time / (1.0 / ring + partial / LOSS_HZ_SECONDS),
        );
        number += 1.0;
    }
    note.add_noise(
        1_000.0 + 2_500.0 * hardness,
        0.12 * params.strike * (0.4 + 0.6 * strength),
        0.045,
    );
}

/// How strongly a body mode at `centre` responds to `hz`: 1 at the centre, falling on both
/// sides; a larger `sharpness` makes the peak narrower.
fn resonance(hz: f64, centre: f64, sharpness: f64) -> f64 {
    let distance = sharpness * (hz / centre - centre / hz);
    1.0 / (1.0 + distance * distance)
}
