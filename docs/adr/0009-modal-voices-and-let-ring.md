# 0009. Modal voices and notes that ring

- Status: Proposed
- Date: 2026-12-23

## Context

Warm, acoustic music needs struck and plucked instruments. The existing voices cannot provide
them: in a kalimba or a guitar every partial has its own frequency and dies away at its own pace,
while an ADSR envelope fades the whole sound at once. FM comes close for bells only. Samples are
ruled out by the project's aims.

Such instruments also ring past the written end of a note. SoundBit releases every note at its
end and at every loop jump, so an arpeggio over open strings was impossible.

## Decision

**One voice kind, `modal`, with a `model`.** `Voice::Modal` holds the instrument (`kalimba`,
`guitar`) and four settings in percent: `brightness`, `decay`, `strike` and `body`. 50 is the
natural instrument. Partials are not exposed: they follow from the model, the pitch and the
velocity. A new instrument is a new model, not a new voice kind. Chip profiles list the voices
they allow, so all but Free reject it.

**DSP.** `ModalOsc` sums up to 64 partials. Each is a vector that is turned and shrunk once per
sample, which needs only multiplication and addition and is therefore bit-exact. Partials above
45 % of the sample rate are left out, and those below -100 dB are dropped while the note sounds.
Partials are computed in groups of four so the compiler can vectorize them without changing the
order of the sum. Pitch modulation is applied every 64 samples. A band of noise adds the finger.

**Limit of 64 partials.** Measured with `tests/load.rs` on one core of a desktop CPU with 16
tracks of 8 notes, vibrato and reverb: the guitar (48 string partials and 2 body resonances)
takes 23 %, the kalimba (5 partials) 11 %.

**State.** The oscillator takes about 3 KB, so a voice holds it once, next to its unison layers
rather than in each of them. Modal voices ignore unison: their partials already give width, and
four copies would cost four times the time.

**Envelope.** Modal voices use only the release of the instrument's envelope: how quickly a note
is damped at its end.

**`let_ring`.** This instrument setting ignores the end of notes. It applies to sounds that die
away by themselves: modal voices and envelopes with a sustain level of 0. FM is excluded because
its operator envelopes may never reach silence. With it:

- The same pitch struck again fades out its old sound within 15 ms, as on a real string.
- When all 8 voices of a track are busy, the quietest ringing note fades out within 15 ms. Four
  extra voices hold such notes meanwhile. Without ringing notes the oldest note is cut as before.
- At the end of a loop ringing notes carry on. A seek by the user still damps them.
- "Oldest" is judged by a clock that never jumps back, not by the position in the song.
- An export lasts up to 20 seconds beyond the arrangement instead of 5 and fades out over the
  last 2 seconds if something still sounds.

**Project format version 3.** `let_ring` is optional and off by default. The version changes
because older builds do not know the voice and would drop the setting.

## Consequences

- Existing songs render bit-identically; both golden hashes are unchanged. The kalimba and the
  guitar have their own.
- In live playback of a loop with more than 8 notes at once per track, the note that is cut may
  differ from before, because the age of notes is now judged correctly across the jump.
- A long bass note can keep one of the 8 voices for several seconds. Dense parts should be spread
  over tracks.
- The engine's memory for voices grows to about 0.9 MB, allocated up front.
