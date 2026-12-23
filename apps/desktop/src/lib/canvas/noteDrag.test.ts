import { describe, expect, it } from 'vitest';

import { draggedLength, noteAt, noteEndAt, withLength } from './noteDrag';
import { rollGrid, rowOfPitch } from './pianoRoll';

const note = (pitch: number, start: number, length: number) => ({ pitch, start, length, velocity: 100 });
// 52 pixels of labels, then 20 pixels per step.
const grid = { ...rollGrid(20), cellWidth: 20 };
const xOf = (step: number): number => 52 + step * 20;
const yOf = (pitch: number): number => rowOfPitch(pitch) * 14 + 7;

describe('dragging note ends', () => {
  const notes = [note(60, 0, 4), note(60, 8, 4), note(64, 2, 4)];

  it('grabs a note just before its end', () => {
    expect(noteEndAt(grid, notes, xOf(4) - 3, yOf(60))).toBe(notes[0]);
    expect(noteEndAt(grid, notes, xOf(4) + 1, yOf(60))).toBeNull();
    expect(noteEndAt(grid, notes, xOf(2), yOf(60))).toBeNull();
    expect(noteEndAt(grid, notes, xOf(4) - 3, yOf(61))).toBeNull();
  });

  it('snaps to steps and goes past the bar', () => {
    expect(draggedLength(grid, notes, note(60, 8, 4), xOf(18) + 4, 16)).toBe(10);
    expect(draggedLength(grid, notes, note(60, 8, 4), xOf(9999), 16)).toBe(256);
    expect(draggedLength(grid, notes, note(60, 8, 4), 0, 16)).toBe(1);
  });

  it('stops at the next note of the same pitch', () => {
    expect(draggedLength(grid, notes, note(60, 0, 4), xOf(12), 16)).toBe(8);
    expect(draggedLength(grid, notes, note(64, 2, 4), xOf(12), 16)).toBe(10);
  });

  it('finds and changes notes', () => {
    expect(noteAt(notes, 9, 60)).toBe(notes[1]);
    expect(noteAt(notes, 5, 60)).toBeNull();
    expect(withLength(notes, note(60, 8, 4), 12)[1]?.length).toBe(12);
  });
});
