// Places in the song, for tempo changes and volume curves.

/** A step of a bar, both counted from 0. */
export interface SongPosition {
  bar: number;
  step: number;
}

/** Steps from the start of the song to a point. */
export const stepOf = (point: SongPosition, stepsPerBar: number): number => point.bar * stepsPerBar + point.step;

/** The place `step` steps from the start of the song, snapped to a multiple of `snap`. */
export function positionAt(step: number, stepsPerBar: number, snap: number): SongPosition {
  const snapped = Math.max(0, Math.round(step / snap) * snap);
  return { bar: Math.floor(snapped / stepsPerBar), step: snapped % stepsPerBar };
}

/** `points` with one more. If its place is taken, it replaces the point there. */
export function withPoint<P extends SongPosition>(points: P[], point: P): P[] {
  const others = points.filter((other) => other.bar !== point.bar || other.step !== point.step);
  return [...others, point].sort((a, b) => a.bar - b.bar || a.step - b.step);
}
