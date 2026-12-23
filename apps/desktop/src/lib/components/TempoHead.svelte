<script lang="ts">
  import type { Song, TempoPoint } from '../ipc/types';
  import { MAX_BPM, MIN_BPM } from '../music/tempo';
  import { editor } from '../stores/editor.svelte';
  import Icon from '../ui/Icon.svelte';

  let { song, selected = $bindable() }: { song: Song; selected: number | null } = $props();

  const point = $derived(selected === null ? undefined : song.tempo_points[selected]);

  function change(changes: Partial<TempoPoint>): void {
    const points = song.tempo_points.map((other, index) => (index === selected ? { ...other, ...changes } : other));
    void editor.act({ kind: 'set_tempo_points', points });
  }

  function setBpm(event: Event & { currentTarget: HTMLInputElement }): void {
    const bpm = Number(event.currentTarget.value);
    if (Number.isInteger(bpm) && bpm !== point?.bpm) change({ bpm });
  }

  function remove(): void {
    const points = song.tempo_points.filter((_, index) => index !== selected);
    selected = null;
    void editor.act({ kind: 'set_tempo_points', points });
  }
</script>

<div class="head">
  <span class="label">Tempo</span>
  {#if point}
    <input type="number" min={MIN_BPM} max={MAX_BPM} value={point.bpm} onchange={setBpm} aria-label="Tempo of the point" />
    <button
      class:on={point.change === 'glide'}
      aria-pressed={point.change === 'glide'}
      title="Move evenly to this tempo from the previous point"
      onclick={() => change({ change: point.change === 'glide' ? 'jump' : 'glide' })}>Glide</button
    >
    <button class="icon-button" onclick={remove} title="Remove this point" aria-label="Remove tempo point">
      <Icon name="trash" size={14} />
    </button>
  {:else}
    <small>{song.tempo_points.length ? 'Select a point' : `${song.timing.bpm} bpm throughout`}</small>
  {/if}
</div>

<style>
  .head {
    display: flex;
    align-items: center;
    gap: 6px;
    height: 100%;
    padding: 0 6px 0 12px;
    border-bottom: 1px solid var(--grid-line);
    box-sizing: border-box;
  }

  .label {
    font-weight: 600;
  }

  small {
    color: var(--muted);
  }

  input {
    width: 56px;
    padding: 1px 4px;
  }

  button {
    padding: 1px 6px;
    font-size: 11px;
  }

  button.on {
    border-color: var(--accent);
    color: var(--accent);
  }

  .icon-button {
    margin-left: auto;
  }
</style>
