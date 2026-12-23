# 0015. Volume curves per track

- Status: Proposed
- Date: 2026-12-23

## Context

A track has one volume for the whole song, and a note keeps the velocity it starts with. Strings
that swell during a chord, or a track that fades out, are not possible.

## Decision

**Points on the track.** A track has a list of points with a position (bar and step) and a level in
percent of the track's volume. The level moves in a straight line from point to point and stays
constant before the first and after the last. Without points it is 100 %. The curve belongs to the
track and not to a pattern, because swells cross bar lines and patterns are reused.

**Applied to the output of the track, per sample.** The curve multiplies the same gain as the track
volume, so it also shapes notes that already sound. Dry sound and reverb send are scaled alike:
what already rings in the reverb keeps ringing, as in a room.

**Computed from the position, not accumulated.** The level is the last point plus slope times
distance. Playing from the start and seeking therefore give the same level, and no rounding error
builds up over a long fade.

**Jumps are smoothed over 10 ms.** The position jumps at a loop seam and when seeking, and the curve
itself changes when it is edited during playback. The difference to the previous level then fades out
linearly. At the first sample of a playback there is nothing to smooth, so an export starts at the
exact level.

**Format version 3** adds `volume_curve` to tracks; it defaults to an empty list.

## Consequences

- Existing songs render bit for bit as before; the golden hashes are unchanged. A curve that stays
  at 100 % gives exactly the same samples as none.
- A curve can only lower a track. To swell above the present level, raise the track volume.
- Straight lines in percent sound faster at the quiet end than in decibels. More points shape a
  curve where that matters.
- Curves for other controls are not part of this decision.
