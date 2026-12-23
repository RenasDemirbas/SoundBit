# 0008. Seamless loop export

- Status: Accepted
- Date: 2026-12-23

## Context

Games repeat their music and ambience. Until now `render` played the song once and appended the
release and reverb tail; the loop region only affected live playback. A file made that way
cannot repeat cleanly: cut at the bar line it loses the tail, and with the tail it is too long.

## Decision

**Play until settled.** `RenderMode::Loop` plays the loop region with the same engine and loop
jump as live playback, again and again, until two rounds in a row differ by at most half a
16-bit step in every sample. The first of these is the result. It is exactly as long as the
loop, and its beginning contains what rings on from its end.

Folding the tail of a single pass back onto the beginning was the alternative. It is cheaper, but
only correct for a linear mix: the master soft clipper is not linear, a reverb can outlast a
short loop many times over, and voices that are reused across the seam would sound different
than in live playback.

**Bounded work.** Rounds stop after 60 seconds of audio (at least three rounds). Sound that is
still changing then never settles, for example an FM voice with release rate 0. In that case the
last 10 ms are cross-faded into the same moment of the previous round, which is what
led into the start of the result, so there is still no jump.

**Intro.** `RenderMode::IntroAndLoop` keeps everything from the start of the song. The first
round follows the intro rather than its own end, so rounds that had not settled stay in the file
in front of the loop. The file can therefore be one or more rounds longer than intro plus loop.

**Loop points.** Loops are marked with a standard `smpl` chunk after the audio data. Its end
offset is inclusive, as the RIFF specification defines it.
Godot 4.8 imports the loop without any setting, but plays
`end - start` frames per round, so it repeats one frame (0.02 ms) early. We follow the
specification instead of one importer; the difference is not audible.

## Consequences

- Rendering a loop costs at least two rounds, very short loops up to 60 seconds of audio.
- The per-track levels in export reports cover all rounds played, not only the exported one.
- Ordinary rendering is unchanged; the golden hashes are the same.
