import type { Keyword, KeywordCue, PresentationState, WeatherKind } from './types';

export const busyStates: ReadonlySet<PresentationState> = new Set([
  'processing', 'planning', 'working', 'coding', 'reading', 'searching', 'terminal', 'testing', 'multi_agent',
]);

export function needsAttention(state: PresentationState): state is 'waiting' | 'error' | 'disconnected' {
  return state === 'waiting' || state === 'error' || state === 'disconnected';
}

/** Observe even ineligible cues so they cannot replay once presentation resumes. */
export class ExtendedCues {
  private readonly seenKeywords = new Set<string>();
  private lastKeyword = -Infinity;
  private weatherKind: WeatherKind | null = null;
  private lastWeather = -Infinity;

  constructor(private readonly hasKeywordPose: (id: Keyword) => boolean = () => false) {}

  keyword(cue: KeywordCue | undefined, eligible: boolean, now: number): Keyword | null {
    if (!cue || this.seenKeywords.has(cue.event_id)) return null;
    this.seenKeywords.add(cue.event_id);
    if (!eligible || now - this.lastKeyword < 120_000) return null;
    const id = cue.ids.find(this.hasKeywordPose) ?? cue.ids[0];
    if (!id) return null;
    this.lastKeyword = now;
    return id;
  }

  weather(kind: WeatherKind | null, eligible: boolean, now: number): WeatherKind | null {
    if (kind === null || kind === this.weatherKind) return null;
    this.weatherKind = kind;
    if (!eligible || now - this.lastWeather < 7_200_000) return null;
    this.lastWeather = now;
    return kind;
  }
}

export type WeatherEffect = { particles: number; frostOpacity: 0 | 0.09 | 0.18 };
const densities: Record<WeatherKind, number> = {
  sunny: 0, cloudy: 0, rain: 40, snow: 32, thunder: 36, fog: 8, hot: 12, wind: 24, cold: 0,
};

export function weatherEffect(kind: WeatherKind | null, state: PresentationState, reducedMotion: boolean, visible: boolean): WeatherEffect {
  if (kind === null || reducedMotion || !visible || needsAttention(state)) return { particles: 0, frostOpacity: 0 };
  const busy = busyStates.has(state);
  return { particles: densities[kind] / (busy ? 2 : 1), frostOpacity: kind === 'cold' ? (busy ? 0.09 : 0.18) : 0 };
}
