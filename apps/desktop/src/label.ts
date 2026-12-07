import type { PresentationState, UiSnapshot } from '@u2ac/character-engine';

const busyStates: ReadonlySet<PresentationState> = new Set([
  'processing', 'planning', 'working', 'coding', 'reading', 'searching', 'terminal', 'testing', 'multi_agent',
]);

export function showBusyGlow(source: UiSnapshot['source'], state: PresentationState): boolean {
  return source === 'live' && busyStates.has(state);
}

export function modeLabel(source: UiSnapshot['source'], state: PresentationState, scale: number): string {
  if (source === 'preview') return 'Xem trước';
  if (source === 'demo') return 'Kịch bản mẫu';
  return scale > 0.5 && showBusyGlow(source, state) ? 'Đang làm' : '';
}
