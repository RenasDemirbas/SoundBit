<script lang="ts">
  import type { ModalModel, ModalSettings, Voice } from '../ipc/types';
  import Segmented from '../ui/Segmented.svelte';
  import Slider from '../ui/Slider.svelte';

  type Modal = Extract<Voice, { type: 'modal' }>;

  let { voice, onchange }: { voice: Modal; onchange: (voice: Modal) => void } = $props();

  const MODELS: { value: ModalModel; label: string; title: string }[] = [
    { value: 'kalimba', label: 'Kalimba', title: 'Thumb piano: soft and nearly pure' },
    { value: 'guitar', label: 'Guitar', title: 'Classical guitar with nylon strings' },
    { value: 'piano', label: 'Piano', title: 'Piano; "Let ring" is its sustain pedal' },
  ];

  const percent = (value: number): string => `${value}%`;
  const set = (change: Partial<ModalSettings>): void => onchange({ ...voice, ...change });
</script>

<Segmented label="Acoustic instrument" options={MODELS} value={voice.model} onchange={(model) => set({ model })} />
<Slider label="Brightness" min={0} max={100} value={voice.brightness} format={percent}
  title="High partials; harder notes are brighter too" onchange={(brightness) => set({ brightness })} />
<Slider label="Decay" min={0} max={100} value={voice.decay} format={percent}
  title="How long notes ring; 50 is natural" onchange={(decay) => set({ decay })} />
<Slider label="Strike" min={0} max={100} value={voice.strike} format={percent}
  title="Noise of the finger or hammer" onchange={(strike) => set({ strike })} />
<Slider label="Body" min={0} max={100} value={voice.body} format={percent}
  title="Resonance of the wooden body" onchange={(body) => set({ body })} />
