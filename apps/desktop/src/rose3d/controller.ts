import { busyStates, type DockSide, type Pose, type PresentationState } from '@u2ac/character-engine';
import { coffeePose, gestureDuration, gesturePose, type Gesture } from './gestures';
import { performanceDuration, performancePose, type Show } from './performance';
import type { RoseStage } from './stage';
import type { Pose3D, Vec3 } from './types';
import { workDuration, workPose } from './work';

type Mouth = (seconds: number) => Record<string, number>;
type Playback = Pick<HTMLAudioElement, 'currentTime' | 'paused' | 'ended'> & { duration?: number };
type Action = {
  id: Gesture | Show | 'close';
  start: number;
  duration: number;
  pose: (ms: number) => Pose3D;
  done?: (finished: boolean) => void;
};

const attention = (state: PresentationState) => state === 'waiting' || state === 'error' || state === 'disconnected';
const waitMs = 5000;
const closeMs = 220;

// Finish the current gesture without waiting for a whole performance or another tap.
function lower(pose: Pose3D, progress: number): Pose3D {
  const k = 1 - progress * progress * (3 - 2 * progress);
  if (pose.prop === 'cup') return coffeePose(Math.min(1, k / .4), (pose.sip ?? 0) * Math.max(0, (k - .4) / .6));
  const scale = (v: Vec3): Vec3 => [v[0] * k, v[1] * k, v[2] * k];
  return {
    prop: pose.prop === 'cake' && progress > 0 ? undefined : pose.prop,
    lion: pose.lion && {
      jaw: pose.lion.jaw * k, blink: pose.lion.blink * k,
      gaze: (pose.lion.gaze ?? 0) * k, sway: (pose.lion.sway ?? 0) * k,
    },
    gaze: pose.gaze && [pose.gaze[0] * k, pose.gaze[1] * k],
    bones: Object.fromEntries(Object.entries(pose.bones ?? {}).map(([id, v]) => [id, scale(v)])),
    offset: pose.offset && scale(pose.offset),
    face: Object.fromEntries(Object.entries(pose.face ?? {}).map(([id, v]) => [id, v * k])),
  };
}

export class RoseController {
  private state: PresentationState = 'idle';
  private dock: DockSide | null = null;
  private reduced = false;
  private visible = false;
  private since = 0;
  private action?: Action;
  private timer?: ReturnType<typeof setTimeout>;
  private wake?: ReturnType<typeof setTimeout>;
  private blink = -Infinity;
  private beat?: number;
  private aim?: { x: number; y: number; start: number; from: [number, number] };
  private voice?: { audio: Playback; mouth: Mouth; clap: boolean };
  private voiceVersion = 0;
  private last: Pose3D = {};
  private idleShow?: Pose['idleShow'];

  constructor(private stage: RoseStage) {}

  get seated() { return this.action?.id === 'sit'; }
  get occupied() { return !!this.action && (!this.seated || !!this.action.done); }
  get interactive() {
    const id = this.action?.id;
    return id === 'high-five' || id === 'high-five-hit' || !!id?.startsWith('drum-');
  }
  get walking() { return this.action?.id === 'walk' || this.action?.id === 'stand'; }

  sync(state: PresentationState, reduced: boolean, dock: DockSide | null, idleShow?: Pose['idleShow'], canFidget = true) {
    const fresh = idleShow && this.idleShow !== idleShow;
    if (idleShow) this.idleShow = idleShow;
    if (this.visible && reduced === this.reduced) {
      if (state === this.state && (dock === this.dock || this.occupied)) {
        this.dock = dock;
        if (fresh && canFidget && state === 'idle' && !dock && !this.occupied && !this.voice && !reduced) {
          switch (idleShow.pose) {
            case 'daily-coffee': this.gesture('coffee'); break;
            case 'weather-cold': this.gesture('cold'); break;
            case 'meme-peace': this.gesture('peace'); break;
            case 'daily-stretch': this.show('stretch'); break;
            case 'meme-music': this.show('hum'); break;
            case 'cool-shades': this.show('glasses'); break;
          }
        }
        return;
      }
      if (this.action?.id === 'close' && busyStates.has(state)) {
        this.state = state;
        this.dock = dock;
        return;
      }
    }
    const now = performance.now();
    const closing = this.occupied && !this.waiting() && !reduced && busyStates.has(state) && !busyStates.has(this.state);
    const previous = this.last;
    this.clear();
    this.visible = true;
    this.state = state;
    this.reduced = reduced;
    this.dock = dock;
    this.since = now;
    if (attention(state) || reduced) {
      this.voiceVersion++;
      this.voice = undefined;
      this.since -= workDuration(state);
    } else if (closing) {
      this.action = { id: 'close', start: now, duration: closeMs, pose: ms => lower(previous, ms / closeMs) };
      this.since += closeMs;
    }
    this.paint();
  }

  private clear() {
    clearTimeout(this.timer);
    clearTimeout(this.wake);
    this.timer = this.wake = undefined;
    this.blink = -Infinity;
    this.aim = undefined;
    this.beat = undefined;
    const previous = this.action;
    this.action = undefined;
    previous?.done?.(false);
  }

  hide() {
    this.visible = false;
    this.clear();
    this.stopSpeaking();
  }

  dispose() { this.hide(); this.stage.dispose(); }
  resize() { if (this.visible) this.paint(); }

  private get movable() { return this.visible && !this.reduced && !attention(this.state); }

  look(x: number, y: number) {
    if (!this.movable || this.occupied || busyStates.has(this.state)) return;
    if (x === this.aim?.x && y === this.aim?.y) return;
    this.aim = { x, y, start: performance.now(), from: this.last.gaze ?? [0, 0] };
    if (!this.timer) this.paint();
  }

  gesture(id: Gesture, done?: Action['done']) {
    if (!this.movable) { done?.(false); return; }
    const start = performance.now();
    const partial = id === 'drop' && this.action?.id === 'drag' && start - this.action.start < this.action.duration;
    const held = this.last;
    this.clear();
    this.action = partial
      ? { id, start, duration: closeMs, pose: ms => lower(held, ms / closeMs), done }
      : { id, start, duration: gestureDuration(id), pose: ms => gesturePose(id, ms), done };
    this.paint();
  }

  cancelAction() {
    if (!this.action) return;
    this.clear();
    this.paint();
  }

  clapAfterPraise() {
    if (this.state !== 'idle' || (this.action && this.action.id !== 'praise')) return false;
    this.gesture('clap');
    return true;
  }

  private show(id: Show, gap?: number) {
    this.clear();
    this.action = { id, start: performance.now(), duration: performanceDuration(id, gap), pose: ms => performancePose(id, ms, gap) };
    this.paint();
  }

  menu(id: string) {
    if (!this.movable || busyStates.has(this.state)) return;
    switch (id) {
      case 'praise': case 'poke': case 'feed': case 'high-five': this.gesture(id); break;
      case 'lion-dance': case 'sway': case 'hum': case 'drum-demo': this.show(id); break;
    }
  }

  fidget(hour: number) {
    if (!this.movable || this.state !== 'idle' || this.occupied || this.dock || this.voice) return;
    this.show(hour >= 22 || hour < 6 ? 'yawn' : hour < 12 ? 'stretch' : 'glasses');
  }

  private waiting() {
    const a = this.action;
    return a?.id === 'drum-wait' || (a?.id === 'high-five' && performance.now() - a.start >= a.duration);
  }

  respond(x?: number, y?: number): boolean {
    if (!this.waiting()) return false;
    const hand = this.action?.id === 'high-five';
    if (x !== undefined && y !== undefined && this.stage.hit(x, y) !== (hand ? 'hand' : 'drum')) return false;
    if (hand) this.gesture('high-five-hit');
    else if (this.beat === undefined) this.beat = performance.now();
    else this.show('drum-echo', performance.now() - this.beat);
    return true;
  }

  async speak(audio: Playback, pending: Promise<Mouth>, clap = false) {
    const version = ++this.voiceVersion;
    const mouth = await pending.catch(() => undefined);
    if (!mouth || version !== this.voiceVersion || !this.movable || audio.ended || audio.paused) return;
    this.voice = { audio, mouth, clap };
    this.paint();
  }

  stopSpeaking() {
    this.voiceVersion++;
    if (!this.voice) return;
    this.voice = undefined;
    if (this.visible) this.paint();
  }

  private paint() {
    clearTimeout(this.timer);
    this.timer = undefined;
    if (!this.visible) return;
    const now = performance.now();
    const a = this.action;
    const elapsed = a ? now - a.start : now - this.since;
    const duration = a?.duration ?? workDuration(this.state);
    const holding = a && ['walk', 'drag', 'sit', 'high-five', 'drum-wait'].includes(a.id);
    if (a && elapsed >= duration && holding && a.done) {
      const done = a.done;
      a.done = undefined;
      done(true);
    }
    if (a && elapsed >= duration && !holding) {
      this.action = undefined;
      a.done?.(true);
      if (a.id === 'drum-demo') this.show('drum-wait');
      else this.paint();
      return;
    }
    const docked = !a && this.dock && this.state === 'idle';
    const pose = a ? a.pose(elapsed) : docked ? gesturePose(`dock-${this.dock!}`, this.reduced ? 1000 : elapsed)
      : workPose(this.state, Math.max(0, elapsed));
    let moving = a?.id === 'walk' || elapsed < (docked ? gestureDuration(`dock-${this.dock!}`) : duration);
    if (this.aim) {
      const { x, y, start, from } = this.aim;
      const t = Math.min(1, (now - start) / 220);
      const k = Math.min(1, 2 * t);
      pose.gaze = [from[0] + (x - from[0]) * k, from[1] + (y - from[1]) * k];
      pose.bones = { ...pose.bones, head: [-4 * y * t, 7 * x * t, 0] };
      moving ||= t < 1;
    }
    if (this.voice) {
      const { audio, mouth } = this.voice;
      if (audio.paused || audio.ended) this.voice = undefined;
      else if (this.voice.clap && audio.duration && audio.duration - audio.currentTime <= .45) {
        this.voice.clap = false;
        if (this.clapAfterPraise()) return;
      } else pose.face = { ...pose.face, ...mouth(audio.currentTime) };
    }
    const blinkMs = now - this.blink;
    // At 15 FPS, draw closed, halfway open, then rest. Skip missed frames on a busy desktop.
    if (blinkMs < 134) {
      pose.face = { ...pose.face, blink: 1 - blinkMs / 134 };
      moving = true;
    }
    this.last = pose;
    this.stage.draw(pose);
    if (!this.movable) return;
    if (this.waiting() && !this.wake) {
      this.wake = setTimeout(() => {
        this.wake = undefined;
        const held = this.last;
        this.clear();
        this.action = { id: 'drop', start: performance.now(), duration: closeMs, pose: ms => lower(held, ms / closeMs) };
        this.paint();
      }, waitMs);
    }
    if (moving || this.voice) {
      const slowDance = a?.id === 'lion-dance' && (elapsed < 2700 || elapsed >= 3500);
      const fps = this.voice ? 24 : slowDance ? 20 : a ? 30 : 15;
      const delay = !this.voice && pose.holdUntil ? pose.holdUntil - elapsed : 0;
      this.timer = setTimeout(() => this.paint(), Math.max(delay, Math.ceil(1000 / fps)));
    } else if (!this.wake && !this.occupied && this.state === 'idle') {
      this.wake = setTimeout(() => {
        this.wake = undefined;
        this.blink = performance.now();
        this.paint();
      }, 3000 + Math.random() * 3000);
    }
  }
}
