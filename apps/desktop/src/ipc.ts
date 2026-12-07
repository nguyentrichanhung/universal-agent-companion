import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { NoticeList, PackView, SpeechMode } from '@u2ac/character-engine';

export type PackOutput = PackView | { warnings: string[] };
export type DockSide = 'left' | 'right' | 'bottom';
export interface Prefs {
  reduced_motion: boolean;
  scale: number;
  docked: DockSide | null;
  keyboard_mode: boolean;
  speech_mode: SpeechMode;
  speech_address: string | null;
  click_through: boolean;
}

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

export async function watchNotices(apply: (list: NoticeList) => void): Promise<void> {
  let revision = 0;
  const refresh = async () => {
    const requested = ++revision;
    const list = await invoke<NoticeList>('get_notices');
    if (requested === revision) apply(list);
  };
  await listen('u2ac://notices', () => {
    void refresh().catch(() => console.error('Không tải được dòng tin'));
  });
  await refresh();
}
