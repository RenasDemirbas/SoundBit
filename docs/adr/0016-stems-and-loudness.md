# 0016. Stems and loudness per section

- Status: Proposed
- Date: 2026-12-23

## Context

To balance a mix, every track had to be muted and exported in turn. The only level per track, the
RMS in export reports, averages over the whole song: a track that plays in 2 of 32 bars looks 12 dB
quieter than it is.

## Decision

**A stem is the song with only one track.** `render_stem` plays the same schedule with the events of
the other tracks removed, once per track. The reverb is linear, so each track's own reverb adds up
to the shared one. The master soft clipper is not linear, so stems leave it out: together they are
the mix before it. A test compares the clipped sum with the mix, for songs, loops and intros; the
difference is rounding, below 1e-6.

Recording all tracks during a single rendering would save the second pass, but needs memory for all
of them at once: about 4 GB for ten minutes with 16 tracks.

**The mix decides the length.** A loop is played until the mix settles (ADR 0008). Stems play the
same number of rounds and blend their end if the mix did, so all files are equally long and their
loop points match.

**Stems are 32-bit float.** Without the clipper a track can exceed full scale, and rounding each of
16 files to 16 bit would add up. The mix stays 16-bit.

**Nothing is replaced silently.** One export writes many files whose names the user did not type.
It refuses to start if one of them exists, unless overwriting is allowed explicitly. The mix alone
behaves as before.

**Loudness after ITU-R BS.1770-4**, in the application layer. It only informs people and never
reaches the audio, so it may use the standard library's logarithm (ADR 0003 covers rendering). Each
section is gated on its own. A section shorter than one block of 400 ms is measured as one block.

Next to it stands the share of 50 ms windows whose peak exceeds -60 dBFS. Gating already keeps
pauses from lowering the loudness; the share tells a track that plays rarely from one that is quiet.

**A separate tool measures.** `mix_measure` works on a copy of the song and writes nothing.

## Consequences

- Exporting stems, or measuring, takes a little more than twice as long as a normal export.
- Stems of muted tracks do not exist, so the sum is always the mix that is heard.
- The peak is the largest sample value, not the true peak between samples.
