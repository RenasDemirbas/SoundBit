<script lang="ts">
  import type { FluteSettings, Voice } from '../ipc/types';
  import Slider from '../ui/Slider.svelte';

  type Flute = Extract<Voice, { type: 'flute' }>;

  let { voice, onchange }: { voice: Flute; onchange: (voice: Flute) => void } = $props();

  const percent = (value: number): string => `${value}%`;
  const set = (change: Partial<FluteSettings>): void => onchange({ ...voice, ...change });
</script>

<Slider label="Brightness" min={0} max={100} value={voice.brightness} format={percent}
  title="Overtones; they also grow with the velocity" onchange={(brightness) => set({ brightness })} />
<Slider label="Breath" min={0} max={100} value={voice.breath} format={percent}
  title="Air noise around the pitch" onchange={(breath) => set({ breath })} />
<Slider label="Puff" min={0} max={100} value={voice.puff} format={percent}
  title="Burst of air at the start of each note" onchange={(puff) => set({ puff })} />
