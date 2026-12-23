# Classical guitar

- Sources:
  - J. Woodhouse, "Euphonics", sections 5.4.3 and 5.4.4, <https://euphonics.org>: frequencies of
    a stiff string and its internal damping.
  - Measured body resonances of a Spanish guitar, DAGA 2021 conference paper 000093,
    <https://pub.dega-akustik.de/DAGA_2021/data/articles/000093.pdf>.
- License: Euphonics is CC BY-NC-SA 4.0; the paper is all rights reserved. Only formulas and
  measured facts are used. No text, figure or code was copied.
- Commit: not applicable.

## What was taken

- Partial `n` of a stiff string lies at `n * f0 * sqrt(1 + B * n^2)`.
- A string plucked at the share `p` of its length has partials with the levels
  `sin(n * pi * p) / n^2` (textbook result for an ideal string).
- Losses inside the string grow with the frequency, so high partials die away first.
- The lowest body resonances: air at 98 Hz, top and back at 200 Hz.

## Design values

No source with usable decay times or inharmonicity of nylon strings was found, so these values in
`modal/guitar.rs` are estimates:

| Value | Setting |
| --- | --- |
| Inharmonicity `B` | 3.2e-5 at E2 to 9e-5 at E5 |
| Decay to -60 dB, fundamental | 3.9 s at E2, 1.7 s at E4, 1.0 s at E5 |
| Decay to -60 dB, 2 kHz | below 0.5 s |
| Plucking position | 0.23 of the string |
| Quality of the body resonances | 20 and 25 |

`crates/soundbit-engine/tests/modal.rs` checks rendered notes against this model: fundamentals
within 0.1 cents of equal temperament and decay times within 4 % for the first five partials.
