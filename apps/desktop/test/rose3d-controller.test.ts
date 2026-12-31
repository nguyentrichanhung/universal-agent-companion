import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { RoseController } from '../src/rose3d/controller';
import { workDuration, workPose } from '../src/rose3d/work';
import type { Pose3D } from '../src/rose3d/types';

beforeEach(() => vi.useFakeTimers());
afterEach(() => { vi.clearAllTimers(); vi.useRealTimers(); });
function scene() {
  const draw = vi.fn<(p: Pose3D) => void>();
  const stage = { draw, hit: vi.fn(() => null), dispose: vi.fn() };
  const rose = new RoseController(stage);
  rose.sync('idle', false, null);
  return { rose, stage, draw, last: () => draw.mock.calls.at(-1)![0] };
}

it('stops drawing at rest, including on an unchanged speech tick, then wakes once on resize', () => {
  const { rose, draw } = scene();
  vi.advanceTimersByTime(1000);
  rose.sync('idle', false, null);
  expect(draw).toHaveBeenCalledTimes(1);
  rose.resize();
  expect(draw).toHaveBeenCalledTimes(2);
  rose.hide();
  vi.advanceTimersByTime(15000);
  expect(draw).toHaveBeenCalledTimes(2);
  expect(vi.getTimerCount()).toBe(0);
});

it('closes the eyelids fully, opens halfway and settles in three idle draws', () => {
  const { draw, last, rose } = scene();
  draw.mockClear();
  vi.advanceTimersToNextTimer();
  expect(last().face?.blink).toBe(1);
  vi.advanceTimersByTime(67);
  expect(last().face?.blink).toBeCloseTo(.5, 1);
  vi.advanceTimersByTime(1000);
  expect(last().face?.blink).toBeUndefined();
  expect(draw).toHaveBeenCalledTimes(3);
  rose.sync('idle', true, null);
  draw.mockClear();
  vi.advanceTimersByTime(7000);
  expect(draw).not.toHaveBeenCalled();
});

it('plays a scheduled idle pose once and keeps the cup in sync when work interrupts', () => {
  const { rose, last } = scene();
  const coffee = { pose: 'daily-coffee', until: 8000 };
  rose.sync('idle', false, null, coffee);
  vi.advanceTimersByTime(1300);
  const sip = last().sip;
  expect(sip).toBeGreaterThan(.9);
  rose.sync('idle', false, null, coffee);
  rose.sync('coding', false, null);
  expect(last().sip).toBe(sip);
  vi.advanceTimersByTime(175);
  expect(last().prop).toBeUndefined();
  vi.advanceTimersByTime(75);
  expect(last().prop).toBe('laptop');
  rose.sync('idle', false, null);
  for (const pose of ['meme-peace', 'weather-cold']) {
    const cue = { pose, until: 8000 };
    rose.sync('idle', false, null, cue);
    expect(rose.occupied).toBe(true);
    vi.advanceTimersByTime(3000);
    rose.sync('idle', false, null);
    rose.sync('idle', false, null, cue);
    expect(rose.occupied).toBe(false);
  }
  rose.sync('idle', true, null, coffee);
  expect(rose.occupied).toBe(false);
});

it.each([['coffee', 1200, 200], ['peace', 830, 120]] as const)('sleeps while holding %s', (id, start, ms) => {
  const { rose, draw } = scene();
  rose.gesture(id);
  vi.advanceTimersByTime(start);
  const count = draw.mock.calls.length;
  vi.advanceTimersByTime(ms);
  expect(draw).toHaveBeenCalledTimes(count);
  vi.advanceTimersByTime(120);
  expect(draw.mock.calls.length).toBeGreaterThan(count);
});

it('reserves the fastest dance frames for the jump and stops after the bow', () => {
  const { rose, draw } = scene();
  rose.menu('lion-dance');
  draw.mockClear();
  vi.advanceTimersByTime(1000);
  expect(draw.mock.calls.length).toBe(20);
  vi.advanceTimersByTime(1800);
  draw.mockClear();
  vi.advanceTimersByTime(600);
  expect(draw.mock.calls.length).toBeGreaterThanOrEqual(17);
  vi.advanceTimersByTime(2700);
  expect(rose.occupied).toBe(false);
  draw.mockClear();
  vi.advanceTimersByTime(1000);
  expect(draw).not.toHaveBeenCalled();
});

it('sleeps between widely spaced drum beats and wakes for the second', () => {
  const { rose, draw } = scene();
  rose.menu('drum-demo');
  vi.advanceTimersByTime(1200);
  rose.respond();
  vi.advanceTimersByTime(2000);
  rose.respond();
  vi.advanceTimersByTime(500);
  const count = draw.mock.calls.length;
  vi.advanceTimersByTime(1500);
  expect(draw).toHaveBeenCalledTimes(count);
  vi.advanceTimersByTime(300);
  expect(draw.mock.calls.length).toBeGreaterThan(count);
});

it('puts away the plate as soon as the arms lower for ordinary work', () => {
  const { rose, last } = scene();
  rose.menu('feed');
  vi.advanceTimersByTime(850);
  expect(last().prop).toBe('cake');
  rose.sync('reading', false, null);
  vi.advanceTimersByTime(50);
  expect(last().prop).toBeUndefined();
  vi.advanceTimersByTime(220);
  expect(last().prop).toBe('book');
});

it('does not replay an idle cue when the pointer leaves or lift higher on a quick release', () => {
  const { rose, last } = scene();
  const cue = { pose: 'meme-peace', until: 8000 };
  rose.sync('idle', false, null, cue, false);
  rose.sync('idle', false, null, cue, true);
  expect(rose.occupied).toBe(false);
  rose.gesture('drag');
  vi.advanceTimersByTime(85);
  const height = last().offset?.[1];
  rose.gesture('drop');
  expect(last().offset?.[1]).toBe(height);
  vi.advanceTimersByTime(250);
  expect(rose.occupied).toBe(false);
});

it('keeps the current motion on repeated state and settles when busy', () => {
  const { rose, draw } = scene();
  rose.sync('coding', false, null);
  vi.advanceTimersByTime(workDuration('coding') + 100);
  const count = draw.mock.calls.length;
  rose.sync('coding', false, null);
  vi.advanceTimersByTime(500);
  expect(draw).toHaveBeenCalledTimes(count);
});

it.each(['waiting', 'error', 'disconnected'] as const)('interrupts a show immediately for %s', state => {
  const { rose, last, draw } = scene();
  rose.menu('drum-demo');
  vi.advanceTimersByTime(1400);
  expect(last().prop).toBe('drum');
  rose.sync(state, false, null);
  expect(last()).toEqual(workPose(state, workDuration(state)));
  const count = draw.mock.calls.length;
  vi.advanceTimersByTime(8000);
  expect(draw).toHaveBeenCalledTimes(count);
  expect(rose.respond()).toBe(false);
});

it('closes a gesture for normal work, cancels a wait, and never revives an interrupted performance', () => {
  const { rose, draw, last } = scene();
  rose.menu('lion-dance');
  vi.advanceTimersByTime(500);
  rose.sync('reading', false, null);
  expect(last().prop).toBe('lion');
  vi.advanceTimersByTime(500);
  expect(last().prop).toBe('book');
  rose.sync('idle', false, null);
  rose.menu('high-five');
  vi.advanceTimersByTime(700);
  rose.sync('coding', false, null);
  expect(rose.respond()).toBe(false);
  expect(draw).toHaveBeenCalled();
});

it('accepts exactly two beats and cancels pending interactions on reduced motion', () => {
  const { rose, last } = scene();
  rose.menu('drum-demo');
  vi.advanceTimersByTime(1300);
  expect(rose.respond()).toBe(true);
  vi.advanceTimersByTime(450);
  expect(rose.respond()).toBe(true);
  expect(rose.respond()).toBe(false);
  vi.advanceTimersByTime(2000);
  expect(last().prop).toBeUndefined();
  rose.menu('high-five');
  rose.sync('idle', true, null);
  expect(rose.respond()).toBe(false);
  expect(vi.getTimerCount()).toBe(0);
});

it('drops late lip data after a voice interrupt and does not draw when disposed', async () => {
  const { rose, draw, stage } = scene();
  let open!: (value: (s: number) => Record<string, number>) => void;
  const lips = new Promise<(s: number) => Record<string, number>>(resolve => { open = resolve; });
  rose.speak({ currentTime: 1, paused: false, ended: false }, lips);
  rose.stopSpeaking();
  rose.dispose();
  const count = draw.mock.calls.length;
  open(() => ({ aa: 1 }));
  await Promise.resolve();
  vi.advanceTimersByTime(3000);
  expect(draw).toHaveBeenCalledTimes(count);
  expect(stage.dispose).toHaveBeenCalledOnce();
});

it('keeps play taps away from the normal click and growth path, even on a miss', () => {
  const { rose, stage } = scene();
  rose.menu('drum-demo');
  expect(rose.interactive).toBe(true);
  expect(rose.respond()).toBe(false);
  vi.advanceTimersByTime(1400);
  expect(rose.respond(.1,.1)).toBe(false);
  expect(stage.hit).toHaveBeenCalled();
  expect(rose.interactive).toBe(true);
  vi.advanceTimersByTime(5500);
  expect(rose.interactive).toBe(false);
  expect(rose.occupied).toBe(false);
});

it('retains an action when leaving a dock pose and applies the latest dock afterwards', () => {
  const { rose, last } = scene();
  rose.sync('idle', false, 'left');
  rose.menu('feed');
  rose.sync('idle', false, null);
  vi.advanceTimersByTime(700);
  expect(last().prop).toBe('cake');
  rose.sync('idle', false, 'right');
  vi.advanceTimersByTime(1500);
  expect(last().bones?.spine?.[2]).toBeLessThan(0);
});

it('claps at the end of the praise recording and abandons a pending clap on stop', async () => {
  const { rose, last } = scene();
  const audio = { currentTime: .2, duration: 2, paused: false, ended: false };
  await rose.speak(audio, Promise.resolve(() => ({})), true);
  expect(rose.occupied).toBe(false);
  audio.currentTime = 1.65;
  vi.advanceTimersByTime(360);
  expect(last().bones?.rightLowerArm).toBeDefined();
  rose.stopSpeaking();
  vi.advanceTimersByTime(800);
  audio.currentTime = 0;
  await rose.speak(audio, Promise.resolve(() => ({})), true);
  rose.stopSpeaking();
  audio.currentTime = 1.8;
  vi.advanceTimersByTime(200);
  expect(rose.occupied).toBe(false);
});

it('does not restart closing on a second busy state and looks around after sitting', () => {
  const { rose, last } = scene();
  rose.gesture('sit');
  vi.advanceTimersByTime(700);
  rose.look(.8, .6);
  vi.advanceTimersByTime(300);
  expect(last().gaze).toEqual([.8, .6]);
  expect(last().bones?.leftUpperLeg).toBeDefined();
  rose.menu('lion-dance');
  vi.advanceTimersByTime(1100);
  rose.sync('processing', false, null);
  vi.advanceTimersByTime(50);
  rose.sync('coding', false, null);
  expect(last().prop).toBe('lion');
  vi.advanceTimersByTime(220);
  expect(last().prop).toBe('laptop');
});
