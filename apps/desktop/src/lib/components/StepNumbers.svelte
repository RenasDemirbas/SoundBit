<script lang="ts">
  import type { Grid } from '../canvas/grid';

  interface Props {
    grid: Grid;
    stepsPerBar: number;
    stepsPerBeat: number;
  }
  const { grid, stepsPerBar, stepsPerBeat }: Props = $props();

  /** Step numbers start again after the bar, as in the bar that is playing then. */
  const steps = $derived(Array.from({ length: grid.columns }, (_, step) => step));
</script>

<div class="steps" style:padding-left={`${grid.labelWidth}px`}>
  {#each steps as step (step)}
    <span
      style:width={`${grid.cellWidth}px`}
      class:beat={(step % stepsPerBar) % stepsPerBeat === 0 && step < stepsPerBar}
      class:past={step >= stepsPerBar}>{step % stepsPerBar}</span
    >
  {/each}
</div>

<style>
  .steps {
    display: flex;
    font: 10px ui-monospace, monospace;
    color: var(--muted);
  }

  .steps span {
    flex: none;
    padding-left: 4px;
  }

  .steps .beat {
    color: var(--text);
  }

  .steps .past {
    opacity: 0.6;
  }
</style>
