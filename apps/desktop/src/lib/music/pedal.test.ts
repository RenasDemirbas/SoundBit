import { describe, expect, it } from 'vitest';

import { spanAt, withSpan, withoutSpan } from './pedal';

describe('pedal spans', () => {
  const spans = [
    { start: 0, length: 4 },
    { start: 8, length: 8 },
  ];

  it('finds the span at a step', () => {
    expect(spanAt(spans, 3)).toBe(spans[0]);
    expect(spanAt(spans, 4)).toBeNull();
  });

  it('adds and stretches spans without overlaps', () => {
    expect(withSpan(spans, 5, 7, 16)[1]).toEqual({ start: 5, length: 2 });
    expect(withSpan(spans, 0, 12, 16)[0]).toEqual({ start: 0, length: 8 });
    expect(withSpan(spans, 8, 40, 16)[1]).toEqual({ start: 8, length: 32 });
    expect(withSpan(spans, 8, 0, 16)[1]).toEqual({ start: 8, length: 1 });
    expect(withSpan(spans, 8, 9999, 16)[1]).toEqual({ start: 8, length: 256 });
  });

  it('removes a span', () => {
    expect(withoutSpan(spans, 0)).toEqual([spans[1]]);
  });
});
