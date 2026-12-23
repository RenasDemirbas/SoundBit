# Kalimba

- Source: D. M. F. Chapman, "Investigating the sound of an African thumb piano (kalimba)",
  Canadian Acoustics 34(3), 26-27 (2006),
  <https://jcaa.caa-aca.ca/index.php/jcaa/article/view/1805>.
- License: all rights reserved; only measured facts are used. No text, figure or code was copied.
- Commit: not applicable.

## What was taken

Frequency of the first overtone relative to the fundamental, for five tines, and the observation
that the overtones die away much faster than the fundamental. The model uses a straight line
through the five ratios, limited to 5.3-5.9.

| Fundamental | Measured ratio | SoundBit |
| --- | --- | --- |
| 304 Hz | 5.86 | 5.81 |
| 336 Hz | 5.63 | 5.78 |
| 415 Hz | 5.76 | 5.64 |
| 462 Hz | 5.61 | 5.55 |
| 581 Hz | 5.30 | 5.35 |

The right column is measured on rendered notes by `crates/soundbit-engine/tests/modal.rs`, at the
nearest semitone. The second overtone, at twice the frequency of the first, comes from the
spectrum of one note in the same paper (3560 Hz over 304 Hz). An ideal clamped bar would have the
ratios 6.27 and 17.5.

## Not measured

The paper gives no decay times and calls its own overtone levels guesswork. The decay times (about
2.5 s to -60 dB at C4), the levels and the box resonances in `modal/kalimba.rs` are design values.
