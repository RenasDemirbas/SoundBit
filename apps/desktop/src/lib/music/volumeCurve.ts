// The volume curve of a track: how to draw and edit it.

import type { VolumePoint } from '../ipc/types';
import { positionAt, stepOf } from './position';

/** Level in percent at a step. Points are sorted; without points it is 100. */
export function levelAt(points: VolumePoint[], stepsPerBar: number, step: number): number {
  const next = points.findIndex((point) => stepOf(point, stepsPerBar) > step);
  const from = points.at(next < 0 ? -1 : next - 1);
  const to = points[next];
  if (!from) return 100;
  if (!to) return from.percent;
  if (next === 0) return to.percent;
  const start = stepOf(from, stepsPerBar);
  return from.percent + ((to.percent - from.percent) * (step - start)) / (stepOf(to, stepsPerBar) - start);
}

/** The curve as corner points `[bars, percent]` from the start of the song to `bars`. */
export function curveCorners(points: VolumePoint[], stepsPerBar: number, bars: number): [number, number][] {
  const corners = points.map((point): [number, number] => [stepOf(point, stepsPerBar) / stepsPerBar, point.percent]);
  return [[0, levelAt(points, stepsPerBar, 0)], ...corners, [bars, points.at(-1)?.percent ?? 100]];
}

/** The point at a place given in bars, snapped to a multiple of `snap` steps. */
export function pointAt(bars: number, percent: number, stepsPerBar: number, snap: number): VolumePoint {
  return {
    ...positionAt(bars * stepsPerBar, stepsPerBar, snap),
    percent: Math.min(100, Math.max(0, Math.round(percent))),
  };
}
