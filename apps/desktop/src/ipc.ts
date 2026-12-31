import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { NoticeList, PackView, ProactiveLevel, SpeechMode, WeatherKind } from '@u2ac/character-engine';

export type PackOutput = (PackView & { selectable?: boolean }) | { warnings: string[] };
export type DockSide = 'left' | 'right' | 'bottom';
export type Feature = 'prompt_topics' | 'shell_kinds' | 'weather' | 'voice';
export type FeatureFlags = Record<Feature, boolean>;
export interface WeatherCity { name: string; latitude: number; longitude: number }
export interface CityCandidate { city: WeatherCity; admin1: string | null; country: string | null }
export interface CitySearch { search_id: number; candidates: CityCandidate[] }
export interface WeatherView { kind: WeatherKind | null; visible: boolean }
export interface BubbleAck { displayed: boolean; voiceAuthorized: boolean }
export interface Prefs {
  reduced_motion: boolean;
  scale: number;
  docked: DockSide | null;
  keyboard_mode: boolean;
  speech_mode: SpeechMode;
  proactive_level: ProactiveLevel;
  speech_address: string | null;
  click_through: boolean;
  features: FeatureFlags;
  feature_consents: FeatureFlags;
  weather_city: WeatherCity | null;
  voice_volume: number;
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

export async function watchWeather(apply: (state: WeatherView) => void): Promise<void> {
  await watchValue('u2ac://weather', 'get_weather', apply);
}
