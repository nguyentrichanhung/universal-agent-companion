import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { PackView } from '@u2ac/character-engine';

export type PackOutput = PackView | { warnings: string[] };
export interface Prefs { reduced_motion: boolean }

export async function watchValue<T>(event: string, command: string, apply: (value: T) => void): Promise<void> {
  let received = false;
  await listen<T>(event, ({ payload }) => {
    received = true;
    apply(payload);
  });
  const initial = await invoke<T>(command);
  if (!received) apply(initial);
}

export async function watchPrefs(apply: (prefs: Prefs) => void): Promise<void> {
  await watchValue('u2ac://prefs', 'get_prefs', apply);
}

export async function watchPack(apply: (pack: PackOutput) => void): Promise<void> {
  await watchValue('u2ac://pack', 'get_pack_view', apply);
}
