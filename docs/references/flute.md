# Flute

- Source: N. H. Fletcher, "Acoustical correlates of flute performance technique", J. Acoust.
  Soc. Am. 57(1), 233-237 (1975), <https://hdl.handle.net/1885/125582>.
- License: all rights reserved; only measured facts are used. No text, figure or code was copied.
- Commit: not applicable.

## What was taken

| Fletcher's finding | In SoundBit |
| --- | --- |
| Lowest octave, loud: harmonics 2 and 3 are above the fundamental | Not reproduced: the fundamental always leads, see below |
| Middle octave: the fundamental dominates, harmonics 2 and 3 within 10 dB | Brightness 100, velocity 127, C5: second harmonic -3.9 dB |
| Third octave: every harmonic more than 10 dB below the fundamental | Same setting, C6: second harmonic -10.2 dB |
| Playing softly mostly weakens the upper harmonics | Velocity 40, C5: second harmonic -9.0 dB |
| Vibrato is close to 5 Hz, with under 1 % frequency modulation; it mostly moves the upper harmonics | Presets: 4.8-5 Hz, 9-12 cents (0.5-0.7 %), 5-8 % loudness |
| Amplitude of harmonic `n` grows with the `n`-th power of the fundamental (weak blowing) | Harmonic `n` has the level `drive^(n-1)` |

The values in the right column are measured on rendered notes by
`crates/soundbit-engine/tests/flute.rs`.

## Deliberate differences

- The fundamental stays the strongest partial even in the lowest octave. This is rounder than the
  real instrument and is the sound the presets are meant for.
- The vibrato moves the loudness of the whole tone, not of each harmonic separately.
- The levels of breath noise and of the puff at the start were chosen as design values
  (breath about 13 dB below the tone at 100), not taken from a measurement. No source with
  usable numbers was found.

`WhiteNoise` in `crates/soundbit-dsp/src/random.rs` is the 32-bit xorshift generator with the
shifts 13, 17 and 5 from G. Marsaglia, "Xorshift RNGs", Journal of Statistical Software 8(14)
(2003), implemented from the published recurrence.
