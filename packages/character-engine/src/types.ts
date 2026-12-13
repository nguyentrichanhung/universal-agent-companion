export type PresentationState =
  | 'idle' | 'greet' | 'processing' | 'planning' | 'working' | 'coding'
  | 'reading' | 'searching' | 'terminal' | 'testing' | 'waiting' | 'completed'
  | 'error' | 'interrupted' | 'sleeping' | 'multi_agent' | 'unknown' | 'disconnected';

export type Animation = 'none' | 'breathe-soft' | 'sway-soft' | 'hop-soft' | 'react-soft';
export type Topic = 'code' | 'bug' | 'deploy' | 'data' | 'write' | 'research' | 'general';
export type Keyword = 'thanks' | 'tired' | 'hungry' | 'goodnight' | 'cheer' | 'help' | 'praise' | 'hug' | 'cute' | 'morning' | 'worker' | 'slack' | 'ddl' | 'cake' | 'crazy' | 'flag' | 'bugtalk' | 'kyun' | 'omg' | 'doge' | 'sike' | 'worship' | 'peace' | 'doubt' | 'wakuwaku' | 'smilepain' | 'ojisan' | 'deploy' | 'meeting' | 'review';
export type WeatherKind = 'sunny' | 'cloudy' | 'rain' | 'snow' | 'thunder' | 'fog' | 'hot' | 'cold' | 'wind';
export type ToolKind = 'review' | 'deploy' | 'debug';
export type ToolCategory = 'read' | 'code_edit' | 'search' | 'shell' | 'test' | 'mcp' | 'subagent' | 'other';
export interface KeywordCue { event_id: string; ids: Keyword[] }
export interface LiveContext { topic?: Topic; keyword_cue?: KeywordCue; tool_kind?: ToolKind; tool_run_id?: string; tool_category?: ToolCategory }
export type SpeechMode = 'chatty' | 'quiet' | 'silent';
export type ProactiveLevel = 'off' | 'light' | 'medium' | 'strong';
export interface UiSnapshot {
  schema_version: '1.0';
  state: PresentationState;
  active_sessions: number;
  pending_approvals: number;
  connection: 'listening' | 'disconnected' | 'error';
  source: 'live' | 'preview' | 'demo';
  transient_until_ms: number | null;
  seq: number;
  context?: LiveContext;
  tool_category?: ToolCategory;
  activity_seq?: number;
}
export interface ResolvedState {
  asset_url: string;
  animation: Animation;
  duration_ms: number | null;
  from_state: PresentationState;
}
export type LayerRole = 'body' | 'head' | 'eyes' | 'tail' | 'arm' | 'other';
export type LoopMode = 'loop' | 'once';
export interface RigLayerView {
  id: string;
  asset: string;
  parent: string | null;
  z: number;
  pivot: [number, number];
  role: LayerRole;
  variants: Record<string, string>;
}
export interface ClipView {
  sheet: string;
  columns: number;
  frames: number;
  durations_ms: number[];
  loop_mode: LoopMode;
  anchor: [number, number];
  locks: string[];
}
export interface MotionView {
  rig: { layers: RigLayerView[] } | null;
  clips: Record<string, ClipView>;
  idle_rig: boolean;
  walk: string | null;
  walk_transition?: string | null;
  fidget?: string | null;
  state_clips: Partial<Record<PresentationState, string>>;
}
export interface PackView {
  schema_version: '1.0';
  id: string;
  name: string;
  display_name?: string;
  version: string;
  canvas: { width: number; height: number };
  anchor: { x: number; y: number };
  states: Record<PresentationState, ResolvedState>;
  poses: Record<string, ResolvedPose>;
  interactions: Interactions;
  warnings: string[];
  dialogue?: Dialogue;
  motion?: MotionView;
}
export interface Dialogue {
  schema_version: '1.0';
  address: { default: string; choices: string[] };
  lines: Record<string, DialogueLine[]>;
}
export interface GrowthContext {
  mood: 'low' | 'mid' | 'high';
  level: number;
  satiety: number;
  nickname?: string;
}
export type GrowthSpeechKey =
  | 'growth.levelup' | 'growth.achievement' | 'growth.signin' | 'growth.quest' | 'growth.hungry' | 'growth.egg'
  | 'game.win' | 'game.draw' | 'game.lose' | 'game.start';
export type ExtendedSpeechKey = `keyword.${Keyword}` | `weather.${WeatherKind}` | `work.kind.${ToolKind}`;
export type DialogueAudio = Record<'anh' | 'chị', string>;
export interface DialogueLine {
  text: string;
  pose?: string;
  audio?: DialogueAudio;
  when?: { topic?: Topic; night?: boolean; mood?: GrowthContext['mood']; bond_min?: number; satiety_below?: number };
}
export interface ResolvedPose { asset_url: string; animation: Animation }
export interface Zone { id: string; x0: number; y0: number; x1: number; y1: number; poses: string[] }
export type DockSide = 'left' | 'right' | 'bottom';
export interface DockPose { pose: string; inset: number }
export type Dock = Partial<Record<DockSide, DockPose>>;
export type MenuGrowth = 'feed' | 'poke' | 'praise';
export type Effect = 'hearts' | 'anger' | 'sparkle';
export type ReactionKind = 'zone' | 'busy' | 'burst' | 'menu';
export interface Reaction { kind: ReactionKind; effect: Effect | null }
export interface Interactions {
  keyword_poses?: Partial<Record<Keyword, string>>;
  tool_kind_poses?: Partial<Record<ToolKind, string>>;
  weather_poses?: Partial<Record<WeatherKind, string[]>>;
  bond?: { '3'?: { idle: string[] }; '5'?: { title: string }; '7'?: { egg: string } };
  growth_poses?: Partial<Record<'levelup' | 'achievement' | 'hungry' | 'game_win' | 'game_lose', string>>;
  games?: { memory_faces?: string[] };
  dock: Dock;
  zones: Zone[];
  busy_click: string[];
  burst: string[];
  drag: string | null;
  menu: { id: string; label: string; poses: string[]; effect?: Effect | null; growth?: MenuGrowth; clip?: string }[];
  idle: { pose: string; months: number[] }[];
  night: string[];
  calendar: { date: string; poses: string[] }[];
  variants: Partial<Record<PresentationState, string[]>>;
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
