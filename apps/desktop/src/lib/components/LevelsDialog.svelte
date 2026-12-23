<script lang="ts">
  import { backend, errorMessage } from '../ipc/client';
  import type { Level, LevelReport } from '../ipc/types';
  import { editor } from '../stores/editor.svelte';

  let dialog = $state<HTMLDialogElement>();
  let sectionBars = $state(8);
  let report = $state.raw<LevelReport | null>(null);
  let problem = $state('');

  const decibels = (value: number | null): string => (value === null ? '–' : value.toFixed(1));

  async function measure(): Promise<void> {
    report = null;
    problem = '';
    try {
      report = await backend.measureLevels(sectionBars);
    } catch (error) {
      problem = errorMessage(error);
    }
  }

  function setSectionBars(event: Event & { currentTarget: HTMLInputElement }): void {
    const bars = Number(event.currentTarget.value);
    if (!Number.isInteger(bars) || bars < 1) return;
    sectionBars = bars;
    void measure();
  }

  $effect(() => {
    dialog?.showModal();
    void measure();
  });
</script>

{#snippet cell(level: Level)}
  <td class:silent={level.lufs === null}>
    <strong>{decibels(level.lufs)}</strong>
    <small>peak {decibels(level.peak)}</small>
    <span class="bar" title={`Sounds ${Math.round(100 * level.sounding)} % of the time`}>
      <span style:width={`${100 * level.sounding}%`}></span>
    </span>
  </td>
{/snippet}

<dialog bind:this={dialog} onclose={() => (editor.showLevels = false)} aria-label="Levels">
  <header>
    <h2>Levels</h2>
    <label>
      Bars per section
      <input type="number" min="1" max="999" value={sectionBars} onchange={setSectionBars} />
    </label>
    <button onclick={() => void measure()}>Measure again</button>
    <button onclick={() => dialog?.close()}>Close</button>
  </header>
  <p class="muted">Loudness in LUFS and peak in dBFS. The bar shows how much of the time a track sounds.</p>
  {#if problem}
    <p role="alert">{problem}</p>
  {:else if report}
    <div class="scroll">
      <table>
        <thead>
          <tr>
            <th></th>
            <th>Song</th>
            {#each report.sections as [start, end] (start)}
              <th>{end - start > 1 ? `Bars ${start}–${end - 1}` : `Bar ${start}`}</th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each report.rows as row, index (index)}
            <tr>
              <th>{row.name}</th>
              {@render cell(row.song)}
              {#each row.sections as level, section (section)}
                {@render cell(level)}
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {:else}
    <p class="muted">Measuring…</p>
  {/if}
</dialog>

<style>
  dialog {
    max-width: 90vw;
    max-height: 80vh;
    padding: 16px;
    color: var(--text);
    background: var(--panel-raised);
    border: 1px solid var(--border);
    border-radius: 8px;
    box-shadow: var(--shadow);
  }

  dialog::backdrop {
    background: rgb(0 0 0 / 40%);
  }

  header {
    display: flex;
    align-items: center;
    gap: 10px;
  }

  h2 {
    flex: 1;
    margin: 0;
    font-size: 15px;
  }

  input {
    width: 60px;
  }

  .scroll {
    overflow: auto;
    max-height: 60vh;
  }

  table {
    border-collapse: collapse;
  }

  th,
  td {
    padding: 5px 12px 5px 0;
    text-align: left;
    white-space: nowrap;
    border-bottom: 1px solid var(--grid-line);
  }

  td {
    font-variant-numeric: tabular-nums;
  }

  td small {
    color: var(--muted);
  }

  .silent {
    opacity: 0.45;
  }

  .bar,
  .bar span {
    display: block;
    height: 3px;
    border-radius: 2px;
  }

  .bar {
    margin-top: 3px;
    background: var(--border);
  }

  .bar span {
    background: var(--accent);
  }
</style>
