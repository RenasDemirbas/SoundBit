// Changing the length of a note by dragging its end in the piano roll.

import type { Note } from '../ipc/types';
import { rowOfPitch } from './pianoRoll';
import type { Grid } from './grid';

/** Pixels before the end of a note in which a press grabs it. */
const GRAB_WIDTH = 7;
/** Longest note in bars, as in `MAX_HOLD_BARS` of the song model. */
const MAX_HOLD_BARS = 16;

/** The note that sounds at a step. */
export function noteAt(notes: Note[], step: number, pitch: number): Note | null {
  return notes.find((n) => n.pitch === pitch && n.start <= step && step < n.start + n.length) ?? null;
}

/** The note whose end is under the pointer. */
export function noteEndAt(grid: Grid, notes: Note[], x: number, y: number): Note | null {
  const row = Math.floor((y - grid.headerHeight) / grid.cellHeight);
  const distance = (note: Note): number => grid.labelWidth + (note.start + note.length) * grid.cellWidth - x;
  return notes.find((n) => rowOfPitch(n.pitch) === row && distance(n) > 0 && distance(n) <= GRAB_WIDTH) ?? null;
}

/** The length of `note` when its end is dragged to `x`: whole steps, up to the next same pitch. */
export function draggedLength(grid: Grid, notes: Note[], note: Note, x: number, stepsPerBar: number): number {
  const end = Math.round((x - grid.labelWidth) / grid.cellWidth);
  const next = notes.filter((n) => n.pitch === note.pitch && n.start > note.start).map((n) => n.start - note.start);
  return Math.max(1, Math.min(end - note.start, MAX_HOLD_BARS * stepsPerBar, ...next));
}

/** `notes` with a new length for one of them. */
export function withLength(notes: Note[], note: Note, length: number): Note[] {
  return notes.map((n) => (n.start === note.start && n.pitch === note.pitch ? { ...n, length } : n));
}
