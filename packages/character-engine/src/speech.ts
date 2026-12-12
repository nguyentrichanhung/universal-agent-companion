import { busyStates as busy, needsAttention } from './extended';
import type { Dialogue, ExtendedSpeechKey, GrowthContext, GrowthSpeechKey, PackView, PresentationState, Reaction, SpeechMode, Topic, UiSnapshot } from './types';

export interface SpeechPrefs { mode: SpeechMode; address: string | null }
export type SpeechEvent =
  | { type: 'click'; zone?: string; reaction?: Reaction; burst?: boolean }
  | { type: 'growth.egg' }
  | { type: 'click.burst' }
  | { type: 'invite.game' }
  | { type: 'menu'; id: string }
  | { type: 'drag.start' | 'drag.drop' | 'dock.enter' };
export interface SpeechLine { key: string; text: string; pose?: string; durationMs: number; audioUrl?: string }
export interface SpeechOffer extends SpeechLine { offerId: number }

type PickInput = {
  snapshot: UiSnapshot;
  prefs: SpeechPrefs;
  nowMs: number;
  localTime: Date;
  event?: SpeechEvent;
  idleSampleMs?: number | null;
};
type Mode = Exclude<SpeechMode, 'silent'>;
type Clock = 'idle' | 'work';
type WorkKindRun = { key: ExtendedSpeechKey; category?: UiSnapshot['tool_category']; id?: string; spent?: boolean };
type Window = { at: number };
type Run = { since: number; spent?: boolean };
type Candidate = { key: string; care?: boolean; commit?: (at: number) => void };
type Reservation = Candidate & { id: number; sourceText: string };

const minute = 60_000;
const awayMs = 3 * minute;
const speechGapMs = 6000;
const freshMs = 10_000;
const restful = new Set<PresentationState>(['idle', 'greet', 'sleeping']);
const windows = {
  chatty: { idle: [5 * minute, 8 * minute], work: [15_000, 40_000] },
  quiet: { idle: [12 * minute, 20 * minute], work: [90_000, 240_000] },
} as const;

export function speechBlocked(snap: UiSnapshot): boolean {
  return needsAttention(snap.state);
}

const pad = (n: number) => String(n).padStart(2, '0');
const localDay = (t: Date) => `${t.getFullYear()}-${pad(t.getMonth() + 1)}-${pad(t.getDate())}`;
function overnight(t: Date): string | undefined {
  const hour = t.getHours();
  if (hour >= 23) return localDay(t);
  if (hour >= 6) return undefined;
  const evening = new Date(t);
  evening.setDate(evening.getDate() - 1);
  return localDay(evening);
}

export function inSpeechQuietHours(t: Date): boolean {
  return overnight(t) !== undefined;
}

function once(key: string, run: Run | undefined, now: number, delay: number, care = false): Candidate | undefined {
  if (!run || run.spent || now - run.since < delay) return undefined;
  return { key, care, commit: () => { run.spent = true; } };
}

/** Offers one line at a time. Only acknowledged displays advance history or pacing. */
export class SpeechDirector {
  private view?: PackView;
  private pending?: Reservation;
  private growth?: GrowthContext;
  private growthRequest?: GrowthSpeechKey;
  private dropIneligibleGrowth = false;
  private lastHungry = -Infinity;
  private offerId = 0;
  private readonly history = new Map<string, string[]>();
  private readonly spokenDates = new Set<string>();
  // A spent run may return after a newer overlapping tool stops winning.
  private readonly spentToolRuns = new Set<string>();
  private lastSpoken = -Infinity;
  private lastCare = -Infinity;

  private prefs?: SpeechPrefs;
  private clock?: Pick<PickInput, 'localTime' | 'nowMs'>;
  private workKind?: WorkKindRun;
  private state?: PresentationState;
  private activitySeq?: number;
  private clicks: number[] = [];
  private readonly schedule: Partial<Record<Clock, Window>> = {};
  private busyRun?: Run;
  private stuckRun?: Run;
  private startEdge?: Run;
  private endEdge?: { night?: string; spent?: boolean };
  private idleSample?: number;
  private presence?: Run;
  private comeback?: Run;

  constructor(private readonly rng: () => number) {}

  setView(view: PackView | undefined): void {
    if (this.view === view) return;
    this.view = view;
    this.clearGrowthRequest();
    this.pause();
    this.history.clear();
    this.spokenDates.clear();
  }

  setGrowth(context: GrowthContext | undefined): void {
    this.growth = context;
  }

  requestGrowth(key: GrowthSpeechKey, dropIneligible = false): void {
    this.growthRequest = key;
    this.dropIneligibleGrowth = dropIneligible;
  }

  hasGrowthRequest(): boolean {
    return this.growthRequest !== undefined;
  }

  clearGrowthRequest(): void {
    this.growthRequest = undefined;
  }

  pause(): void {
    this.pending = undefined;
    this.clock = undefined;
    this.workKind = undefined;
    this.state = undefined;
    this.activitySeq = undefined;
    this.clicks = [];
    this.schedule.idle = this.schedule.work = undefined;
    this.busyRun = this.stuckRun = this.startEdge = undefined;
    this.endEdge = undefined;
    this.idleSample = undefined;
    this.presence = this.comeback = undefined;
  }

  pick(input: PickInput): SpeechOffer | null {
    const { snapshot, prefs, nowMs, localTime, event } = input;
    const view = this.view;
    const dialogue = view?.dialogue;
    if (!view || !dialogue || snapshot.source !== 'live' || speechBlocked(snapshot)) {
      this.pause();
      return null;
    }
    if (prefs.mode !== this.prefs?.mode || prefs.address !== this.prefs?.address) this.pending = undefined;
    if (prefs.mode !== this.prefs?.mode) this.schedule.idle = this.schedule.work = undefined;
    this.prefs = { ...prefs };
    this.clock = { localTime, nowMs };

    const hour = localTime.getHours();
    const night = overnight(localTime);
    this.observe(input, night);
    const burst = event?.type === 'click' && (event.burst ?? this.observeClick(nowMs, event.reaction));
    if (this.pending) return null;

    const careReady = prefs.mode !== 'silent' && nowMs - this.lastCare >= 15 * minute;
    const lateNight = night && careReady ? this.dated('care.late-night', `night:${night}`, true) : undefined;
    const choose = (...candidates: (Candidate | undefined)[]) => this.reserve(dialogue, prefs, !!night, candidates, snapshot.context?.topic);
    // A committed egg cue is a direct response, independent of the burst IPC reply.
    if (event?.type === 'growth.egg') return this.growthRequest === event.type ? choose({ key: event.type }) : null;
    if (event?.type === 'click' || event?.type === 'click.burst' || event?.type === 'menu') {
      if (night) return choose(lateNight, { key: 'idle.night' });
      if (event.type === 'click.burst') return choose({ key: event.type });
      if (event.type === 'menu') return choose({ key: `menu.${event.id}` });
      const busyClick = event.reaction?.kind === 'busy' || (!event.reaction || burst) && busy.has(snapshot.state);
      // The daily egg replaces this direct click response; other growth cues remain proactive.
      return choose(burst && this.growthRequest === 'growth.egg' ? { key: 'growth.egg' } : undefined,
        burst ? { key: 'click.burst' } : undefined,
        busyClick ? { key: 'click.busy' } : undefined, event.zone ? { key: `click.${event.zone}` } : undefined);
    }
    if (prefs.mode === 'silent' || nowMs - this.lastSpoken < speechGapMs) return null;
    if (event?.type === 'invite.game') return night || busy.has(snapshot.state) ? null : choose({ key: event.type });
    if (night) return this.endEdge?.night === night ? choose(lateNight) : null;

    const key = this.growthRequest;
    const hungryReady = !event && restful.has(snapshot.state) && this.growth !== undefined &&
      this.growth.satiety < 30 && nowMs - this.lastHungry >= 60 * minute;
    const growth = key && key !== 'growth.egg' && (key !== 'growth.hungry' || hungryReady) ? { key } : undefined;
    const beforeWork: (Candidate | undefined)[] = [growth, event ? { key: event.type } : undefined];
    if (event?.type === 'dock.enter') beforeWork.push({ key: 'drag.drop' });
    if (careReady) beforeWork.push(
      once('work.long', this.busyRun, nowMs, 25 * minute, true),
      once('care.stuck', this.stuckRun, nowMs, 8 * minute, true),
      once('care.sit', this.presence, nowMs, 60 * minute, true),
    );
    if (this.comeback && nowMs - this.comeback.since < freshMs) {
      beforeWork.push(once('greet.comeback', this.comeback, nowMs, 0));
    }
    if (restful.has(snapshot.state)) {
      const day = localDay(localTime);
      const period = hour < 9 ? 'morning' : hour < 11 ? 'forenoon' : hour < 13 ? 'noon' : hour < 18 ? 'afternoon' : 'evening';
      const festivals = view.interactions.calendar
        .filter(({ date }) => date === day || date === day.slice(-5))
        .flatMap(({ poses }) => poses.map((pose) => this.dated(`festival.${pose}`, `festival:${day}`)));
      const greeting = (this.idleSample ?? 0) < awayMs ? this.dated(`greet.${period}`, `greet:${day}:${period}`) : undefined;
      return choose(...beforeWork, ...festivals, greeting, this.scheduled('idle.chat', 'idle', nowMs, prefs.mode));
    }
    return choose(...beforeWork, ...this.toolTransition(snapshot, prefs.mode),
      once('work.start', this.startEdge, nowMs, 0), ...this.workCandidates(snapshot, nowMs, prefs.mode));
  }

  /** Reserves a one-shot cue; the caller settles it just like a regular offer. */
  extended(key: ExtendedSpeechKey, snapshot: UiSnapshot, now: number): SpeechOffer | null {
    const { prefs, clock } = this;
    const dialogue = this.view?.dialogue;
    if (!dialogue || !prefs || !clock || this.pending || prefs.mode === 'silent' ||
        snapshot.source !== 'live' || speechBlocked(snapshot) || now - this.lastSpoken < speechGapMs) return null;
    if (inSpeechQuietHours(new Date(clock.localTime.getTime() + now - clock.nowMs))) return null;
    const candidate = key.startsWith('work.kind.')
      ? this.toolTransition(snapshot, prefs.mode).find((entry) => entry.key === key)
      : { key };
    return this.reserve(dialogue, prefs, false, [candidate]);
  }

  settle(offerId: number, displayedAtMs: number | null): boolean {
    const offer = this.pending;
    if (!offer || offer.id !== offerId) return false;
    this.pending = undefined;
    if (displayedAtMs === null) return false;

    this.lastSpoken = displayedAtMs;
    if (offer.key === 'growth.hungry') this.lastHungry = displayedAtMs;
    if (offer.care) this.lastCare = displayedAtMs;
    const recent = this.history.get(offer.key) ?? [];
    this.history.set(offer.key, [offer.sourceText, ...recent.slice(0, 9)]);
    offer.commit?.(displayedAtMs);
    return true;
  }

  private observe({ snapshot, nowMs, prefs, idleSampleMs }: PickInput, night: string | undefined): void {
    const { state, activity_seq, context } = snapshot;
    const wasBusy = this.state !== undefined && busy.has(this.state);
    const isBusy = busy.has(state);
    const terminal = state === 'completed' || state === 'interrupted';
    const kind = isBusy ? context?.tool_kind : undefined;
    const category = context?.tool_category ?? snapshot.tool_category;
    const runId = context?.tool_run_id;
    if (!kind) this.workKind = undefined;
    else if (this.workKind?.key !== `work.kind.${kind}` || this.workKind.category !== category || this.workKind.id !== runId) {
      this.workKind = { key: `work.kind.${kind}`, category, id: runId };
    }
    if (state !== this.state) {
      this.startEdge = isBusy && this.state && restful.has(this.state) ? { since: nowMs } : undefined;
      this.endEdge = terminal && this.state !== undefined ? { night: state === 'completed' ? night : undefined } : undefined;
    }
    if (isBusy) {
      this.busyRun ??= { since: nowMs };
      if (state !== this.state || activity_seq !== this.activitySeq) this.stuckRun = { since: nowMs };
    } else {
      this.busyRun = this.stuckRun = undefined;
    }
    this.state = state;
    this.activitySeq = activity_seq;

    if (prefs.mode === 'silent') this.endEdge = undefined;
    if (night || prefs.mode === 'silent') {
      this.startEdge = undefined;
      this.schedule.idle = this.schedule.work = undefined;
    } else {
      if (restful.has(state)) this.schedule.idle ??= this.nextWindow('idle', nowMs, prefs.mode);
      else this.schedule.idle = undefined;
      if (isBusy && (!wasBusy || !this.schedule.work)) this.schedule.work = this.nextWindow('work', nowMs, prefs.mode);
      else if (!isBusy && !terminal) this.schedule.work = undefined;
    }

    if (idleSampleMs === undefined) return;
    this.comeback = idleSampleMs !== null && idleSampleMs <= freshMs && (this.idleSample ?? 0) >= awayMs
      ? { since: nowMs } : undefined;
    this.idleSample = idleSampleMs ?? undefined;
    if (idleSampleMs === null || idleSampleMs >= awayMs) this.presence = undefined;
    else this.presence ??= { since: nowMs };
  }

  private observeClick(now: number, reaction: Reaction | undefined): boolean {
    this.clicks = this.clicks.filter((at) => now - at < 1200);
    this.clicks.push(now);
    const burst = reaction?.kind === 'burst' || this.clicks.length === 3;
    if (burst) this.clicks = [];
    else this.clicks = this.clicks.slice(-2);
    return burst;
  }

  private toolTransition({ state, context, tool_category }: UiSnapshot, mode: Mode): Candidate[] {
    const run = this.workKind;
    const category = context?.tool_category ?? tool_category;
    if (!busy.has(state) || !run || run.spent || run.key !== `work.kind.${context?.tool_kind}` ||
        run.category !== category || run.id !== context?.tool_run_id ||
        (run.id !== undefined && this.spentToolRuns.has(run.id))) return [];
    const window = this.schedule.work;
    const edge = this.startEdge;
    const commit = (at: number) => {
      if (run.id === undefined) run.spent = true;
      else this.spentToolRuns.add(run.id);
      if (edge) edge.spent = true;
      if (window && this.schedule.work === window) this.schedule.work = this.nextWindow('work', at, mode);
    };
    return [{ key: run.key, commit }, ...(category ? [{ key: `work.tool.${category}`, commit }] : [])];
  }

  private workCandidates({ state, tool_category, context }: UiSnapshot, now: number, mode: Mode): (Candidate | undefined)[] {
    if (state === 'completed' || state === 'interrupted') {
      const edge = this.endEdge;
      const candidate = this.scheduled(state === 'completed' ? 'work.success' : 'work.failure', 'work', now, mode);
      if (!edge || edge.spent || !candidate) return [];
      return [{ ...candidate, commit: (at) => {
        edge.spent = true;
        candidate.commit?.(at);
      } }];
    }
    if (!busy.has(state)) return [];
    const category = context?.tool_category ?? tool_category;
    const tool = category && this.scheduled(`work.tool.${category}`, 'work', now, mode);
    const fallback = state === 'multi_agent' ? 'work.multi' : state === 'processing' || state === 'planning' ? 'work.thinking' : undefined;
    return [tool, fallback ? this.scheduled(fallback, 'work', now, mode) : undefined];
  }

  private nextWindow(clock: Clock, now: number, mode: Mode): Window {
    const [min, max] = windows[mode][clock];
    return { at: now + min + this.index(max - min + 1) };
  }

  private scheduled(key: string, clock: Clock, now: number, mode: Mode): Candidate | undefined {
    const window = this.schedule[clock];
    if (!window || now < window.at) return undefined;
    return { key, commit: (at) => {
      // Observations during an in-flight display can already have started a new window.
      if (this.schedule[clock] === window) this.schedule[clock] = this.nextWindow(clock, at, mode);
    } };
  }

  private dated(key: string, dateId: string, care = false): Candidate | undefined {
    if (this.spokenDates.has(dateId)) return undefined;
    return { key, care, commit: () => { this.spokenDates.add(dateId); } };
  }

  private reserve(dialogue: Dialogue, prefs: SpeechPrefs, night: boolean, candidates: (Candidate | undefined)[], topic?: Topic): SpeechOffer | null {
    for (const candidate of candidates) {
      if (!candidate) continue;
      const lines = dialogue.lines[candidate.key];
      const growth = this.growth;
      const workTopic = candidate.key === 'work.thinking' || candidate.key.startsWith('work.tool.') ? topic : undefined;
      const eligible = (lines ?? []).filter(({ when }) => !when || (
        (when.topic === undefined || when.topic === workTopic) &&
        (when.night === undefined || when.night === night) &&
        (when.mood === undefined || when.mood === growth?.mood) &&
        (when.bond_min === undefined || (growth !== undefined && growth.level >= when.bond_min)) &&
        (when.satiety_below === undefined || (growth !== undefined && growth.satiety < when.satiety_below))
      ))
        .map((line) => ({ line, normalized: line.text.normalize().trim().replace(/\s+/gu, ' ') }));
      if (!eligible.length) {
        if (candidate.key === this.growthRequest && this.dropIneligibleGrowth) this.clearGrowthRequest();
        continue;
      }
      const matched = workTopic ? eligible.filter(({ line }) => line.when?.topic === workTopic) : [];
      const tier = matched.length ? matched : eligible;
      const history = this.history.get(candidate.key) ?? [];
      const fresh = new Set(tier.map(({ normalized }) => normalized)).size > 10
        ? tier.filter(({ normalized }) => !history.includes(normalized)) : [];
      const notLast = tier.filter(({ normalized }) => normalized !== history[0]);
      const nonRepeating = fresh.length ? fresh : notLast.length ? notLast : tier;
      const conditioned = nonRepeating.filter(({ line }) => line.when);
      const pool = conditioned.length ? conditioned : nonRepeating;
      const { line, normalized } = pool[this.index(pool.length)];
      const address = prefs.address !== null && dialogue.address.choices.includes(prefs.address) ? prefs.address : dialogue.address.default;
      const [first = '', ...rest] = Array.from(address);
      const nickname = growth?.nickname;
      const text = line.text.replace(/\{(?:goi|Goi|ten)\}/gu, (token) => {
        if (token === '{Goi}') return first.toUpperCase() + rest.join('');
        return token === '{ten}' && nickname?.trim() ? nickname : address;
      });
      const durationMs = Math.max(3000, Math.min(8000, 2500 + 60 * Array.from(text).length));
      const offerId = ++this.offerId;
      this.pending = { ...candidate, id: offerId, sourceText: normalized };
      if (candidate.key === this.growthRequest) this.clearGrowthRequest();
      const audioUrl = address === 'anh' || address === 'chị' ? line.audio?.[address] : undefined;
      return { offerId, key: candidate.key, text, ...(line.pose !== undefined && { pose: line.pose }), durationMs,
        ...(audioUrl !== undefined && { audioUrl }) };
    }
    return null;
  }

  private index(size: number): number {
    return Math.min(size - 1, Math.floor(this.rng() * size));
  }
}
