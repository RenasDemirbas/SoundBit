//! Guidance for agents: server instructions and the `reference_get` content.

use serde_json::{Value, json};
use soundbit_app::model::limits::{
    MAX_BARS, MAX_HOLD_BARS, MAX_INSTRUMENTS, MAX_NOTES_PER_PATTERN, MAX_PATTERNS,
    MAX_TEMPO_POINTS, MAX_TRACKS, MAX_VOLUME_POINTS,
};
use soundbit_app::model::{ChipProfile, ScaleKind};

/// Sent to the client at connection time.
pub(crate) const INSTRUCTIONS: &str = "\
SoundBit composes 8-bit and 16-bit chiptune music. One song is open at a time; every change \
you make is undoable (history_undo) and is shown to the user as an 'AI:' step.

Song model:
- Instruments define a sound: a voice (pulse, triangle, sawtooth, sine, noise, wavetable, fm, \
flute, modal) plus envelope, volume and pan, and optional sound shaping: a pitch envelope (kicks, toms, \
timpani, lasers), vibrato, unison (detuned copies for strings and choirs), a resonant filter \
and a reverb send into the song's shared reverb room. preset_list offers ready-made \
instruments (orchestral strings, brass, choir, timpani, drum kit, chip leads, FM keys); \
instrument_add_preset adds one in a single call.
- A pattern is exactly ONE BAR of notes for one instrument. Steps are numbered from 0; a bar has \
steps_per_bar steps (default 16 = sixteenth notes in 4/4). Notes are written as names with an \
octave: C4 is middle C, F#3, Bb5. Length is in steps. Every note starts in the bar, but it may \
be held past the end for up to 16 bars: length 32 from step 0 lasts two bars without a new \
attack. The next bars of the track play along, and the note ends early where the same pitch \
starts again. Use it to tie flutes, strings and pads over bar lines.
- A pattern can also have a sustain pedal (pattern_set_pedal): notes that end while it is down \
ring on until it is lifted. For a piano, change it with every chord. Instruments with let_ring \
always ring and ignore it.
- Tracks are lanes. Placing a pattern on a track at a bar creates a clip; each bar of a track \
holds at most one pattern. Reuse patterns across bars for repetition.
- The tempo is song-wide. song_set_tempo adds points at which it jumps or glides to another \
value, e.g. a ritardando in the last two bars.
- A track can have a volume curve (track_set_volume_curve), which also shapes notes that already \
sound: swells of strings, fades in and out.
- An optional chip profile (nes, game_boy, c64, genesis) limits tracks, voices per track and \
notes at once (1 per track). Changes that break the profile are rejected with an explanation.

Workflow: reference_get (once) -> song_get or song_new -> preset_list + instrument_add_preset \
(or instrument_add) -> pattern_create -> track_add -> arrangement_place_many for the whole \
arrangement -> song_get to review -> mix_measure to balance the tracks -> export_wav to render \
audio -> song_save. Paths are relative to the workspace. Errors explain what to fix; read them and \
retry.";

/// Reference data about voices, profiles, scales and limits.
pub(crate) fn reference() -> Value {
    json!({
        "notes": {
            "format": "Letter A-G, optional # or b, octave number: C4 (middle C, MIDI 60), F#3, Bb5. Range C-1 to G9.",
            "timing": "start and length are in steps; a bar has steps_per_bar steps (steps_per_beat x beats_per_bar). start must be inside the bar; start + length may go past it.",
            "held_notes": "A note held past its bar keeps its envelope and vibrato running, plays along with the next clips of its track, and ends where the same pitch starts again on the track, at the loop end, or at its written length. Rests in the next bars do not stop it.",
            "velocity": "1-127, default 100.",
        },
        "tempo": "song_update bpm sets the tempo up to the first tempo point. song_set_tempo replaces all points. change 'jump': the new tempo starts at the point; 'glide': the tempo moves evenly from the previous point (or the song start) and arrives at the point. Slowing down over the last 2 of 32 bars: [{bar: 30, bpm: 90}, {bar: 32, bpm: 60, change: glide}]. For a seamless loop, return to the tempo of the loop start at its end.",
        "volume_curve": "Points of bar, step and percent (0-100) of the track volume, straight lines in between, constant before the first and after the last point. Scales dry sound and reverb send. Swell over two bars: [{bar: 8, percent: 40}, {bar: 10, percent: 100}]. Raise the track volume if a curve makes it too quiet overall. At a loop seam the level returns to that of the loop start within 10 ms.",
        "mixing": "mix_measure reports LUFS, peak and the share of time in which each track sounds, for the song and per section. Balance tracks by lufs, not by the rms of export_wav: rms averages over the whole song, so a track that plays rarely looks quieter than it is. export_wav with stems writes each track as its own file.",
        "voices": {
            "pulse": {"params": {"duty": ["eighth", "quarter", "half", "three_quarters"]}, "use": "NES/Game Boy leads and harmonies; quarter is the classic lead."},
            "triangle": {"params": {}, "use": "NES-style stepped triangle; basslines."},
            "sawtooth": {"params": {}, "use": "Bright, buzzy leads and pads (C64 style)."},
            "sine": {"params": {}, "use": "Pure tone; soft pads, sub bass."},
            "noise": {"params": {"mode": ["long", "short"]}, "use": "Drums. Long = hiss (snare, hats); short = metallic. Higher notes sound brighter: kick ~C3, snare ~A5, hats ~C8."},
            "wavetable": {"params": {"samples": "exactly 32 integers 0-15 (one waveform cycle)"}, "use": "Game Boy wave channel: custom timbres."},
            "fm": {
                "params": {
                    "algorithm": "0-7 operator routing (0 = 1>2>3>4 serial, 4 = two pairs, 7 = four parallel sines)",
                    "feedback": "0-7 self-modulation of operator 1",
                    "operators": "up to 4 objects: multiple 0-15, detune -3..3, total_level 0-127 (0 loudest), attack_rate/decay_rate/sustain_rate 0-31, sustain_level 0-15, release_rate 0-15",
                },
                "use": "Sega Genesis style: basses, bells, brass. Ignores the instrument envelope.",
            },
            "flute": {
                "params": {"brightness": "0-100 overtones", "breath": "0-100 air noise", "puff": "0-100 burst of air at the start"},
                "use": "Warm flutes and ocarinas; velocity changes the timbre. Not available in chip profiles. Notes C4-C7.",
            },
            "modal": {
                "params": {"model": "kalimba | guitar | piano", "brightness": "0-100, 50 natural", "decay": "0-100, 50 natural, +25 doubles the ringing time", "strike": "0-100 finger or hammer noise", "body": "0-100 wooden body"},
                "use": "Acoustic instruments that ring by themselves; velocity changes the timbre. Set let_ring for arpeggios and open strings. Uses only the envelope's release. Not available in chip profiles. Kalimba C4-C6, guitar E2-E5, piano A0-C8 (use pattern_set_pedal to change the pedal with the harmony instead of let_ring; brightness 20-30 gives a felt piano).",
            },
        },
        "pedal": "Spans of steps in a pattern. A span may last past the bar (up to 16 bars) but ends where the next one of the same instrument on the track starts. A new span at the step where the old one ends is a pedal change: old notes stop with their release time, notes struck there ring on. Works for every instrument without let_ring; short release_ms make changes clean.",
        "envelope": "attack_ms, decay_ms, release_ms 0-10000; sustain_percent 0-100.",
        "sound_shaping": {
            "pitch_envelope": "semitones -48..48 (start offset, glides to the note) + time_ms. Kick: sine, +36 over 50 ms, play C2. Tom: +12 over 120 ms. Timpani: +5 over 90 ms.",
            "vibrato": "depth_cents 0-100, rate_hz 0.1-20, delay_ms, fade_ms (grows in), loudness_percent 0-50. Strings: 10-20 cents, 5-6 Hz, 150-300 ms delay. Flute: 12 cents, 5 Hz, 250 ms delay, 500 ms fade, 8 % loudness.",
            "unison": "voices 1-4, detune_cents 0-50 (outermost copies). Strings: 3 voices, 12-15 cents. Supersaw: 4 voices, 25 cents. Noise ignores it.",
            "filter": "mode off/low_pass/high_pass/band_pass, cutoff_hz 20-20000, resonance_percent 0-100, envelope_semitones -72..72 (cutoff follows the amplitude envelope). Soft strings: saw + low_pass 3000. Acid bass: low_pass 300, resonance 75, envelope 40.",
            "humanize": "pitch_cents, volume_percent, timing_ms, each 0-50: small deviations from note to note, the same in every render. Acoustic instruments: volume 10, timing 12; pitch 3-5 for winds and strings only.",
            "reverb": "reverb_send_percent 0-100 per instrument into one shared room; song_update reverb_size and reverb_damping shape the room. Orchestral: room 60-80, sends 25-50; keep kicks and basses dry.",
        },
        "presets": "Call preset_list for ready-made instruments; their descriptions say which octaves or drum notes to use.",
        "chip_profiles": chip_profiles(),
        "scales": ScaleKind::ALL.iter().map(|kind| json!({"kind": kind, "intervals": kind.intervals()})).collect::<Vec<_>>(),
        "limits": {
            "instruments": MAX_INSTRUMENTS,
            "patterns": MAX_PATTERNS,
            "tracks": MAX_TRACKS,
            "notes_per_pattern": MAX_NOTES_PER_PATTERN,
            "bars": MAX_BARS,
            "bars_a_note_can_be_held": MAX_HOLD_BARS,
            "tempo_points": MAX_TEMPO_POINTS,
            "volume_points_per_track": MAX_VOLUME_POINTS,
            "bpm": "20-400",
            "steps_per_beat": "1-16",
            "beats_per_bar": "1-16",
        },
    })
}

fn chip_profiles() -> Vec<Value> {
    ChipProfile::ALL
        .iter()
        .map(|profile| {
            let channels = profile.channels().map(|channels| {
                channels
                    .iter()
                    .enumerate()
                    .map(|(index, channel)| {
                        json!({
                            "track": index + 1,
                            "name": channel.name,
                            "voices": channel.voices,
                            "notes_at_once": channel.polyphony,
                        })
                    })
                    .collect::<Vec<_>>()
            });
            json!({"profile": profile, "name": profile.name(), "channels": channels})
        })
        .collect()
}
