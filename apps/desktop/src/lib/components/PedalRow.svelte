<script lang="ts">
  import type { Grid } from '../canvas/grid';
  import type { Pattern, PedalSpan } from '../ipc/types';
  import { spanAt, withSpan, withoutSpan } from '../music/pedal';
  import { editor } from '../stores/editor.svelte';

  interface Props {
    pattern: Pattern;
    /** The grid of the piano roll above, so that steps line up. */
    grid: Grid;
    stepsPerBar: number;
  }
  const { pattern, grid, stepsPerBar }: Props = $props();

  /** Pixels before the end of a span in which a press grabs it. */
  const GRAB_WIDTH = 7;

  /** The span being drawn or stretched, and where the press began. */
  let drag = $state<{ start: number; end: number; moved: boolean; existing: boolean } | null>(null);

  const rings = $derived(editor.song?.instruments.find((i) => i.id === pattern.instrument)?.let_ring ?? false);
  const spans = $derived(drag ? withSpan(pattern.pedal, drag.start, drag.end, stepsPerBar) : pattern.pedal);

  /** Steps of a span that the grid shows; the rest is given as a number. */
  const visible = (span: PedalSpan): number => Math.min(span.length, grid.columns - span.start);

  function set(next: PedalSpan[]): Promise<void> {
    return editor.act({ kind: 'set_pedal', pattern: pattern.id, spans: next });
  }

  function onPointerDown(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (event.button !== 0) return;
    const x = event.clientX - event.currentTarget.getBoundingClientRect().left;
    const step = Math.floor(x / grid.cellWidth);
    if (step < 0) return;
    const span = spanAt(pattern.pedal, step);
    if (!span && step >= stepsPerBar) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const end = span ? span.start + span.length : step + 1;
    const nearEnd = !span || Math.min(end, grid.columns) * grid.cellWidth - x <= GRAB_WIDTH;
    if (nearEnd) drag = { start: span?.start ?? step, end, moved: false, existing: !!span };
    else if (span) void set(withoutSpan(pattern.pedal, span.start));
  }

  function onPointerMove(event: PointerEvent & { currentTarget: HTMLElement }): void {
    if (!drag) return;
    const x = event.clientX - event.currentTarget.getBoundingClientRect().left;
    const end = Math.max(drag.start + 1, drag.existing ? Math.round(x / grid.cellWidth) : Math.ceil(x / grid.cellWidth));
    if (end !== drag.end) drag = { ...drag, end, moved: true };
  }

  async function onPointerUp(): Promise<void> {
    if (!drag) return;
    const ended = drag;
    const next = drag.existing && !drag.moved ? withoutSpan(pattern.pedal, drag.start) : spans;
    await set($state.snapshot(next));
    // The next drag may have begun while this one was saved.
    if (drag === ended) drag = null;
  }

  /** Presses the pedal once for the whole bar, or removes it. */
  function toggleBar(): void {
    void set(pattern.pedal.length ? [] : [{ start: 0, length: stepsPerBar }]);
  }
</script>

<div class="pedal" class:unused={rings} title={rings ? 'This instrument rings on, so the pedal has no effect' : undefined}>
  <button
    style:width={`${grid.labelWidth - 2}px`}
    onclick={toggleBar}
    title={pattern.pedal.length ? 'Remove the pedal' : 'Hold the pedal for the whole bar'}>Pedal</button
  >
  <div
    class="lane"
    role="application"
    aria-label="Sustain pedal"
    title={rings ? undefined : 'Drag to hold the pedal, drag its end to change it, click to remove it'}
    style:width={`${grid.columns * grid.cellWidth}px`}
    style:background-size={`${grid.cellWidth}px 100%`}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={() => (drag = null)}
  >
    {#each spans as span (span.start)}
      {@const beyond = span.length - visible(span)}
      <span
        class="span"
        class:beyond={beyond > 0}
        style:left={`${span.start * grid.cellWidth}px`}
        style:width={`${visible(span) * grid.cellWidth - 2}px`}>{beyond > 0 ? `+${beyond} ›` : ''}</span
      >
    {/each}
  </div>
</div>

<style>
  .pedal {
    position: sticky;
    bottom: 0;
    display: flex;
    gap: 2px;
    width: max-content;
    padding-top: 4px;
    background: var(--panel);
  }

  .pedal.unused > * {
    opacity: 0.45;
  }

  button {
    flex: none;
    padding: 0;
    font-size: 10px;
    line-height: 16px;
  }

  .lane {
    position: relative;
    flex: none;
    height: 18px;
    cursor: crosshair;
    touch-action: none;
    background-color: var(--bg);
    background-image: linear-gradient(to right, var(--grid-line) 1px, transparent 1px);
  }

  /* The left edge marks where the pedal goes down, so that changes between spans are visible. */
  .span {
    position: absolute;
    top: 3px;
    bottom: 3px;
    box-sizing: border-box;
    border-left: 3px solid var(--accent-2);
    border-right: 3px solid var(--accent-2);
    border-radius: 2px;
    background: color-mix(in srgb, var(--accent-2) 40%, transparent);
    font: 10px/12px ui-monospace, monospace;
    text-align: right;
    pointer-events: none;
    white-space: nowrap;
  }

  .span.beyond {
    border-right-color: transparent;
  }
</style>
