import type { Animation, PackView, PresentationState, UiSnapshot } from './types';

export const CORE_STATES = ['idle', 'processing', 'working', 'waiting', 'completed', 'error'] as const;
// Resting poses play their loop briefly, then hold still to keep idle CPU near zero.
const resting: ReadonlySet<PresentationState> = new Set(['idle', 'sleeping', 'unknown', 'disconnected']);
const working: ReadonlySet<PresentationState> = new Set(['working', 'coding', 'reading', 'searching', 'terminal', 'testing', 'processing']);

export function resolvePose(snap: UiSnapshot, view: PackView, opts: { reducedMotion: boolean }): {
  state: PresentationState; asset: string; animation: Animation; settle: boolean;
  badge: 'waiting' | 'error' | 'disconnected' | null; label: 'preview' | 'demo' | null;
} {
  const state = snap.source === 'live' && snap.active_sessions >= 2 && working.has(snap.state) && view.states.multi_agent.from_state === 'multi_agent'
    ? 'multi_agent' : snap.state;
  const resolved = view.states[state];
  const attention = state === 'waiting' || state === 'error' || state === 'disconnected';
  return {
    state, asset: resolved.asset_url, animation: opts.reducedMotion ? 'none' : resolved.animation,
    settle: resting.has(state),
    badge: attention && resolved.from_state !== state ? state : null,
    label: snap.source === 'live' ? null : snap.source,
  };
}
