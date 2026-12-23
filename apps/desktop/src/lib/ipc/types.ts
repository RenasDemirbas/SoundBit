// Types mirrored from the Rust side. The song uses the project-file JSON shape produced by
// `soundbit-core`; the rest mirrors `src-tauri/src/dto.rs` and `commands/action.rs`.

export type ChipProfile = 'free' | 'nes' | 'game_boy' | 'c64' | 'genesis';

export type ScaleKind =
  | 'chromatic'
  | 'major'
  | 'natural_minor'
  | 'harmonic_minor'
  | 'melodic_minor'
  | 'dorian'
  | 'phrygian'
  | 'lydian'
  | 'mixolydian'
  | 'locrian'
  | 'major_pentatonic'
  | 'minor_pentatonic'
  | 'blues'
  | 'whole_tone';

export type DutyCycle = 'eighth' | 'quarter' | 'half' | 'three_quarters';
export type NoiseMode = 'long' | 'short';

export interface FmOperator {
  multiple: number;
  detune: number;
  total_level: number;
  attack_rate: number;
  decay_rate: number;
  sustain_rate: number;
  sustain_level: number;
  release_rate: number;
}

/** All in percent: overtones, breath noise and the puff of air at the start of a note. */
export interface FluteSettings {
  brightness: number;
  breath: number;
  puff: number;
}

export type ModalModel = 'kalimba' | 'guitar' | 'piano';

/** An acoustic instrument; the numbers are in percent and 50 is natural. */
export interface ModalSettings {
  model: ModalModel;
  brightness: number;
  decay: number;
  strike: number;
  body: number;
}

export type Voice =
  | { type: 'pulse'; duty: DutyCycle }
  | { type: 'triangle' }
  | { type: 'sawtooth' }
  | { type: 'sine' }
  | { type: 'noise'; mode: NoiseMode }
  | { type: 'wavetable'; samples: number[] }
  | { type: 'fm'; algorithm: number; feedback: number; operators: FmOperator[] }
  | ({ type: 'flute' } & FluteSettings)
  | ({ type: 'modal' } & ModalSettings);

export type VoiceKind = Voice['type'];

export interface Envelope {
  attack: number;
  decay: number;
  sustain: number;
  release: number;
}

/** Pitch glide at note start: `semitones` away, gliding to the note over `time` ms. */
export interface PitchEnvelope {
  semitones: number;
  time: number;
}

/** `depth` in cents, `rate` in tenths of a hertz, `delay` and `fade` in ms, `loudness` in percent. */
export interface Vibrato {
  depth: number;
  rate: number;
  delay: number;
  fade: number;
  loudness: number;
}

/** `voices` copies, outermost detuned by `detune` cents. */
export interface Unison {
  voices: number;
  detune: number;
}

export type FilterMode = 'off' | 'low_pass' | 'high_pass' | 'band_pass';

/** `cutoff` in Hz, `resonance` in percent, `envelope_depth` in semitones. */
export interface Filter {
  mode: FilterMode;
  cutoff: number;
  resonance: number;
  envelope_depth: number;
}

/** Largest deviations from note to note: `pitch` in cents, `volume` in percent, `timing` in ms. */
export interface Humanize {
  pitch: number;
  volume: number;
  timing: number;
}

export interface Instrument {
  id: number;
  name: string;
  voice: Voice;
  envelope: Envelope;
  pitch_envelope: PitchEnvelope;
  vibrato: Vibrato;
  unison: Unison;
  filter: Filter;
  volume: number;
  pan: number;
  reverb_send: number;
  let_ring: boolean;
  humanize: Humanize;
}

export interface Note {
  pitch: number;
  start: number;
  length: number;
  velocity: number;
}

/** The sustain pedal is down for `length` steps, maybe beyond the end of the bar. */
export interface PedalSpan {
  start: number;
  length: number;
}

export interface Pattern {
  id: number;
  name: string;
  instrument: number;
  notes: Note[];
  pedal: PedalSpan[];
}

export interface Clip {
  bar: number;
  pattern: number;
}

/** A level in percent of the track's volume, reached at a step of a bar. */
export interface VolumePoint {
  bar: number;
  step: number;
  percent: number;
}

export interface Track {
  id: number;
  name: string;
  muted: boolean;
  volume: number;
  volume_curve: VolumePoint[];
  clips: Clip[];
}

/** `glide` moves evenly from the previous point to this one, `jump` changes at the point. */
export interface TempoPoint {
  bar: number;
  step: number;
  bpm: number;
  change: 'jump' | 'glide';
}

export interface Song {
  meta: { title: string; author: string; description: string };
  timing: { bpm: number; steps_per_beat: number; beats_per_bar: number; swing: number };
  tempo_points: TempoPoint[];
  scale: { root: number; kind: ScaleKind };
  chip_profile: ChipProfile;
  reverb: { size: number; damping: number };
  instruments: Instrument[];
  patterns: Pattern[];
  tracks: Track[];
  loop_range: { start: number; end: number } | null;
}

/** A note that sounds beyond its bar; `end` is in bars from the start of the song. */
export interface HeldNote {
  track: number;
  bar: number;
  pattern: number;
  pitch: number;
  end: number;
}

export interface EditorState {
  editor_id: number;
  revision: number;
  song: Song;
  steps_per_bar: number;
  length_bars: number;
  length_seconds: number;
  scale_classes: number[];
  channels: (string | null)[];
  problems: string[];
  held_notes: HeldNote[];
  undo: string | null;
  redo: string | null;
  file: string | null;
  modified: boolean;
}

export interface Environment {
  audio_device: string | null;
  audio_error: string | null;
  mcp_url: string | null;
  mcp_error: string | null;
  workspace: string;
}

/** A built-in instrument preset, mirrored by `PresetInfo` in `commands/presets.rs`. */
export interface PresetInfo {
  id: string;
  name: string;
  category: string;
  description: string;
  voice: VoiceKind;
}

/** What to export: the song with its tail, a seamless loop, or everything up to and including the loop. */
export type ExportMode = 'song' | 'loop' | 'intro_and_loop';

/** Loudness in LUFS and peak in dBFS, `null` for silence, and the share of time it sounds. */
export interface Level {
  lufs: number | null;
  peak: number | null;
  sounding: number;
}

/** Measured levels: the mix first, then every track that is not muted. */
export interface LevelReport {
  sections: [start: number, end: number][];
  rows: { name: string; song: Level; sections: Level[] }[];
}

export interface PlaybackState {
  playing: boolean;
  position_bars: number | null;
  position_seconds: number | null;
}

/** One edit, mirrored by `Action` in `commands/action.rs`. */
export type Action =
  | {
      kind: 'update_song';
      title?: string;
      bpm?: number;
      steps_per_beat?: number;
      beats_per_bar?: number;
      swing?: number;
      chip_profile?: ChipProfile;
      scale_root?: number;
      scale_kind?: ScaleKind;
      reverb_size?: number;
      reverb_damping?: number;
      loop_start?: number;
      loop_end?: number;
      clear_loop?: boolean;
    }
  | { kind: 'set_tempo_points'; points: TempoPoint[] }
  | { kind: 'add_instrument'; name: string; voice: Voice }
  | { kind: 'add_preset'; preset: string }
  | ({ kind: 'update_instrument'; id: number } & InstrumentChanges)
  | { kind: 'remove_instrument'; id: number }
  | { kind: 'create_pattern'; name: string; instrument: number }
  | { kind: 'update_pattern'; id: number; name?: string; instrument?: number }
  | { kind: 'duplicate_pattern'; id: number }
  | { kind: 'remove_pattern'; id: number }
  | { kind: 'transpose_pattern'; id: number; semitones: number }
  | { kind: 'toggle_note'; pattern: number; start: number; pitch: number; length: number }
  | { kind: 'resize_note'; pattern: number; start: number; pitch: number; length: number }
  | { kind: 'set_pedal'; pattern: number; spans: PedalSpan[] }
  | { kind: 'add_track'; name: string }
  | { kind: 'update_track'; id: number; name?: string; muted?: boolean; volume?: number }
  | { kind: 'set_volume_curve'; track: number; points: VolumePoint[] }
  | { kind: 'remove_track'; id: number }
  | { kind: 'set_clip'; track: number; bar: number; pattern: number | null };

/** Instrument fields the editor can change; groups are sent whole. */
export interface InstrumentChanges {
  name?: string;
  voice?: Voice;
  envelope?: Envelope;
  pitch_envelope?: PitchEnvelope;
  vibrato?: Vibrato;
  unison?: Unison;
  filter?: Filter;
  volume?: number;
  pan?: number;
  reverb_send?: number;
  let_ring?: boolean;
  humanize?: Humanize;
}
