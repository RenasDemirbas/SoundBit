// Editing the times at which the sustain pedal is down in a pattern.

import type { PedalSpan } from '../ipc/types';

/** Longest span in bars, as in `MAX_PEDAL_BARS` of the song model. */
const MAX_PEDAL_BARS = 16;

/** The span that covers a step. */
export function spanAt(spans: PedalSpan[], step: number): PedalSpan | null {
  return spans.find((span) => span.start <= step && step < span.start + span.length) ?? null;
}

/** `spans` with one that is down from `start` to `end`, or as far as the next span allows. */
export function withSpan(spans: PedalSpan[], start: number, end: number, stepsPerBar: number): PedalSpan[] {
  const others = spans.filter((span) => span.start !== start);
  const next = Math.min(...others.filter((span) => span.start > start).map((span) => span.start));
  const length = Math.max(1, Math.min(end, next, start + MAX_PEDAL_BARS * stepsPerBar) - start);
  return [...others, { start, length }].sort((a, b) => a.start - b.start);
}

/** `spans` without the one that starts at `start`. */
export function withoutSpan(spans: PedalSpan[], start: number): PedalSpan[] {
  return spans.filter((span) => span.start !== start);
}
