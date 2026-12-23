use super::*;
use std::vec::Vec;

const RATE: f64 = 48_000.0;
const MODELS: [ModalModel; 3] = [ModalModel::Kalimba, ModalModel::Guitar, ModalModel::Piano];

fn params(model: ModalModel) -> ModalParams {
    ModalParams {
        model,
        brightness: 0.5,
        decay: 0.5,
        strike: 0.5,
        body: 0.5,
    }
}

fn single(hz: f64, seconds: f64) -> ModalOsc {
    let mut note = ModalOsc {
        hz,
        sample_rate: RATE,
        ..ModalOsc::default()
    };
    note.add(hz, 1.0, seconds);
    note
}

#[test]
fn a_partial_is_a_decaying_sine() {
    let mut note = single(480.0, 0.5);
    for n in 0..24_000 {
        let time = f64::from(n);
        let expected =
            (time / 100.0 * std::f64::consts::TAU).sin() * 10.0_f64.powf(-3.0 * time / 24_000.0);
        let sample = f64::from(note.next_sample());
        assert!((sample - expected).abs() < 1e-5, "{n}: {sample} {expected}");
    }
}

#[test]
fn partials_near_nyquist_are_left_out() {
    assert_eq!(single(0.46 * RATE, 1.0).count, 0);
    assert_eq!(single(0.44 * RATE, 1.0).count, 1);
}

#[test]
fn bending_moves_every_partial() {
    let mut note = single(1_000.0, 10.0);
    note.set_frequency(1_500.0);
    for _ in 0..CONTROL_PERIOD {
        note.next_sample();
    }
    let samples: Vec<f32> = (0..48_000).map(|_| note.next_sample()).collect();
    let rises = samples
        .windows(2)
        .filter(|pair| pair[0] <= 0.0 && pair[1] > 0.0)
        .count();
    assert!((1_499..=1_501).contains(&rises), "{rises} cycles");
    note.set_frequency(1_000_000.0);
    for _ in 0..2 * CONTROL_PERIOD {
        assert!(note.next_sample().is_finite());
    }
}

#[test]
fn notes_end_and_stay_silent() {
    for model in MODELS {
        let mut note = ModalOsc::new(&params(model), 440.0, RATE, 1.0, 1);
        assert!(!note.is_silent() && note.power() > 0.1);
        let mut samples = 0;
        while !note.is_silent() {
            assert!(note.next_sample().is_finite());
            samples += 1;
            assert!(samples < 60 * 48_000, "{model:?} never ends");
        }
        assert!(note.next_sample().abs() <= 0.0);
    }
}

#[test]
fn stays_bounded_at_every_setting() {
    for model in MODELS {
        for hz in [8.2, 82.0, 440.0, 4_000.0, 12_500.0] {
            for value in [0.0, 1.0] {
                let extreme = ModalParams {
                    model,
                    brightness: value,
                    decay: value,
                    strike: value,
                    body: value,
                };
                let mut note = ModalOsc::new(&extreme, hz, RATE, 1.0, 1);
                for _ in 0..24_000 {
                    let sample = note.next_sample();
                    assert!(sample.is_finite() && sample.abs() < 4.0, "{hz}: {sample}");
                }
            }
        }
    }
}
