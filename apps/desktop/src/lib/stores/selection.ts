// Which item stays selected when the song changes.

/**
 * Keeps `selected` while it still exists and falls back to the first item otherwise. With
 * `cleared`, the user has emptied the selection on purpose, so an empty one stays empty.
 */
export function keepSelection(items: { id: number }[], selected: number | null, cleared = false): number | null {
  if (selected === null && cleared) return null;
  if (items.some((item) => item.id === selected)) return selected;
  return items[0]?.id ?? null;
}
