import { describe, expect, it } from 'vitest';

import { MAX_STEP_WIDTH, MIN_STEP_WIDTH, pitchAtRow, rollGrid, rowOfPitch, stepsPastBar } from './pianoRoll';

describe('piano roll grid', () => {
  it('fills the available width', () => {
    expect(rollGrid(16, 52 + 2 + 16 * 40).cellWidth).toBe(40);
  });

  it('stays readable when narrow or wide', () => {
    expect(rollGrid(16, 100).cellWidth).toBe(MIN_STEP_WIDTH);
    expect(rollGrid(16, 10_000).cellWidth).toBe(MAX_STEP_WIDTH);
  });

  it('leaves room after the bar for held notes', () => {
    const note = (start: number, length: number) => ({ pitch: 60, start, length, velocity: 100 });
    expect(stepsPastBar([], 16, 4)).toBe(4);
    expect(stepsPastBar([note(0, 16)], 16, 4)).toBe(4);
    expect(stepsPastBar([note(12, 9)], 16, 4)).toBe(12);
    expect(stepsPastBar([note(0, 4096)], 256, 16)).toBe(256);
  });

  it('maps rows and pitches both ways', () => {
    expect(pitchAtRow(rowOfPitch(60))).toBe(60);
  });
});
