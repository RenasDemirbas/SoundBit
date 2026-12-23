import { describe, expect, it } from 'vitest';

import { withPoint } from './position';
import { curveCorners, levelAt, pointAt } from './volumeCurve';

const points = [
  { bar: 1, step: 0, percent: 40 },
  { bar: 2, step: 0, percent: 100 },
];

describe('volume curve', () => {
  it('is straight between points and constant outside', () => {
    expect([0, 16, 24, 32, 99].map((step) => levelAt(points, 16, step))).toEqual([40, 40, 70, 100, 100]);
    expect(levelAt([], 16, 5)).toBe(100);
  });

  it('is drawn from the start to the end', () => {
    expect(curveCorners(points, 16, 4)).toEqual([
      [0, 40],
      [1, 40],
      [2, 100],
      [4, 100],
    ]);
    expect(curveCorners([], 16, 4)).toEqual([
      [0, 100],
      [4, 100],
    ]);
  });
});

describe('editing volume points', () => {
  it('keeps points sorted and unique', () => {
    expect(withPoint(points, { bar: 1, step: 8, percent: 5 }).map((p) => p.percent)).toEqual([40, 5, 100]);
    expect(withPoint(points, { bar: 1, step: 0, percent: 5 }).map((p) => p.percent)).toEqual([5, 100]);
  });

  it('snaps to beats and stays in range', () => {
    expect(pointAt(1.3, 55.4, 16, 4)).toEqual({ bar: 1, step: 4, percent: 55 });
    expect(pointAt(1.3, 55.4, 16, 1)).toEqual({ bar: 1, step: 5, percent: 55 });
    expect(pointAt(-1, 140, 16, 4)).toEqual({ bar: 0, step: 0, percent: 100 });
  });
});
