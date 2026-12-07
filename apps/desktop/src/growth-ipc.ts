import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';

export type GrowthKind = `click.${string}` | 'burst' | 'menu.feed' | 'menu.poke' | 'menu.praise' | 'drag' | 'dock';
export type GrowthCue = 'levelup' | 'achievement' | 'signin' | 'quest' | 'egg' | 'game_start' | 'game_win' | 'game_draw' | 'game_lose';
export interface GrowthSummary {
  seq: number; epoch: number; mood: number; mood_tier: 'low' | 'mid' | 'high'; affinity: number; satiety: number;
  level: number; nickname: string; newly_unlocked: string[]; cues: GrowthCue[];
}
export interface InteractionAck { egg: boolean }
export const growthEvent = (kind: GrowthKind) => invoke<InteractionAck>('growth_event', { kind });
export async function watchGrowth(apply: (value: GrowthSummary, initial: boolean) => void): Promise<() => void> {
  let latest: GrowthSummary | undefined;
  const accept = (value: GrowthSummary, initial: boolean) => {
    if (latest && (value.epoch < latest.epoch || (value.epoch === latest.epoch && value.seq <= latest.seq))) return;
    latest = value;
    apply(initial ? { ...value, cues: [], newly_unlocked: [] } : value, initial);
  };
  const unlisten = await listen<GrowthSummary>('u2ac://growth', ({ payload }) => accept(payload, false));
  try { accept(await invoke<GrowthSummary>('get_growth_summary'), true); } catch (error) { unlisten(); throw error; }
  return unlisten;
}
