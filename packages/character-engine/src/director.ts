import { busyStates, needsAttention } from './extended';
import { resolvePose } from './resolve';
import { speechBlocked } from './speech';
import type { DockSide, Keyword, PackView, PresentationState, Reaction, ReactionKind, UiSnapshot, WeatherKind, Zone } from './types';

export type Pose = ReturnType<typeof resolvePose> & {
  reason: 'state' | 'variant' | 'drag' | 'reaction' | 'dock' | 'idle' | 'night' | 'calendar' | 'tool-kind';
  growthPose?: string;
  idleShow?: Readonly<{ pose: string; until: number }>;
  inset: number;
  dock: DockSide | null;
};

const REACTION_MS = 2600;
const BURST_CLICKS = 3;
const BURST_WINDOW_MS = 1200;
const IDLE_AFTER_MS = 60_000;
const IDLE_SHOW_MS = 8000;
const IDLE_GAP_MIN_MS = 45_000;
const IDLE_GAP_SPAN_MS = 45_000;
const restful: ReadonlySet<PresentationState> = new Set(['idle', 'sleeping', 'greet']);

export function zoneAt(zones: Zone[], nx: number, ny: number): Zone | undefined {
  return zones.find((z) => nx >= z.x0 && nx <= z.x1 && ny >= z.y0 && ny <= z.y1);
}

const pad = (n: number) => String(n).padStart(2, '0');

/** Chooses which pose to show from the live snapshot plus local interactions; never changes agent state. */
export class PoseDirector {
  private view?: PackView;
  private snap?: UiSnapshot;
  private variant: string | null = null;
  private reaction?: { pose: string; until: number; keyword?: true };
  private growthPose?: { pose: string; until: number; awaitingLand: boolean };
  private bondLevel = 1;
  private burst = false;
  private speechReaction?: { pose: string; until: number };
  private clicks: number[] = [];
  private dragging = false;
  private dock: DockSide | null = null;
  private weatherKind: WeatherKind | null = null;
  private nextIdleAt = 0;
  private idleShow?: { pose: string; until: number };
  // Stable choice for a calendar day / night so the pose does not flicker each tick.
  private sticky?: { key: string; pose: string };

  constructor(private readonly rng: () => number = Math.random) {}

  setView(view: PackView | undefined): void {
    this.view = view;
    this.clearSpeechReaction();
    this.reaction = undefined;
    this.growthPose = undefined;
    this.burst = false;
    this.idleShow = undefined;
    this.sticky = undefined;
    this.clicks = [];
    if (this.snap) this.enter(this.snap.state, this.nextIdleAt - IDLE_AFTER_MS);
  }

  setSnapshot(snap: UiSnapshot, now: number): void {
    const previous = this.snap?.state;
    if (this.snap?.source !== snap.source) this.clicks = [];
    this.snap = snap;
    if (snap.source !== 'live' || speechBlocked(snap)) {
      this.clearSpeechReaction();
      this.clearKeyword();
      this.growthPose = undefined;
    }
    if (previous !== snap.state) this.enter(snap.state, now, previous);
  }

  click(nx: number, ny: number, now: number): Reaction | undefined {
    this.burst = false;
    const i = this.view?.interactions;
    if (!i || !this.snap) return;
    this.restartIdle(now);
    this.clicks = [...this.clicks.filter((t) => now - t < BURST_WINDOW_MS), now];
    if (this.clicks.length >= BURST_CLICKS && (i.burst.length || (this.bondLevel >= 7 && i.bond?.['7']?.egg))) {
      this.burst = true;
      this.clicks = [];
      if (i.burst.length) return this.react(i.burst, now, 'burst');
    }
    if (!restful.has(this.snap.state)) return this.react(i.busy_click, now, 'busy');
    return this.react(zoneAt(i.zones, nx, ny)?.poses ?? [], now, 'zone');
  }

  menu(id: string, now: number): Reaction | undefined {
    const item = this.view?.interactions.menu.find((m) => m.id === id);
    if (!item) return;
    this.restartIdle(now);
    const reaction = this.react(item.poses, now, 'menu');
    return reaction && { ...reaction, effect: item.effect ?? 'sparkle' };
  }

  takeBurst(): boolean {
    const burst = this.burst;
    this.burst = false;
    return burst;
  }

  setBondLevel(level: number): void {
    this.bondLevel = level;
    if (level < 3 && this.idleShow && this.view?.interactions.bond?.['3']?.idle.includes(this.idleShow.pose) &&
        !this.view.interactions.idle.some(({ pose }) => pose === this.idleShow?.pose)) {
      this.idleShow = undefined;
    }
  }

  growthReaction(pose: string, now: number, awaitingLand = false): void {
    if (this.view && Object.hasOwn(this.view.poses, pose) && this.snap?.source === 'live' && !speechBlocked(this.snap)) {
      this.growthPose = { pose, until: now + REACTION_MS, awaitingLand };
    }
  }

  growthReactionLanded(now: number): void {
    if (this.growthPose) {
      this.growthPose.awaitingLand = false;
      this.growthPose.until = now + REACTION_MS;
    }
  }

  hasGrowthReaction(now: number): boolean {
    return !!this.growthPose && (this.growthPose.awaitingLand || now < this.growthPose.until);
  }

  clearGrowthReaction(): void {
    this.growthPose = undefined;
  }

  setDock(side: DockSide | null): void {
    this.dock = side;
  }

  setWeather(enabled: boolean, kind: WeatherKind | null): void {
    const next = enabled ? kind : null;
    if (next === this.weatherKind) return;
    const pose = this.idleShow?.pose;
    if (pose && (this.isLegacyWeatherPose(pose) ||
        (this.weatherKind && this.view?.interactions.weather_poses?.[this.weatherKind]?.includes(pose)))) {
      this.idleShow = undefined;
    }
    this.weatherKind = next;
  }

  hasKeywordPose(id: Keyword): boolean {
    const pose = this.view?.interactions.keyword_poses?.[id];
    return !!pose && Object.hasOwn(this.view!.poses, pose);
  }

  showKeyword(id: Keyword, now: number): boolean {
    if (!this.hasKeywordPose(id) || this.snap?.source !== 'live' || speechBlocked(this.snap) || this.dragging ||
        (this.reaction && now < this.reaction.until && !this.reaction.keyword)) return false;
    this.reaction = { pose: this.view!.interactions.keyword_poses![id]!, until: now + REACTION_MS, keyword: true };
    return true;
  }

  clearKeyword(): void {
    if (this.reaction?.keyword) this.reaction = undefined;
  }

  setDragging(on: boolean): void {
    this.dragging = on;
  }

  reactToSpeech(pose: string, now: number): void {
    this.clearSpeechReaction();
    if (this.view?.poses[pose] && this.snap?.source === 'live' && !speechBlocked(this.snap)) {
      this.speechReaction = { pose, until: now + REACTION_MS };
    }
  }

  clearSpeechReaction(): void {
    this.speechReaction = undefined;
  }

  pick(now: Date, reducedMotion: boolean): Pose | undefined {
    const { view, snap } = this;
    if (!view || !snap) return undefined;
    const base = resolvePose(snap, view, { reducedMotion });
    const as = (pose: string | null | undefined, reason: Pose['reason']): Pose | undefined => {
      const resolved = pose ? view.poses[pose] : undefined;
      if (!resolved) return undefined;
      return { ...base, asset: resolved.asset_url, animation: reducedMotion ? 'none' : resolved.animation, reason, inset: 0, dock: null,
        ...(reason === 'idle' ? { idleShow: this.idleShow } : {}) };
    };
    const plain: Pose = { ...base, reason: 'state', inset: 0, dock: null };
    if (snap.source !== 'live') return plain;
    if (needsAttention(base.state)) {
      return this.dock ? { ...plain, badge: base.state } : plain;
    }
    if (speechBlocked(snap)) return plain;
    const t = now.getTime();
    const i = view.interactions;
    if (this.dragging && i.drag) return as(i.drag, 'drag') ?? plain;
    if (this.speechReaction && t < this.speechReaction.until) return as(this.speechReaction.pose, 'reaction') ?? plain;
    this.clearSpeechReaction();
    if (!this.hasGrowthReaction(t)) this.clearGrowthReaction();
    if (this.reaction && t >= this.reaction.until) this.reaction = undefined;
    if (!this.dragging && this.growthPose && this.growthPose.until >= (this.reaction?.until ?? -Infinity)) {
      const pose = as(this.growthPose.pose, 'reaction');
      return pose ? { ...pose, growthPose: this.growthPose.pose } : plain;
    }
    if (this.reaction) return as(this.reaction.pose, 'reaction') ?? plain;
    const dockPose = this.dock && i.dock?.[this.dock];
    if (restful.has(base.state) && dockPose && this.dock) {
      const pose = as(dockPose.pose, 'dock');
      if (pose) return { ...pose, inset: dockPose.inset, dock: this.dock };
    }
    const kind = busyStates.has(base.state) && snap.context?.tool_kind;
    const tool = kind ? i.tool_kind_poses?.[kind] : undefined;
    const kindPose = tool && Object.hasOwn(view.poses, tool) ? as(tool, 'tool-kind') : undefined;
    const variant = kindPose ?? (base.state === snap.state ? as(this.variant, 'variant') : undefined) ?? plain;
    return (restful.has(base.state) ? this.rest(now, as) : undefined) ?? variant;
  }

  private rest(now: Date, as: (pose: string | undefined, reason: Pose['reason']) => Pose | undefined): Pose | undefined {
    const i = this.view!.interactions;
    const day = `${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
    const full = `${now.getFullYear()}-${day}`;
    const holiday = i.calendar.filter((c) => c.date === day || c.date === full).flatMap((c) => c.poses);
    if (holiday.length) return as(this.stick(`cal:${full}`, holiday), 'calendar');
    const hour = now.getHours();
    if (i.night.length && (hour >= 23 || hour < 6)) {
      // Key by the evening's date so 23:30 and 05:59 share one choice.
      const evening = new Date(now.getTime() - (hour < 6 ? 86_400_000 : 0));
      return as(this.stick(`night:${evening.toDateString()}`, i.night), 'night');
    }
    const t = now.getTime();
    if (this.idleShow && t < this.idleShow.until) return as(this.idleShow.pose, 'idle');
    if (this.idleShow) {
      this.nextIdleAt = this.idleShow.until + IDLE_GAP_MIN_MS + Math.floor(this.rng() * IDLE_GAP_SPAN_MS);
      this.idleShow = undefined;
    }
    const month = now.getMonth() + 1;
    const pool = i.idle.filter(({ pose, months }) =>
      (!months?.length || months.includes(month)) && (!this.weatherKind || !this.isLegacyWeatherPose(pose))
    ).map((e) => e.pose);
    if (this.weatherKind) pool.push(...(i.weather_poses?.[this.weatherKind] ?? []));
    if (this.bondLevel >= 3) pool.push(...(i.bond?.['3']?.idle ?? []));
    if (t >= this.nextIdleAt && pool.length) {
      this.idleShow = { pose: this.choose(pool)!, until: t + IDLE_SHOW_MS };
      return as(this.idleShow.pose, 'idle');
    }
    return undefined;
  }

  private isLegacyWeatherPose(pose: string): boolean {
    const i = this.view?.interactions;
    return pose.startsWith('weather-') || !!(i?.idle.some((entry) => entry.pose === pose && entry.months?.length) &&
      Object.values(i.weather_poses ?? {}).some((poses) => poses.includes(pose)));
  }

  private enter(state: PresentationState, now: number, previous?: PresentationState): void {
    const variants = this.view?.interactions.variants[state] ?? [];
    // Index 0 is the plain state image, so it stays in the rotation.
    const index = Math.floor(this.rng() * (variants.length + 1));
    this.variant = index === 0 ? null : variants[index - 1];
    if (restful.has(state) && !(previous && restful.has(previous))) this.restartIdle(now);
  }

  private restartIdle(now: number): void {
    this.idleShow = undefined;
    this.nextIdleAt = now + IDLE_AFTER_MS;
  }

  private react(poses: string[], now: number, kind: ReactionKind): Reaction | undefined {
    const pose = this.choose(poses);
    if (!pose) return undefined;
    this.reaction = { pose, until: now + REACTION_MS };
    if (!this.view?.poses[pose] || !this.snap || this.snap.source !== 'live' ||
        speechBlocked(this.snap) || (this.dragging && this.view.interactions.drag)) return undefined;
    return { kind, effect: null };
  }

  private stick(key: string, poses: string[]): string {
    if (this.sticky?.key !== key || !poses.includes(this.sticky.pose)) this.sticky = { key, pose: this.choose(poses)! };
    return this.sticky.pose;
  }

  private choose(poses: string[]): string | undefined {
    return poses.length ? poses[Math.min(poses.length - 1, Math.floor(this.rng() * poses.length))] : undefined;
  }
}
