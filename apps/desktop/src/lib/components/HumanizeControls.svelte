<script lang="ts">
  import type { Humanize } from '../ipc/types';
  import Slider from '../ui/Slider.svelte';

  let { humanize, onchange }: { humanize: Humanize; onchange: (humanize: Humanize) => void } = $props();

  const set = (change: Partial<Humanize>): void => onchange({ ...humanize, ...change });
</script>

<Slider label="Pitch" min={0} max={50} value={humanize.pitch} format={(v) => `${v} ct`}
  title="Largest deviation from the pitch, up or down" onchange={(pitch) => set({ pitch })} />
<Slider label="Volume" min={0} max={50} value={humanize.volume} format={(v) => `${v}%`}
  title="Largest change of the velocity, up or down" onchange={(volume) => set({ volume })} />
<Slider label="Timing" min={0} max={50} value={humanize.timing} format={(v) => `${v} ms`}
  title="Longest delay of a note" onchange={(timing) => set({ timing })} />
