# 0013. A sustain pedal in patterns

- Status: Proposed
- Date: 2026-12-23

## Context

`let_ring` (ADR 0009) lets every note of an instrument ring until it has died away. ADR 0010 called
it the piano's sustain pedal, but a pianist lifts the pedal at every change of harmony. With
`let_ring` two chords blur into each other; without it, every note stops when its key is let go.

## Decision

**The pedal belongs to the pattern.** A pattern has a list of spans (`start`, `length` in steps)
during which the pedal is down. Spans must start in the bar, may last up to 16 bars, and may touch
but not overlap. An instrument setting could not follow the harmony, and a separate pedal lane in
the arrangement would have to be copied along with every clip.

**The pedal moves the note-off.** `Song::placed_notes` works out when each note of a track is
released: at its end, or when the pedal is lifted if it is down then. The schedule contains the
result, so playback needs no pedal state and nothing changes for songs without one.

**Pedal changes.** A note that ends at the very step at which a span starts is not caught by it.
So where one span ends and the next begins, the old chord is released with its release time, and
notes struck at that step ring on. A key that is still down at the change is caught by the new
span, as on a real piano.

**Across bars.** Each instrument on a track has one pedal. A span that reaches into later bars
lasts until its end or until a clip there starts a new span.

**Striking a note again** damps the old sound within 15 ms, as with `let_ring`. The audio thread
only learns from which sample on the pedal alone keeps a voice sounding. It uses that to damp such
voices, and to let the quietest of them fade out when all eight voices of the track are busy.

**`let_ring` stays as it is.** Such instruments ignore the pedal, and so do the topmost piano
strings, which have no dampers (ADR 0010).

**Chip profiles** count notes that the pedal holds, since a channel for one note cannot play two.

**Format version 4** adds `pedal` to patterns; it defaults to an empty list.

## Consequences

- Existing songs render bit for bit as before; the golden hashes are unchanged.
- At the end of a loop the pedal is lifted. Jumping into the middle of a span does not start notes
  again whose keys were already let go.
- There is no half pedal and no sympathetic resonance of other strings.
