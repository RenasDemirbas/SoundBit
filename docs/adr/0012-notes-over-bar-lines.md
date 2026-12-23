# 0012. Notes held over bar lines

- Status: Proposed
- Date: 2026-12-23

## Context

ADR 0002 made patterns one bar long and required every note to end within the bar. Long notes of
flutes, strings and pads therefore start again at every bar line, with a new attack and a new
vibrato. Splitting a note into two that "belong together" would need a second concept (ties), and
patterns of several bars would change the arrangement, the pattern editor and the way agents write
music.

## Decision

**Patterns stay one bar long; only the end of a note is free.** A note must start in the bar and
may last up to 16 bars (`MAX_HOLD_BARS`). It is one note with one attack, so envelope, vibrato and
filter simply keep running. The bar check and the check for new time settings look at note starts.

**`Song::placed_notes` decides how notes meet.** It returns the notes of a track at their place in
the song. Notes held into later bars sound along with the clips there, whatever pattern or
instrument those have. Where the same pitch starts again on the track, the held note ends. Playback,
the chip-profile check, the MCP views and the editor all use this one function, so they agree.

**Jumps start held notes again.** `Engine::seek`, also used at the loop end, starts only notes at or
after its target. It now also starts notes that are held over a bar line and already sound there,
with a new attack, because the engine cannot know a voice's state at a position it has not played.
Every round of a loop does the same. Notes within one bar are not started again: that is how
seeking has always worked, and existing songs must sound the same. Each track keeps a sorted list of
its held notes with a running maximum of their ends, so finding them is a short search without
allocation. Replacing the schedule during playback starts nothing, since those notes already sound.

**Ends.** At the loop end every note is released, as before. Offline rendering allows its tail
after the last note-off instead of after the last bar line, so a note held in the last bar is
complete. The song's length in bars and seconds stays that of the arrangement.

**Chip profiles count held notes.** A channel that plays one note at a time cannot hold one and
start another. The violation is reported for the clip that exceeds the limit and says how many of
the notes come from earlier bars.

**Format version 3.** The JSON layout does not change, but older builds reject such songs. The new
version number makes them ask for an update instead of reporting an invalid note.

## Consequences

- Existing songs render bit for bit as before; the golden hashes are unchanged.
- This replaces the sentence of ADR 0002 that every note fits in its bar. One-bar patterns remain.
- A pattern with held notes sounds different depending on the clips after it.
- A loop that starts inside a held note is not seamless on its own: the note begins with its attack.
- Shortening the bar is now possible while notes are longer than the new bar; they are held then.
