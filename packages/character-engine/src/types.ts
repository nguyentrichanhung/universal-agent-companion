export type PresentationState =
  | 'idle' | 'greet' | 'processing' | 'planning' | 'working' | 'coding'
  | 'reading' | 'searching' | 'terminal' | 'testing' | 'waiting' | 'completed'
  | 'error' | 'interrupted' | 'sleeping' | 'multi_agent' | 'unknown' | 'disconnected';

export type Animation = 'none' | 'breathe-soft' | 'sway-soft' | 'hop-soft' | 'react-soft';
export interface UiSnapshot {
  schema_version: '1.0';
  state: PresentationState;
  active_sessions: number;
  pending_approvals: number;
  connection: 'listening' | 'disconnected' | 'error';
  source: 'live' | 'preview' | 'demo';
  transient_until_ms: number | null;
  seq: number;
}
export interface ResolvedState {
  asset_url: string;
  animation: Animation;
  duration_ms: number | null;
  from_state: PresentationState;
}
export interface PackView {
  schema_version: '1.0';
  id: string;
  name: string;
  version: string;
  canvas: { width: number; height: number };
  anchor: { x: number; y: number };
  states: Record<PresentationState, ResolvedState>;
  warnings: string[];
}

export type NoticeKind = 'approval' | 'done';
export interface Notice {
  provider: 'claude' | 'codex';
  label: string | null;
  ordinal: number;
  kind: NoticeKind;
}
export interface NoticeList {
  schema_version: '1.0';
  items: Notice[];
  more: number;
}
