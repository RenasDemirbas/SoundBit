import { describe, expect, it } from 'vitest';

import type { TempoPoint } from '../ipc/types';
import { withPoint } from './position';
import { movedPoint, tempoAt, tempoCorners, tempoRange } from './tempo';

const point = (bar: number, step: number, bpm: number, change: 'jump' | 'glide'): TempoPoint => ({
  bar,
  step,
  bpm,
  change,
});

describe('tempo curve', () => {
  const points = [point(1, 0, 100, 'jump'), point(2, 0, 60, 'glide')];

  it('jumps and glides like the song model', () => {
    const at = (step: number): number => tempoAt(points, 120, 16, step);
    expect([at(0), at(15), at(16), at(24), at(32), at(500)]).toEqual([120, 120, 100, 80, 60, 60]);
    expect(tempoAt([point(1, 0, 60, 'glide')], 120, 16, 8)).toBe(90);
  });

  it('has a corner for every change', () => {
    expect(tempoCorners(points, 120, 16, 64)).toEqual([[0, 120], [16, 120], [16, 100], [32, 60], [64, 60]]);
  });

  it('leaves room above and below', () => {
    expect(tempoRange(points, 120)).toEqual({ low: 45, high: 135 });
  });
});

describe('editing tempo points', () => {
  it('keeps points sorted and unique', () => {
    const points = withPoint([point(2, 0, 90, 'jump')], point(0, 4, 80, 'jump'));
    expect(points.map((p) => p.bar)).toEqual([0, 2]);
    expect(withPoint(points, point(2, 0, 70, 'glide'))).toHaveLength(2);
  });

  it('moves in whole beats and stays in range', () => {
    const start = point(1, 0, 100, 'jump');
    expect(movedPoint(start, { steps: 21, bpm: -12.4 }, 16, 4)).toEqual(point(2, 4, 88, 'jump'));
    expect(movedPoint(start, { steps: -99, bpm: 999 }, 16, 4)).toEqual(point(0, 0, 400, 'jump'));
  });
});
