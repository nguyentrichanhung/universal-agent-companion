import type { PresentationState } from '@u2ac/character-engine';
import type { Pose3D } from './types';

const durations: Record<PresentationState, number> = {
  idle: 0, greet: 900, processing: 1350, planning: 1850, working: 1450, coding: 1450,
  reading: 1500, searching: 1300, terminal: 1050, testing: 770, waiting: 0, completed: 900,
  error: 0, interrupted: 0, sleeping: 950, multi_agent: 1150, unknown: 0, disconnected: 0,
};

export function workDuration(state: PresentationState): number {
  return durations[state];
}

function ease(t: number) {
  const p = Math.max(0, Math.min(1, t));
  return p * p * (3 - 2 * p);
}

export function workPose(state: PresentationState, ms: number): Pose3D {
  const end = workDuration(state);
  const t = Math.max(0, Math.min(ms, end));
  const p = end ? ease(t / end) : 1;
  switch (state) {
    case 'idle': return {};
    case 'greet':
      return { bones: { head: [8 * Math.sin(Math.PI * p), 0, -4 * p] }, face: { smile: .8 * p } };
    case 'completed': {
      const lift = ease(t / 360) * ease((end - t) / 500);
      return {
        bones: {
          head: [12 - 15 * p - 5 * lift, 0, 3 * p],
          leftShoulder: [0, 0, 10 * lift], rightShoulder: [0, 0, -10 * lift],
          leftLowerArm: [-22 * lift, 0, 8 * lift], rightLowerArm: [-22 * lift, 0, -8 * lift],
        },
        face: { smile: .85 * p, browJoy: .3 * lift },
      };
    }
    case 'sleeping':
      return { bones: { head: [12 * p, 0, 8 * p], neck: [5 * p, 0, 0] }, face: { blink: p } };
    case 'waiting':
      return { bones: { head: [-5, 0, 8], rightUpperArm: [-15, 0, -40], rightLowerArm: [-24, 18, -66] },
        face: { eyeWide: .55, browJoy: .35 } };
    case 'error':
      return { bones: { head: [7, 0, -4], chest: [4, 0, 0] }, face: { sad: .75, eyeWide: .25 } };
    case 'interrupted':
      return { bones: { head: [-3, -10, -7] }, face: { surprised: .45, browSad: .35 } };
    case 'disconnected':
      return { bones: { head: [13, 19, 4], neck: [5, 0, 0] }, face: { eyeRelax: .7, mouthSad: .5 } };
    case 'unknown':
      return { bones: { head: [0, 5, -6] }, face: { eyeWide: .2 } };
    case 'processing':
    case 'planning':
    case 'reading':
    case 'searching': {
      const think = state === 'planning' ? ease(t / 500) * ease((1250 - t) / 500) : 0;
      const nod = state === 'processing'
        ? -6 * ease(t / 150) + 19 * ease((t - 150) / 240) - 7 * ease((t - 390) / 160) + 9 * ease((t - 550) / 250)
        : 15 * ease(t / 380) - 20 * think;
      const nextLine = state === 'reading' ? ease((t - 800) / 160) : 0;
      const scan = state === 'reading'
        ? -.65 * ease(t / 350) + 1.3 * ease((t - 350) / 450) - 1.3 * nextLine + 1.1 * ease((t - 960) / 540)
        : state === 'searching' ? .85 * Math.sin(2 * Math.PI * p) : 0;
      const writeAt = state === 'planning' ? 1250 : 450;
      const writing = state === 'planning' || state === 'processing';
      const stroke = writing ? Math.sin(5 * Math.PI * ease((t - writeAt) / (end - writeAt))) : 0;
      const follow = writing ? ease((t - writeAt) / 200) * ease((end - t) / 380) : 0;
      const down = state === 'reading' ? -.65 * ease(t / 350) - .25 * nextLine : -.85 * ease(t / 500);
      return {
        prop: 'book', gaze: [scan - .45 * think - .5 * follow, down + 1.25 * think], face: { eyeRelax: .25, browUp: .45 * think },
        bones: {
          head: [nod + 3 * nextLine, scan * 9 - 8 * think - 6 * follow, 3 * follow - 6 * think], neck: [nod * .35, 0, 0],
          leftUpperArm: [-16, -1, -9], leftLowerArm: [-100, -27, -3], leftHand: [28, 60, -4],
          // Keep the book steady with the left hand as the right index rises to the chin.
          rightUpperArm: [-16 - 41 * think, 1 + think, 9 - 13 * think],
          rightLowerArm: [-100 + 27 * think, 27 + 38 * think, 3 + 4 * think],
          rightHand: [28 + 17 * think, -60 + 105 * think + 8 * stroke, 4 - 21 * think + 4 * stroke],
          rightMiddleProximal: [0, 0, 34 * think], rightRingProximal: [0, 0, 40 * think],
          rightLittleProximal: [0, 0, 45 * think],
        },
      };
    }
    case 'working':
    case 'coding':
    case 'terminal':
    case 'testing':
    case 'multi_agent': {
      const testing = state === 'testing', terminal = state === 'terminal';
      const interval = state === 'working' ? 250 : 170;
      const beat = Math.sin((t - 240) * Math.PI / interval) * ease((t - 240) / 120) * ease((end - t) / 170);
      const tap = state === 'multi_agent' ? 0 : testing ? -ease(1 - Math.abs(t - 260) / 170) : beat;
      // The laptop lid hides the wrists from the front. Let the head follow small groups of keystrokes.
      const dip = (at: number) => ease(1 - Math.abs(t - at) / 215);
      const rhythm = state === 'multi_agent' ? 0 : testing ? dip(260)
        : dip(495) + .75 * dip(terminal ? 820 : 940);
      const screen = testing || terminal ? ease((t - end + 340) / 340) : 0;
      const turn = state === 'multi_agent' ? 13 * Math.sin(2 * Math.PI * p) + 6 * p
        : terminal ? -8 * screen : state === 'working' ? 5 * p : 0;
      return {
        prop: 'laptop', gaze: [turn / 22, -.65 * ease(t / 250) + .43 * screen],
        face: { eyeRelax: testing ? .1 : .3, browUp: .35 * screen },
        bones: {
          head: [11 * ease(t / 400) - 7 * screen + 2.6 * rhythm, turn, testing ? 6 * screen : 1.6 * rhythm],
          leftUpperArm: [-25, 10, 4], rightUpperArm: [-25, -10, -4],
          leftLowerArm: [-58, 6, -65], rightLowerArm: [-58, -6, 65],
          leftHand: [-2 - 10 * Math.max(0, tap), 60, -16],
          rightHand: [-2 - 10 * Math.max(0, -tap), -60, 16],
        },
      };
    }
  }
}
