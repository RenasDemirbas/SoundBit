<script lang="ts">
  import type { Song, TempoPoint } from '../ipc/types';
  import { stepOf, withPoint } from '../music/position';
  import { movedPoint, tempoAt, tempoCorners, tempoRange } from '../music/tempo';
  import { editor } from '../stores/editor.svelte';

  interface Props {
    song: Song;
    stepsPerBar: number;
    bars: number;
    barWidth: number;
    height: number;
    /** Index of the point whose values the track header shows. */
    selected: number | null;
  }
  let { song, stepsPerBar, bars, barWidth, height, selected = $bindable() }: Props = $props();

  /** The point being moved: the others, and the point at the start of the drag and now. */
  interface Drag {
    others: TempoPoint[];
    from: TempoPoint;
    now: TempoPoint;
    x: number;
    y: number;
    range: { low: number; high: number };
    added: boolean;
  }
  let drag = $state<Drag | null>(null);

  const bpm = $derived(song.timing.bpm);
  const points = $derived(drag ? withPoint(drag.others, drag.now) : song.tempo_points);
  const range = $derived(drag?.range ?? tempoRange(song.tempo_points, bpm));
  const stepWidth = $derived(barWidth / stepsPerBar);
  const yOf = (tempo: number): number => height - ((tempo - range.low) / (range.high - range.low)) * height;
  const corners = $derived(
    tempoCorners(points, bpm, stepsPerBar, bars * stepsPerBar)
      .map(([step, tempo]) => `${step * stepWidth},${yOf(tempo)}`)
      .join(' '),
  );

  const save = (next: TempoPoint[]): Promise<void> => editor.act({ kind: 'set_tempo_points', points: next });

  function onPointerDown(event: PointerEvent & { currentTarget: SVGSVGElement }): void {
    if (event.button !== 0) return;
    const index = Number((event.target as Element).getAttribute('data-point') ?? -1);
    let from = points[index];
    const others = points.filter((_, other) => other !== index);
    if (!from) {
      const beat = song.timing.steps_per_beat;
      const x = event.clientX - event.currentTarget.getBoundingClientRect().left;
      const step = Math.round(x / stepWidth / beat) * beat;
      const tempo = Math.round(tempoAt(points, bpm, stepsPerBar, step));
      from = { bar: Math.floor(step / stepsPerBar), step: step % stepsPerBar, bpm: tempo, change: 'jump' };
    }
    event.currentTarget.setPointerCapture(event.pointerId);
    drag = { others, from, now: from, x: event.clientX, y: event.clientY, range, added: index < 0 };
    selected = withPoint(others, from).indexOf(from);
  }

  function onPointerMove(event: PointerEvent): void {
    if (!drag) return;
    const by = { steps: (event.clientX - drag.x) / stepWidth, bpm: drag.y - event.clientY };
    const now = movedPoint(drag.from, by, stepsPerBar, event.shiftKey ? 1 : song.timing.steps_per_beat);
    // Points do not replace each other while one is dragged across.
    if (drag.others.some((other) => other.bar === now.bar && other.step === now.step)) return;
    drag.now = now;
    selected = withPoint(drag.others, now).findIndex((p) => p.bar === now.bar && p.step === now.step);
  }

  async function onPointerUp(): Promise<void> {
    if (!drag) return;
    const ended = drag;
    const { from, now, added } = drag;
    const moved = from.bar !== now.bar || from.step !== now.step || from.bpm !== now.bpm;
    if (moved || added) await save($state.snapshot(points));
    // The next drag may have begun while this one was saved.
    if (drag === ended) drag = null;
  }

  function onContextMenu(event: MouseEvent): void {
    event.preventDefault();
    const index = Number((event.target as Element).getAttribute('data-point') ?? -1);
    if (index < 0) return;
    selected = null;
    void save(points.filter((_, other) => other !== index));
  }
</script>

<svg
  width={bars * barWidth}
  {height}
  role="application"
  aria-label="Tempo curve"
  onpointerdown={onPointerDown}
  onpointermove={onPointerMove}
  onpointerup={onPointerUp}
  onpointercancel={() => (drag = null)}
  oncontextmenu={onContextMenu}
>
  <title>Click to add a tempo point and drag it. Shift: single steps. Right-click: remove.</title>
  <polyline points={corners} />
  {#each points as point, index (index)}
    <circle
      data-point={index}
      class:selected={index === selected}
      cx={stepOf(point, stepsPerBar) * stepWidth}
      cy={yOf(point.bpm)}
      r="5"
    />
    <text x={stepOf(point, stepsPerBar) * stepWidth + 8} y={Math.max(10, yOf(point.bpm) - 4)}>{point.bpm}</text>
  {/each}
</svg>

<style>
  svg {
    display: block;
    cursor: crosshair;
    touch-action: none;
    user-select: none;
  }

  polyline {
    fill: none;
    stroke: var(--accent);
    stroke-width: 1.5;
    pointer-events: none;
  }

  circle {
    fill: var(--panel);
    stroke: var(--accent);
    stroke-width: 2;
    cursor: grab;
  }

  circle.selected {
    fill: var(--accent);
  }

  text {
    fill: var(--text);
    font: 10px ui-monospace, monospace;
    pointer-events: none;
  }
</style>
