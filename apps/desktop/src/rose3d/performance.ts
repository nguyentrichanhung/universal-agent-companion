import type { Pose3D } from './types';

export type Show = 'lion-dance' | 'hum' | 'sway' | 'drum-demo' | 'drum-wait' | 'drum-echo'
  | 'glasses' | 'stretch' | 'yawn';

const durations = {
  'lion-dance': 6000, hum: 2900, sway: 3200, glasses: 1150, stretch: 2350, yawn: 2100,
  'drum-wait': 0,
};

export function drumBeats(id: 'drum-demo' | 'drum-echo', gapMs = 480): [number, number] {
  return id === 'drum-demo' ? [400, 880] : [240, 240 + gapMs];
}

export function performanceDuration(id: Show, gapMs?: number): number {
  if (id === 'drum-demo' || id === 'drum-echo') {
    return drumBeats(id, gapMs)[1] + (id === 'drum-demo' ? 240 : 900);
  }
  return durations[id];
}

function ease(t: number) {
  const x = Math.max(0, Math.min(t, 1));
  return x * x * (3 - 2 * x);
}

function drumPose(id: 'drum-demo' | 'drum-echo' | 'drum-wait', ms: number, gapMs?: number): Pose3D {
  const [first, second] = id === 'drum-wait' ? [Infinity, Infinity] : drumBeats(id, gapMs);
  const after = ms - second;
  const echo = id === 'drum-echo';
  const raise = echo ? 1 - ease((after - 200) / 360) : id === 'drum-demo' ? ease(ms / 240) : 1;
  const bow = echo ? ease((after - 190) / 260) * ease((900 - after) / 450) : 0;
  const strike = (beat: number) => ease(1 - Math.abs(ms - beat) / 160);
  const right = strike(first);
  const left = strike(second);
  const nod = Math.max(right, left);
  // Mirrored v19 fingertips touch the tilted drum at x ±.064, z .207.
  return {
    prop: 'drum',
    holdUntil: ms >= first + 160 && ms < second - 160 ? second - 160 : undefined,
    bones: {
      rightUpperArm: [-43 * raise + 6 * right, 3 * raise + right, -3 * right],
      rightLowerArm: [-64 * raise + 16 * right, 47 * raise + 6 * right, 8 * raise + 7 * right],
      rightHand: [-raise + 12 * right, raise - 10 * right, 4 * right],
      leftUpperArm: [-43 * raise + 6 * left, -3 * raise - left, 3 * left],
      leftLowerArm: [-64 * raise + 16 * left, -47 * raise - 6 * left, -8 * raise - 7 * left],
      leftHand: [-raise + 12 * left, -raise + 10 * left, -4 * left],
      chest: [14 * bow, 0, 0],
      head: [6 * nod + 10 * bow, 0, 4 * raise * (1 - nod)],
    },
    gaze: [0, -0.65 * nod],
    face: { smile: 0.5 * raise, happy: 0.85 * bow },
  };
}

// Time (ms), pitch, turn, lean, knee flexion, weight shift (degrees), jaw, gaze.
const lionKeys = [
  // Wake, raise the head and salute.
  [0, 0, 0, 0, 0, 0, 0, 0],
  [300, -7, 0, 0, 6, 0, .75, 0],
  [600, 18, 0, 0, 38, 0, 0, 0],
  [870, -4, 0, 0, 13, 0, .45, 0],
  // Search. The eyes move first, then the head and hips follow.
  [1020, -4, -3, 1, 14, 0, .35, -.9],
  [1350, 1, -32, 10, 27, -6, .14, -.6],
  [1590, 14, -35, 15, 49, -8, .43, -.3],
  [1740, 10, -30, 12, 40, -7, 0, .95],
  [2110, -4, 31, -11, 20, 6, .7, .65],
  [2380, 15, 34, -16, 51, 8, .18, .25],
  [2580, -10, 14, -4, 8, 4, .88, -.32],
  // Coil, spring up to pluck the greens, close the jaw and absorb the landing.
  [2820, 18, -6, 3, 68, -1, .05, .25],
  [3000, -4, 4, -2, 0, 0, .76, .35],
  [3160, -8, 14, -7, 0, 0, 1, .12],
  [3320, 4, 6, -3, 0, 0, .04, 0],
  [3440, 20, 1, 0, 66, 0, 0, 0],
  // Chew, shake the mane, offer the blessing and bow.
  [3740, -1, -15, 9, 24, -4, .47, -.55],
  [3900, 9, -20, 12, 38, -5, 0, -.35],
  [4090, 0, -11, 5, 24, -3, .39, .67],
  [4220, 6, 5, -3, 31, 0, 0, .85],
  [4420, -3, 25, -15, 16, 6, .52, .38],
  [4690, 5, -22, 14, 37, -5, .02, -.46],
  [4950, -10, 3, -2, 6, 1, 1, 0],
  [5070, -7, 0, 0, 10, 0, .81, 0],
  [5400, 28, 0, 0, 52, 0, 0, 0],
  [5540, 28, 0, 0, 52, 0, 0, 0],
  [5800, -2, 0, 0, 5, 0, .23, 0],
  [durations['lion-dance'], 0, 0, 0, 0, 0, 0, 0],
];

function lionPose(ms: number): Pose3D {
  const next = lionKeys.findIndex(key => key[0] >= ms);
  const from = lionKeys[next - 1], to = lionKeys[next];
  const phase = (ms - from[0]) / (to[0] - from[0]);
  const t = ease(phase);
  const [, pitch, turn, lean, knee, shift, jaw, gaze] = from.map((value, i) => value + (to[i] - value) * t);
  const lift = ease(ms / 300) * ease((durations['lion-dance'] - ms) / 300);
  const blink = Math.max(1 - ease((ms - 65) / 165),
    ...[600, 1700, 3440, 3900, 4690, 5450].map(at => ease(1 - Math.abs(ms - at) / 110)));
  const flight = Math.max(0, 1 - ((ms - 3160) / 160) ** 2);
  // Fringe trails the turn, and hangs vertically when the head tilts.
  const sway = -.035 * lean - (to[2] - from[2]) * phase * (1 - phase) * .05;

  // Roll the bent legs under the hips. Convert Z then X to the v19 YXZ order.
  const thigh = -.43 * knee, shin = thigh + knee;
  const rad = Math.PI / 180;
  const a = thigh * rad, b = shin * rad, r = -shift * rad;
  const legX = Math.asin(Math.cos(r) * Math.sin(a)) / rad;
  const legY = Math.atan2(Math.sin(r) * Math.sin(a), Math.cos(a)) / rad;
  const legZ = Math.atan2(Math.sin(r), Math.cos(r) * Math.cos(a)) / rad;
  const reach = .1892 * Math.cos(a) + .14405 * Math.cos(b) - .01376 * Math.sin(a) - .03268 * Math.sin(b);
  const dz = .1892 * Math.sin(a) + .14405 * Math.sin(b) + .01376 * (Math.cos(a) - 1) + .03268 * (Math.cos(b) - 1);
  return {
    prop: 'lion', lion: { jaw, blink, gaze, sway },
    offset: [-reach * Math.sin(r), reach * Math.cos(r) - .33325 + .125 * flight, dz],
    bones: {
      chest: [.7 * pitch, .65 * turn, .7 * lean], head: [.3 * pitch, .35 * turn, .3 * lean],
      rightShoulder: [0, 0, -10 * lift], leftShoulder: [0, 0, 10 * lift],
      rightUpperArm: [0, 32 * lift + .45 * turn, -97 * lift + .3 * lean],
      leftUpperArm: [0, -32 * lift + .45 * turn, 97 * lift + .3 * lean],
      rightLowerArm: [0, 8 * lift, -17 * lift], leftLowerArm: [0, -8 * lift, 17 * lift],
      rightHand: [-.4 * pitch, 9 * jaw, .55 * lean - 8 * sway],
      leftHand: [-.4 * pitch, -9 * jaw, .55 * lean - 8 * sway],
      leftUpperLeg: [legX - 9 * flight, legY, legZ + 5 * flight],
      rightUpperLeg: [legX - 47 * flight, legY, legZ - 17 * flight],
      leftLowerLeg: [knee + 21 * flight, 0, 0], rightLowerLeg: [knee + 79 * flight, 0, 0],
      leftFoot: [-shin + 12 * flight, 0, shift], rightFoot: [-shin + 8 * flight, 0, shift],
      skirt0_0: [thigh - 14 * flight, 0, 0], skirt1_0: [.7 * thigh, 0, 0],
      skirt7_0: [.7 * thigh - 22 * flight, 0, -6 * flight], skirt6_0: [-8 * flight, 0, -6 * flight],
    },
    gaze: [.55 * gaze, -pitch / 40],
    face: { smile: .5 * lift, joy: .48 * jaw, happy: .75 * flight, blink: .88 * blink },
  };
}

export function performancePose(id: Show, ms: number, gapMs?: number): Pose3D {
  const end = performanceDuration(id, gapMs);
  if (id === 'drum-wait' || (id === 'drum-demo' && ms >= end)) return drumPose('drum-wait', 0);
  if (ms >= end || (ms <= 0 && id !== 'drum-echo')) return {};
  if (id === 'drum-demo' || id === 'drum-echo') return drumPose(id, ms, gapMs);

  const t = ms / end;
  const k = ease(t * 3) * ease((1 - t) * 3);
  const beat = Math.sin(2 * Math.PI * t * 3) * k;
  switch (id) {
    case 'lion-dance': return lionPose(ms);
    case 'hum':
      return {
        bones: { chest: [-2 * k, 0, 3 * beat], head: [-5 * k, 5 * beat, 6 * beat] },
        face: { blink: 0.85 * k, smile: 0.55 * k, ou: 0.2 * k + 0.1 * beat },
      };
    case 'sway':
      return {
        bones: {
          chest: [0, 6 * beat, 9 * beat], head: [2 * k, 0, -5 * beat],
          leftShoulder: [0, 0, 12 * beat], rightShoulder: [0, 0, 12 * beat],
          leftUpperArm: [0, 0, 16 * k - 8 * beat], rightUpperArm: [0, 0, -16 * k - 8 * beat],
        },
        face: { smile: 0.85 * k },
      };
    case 'glasses': {
      // v19 wears the lenses on her crown. Reach for the frame by her right ear.
      const push = ease((t - 0.35) * 8) * ease((0.65 - t) * 8);
      return {
        bones: {
          rightUpperArm: [-3 * k, 12 * k, -73 * k - 3 * push],
          rightLowerArm: [-8 * k, -4 * k, -40 * k], rightHand: [-6 * k, -5 * k, -69 * k],
          head: [3 * push, 0, -3 * k],
        },
        face: { blink: 0.65 * push, smile: 0.3 * k },
      };
    }
    case 'stretch':
      return {
        bones: {
          chest: [-6 * k, 0, 0], head: [-7 * k, 0, 3 * k],
          leftUpperArm: [0, 0, 98 * k], rightUpperArm: [0, 0, -98 * k],
          leftLowerArm: [0, -15 * k, 18 * k], rightLowerArm: [0, 15 * k, -18 * k],
        },
        face: { happy: 0.75 * k },
      };
    case 'yawn':
      return {
        bones: {
          rightUpperArm: [-22 * k, 32 * k, -55 * k], rightLowerArm: [-91 * k, 39 * k, -21 * k],
          rightHand: [-7 * k, 8 * k, 15 * k], head: [-8 * k, 0, -4 * k],
        },
        face: { blink: k, aa: 0.9 * k * Math.sin(Math.PI * t) },
      };
  }
}
