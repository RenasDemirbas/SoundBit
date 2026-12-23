# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this
project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Seamless loop export (ADR 0008): the loop region, or the whole song, as a WAV file exactly as
  long as the loop. Releases and reverb from its end ring on at its beginning. Optionally with
  the intro in front. In the File menu, as `soundbit render --loop [--intro]`, and as the `mode`
  of the MCP tool `export_wav`.
- Exported loops carry loop points in a `smpl` chunk, which Godot and most samplers read.
- The loop region can be set in the desktop app's song settings.
- Flute voice with velocity-dependent overtones, breath noise and a puff of air at the start of
  each note, in the editor and over MCP. New presets "Concert Flute" and "Ocarina"; the old
  "Flute" preset is unchanged.
- Vibrato can grow in over a fade time and move the loudness as well as the pitch.
- Modal voice for struck and plucked acoustic instruments, with the models kalimba and guitar and
  settings for brightness, decay, strike and body (ADR 0009). Presets "Kalimba" and "Nylon
  Guitar".
- Piano model for the modal voice, with stretched tuning, two-stage decay and hammers that sound
  brighter when they strike harder (ADR 0010). Presets "Grand Piano" and "Felt Piano".
- `let_ring` for instruments: notes ignore their end and ring until they have died away, also
  across the end of a loop. Exports of such songs may last up to 20 seconds beyond the
  arrangement and fade out.
- `humanize` for instruments: small deviations in pitch, volume and timing from note to note, for
  every voice kind. They follow from the note's place in the song, so renders stay bit-exact
  (ADR 0011).
- Escape deselects the pattern in the desktop app. With none selected, a click in the arrangement
  selects a clip instead of overwriting it.
- Notes can be held over the bar line, for up to 16 bars and without a new attack (ADR 0012). They
  sound along with the following clips of their track and end where the same pitch starts again.
  Seeking and looping into a held note start it there, and chip profiles count it in later bars.
- Pattern editor: drag the end of a note to change its length. The steps after the bar show how
  far notes are held, and so do lines in the arrangement.
- MCP: `length` may reach past the bar; pattern and arrangement grids show held notes.
- Sustain pedal in patterns (ADR 0013): notes that end while it is down ring on until it is lifted,
  also over bar lines. Where one span follows another, only the old notes stop. Instruments with
  `let_ring` ignore it.
- Pattern editor: a pedal row below the notes. MCP tool `pattern_set_pedal`, which renews the pedal
  once per bar unless told otherwise.
- Tempo changes within a song (ADR 0014): points at which the tempo jumps or glides to a new value.
  Swing, loops, seeking, the play head and the length in seconds follow it exactly.
- Tempo track above the arrangement: click to add a point, drag to move it.
- MCP tool `song_set_tempo`; `soundbit info` lists the tempo points.
- Volume curves for tracks (ADR 0015): points in percent of the track volume with straight lines in
  between. They also shape notes that already sound, dry and in the reverb.
- Curve button in the track header: click in the track to add a point, drag to move it.
- MCP tool `track_set_volume_curve`.
- Stem export (ADR 0016): every track that is not muted as a WAV file of its own, with its share of
  the reverb and exactly as long as the mix. In the File menu, as `soundbit render --stems`, and as
  `stems` of the MCP tool `export_wav`. Existing files are only replaced when allowed.
- Loudness in LUFS (ITU-R BS.1770), peak and share of sounding time per section, for the mix and
  every track: MCP tool `mix_measure`, `soundbit measure`, and "Measure levels" in the File menu.

### Changed

- Project format version 4. Version 1, 2 and 3 files load unchanged and sound the same.
- MCP schema (additive): `export_wav` accepts `mode`, `stems` and `overwrite`, and reports
  `loop_frames` and `stems`; instruments accept the new voices, `let_ring`, `humanize` and two more
  vibrato settings.
- Notes that are cut because a track plays more than eight at once are now chosen by their real
  age after a loop has jumped back.
- Changing the time settings fails only if a note would no longer start in its bar.

## [0.1.0] - 2026-10-26

First public release.

### Added

- Cargo workspace skeleton with the layered crate structure from ADR 0001.
- `cargo xtask check` enforcing crate dependency rules and file-size limits.
- CI on Linux, Windows and macOS: formatting, Clippy, tests, cargo-deny.
- `soundbit-core` song model (ADR 0002): pitches with note-name parsing, scales, time settings,
  one-bar patterns, instruments (pulse, triangle, sawtooth, sine, noise, wavetable, 4-op FM),
  tracks with clips, loop range, and the `Song` aggregate with undo-friendly edits.
- Chip profiles (NES, Game Boy, Commodore 64, Genesis) with actionable violation reports.
- Validated JSON (de)serialization of songs.
- `soundbit-dsp` (`no_std`): band-limited pulse and sawtooth, stepped triangle, sine, NES-style
  LFSR noise, wavetable, ADSR, and 4-operator YM2612-style FM with 8 algorithms.
- `soundbit-engine`: sample-accurate scheduling, 8-voice pools per track, stereo mixing with a
  soft clipper, and bit-exact offline rendering (ADR 0003). `Engine::process` never allocates.
- `.sbproj` project files (versioned JSON) and 16-bit WAV export.
- `soundbit render` and `soundbit info` commands.
- Example song `examples/songs/first-light.sbproj` (NES profile).
- Command layer in `soundbit-app` (ADR 0004): domain commands, atomic batches, undo/redo
  history, chip-profile enforcement, `AI:`-labelled agent changes, unsaved-change tracking.
- MCP server (`soundbit mcp`) with 27 tools for songs, instruments, patterns, tracks,
  arrangement, history, files and WAV export; tracker-grid views for agents; workspace
  sandbox for file access.
- Live playback (ADR 0005): a real-time player with lock-free control queues, seek, loop and
  glitch-free song updates while playing; `soundbit-audio-io` output via cpal;
  `soundbit play`.
- MCP over streamable HTTP on localhost (`soundbit mcp --http <port>`), with DNS-rebinding
  and browser-origin protection.
- Desktop app (Tauri 2 + Svelte 5): arrangement and piano-roll editors on canvas, instrument
  and pattern panels, transport, undo/redo, open/save/export, and an embedded MCP endpoint so
  AI edits appear live.
- Arrangement view: track headers and the bar ruler stay in view and scroll with the clips
  (tracks below the visible area were unreachable before); clips show a preview of their
  notes and fitted labels; hovering an empty bar previews where the selected pattern goes.
- Pattern list grouped by instrument with search and usage counts; compact instrument editor;
  the piano roll widens its steps to fill the panel.
- Desktop UI redesign: minimal top bar (File menu, title, transport pill, song-settings
  popover, icon undo/redo); shared panel headers, icon buttons, segmented controls, styled
  sliders, selects and scrollbars; hover actions on patterns and tracks; status-bar pills for
  MCP and audio; information messages fade after five seconds.
- Color themes: Graphite (default), Midnight, Game Boy, Synthwave and Paper (light), chosen
  from the palette menu in the top bar and remembered. Canvas editors and instrument colors
  follow the theme.
- Transport shows elapsed time and song length (`m:ss.t / m:ss`) next to the bar position,
  measured from the samples actually played.
- Instrument sound shaping (ADR 0006): pitch envelope (kicks, toms, timpani, lasers), delayed
  vibrato, unison with up to four detuned layers, and a resonant low/high/band-pass filter
  whose cutoff can follow the amplitude envelope. All default to off.
- A shared reverb room per song (size, damping) with a reverb send per instrument.
- Preset library in `assets/presets/` (orchestral, drums, chip, FM; 32 instruments), used by
  the desktop app's "Add instrument" menu and by MCP.
- MCP tools `preset_list`, `instrument_add_preset` and `arrangement_place_many` (a whole
  arrangement in one call and one undo step), bringing the total to 30.
- `export_wav` (MCP) reports the RMS level of the mix and the peak and RMS level of every
  track.
- Desktop instrument editor: envelope, filter, pitch sweep, vibrato, unison and reverb send
  controls; reverb room settings in the song settings.
- Project format migrations (`soundbit-formats/src/migrations/`).
- Logo and brand assets (`assets/brand/`): an eighth note dissolving into pixels, in Game Boy
  greens; new desktop app icons and favicon.
- Example songs `clash-of-banners` (orchestral battle theme) and `pixel-sunrise` (upbeat title-screen theme).
- Community files: `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`,
  `THIRD_PARTY_NOTICES.md`, issue and pull request templates.
- Release workflow: tagging `vX.Y.Z` builds installers for Linux (AppImage, .deb, .rpm),
  Windows (.msi, setup .exe) and macOS (universal .dmg), plus `soundbit` command-line
  archives, and attaches them to a draft release.

### Fixed

- MCP tools show workspace paths with `/` on every platform; on Windows they used `\`, unlike
  the paths agents write.

### Changed

- SoundBit is now licensed under the GNU GPL, version 3 or later (ADR 0007), instead of
  MIT OR Apache-2.0.
- Project files are written as `format_version` 2. Version 1 files still load (their
  instruments get sound shaping off); older builds cannot open version 2 files.
- MCP schema (additive, no fields removed): `instrument_add` and `instrument_update` accept
  `pitch_envelope`, `vibrato`, `unison`, `filter` and `reverb_send_percent`; `song_update`
  accepts `reverb_size` and `reverb_damping`; `song_get` and instrument views include the new
  settings. `instrument_update` with nothing to change is now a tool error.

[Unreleased]: https://github.com/RenasDemirbas/SoundBit/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/RenasDemirbas/SoundBit/releases/tag/v0.1.0
