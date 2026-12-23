<script lang="ts">
  import { BAR_WIDTH, TRACK_HEIGHT } from '../canvas/arrangement';
  import type { Track, VolumePoint } from '../ipc/types';
  import { withPoint } from '../music/position';
  import { curveCorners, pointAt } from '../music/volumeCurve';
  import { editor } from '../stores/editor.svelte';

  interface Props {
    track: Track;
    row: number;
    bars: number;
    stepsPerBar: number;
    stepsPerBeat: number;
    /** Whether the mouse edits this curve instead of the clips below it. */
    editing: boolean;
  }
  let { track, row, bars, stepsPerBar, stepsPerBeat, editing }: Props = $props();

  /** Room above 100 % and below 0 %, so points at the edge can be grabbed. */
  const MARGIN = 6;

  /** The point being moved: the other points, and where it was and is now. */
  let drag = $state<{ others: VolumePoint[]; from: VolumePoint | null; now: VolumePoint } | null>(null);

  const points = $derived(drag ? withPoint(drag.others, drag.now) : track.volume_curve);
  const xOf = (point: VolumePoint): number => (point.bar + point.step / stepsPerBar) * BAR_WIDTH;
  const yOf = (percent: number): number => MARGIN + (1 - percent / 100) * (TRACK_HEIGHT - 2 * MARGIN);
  const line = $derived(
    curveCorners(points, stepsPerBar, bars)
      .map(([bar, percent]) => `${bar * BAR_WIDTH},${yOf(percent)}`)
      .join(' '),
  );

  const save = (next: VolumePoint[]): Promise<void> =>
    editor.act({ kind: 'set_volume_curve', track: track.id, points: next });

  const hitIndex = (event: MouseEvent): number =>
    Number((event.target as Element).getAttribute('data-point') ?? -1);

  function pointUnder(event: PointerEvent & { currentTarget: SVGSVGElement }): VolumePoint {
    const box = event.currentTarget.getBoundingClientRect();
    const percent = (1 - (event.clientY - box.top - MARGIN) / (TRACK_HEIGHT - 2 * MARGIN)) * 100;
    const snap = event.shiftKey ? 1 : stepsPerBeat;
    return pointAt((event.clientX - box.left) / BAR_WIDTH, percent, stepsPerBar, snap);
  }

  function onPointerDown(event: PointerEvent & { currentTarget: SVGSVGElement }): void {
    if (event.button !== 0) return;
    event.currentTarget.setPointerCapture(event.pointerId);
    const hit = hitIndex(event);
    const from = points[hit] ?? null;
    drag = { others: points.filter((_, index) => index !== hit), from, now: from ?? pointUnder(event) };
  }

  function onPointerMove(event: PointerEvent & { currentTarget: SVGSVGElement }): void {
    if (!drag) return;
    const now = pointUnder(event);
    // Points do not replace each other while one is dragged across.
    if (!drag.others.some((other) => other.bar === now.bar && other.step === now.step)) drag.now = now;
  }

  async function onPointerUp(): Promise<void> {
    if (!drag) return;
    const ended = drag;
    const { from, now } = drag;
    const same = from?.bar === now.bar && from.step === now.step && from.percent === now.percent;
    if (!same) await save($state.snapshot(points));
    // The next drag may have begun while this one was saved.
    if (drag === ended) drag = null;
  }

  function onContextMenu(event: MouseEvent): void {
    event.preventDefault();
    const hit = hitIndex(event);
    if (hit >= 0) void save(points.filter((_, index) => index !== hit));
  }
</script>

{#if editing || track.volume_curve.length > 0}
  <svg
    class:editing
    width={bars * BAR_WIDTH}
    height={TRACK_HEIGHT}
    style:top={`${row * TRACK_HEIGHT}px`}
    role="application"
    aria-label={`Volume curve of ${track.name}`}
    onpointerdown={onPointerDown}
    onpointermove={onPointerMove}
    onpointerup={onPointerUp}
    onpointercancel={() => (drag = null)}
    oncontextmenu={onContextMenu}
  >
    {#if editing}
      <title>Click to add a point and drag it. Shift: single steps. Right-click: remove.</title>
    {/if}
    <polyline points={line} />
    {#if editing}
      {#each points as point, index (index)}
        <circle data-point={index} cx={xOf(point)} cy={yOf(point.percent)} r="5" />
        <text x={xOf(point) + 8} y={Math.max(10, yOf(point.percent) + 3)}>{point.percent} %</text>
      {/each}
    {/if}
  </svg>
{/if}

<style>
  svg {
    position: absolute;
    left: 0;
    pointer-events: none;
    touch-action: none;
    user-select: none;
  }

  svg.editing {
    background: color-mix(in srgb, var(--bg) 55%, transparent);
    cursor: crosshair;
    pointer-events: auto;
  }

  polyline {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5;
    opacity: 0.75;
    pointer-events: none;
  }

  .editing polyline {
    opacity: 1;
  }

  circle {
    fill: var(--panel);
    stroke: var(--accent);
    stroke-width: 2;
    cursor: grab;
  }

  text {
    fill: var(--text);
    font: 10px ui-monospace, monospace;
    pointer-events: none;
  }
</style>
