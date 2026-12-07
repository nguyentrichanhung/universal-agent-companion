import { invoke } from '@tauri-apps/api/core';

export type GrowthKind = `click.${string}` | 'burst' | 'menu.feed' | 'menu.poke' | 'menu.praise' | 'drag' | 'dock';
export type GrowthCue = 'levelup' | 'achievement' | 'signin' | 'quest' | 'egg' | 'game_start' | 'game_win' | 'game_draw' | 'game_lose';
export interface GrowthSummary {
  seq: number; epoch: number; pack_generation: number; mood: number; mood_tier: 'low' | 'mid' | 'high'; affinity: number; satiety: number;
  level: number; nickname: string; newly_unlocked: string[]; cues: GrowthCue[];
}
export interface InteractionAck { egg: boolean }
export const growthEvent = (kind: GrowthKind) => invoke<InteractionAck>('growth_event', { kind });
// Rust dispatches into the authorized webview's document only; a Tauri Any
// listener in another window cannot subscribe to this stream.
export function listenGrowth(handler: (value: GrowthSummary) => void, target: EventTarget = document): () => void {
  const name = 'u2ac://growth';
  const listener = (event: Event) => handler((event as CustomEvent<GrowthSummary>).detail);
  target.addEventListener(name, listener);
  return () => target.removeEventListener(name, listener);
}

export async function watchGrowth(apply: (value: GrowthSummary, initial: boolean) => void): Promise<() => void> {
  let latest: GrowthSummary | undefined;
  let liveSeq = -1; // Native sequences increase across save and pack changes.
  const unlisten = listenGrowth(value => {
    if (value.seq <= liveSeq || (latest &&
      (value.epoch < latest.epoch || value.pack_generation < latest.pack_generation))) return;
    liveSeq = value.seq;
    if (!latest || value.seq >= latest.seq) latest = value;
    apply({ ...latest, cues: value.cues, newly_unlocked: value.newly_unlocked }, false);
  });
  try {
    const value = await invoke<GrowthSummary>('get_growth_summary');
    if (!latest || (value.epoch >= latest.epoch && value.pack_generation >= latest.pack_generation &&
        (value.seq > latest.seq || value.epoch > latest.epoch || value.pack_generation > latest.pack_generation))) {
      latest = { ...value, cues: [], newly_unlocked: [] };
      apply(latest, true);
    }
  } catch (error) { unlisten(); throw error; }
  return unlisten;
}
