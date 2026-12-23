import { describe, expect, it } from 'vitest';

import { keepSelection } from './selection';

const items = [{ id: 4 }, { id: 7 }];

describe('selection after a change', () => {
  it('stays on an item that still exists', () => {
    expect(keepSelection(items, 7)).toBe(7);
  });

  it('falls back to the first item', () => {
    expect(keepSelection(items, 9)).toBe(4);
    expect(keepSelection(items, null)).toBe(4);
    expect(keepSelection([], 9)).toBe(null);
  });

  it('stays empty only when the user cleared it', () => {
    expect(keepSelection(items, null, true)).toBe(null);
    expect(keepSelection(items, 9, true)).toBe(4);
  });
});
