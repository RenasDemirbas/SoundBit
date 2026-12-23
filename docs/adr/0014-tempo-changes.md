# 0014. Tempo changes within a song

- Status: Proposed
- Date: 2026-12-23

## Context

A song has one tempo. Music that slows down at its end, or has a calmer middle part, is not
possible. `StepClock` computes the sample position of every step with exact integer arithmetic from
the start of the song (ADR 0003). That only works because all steps are equally long.

## Decision

**Tempo points.** A song has a list of points with a position (bar and step), a tempo and the kind
of change. With `jump` the new tempo starts at the point. With `glide` the tempo moves evenly from
the previous point, or from the start of the song, and arrives at the point. Before the first point
the tempo of the time settings applies, so a song without points is what it was.

The kind describes how a point is *reached*. A ritardando is then two points, one where it begins
and one with `glide` where it ends, and removing the second leaves a sensible song.

**The tempo is constant within a step.** During a glide each step has its own tempo, as an exact
fraction. At 16 steps per bar the difference to a continuous curve is not audible, and every
position is a sum of step lengths instead of an integral with a logarithm, which would need
floating-point functions that differ between platforms.

**Positions are added up once, with 64 fractional bits.** Exact fractions would grow without limit
in a long glide. Rounding every step down by less than 2^-64 samples keeps the error of the longest
possible song (131 072 steps) below 2^-46 samples. A position is cut to a whole sample only when it
is used, after adding 2^-32, so that a sum that should be a whole number does not land one sample
early. After the last point positions are again computed directly from there.

Songs without points use the old formula unchanged. Tests check that points which repeat the same
tempo give the same positions, and that glides agree with exact fractions.

**What follows from the clock.** Swing delays an odd step by a share of that step's own length.
Bar positions, loops, the play head, seeking and the end of exports already ask the clock and
needed no other change. `Song::length_seconds` adds up the same step tempos.

**Format version 3** adds `tempo_points`; it defaults to an empty list.

## Consequences

- Existing songs render bit for bit as before; the golden hashes are unchanged.
- The schedule stores the start of every step up to the last point, at most about 2 MB. It is built
  off the audio thread.
- `PositionMap` is no longer `Copy`; it shares that table.
- Envelopes, vibrato and other times in milliseconds do not follow the tempo.
- Changing the tempo during playback keeps the position in time, not in bars, as before.
