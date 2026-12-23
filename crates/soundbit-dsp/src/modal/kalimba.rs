//! The kalimba: a strong fundamental and a few inharmonic overtones that die away at once.
//!
//! The overtone ratios follow the notes measured by Chapman; see `docs/references/kalimba.md`.

use super::{ModalOsc, ModalParams};

/// Ratio of the first overtone at 420 Hz, and how it falls with the pitch: a fit to the five
/// measured tines.
const OVERTONE_RATIO: f64 = 5.63;
const OVERTONE_SLOPE: f64 = -0.001_69;
/// Measured range of the ratio.
const OVERTONE_MIN: f64 = 5.3;
const OVERTONE_MAX: f64 = 5.9;

/// The second overtone relative to the first.
const SECOND_OVERTONE: f64 = 2.0;

/// Resonances of the wooden box in hertz.
const BOX_HZ: [f64; 2] = [190.0, 370.0];

pub(super) fn strike(note: &mut ModalOsc, params: &ModalParams, strength: f64) {
    let hz = note.hz;
    let time = params.time_scale();
    let hardness = params.hardness(strength);
    let ratio = (OVERTONE_RATIO + OVERTONE_SLOPE * (hz - 420.0)).clamp(OVERTONE_MIN, OVERTONE_MAX);

    let ring = 3.6 * time / (1.0 + hz / 600.0);
    note.add(hz, 1.0, ring);
    note.add(hz * ratio, 0.5 * hardness, 0.11 * ring);
    note.add(
        hz * ratio * SECOND_OVERTONE,
        0.35 * hardness * hardness,
        0.05 * ring,
    );
    for (index, centre) in BOX_HZ.into_iter().enumerate() {
        let level = if index == 0 { 0.3 } else { 0.2 };
        note.add(centre, level * params.body, 0.09);
    }
    note.add_noise(
        1_800.0 + 3_000.0 * hardness,
        0.25 * params.strike * (0.4 + 0.6 * strength),
        0.03,
    );
}
