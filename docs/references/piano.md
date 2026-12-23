# Piano

- Sources:
  - H. Hinrichsen, "Entropy-based tuning of musical instruments", Rev. Bras. Ens. Fis. 34(2),
    2301 (2012), <https://arxiv.org/abs/1203.5101>: stiff-string formula, inharmonicity of an
    upright piano (figure 4a), spectrum of A0 (figure 4b), 4:2 tuning.
  - T. Cheng, S. Dixon, M. Mauch, "Modelling the decay of piano sounds", ICASSP 2015,
    <https://webspace.eecs.qmul.ac.uk/s.e.dixon/pub/2015/ChengDixonMauch-ICASSP2015-Decay.pdf>:
    decay rates of partials over the whole range (figure 8).
  - G. Weinreich, "The coupled motion of piano strings", in Five Lectures on the Acoustics of the
    Piano (1990), <https://www.speech.kth.se/music/5_lectures/weinreic/motion.html>: decay in two
    stages.
- License: all rights reserved; only formulas and measured facts are used. No text, figure or
  code was copied. Values from figures were read off by eye, so they are accurate to about 20 %.
- Commit: not applicable.

## What was taken

| Quantity | Published | SoundBit |
| --- | --- | --- |
| Inharmonicity at 200 / 400 / 1000 / 4000 Hz | 2.2e-4 / 5e-4 / 2e-3 / 1.5e-2 | 2.1e-4 / 5.4e-4 / 2.1e-3 / 1.7e-2 |
| Inharmonicity at 27.5 Hz | 6e-4 (upright) | 3e-4 |
| Decay at 440 Hz / 1 / 2 / 4.2 / 7 kHz, dB/s | 6 / 7 / 10 / 25 / 60 | 5.9 / 7.5 / 11.2 / 26.3 / 61.0 |
| Eb4, first stage | about 8 dB/s | 7.3 dB/s |
| Eb4, second stage | less than a quarter of that | 2.1 dB/s |
| Weak partials of A0 | every ninth or so | every ninth |

## Deliberate differences and design values

- The bass strings have half the measured inharmonicity, because a grand has longer strings than
  the upright of the source.
- No source with usable numbers was found for the hammer's felt, the mistuning of the strings, the
  soundboard's knock and the share of the aftersound. They are design values.

`crates/soundbit-dsp/src/modal/piano.rs` checks the model against the published values, and
`crates/soundbit-engine/tests/piano.rs` checks rendered notes against the model.
