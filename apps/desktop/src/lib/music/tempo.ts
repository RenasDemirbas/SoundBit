// The tempo curve: where the tempo changes, and how to draw and edit it.

import type { TempoPoint } from '../ipc/types';

/** Slowest and fastest tempo of the song model. */
export const MIN_BPM = 20;
export const MAX_BPM = 400;

/** Steps from the start of the song to a point. */
export const stepOf = (point: { bar: number; step: number }, stepsPerBar: number): number =>
  point.bar * stepsPerBar + point.step;

/** The tempo at a step. `bpm` applies before the first point; points are sorted. */
export function tempoAt(points: TempoPoint[], bpm: number, stepsPerBar: number, step: number): number {
  let from = { step: 0, bpm };
  for (const point of points) {
    const at = stepOf(point, stepsPerBar);
    if (at > step) {
      if (point.change === 'jump') return from.bpm;
      return from.bpm + ((point.bpm - from.bpm) * (step - from.step)) / (at - from.step);
    }
    from = { step: at, bpm: point.bpm };
  }
  return from.bpm;
}

/** Tempos to show at the bottom and top, with room to drag beyond the current ones. */
export function tempoRange(points: TempoPoint[], bpm: number): { low: number; high: number } {
  const tempos = [bpm, ...points.map((point) => point.bpm)];
  return { low: Math.max(0, Math.min(...tempos) - 15), high: Math.max(...tempos) + 15 };
}

/** The curve as corner points `[step, bpm]`, ending at `lastStep`. */
export function tempoCorners(
  points: TempoPoint[],
  bpm: number,
  stepsPerBar: number,
  lastStep: number,
): [number, number][] {
  const corners: [number, number][] = [[0, bpm]];
  let current = bpm;
  for (const point of points) {
    const step = stepOf(point, stepsPerBar);
    if (point.change === 'jump') corners.push([step, current]);
    corners.push([step, point.bpm]);
    current = point.bpm;
  }
  corners.push([lastStep, current]);
  return corners;
}

/** `points` with one more. If its place is taken, it replaces the point there. */
export function withPoint(points: TempoPoint[], point: TempoPoint): TempoPoint[] {
  const others = points.filter((other) => other.bar !== point.bar || other.step !== point.step);
  return [...others, point].sort((a, b) => a.bar - b.bar || a.step - b.step);
}

/** A point moved by some steps and beats per minute, snapped to a multiple of `snap` steps. */
export function movedPoint(
  point: TempoPoint,
  by: { steps: number; bpm: number },
  stepsPerBar: number,
  snap: number,
): TempoPoint {
  const step = Math.max(0, Math.round((stepOf(point, stepsPerBar) + by.steps) / snap) * snap);
  return {
    ...point,
    bar: Math.floor(step / stepsPerBar),
    step: step % stepsPerBar,
    bpm: Math.min(MAX_BPM, Math.max(MIN_BPM, Math.round(point.bpm + by.bpm))),
  };
}
