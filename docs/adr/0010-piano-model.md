# 0010. Piano model

- Status: Proposed
- Date: 2026-12-23

## Context

A piano differs from the kalimba and the guitar of ADR 0009 in ways a listener notices at once:
its strings are stiff, so octaves must be tuned slightly wide; each note has up to three strings
that first die away quickly and then slowly; and the hammer's felt makes hard strokes brighter.

## Decision

The piano is a third `model` of the modal voice. It needs no new settings and no new voice kind.

- **Strings.** Partial `n` lies at `n * f0 * sqrt(1 + B * n^2)`. `B` is the sum of a bass part that
  falls and a treble part that rises with the frequency to the power of 1.5, fitted to a measured
  piano. The power of 1.5 needs only a multiplication and a square root, so it stays bit-exact.
- **Tuning.** The first partial follows a stretch curve in closed form: 4:2 octaves in the bass
  and 2:1 octaves in the treble. A4 stays at 440 Hz. The stretch is -6 cents at A0, within
  3 cents from C2 to C6, and +25 cents at C8. Mixed with other instruments the difference is
  therefore small in the usual range.
- **Two-stage decay.** The first ten partials consist of a fast part and an aftersound at 18 % of
  the level. In notes with two or three strings the aftersound is 0.3-0.7 cents out of tune, which
  gives the slow movement of a real piano.
- **Hammer.** The striking point at about 1/9 of the string weakens every ninth partial. The felt
  is a low-pass whose limit rises with brightness and velocity. A band of noise and three short
  soundboard modes add the knock.
- **Dampers.** The end of a note damps it within the envelope's release time. Keys from F#6 up
  have no damper and always ring, as on a real piano. `let_ring` is the sustain pedal.
- **Limit.** A voice may now have 96 partials instead of 64, for the bass. The worst case of 16
  tracks with 8 low piano notes, vibrato and reverb takes 48 % of one desktop core
  (`tests/load.rs`).

## Consequences

- The pedal is on or off for a whole instrument. Pedalling within a piece needs two instruments,
  one with `let_ring` and one without.
- A track sounds 8 notes at once. With the pedal down, long chords should be spread over tracks.
- Strings do not excite each other, there is no una corda pedal, and the damper acts on all
  partials alike.
- Each voice takes about 6.5 KB, 1.2 MB for all of them, allocated up front.
