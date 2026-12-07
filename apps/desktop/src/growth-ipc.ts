import { invoke } from '@tauri-apps/api/core';

export type GrowthKind = `click.${string}` | 'burst' | 'menu.feed' | 'menu.poke' | 'menu.praise' | 'drag' | 'dock';
export type GrowthCue = 'levelup' | 'achievement' | 'signin' | 'quest' | 'egg' | 'game_start' | 'game_win' | 'game_draw' | 'game_lose';
export interface GrowthSummary {
  seq: number; epoch: number; mood: number; mood_tier: 'low' | 'mid' | 'high'; affinity: number; satiety: number;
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
  const accept = (value: GrowthSummary, initial: boolean) => {
    if (latest && (value.epoch < latest.epoch || (value.epoch === latest.epoch && value.seq <= latest.seq))) return;
    latest = value;
    apply(initial ? { ...value, cues: [], newly_unlocked: [] } : value, initial);
  };
  const unlisten = listenGrowth(payload => accept(payload, false));
  try { accept(await invoke<GrowthSummary>('get_growth_summary'), true); } catch (error) { unlisten(); throw error; }
  return unlisten;
}
