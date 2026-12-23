# 0011. Humanized notes

- Status: Proposed
- Date: 2026-12-23

## Context

Repeated notes that are identical down to the sample sound mechanical, above all with acoustic
sounds. A player varies pitch, volume and timing a little from note to note. Rendering must stay
bit-exact (ADR 0003), and a loop must sound the same in every round.

## Decision

**An instrument setting `humanize`** with three largest deviations, all 0 by default: `pitch` (up
to 50 cents up or down), `volume` (up to 50 % of the velocity up or down) and `timing` (up to
50 ms late). It works with every voice kind, because it changes the note and not the sound.

**Deviations are computed, not random.** Step in the song, track id and pitch of the note, mixed
with a fixed seed by `SplitMix64`, give three numbers between -1 and 1, small ones more often than
large ones. A song therefore sounds the same in every render, on every platform and in every round
of a loop. The same pattern in another bar gets other deviations.

**The schedule applies them.** They are part of compiling the song, off the audio thread. The
engine only learns one new value per note, its detuning.

**Notes are late, never early.** If a note could start before its bar, playback from that bar would
skip it, and the first note of a loop would fall outside the loop. Delays between 0 and the
maximum have neither problem and the same effect between the notes of a chord or between
instruments. A note never leaves its section: the ends of the song and of the loop region are
limits.

**Project format version 3.** The setting is optional and off by default. The version changes
because older builds would drop it.

## Consequences

- Moving a pattern to another bar changes its deviations slightly.
- A humanized instrument plays on average half the maximum delay late. At the recommended
  8-20 ms this is not noticeable as a delay.
- Notes at full velocity can only become quieter.
- Voices whose timbre depends on the velocity also vary in timbre.
