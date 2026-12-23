<script lang="ts">
  import { arrangementGrid, clipLook, drawArrangement, type ClipLook } from '../canvas/arrangement';
  import { clipAction } from '../canvas/clipAction';
  import { cellAt, prepareCanvas, type Cell } from '../canvas/grid';
  import type { Track } from '../ipc/types';
  import { editor } from '../stores/editor.svelte';
  import { transport } from '../stores/transport.svelte';
  import { theme } from '../theme/theme.svelte';
  import VolumeCurve from './VolumeCurve.svelte';

  interface Props {
    /** Bars to show. */
    bars: number;
    /** The track whose volume curve the mouse edits. */
    curveTrack: number | null;
  }
  const { bars, curveTrack }: Props = $props();

  let canvas = $state<HTMLCanvasElement>();
  let hover = $state<Cell | null>(null);
  const editorState = $derived(editor.state);
  const song = $derived(editorState?.song);
  const tracks = $derived(song?.tracks ?? []);
  const held = $derived(editorState?.held_notes ?? []);
  const grid = $derived(arrangementGrid(bars, tracks.length));

  const colorOf = (instrument: number): string =>
    theme.instrumentColor(song?.instruments.findIndex((i) => i.id === instrument) ?? 0);

  const looks = $derived.by(() => {
    // Rebuilt from scratch on every change and never mutated afterwards, so it needs no reactivity.
    // eslint-disable-next-line svelte/prefer-svelte-reactivity
    const map = new Map<number, ClipLook>();
    for (const pattern of song?.patterns ?? []) {
      map.set(pattern.id, clipLook(pattern.name, colorOf(pattern.instrument), pattern.notes));
    }
    return map;
  });

  $effect(() => {
    const context = canvas && editorState ? prepareCanvas(canvas, grid) : null;
    if (!context || !editorState) return;
    drawArrangement(context, {
      grid,
      tracks,
      looks,
      stepsPerBar: editorState.steps_per_bar,
      held,
      selectedPattern: editor.selectedPattern,
      hover,
      loop: editorState.song.loop_range,
      playBars: transport.position,
      colors: theme.current.canvas,
    });
  });

  function setClip(track: Track, bar: number, pattern: number | null): void {
    void editor.act({ kind: 'set_clip', track: track.id, bar, pattern });
  }

  function onClick(event: MouseEvent): void {
    const cell = cellAt(grid, event.offsetX, event.offsetY);
    const track = cell ? tracks[cell.row] : undefined;
    if (!cell || !track) return;
    const current = track.clips.find((clip) => clip.bar === cell.column)?.pattern ?? null;
    const action = clipAction(current, editor.selectedPattern, event.altKey);
    if (action.kind === 'select') editor.selectedPattern = action.pattern;
    else if (action.kind === 'place') setClip(track, cell.column, action.pattern);
    else if (action.kind === 'clear') setClip(track, cell.column, null);
  }

  function onContextMenu(event: MouseEvent): void {
    event.preventDefault();
    const cell = cellAt(grid, event.offsetX, event.offsetY);
    const track = cell ? tracks[cell.row] : undefined;
    if (cell && track) setClip(track, cell.column, null);
  }

  function onMove(event: MouseEvent): void {
    const cell = cellAt(grid, event.offsetX, event.offsetY);
    if (cell?.column !== hover?.column || cell?.row !== hover?.row) hover = cell;
  }
</script>

<div class="lanes">
  <canvas
    bind:this={canvas}
    onclick={onClick}
    oncontextmenu={onContextMenu}
    onmousemove={onMove}
    onmouseleave={() => (hover = null)}
  ></canvas>
  {#each tracks as track, row (track.id)}
    <VolumeCurve
      {track}
      {row}
      {bars}
      stepsPerBar={editorState?.steps_per_bar ?? 16}
      stepsPerBeat={song?.timing.steps_per_beat ?? 4}
      editing={curveTrack === track.id}
    />
  {/each}
</div>

<style>
  .lanes {
    position: relative;
  }

  canvas {
    display: block;
    cursor: pointer;
  }
</style>
