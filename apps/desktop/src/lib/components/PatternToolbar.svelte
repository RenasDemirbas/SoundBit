<script lang="ts">
  import { theme } from '../theme/theme.svelte';
  import type { Pattern } from '../ipc/types';
  import { editor } from '../stores/editor.svelte';
  import Segmented from '../ui/Segmented.svelte';

  const { pattern }: { pattern: Pattern } = $props();

  const LENGTHS = [1, 2, 4, 8, 16].map((steps) => ({
    value: steps,
    label: String(steps),
    title: `New notes last ${steps} step${steps === 1 ? '' : 's'}`,
  }));

  const instruments = $derived(editor.song?.instruments ?? []);
  const instrumentIndex = $derived(instruments.findIndex((i) => i.id === pattern.instrument));

  function rename(event: Event & { currentTarget: HTMLInputElement }): void {
    const name = event.currentTarget.value.trim();
    if (name && name !== pattern.name) void editor.act({ kind: 'update_pattern', id: pattern.id, name });
  }

  function setInstrument(event: Event & { currentTarget: HTMLSelectElement }): void {
    void editor.act({ kind: 'update_pattern', id: pattern.id, instrument: Number(event.currentTarget.value) });
  }

  function transpose(semitones: number): void {
    void editor.act({ kind: 'transpose_pattern', id: pattern.id, semitones });
  }
</script>

<div class="toolbar">
  <span class="swatch" style:background={theme.instrumentColor(instrumentIndex)}></span>
  <input class="pattern-name" value={pattern.name} onchange={rename} aria-label="Pattern name" spellcheck="false" />
  <select class="instrument" value={String(pattern.instrument)} onchange={setInstrument} aria-label="Instrument">
    {#each instruments as instrument (instrument.id)}
      <option value={String(instrument.id)}>{instrument.name}</option>
    {/each}
  </select>
  <span class="spacer"></span>
  <span class="group-label">Note</span>
  <Segmented label="Note length" options={LENGTHS} value={editor.noteLength} onchange={(length) => (editor.noteLength = length)} />
  <span class="group-label">Transpose</span>
  <div class="button-group" role="group" aria-label="Transpose">
    <button onclick={() => transpose(-12)} title="Down an octave">−8va</button>
    <button onclick={() => transpose(-1)} title="Down a semitone">−1</button>
    <button onclick={() => transpose(1)} title="Up a semitone">+1</button>
    <button onclick={() => transpose(12)} title="Up an octave">+8va</button>
  </div>
</div>

<style>
  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
  }

  .pattern-name {
    width: 200px;
    border-color: transparent;
    background: transparent;
    font-size: 14px;
    font-weight: 600;
  }

  .pattern-name:hover {
    border-color: var(--border);
  }

  .pattern-name:focus {
    border-color: var(--accent);
    background: var(--bg);
  }

  .instrument {
    padding-top: 2px;
    padding-bottom: 2px;
  }

  .spacer {
    flex: 1;
  }

  .group-label {
    font-size: 10px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--muted);
  }
</style>
