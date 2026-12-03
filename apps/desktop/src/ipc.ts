import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { PackView } from '@u2ac/character-engine';

export type PackOutput = PackView | { warnings: string[] };
export interface Prefs { reduced_motion: boolean }

export async function watchPrefs(apply: (prefs: Prefs) => void): Promise<void> {
  let received = false;
  await listen<Prefs>('u2ac://prefs', ({ payload }) => {
    received = true;
    apply(payload);
  });
  const initial = await invoke<Prefs>('get_prefs');
  if (!received) apply(initial);
}
