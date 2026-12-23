<script lang="ts">
  import { theme } from '../theme/theme.svelte';
  import { cellAt, prepareCanvas, type Grid } from '../canvas/grid';
  import { draggedLength, noteAt, noteEndAt, withLength } from '../canvas/noteDrag';
  import { drawPianoRoll, pitchAtRow, rollGrid, rowOfPitch, stepsPastBar } from '../canvas/pianoRoll';
  import type { Note, Pattern } from '../ipc/types';
  import { editor } from '../stores/editor.svelte';
  import { transport } from '../stores/transport.svelte';
  import PatternToolbar from './PatternToolbar.svelte';
  import PedalRow from './PedalRow.svelte';
  import StepNumbers from './StepNumbers.svelte';

  /** Pitch centred in view for an empty pattern. */
  const DEFAULT_FOCUS_PITCH = 64;

  let canvas = $state<HTMLCanvasElement>();
  let scroller = $state<HTMLDivElement>();
  let width = $state(0);
  const editorState = $derived(editor.state);
  const pattern = $derived(editor.pattern);
  const stepsPerBar = $derived(editorState?.steps_per_bar ?? 16);
  const stepsPerBeat = $derived(editorState?.song.timing.steps_per_beat ?? 4);

  /** The note whose end is being dragged. The grid keeps its scale meanwhile. */
  let drag = $state<{ pattern: Pattern; note: Note; grid: Grid; length: number } | null>(null);
  /** Whether the last press changed a length, so that the click after it does nothing. */
  let lengthChanged = false;
  let overEnd = $state(false);

  const notes = $derived(drag ? withLength(drag.pattern.notes, drag.note, drag.length) : (pattern?.notes ?? []));
  const grid = $derived.by(() => {
    const columns = stepsPerBar + stepsPastBar([...notes, ...(pattern?.pedal ?? [])], stepsPerBar, stepsPerBeat);
    if (!drag) return rollGrid(columns, width);
    return { ...drag.grid, columns: Math.max(columns, drag.grid.columns) };
  });
  const instrumentIndex = $derived(editorState?.song.instruments.findIndex((i) => i.id === pattern?.instrument) ?? 0);

  /** The step under the play head, if this pattern is playing on some track right now. */
  const playStep = $derived.by(() => {
    const position = transport.position;
    if (position === null || !pattern || !editorState) return null;
    const bar = Math.floor(position);
    const playing = editorState.song.tracks.some((t) => t.clips.some((c) => c.bar === bar && c.pattern === pattern.id));
    return playing ? Math.floor((position - bar) * editorState.steps_per_bar) : null;
  });

  $effect(() => {
    const context = canvas && editorState ? prepareCanvas(canvas, grid) : null;
    if (!context || !editorState) return;
    drawPianoRoll(context, {
      grid,
      notes,
      stepsPerBar,
      stepsPerBeat,
      scaleClasses: editorState.scale_classes,
      color: theme.instrumentColor(instrumentIndex),
      playStep,
      colors: theme.current.canvas,
    });
  });

  /** When another pattern is selected, centre its notes in view. */
  let focusedPattern: number | null = null;
  $effect(() => {
    if (!scroller || !pattern || pattern.id === focusedPattern) return;
    focusedPattern = pattern.id;
    const pitches = pattern.notes.map((note) => note.pitch);
    const middle = pitches.length ? (Math.max(...pitches) + Math.min(...pitches)) / 2 : DEFAULT_FOCUS_PITCH;
    scroller.scrollTop = (rowOfPitch(Math.round(middle)) + 0.5) * grid.cellHeight - scroller.clientHeight / 2;
  });

  function onPointerDown(event: PointerEvent): void {
    lengthChanged = false;
    const note = pattern && event.button === 0 ? noteEndAt(grid, pattern.notes, event.offsetX, event.offsetY) : null;
    if (!note || !pattern) return;
    canvas?.setPointerCapture(event.pointerId);
    drag = { pattern, note, grid, length: note.length };
  }

  function onPointerMove(event: PointerEvent): void {
    if (drag) drag.length = draggedLength(drag.grid, drag.pattern.notes, drag.note, event.offsetX, stepsPerBar);
    else overEnd = !!pattern && noteEndAt(grid, pattern.notes, event.offsetX, event.offsetY) !== null;
  }

  async function onPointerUp(): Promise<void> {
    if (!drag) return;
    const ended = drag;
    const { note, length } = drag;
    lengthChanged = length !== note.length;
    if (lengthChanged) {
      await editor.act({ kind: 'resize_note', pattern: drag.pattern.id, start: note.start, pitch: note.pitch, length });
    }
    // The next drag may have begun while this one was saved.
    if (drag === ended) drag = null;
  }

  function onClick(event: MouseEvent): void {
    const cell = cellAt(grid, event.offsetX, event.offsetY);
    if (!cell || !pattern || lengthChanged) return;
    const pitch = pitchAtRow(cell.row);
    // After the bar there are only the ends of held notes, which a click removes.
    if (cell.column >= stepsPerBar && !noteAt(pattern.notes, cell.column, pitch)) return;
    void editor.act({ kind: 'toggle_note', pattern: pattern.id, start: cell.column, pitch, length: editor.noteLength });
  }
</script>

<section class="panel roll">
  {#if pattern}
    <PatternToolbar {pattern} />
    <div class="scroll" bind:this={scroller} bind:clientWidth={width}>
      <div class="numbers"><StepNumbers {grid} {stepsPerBar} {stepsPerBeat} /></div>
      <canvas
        bind:this={canvas}
        class:resizing={drag || overEnd}
        title="Click to add or remove a note, drag its end to change its length"
        onclick={onClick}
        onpointerdown={onPointerDown}
        onpointermove={onPointerMove}
        onpointerup={onPointerUp}
        onpointercancel={() => (drag = null)}
      ></canvas>
      <PedalRow {pattern} {grid} {stepsPerBar} />
    </div>
  {:else}
    <p class="muted empty">Create or select a pattern to edit its notes.</p>
  {/if}
</section>

<style>
  .roll {
    display: flex;
    flex-direction: column;
    gap: 8px;
    min-height: 0;
  }

  .scroll {
    overflow: auto;
    min-height: 0;
    flex: 1;
  }

  canvas {
    display: block;
    cursor: crosshair;
  }

  canvas.resizing {
    cursor: ew-resize;
  }

  /* The step numbers scroll sideways with the notes but stay on top. */
  .numbers {
    position: sticky;
    top: 0;
    width: max-content;
    background: var(--panel);
  }

  .empty {
    margin: auto;
  }
</style>
