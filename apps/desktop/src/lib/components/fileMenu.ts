// The entries of the File menu.

import { editor } from '../stores/editor.svelte';
import type { MenuEntry } from '../ui/Menu.svelte';

/** Reads the editor state, so call it where changes should show. */
export const fileMenu = (): MenuEntry[] => [
  { label: 'New song', shortcut: 'Mod+N', action: () => void editor.newSong() },
  { label: 'Open…', shortcut: 'Mod+O', action: () => void editor.open() },
  null,
  { label: 'Save', shortcut: 'Mod+S', action: () => void editor.save() },
  { label: 'Save as…', shortcut: 'Mod+Shift+S', action: () => void editor.save(true) },
  null,
  { label: 'Export WAV…', shortcut: 'Mod+E', action: () => void editor.exportWav() },
  {
    label: 'Export loop…',
    title: 'The loop region (or whole song) as a seamless loop for games',
    action: () => void editor.exportWav('loop'),
  },
  {
    label: 'Export intro + loop…',
    title: 'Everything from the start, ending with a seamless loop',
    action: () => void editor.exportWav('intro_and_loop'),
  },
  {
    label: 'Export tracks as well',
    title: 'Every export also writes each track that is not muted as a WAV file of its own',
    checked: editor.exportStems,
    action: () => (editor.exportStems = !editor.exportStems),
  },
  null,
  {
    label: 'Measure levels…',
    title: 'Loudness, peak and share of sounding time of the mix and every track',
    action: () => (editor.showLevels = true),
  },
];
