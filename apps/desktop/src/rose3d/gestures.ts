import type { Pose3D } from './types';

const duration = {
  head: 800, belly: 720, tail: 760, burst: 940, drag: 320, drop: 540,
  coffee: 2600, peace: 1800, cold: 2200,
  feed: 1700, poke: 600, praise: 1050, clap: 700,
  'high-five': 460, 'high-five-hit': 720, walk: 960, stand: 660, sit: 660,
  'dock-left': 480, 'dock-right': 480, 'dock-bottom': 480,
};

export type Gesture = keyof typeof duration;
export const gestureDuration = (id: Gesture): number => duration[id];

function ease(t: number) {
  const x = Math.max(0, Math.min(1, t));
  return x * x * (3 - 2 * x);
}

// Vertical reach of the v19 thigh and shin, including the ankle's rearward offset.
function reach(thigh: number, knee: number) {
  const a = thigh * Math.PI / 180, b = (thigh + knee) * Math.PI / 180;
  return .1892 * Math.cos(a) - .0138 * Math.sin(a) + .1441 * Math.cos(b) - .0327 * Math.sin(b);
}

// Keep both soles flat while Rose bends to jump or absorb a landing.
function crouch(bend: number) {
  const thigh = -26 * bend, knee = 52 * bend;
  const legs = {
    leftUpperLeg: [thigh, 0, 0], rightUpperLeg: [thigh, 0, 0],
    leftLowerLeg: [knee, 0, 0], rightLowerLeg: [knee, 0, 0],
    leftFoot: [thigh, 0, 0], rightFoot: [thigh, 0, 0],
  } satisfies Pose3D['bones'];
  return { legs, height: reach(thigh, knee) - reach(0, 0) };
}

function stride(ms: number): Pose3D {
  const phase = ms % duration.walk / duration.walk * 2 * Math.PI;
  const step = Math.cos(phase), lift = Math.sin(phase);
  // Centre the swing on the hip-to-ankle line so both feet meet the floor together.
  const centre = -Math.atan2(.0138 + .0327, .1892 + .1441) * 180 / Math.PI;
  const bones: NonNullable<Pose3D['bones']> = {
    hips: [0, 48, 0], chest: [4, 6 * step, 4 * lift], head: [-3, -16 - 4 * step, -3 * lift],
  };
  let height = 0;
  for (const side of ['left', 'right'] as const) {
    const sign = side === 'left' ? 1 : -1;
    const knee = 46 * Math.max(0, sign * lift) ** 2;
    const thigh = centre + sign * step * 17 - knee * .43;
    bones[side + 'UpperLeg'] = [thigh, 0, 0];
    bones[side + 'LowerLeg'] = [knee, 0, 0];
    bones[side + 'Foot'] = [-thigh - knee, 0, 0];
    bones[side + 'UpperArm'] = [3 - sign * step * 22, 0, 0];
    bones[side + 'LowerArm'] = [-16 - sign * step * 7, 0, 0];
    bones[side === 'left' ? 'skirt1_0' : 'skirt7_0'] = [Math.min(0, thigh) * .65, 0, 0];
    height = Math.max(height, reach(thigh, knee));
  }
  return { bones, offset: [0, height - reach(0, 0), 0], gaze: [.4, 0] };
}

function raisedHand(up: number, curl = 0): Pose3D {
  const bones: NonNullable<Pose3D['bones']> = {
    rightUpperArm: [-9 * up, 41 * up, -87 * up],
    rightLowerArm: [-8 * up, -7 * up, 5 * up],
    rightHand: [-34 * up, -17 * up, -4 * up],
    head: [4 * curl, -6 * up, -5 * up],
  };
  if (curl) {
    for (const finger of ['Index', 'Middle', 'Ring', 'Little']) {
      bones['right' + finger + 'Proximal'] = [0, 0, 30 * curl];
      bones['right' + finger + 'Intermediate'] = [0, 0, 45 * curl];
    }
  }
  return { bones, face: { smile: .6 * up, joy: curl } };
}

export function coffeePose(hold: number, sip: number): Pose3D {
  // Two v19 grips, measured at the middle knuckles on opposite sides of the cup.
  const bones: NonNullable<Pose3D['bones']> = { head: [5 * sip, 0, 0] };
  for (const side of ['left', 'right'] as const) {
    const k = side === 'right' ? hold : -hold;
    bones[side + 'Shoulder'] = [8 * hold - 10 * sip, (26 + 11 * sip) * k, (-4 - 14 * sip) * k];
    bones[side + 'UpperArm'] = [-42 * hold - 35 * sip, (-1 - 19 * sip) * k, (-4 + 8 * sip) * k];
    bones[side + 'LowerArm'] = [-57 * hold + 20 * sip, (20 - 13 * sip) * k, (36 - 8 * sip) * k];
    bones[side + 'Hand'] = [-13 * hold + 20 * sip, (2 - 18 * sip) * k, (-31 + 21 * sip) * k];
  }
  return {
    bones, face: { ou: .55 * sip, eyeRelax: .55 * hold, smile: .45 * (hold - sip) },
    gaze: [0, -.5 * hold], prop: hold === 1 ? 'cup' : undefined, sip,
  };
}

export function gesturePose(id: Gesture, ms: number): Pose3D {
  const t = Math.max(0, Math.min(1, ms / duration[id]));
  if (id === 'walk') return stride(Math.max(0, ms));
  if (id === 'stand') return gesturePose('sit', (1 - t) * duration.sit);
  if (id === 'drag' || id === 'drop') {
    const lifting = id === 'drag';
    if (lifting ? t === 0 : t === 1) return {};
    const lift = lifting ? ease(t / .7) : ease(1 - t / .32);
    const tuck = lifting ? ease((t - .3) / .7) : ease(1 - t / .28);
    const land = lifting ? 0 : ease((t - .26) / .17) * ease((.84 - t) / .41);
    const balance = lifting ? 0 : ease(t / .35) * ease((1 - t) / .65);
    const tilt = 5 * lift + 7 * balance * Math.cos((t - .36) * Math.PI * 2);
    const arms = 36 * lift + 34 * balance;
    const { legs, height } = crouch(land);
    legs.leftLowerLeg[0] += 19 * tuck;
    legs.rightLowerLeg[0] += 48 * tuck;
    legs.rightUpperLeg[0] -= 13 * tuck;
    legs.rightFoot[0] += 9 * lift;
    legs.leftFoot[0] += 14 * lift;
    return {
      bones: { ...legs, chest: [8 * land, 0, tilt], head: [-8 * lift + 7 * land, 0, -tilt * .45],
        leftUpperArm: [0, 0, arms + tilt], rightUpperArm: [0, 0, -arms + tilt],
        leftLowerArm: [-9 * lift, 0, -14 * lift], rightLowerArm: [-12 * lift, 0, 12 * lift] },
      face: { surprised: .8 * lift, blink: land, smile: .5 * balance },
      offset: [0, .038 * lift + height, 0],
    };
  }
  if (id === 'high-five-hit' && t === 0) return raisedHand(1);
  if (!t) return {};
  const up = ease(t);
  switch (id) {
    case 'high-five': return raisedHand(up);
    case 'dock-left':
    case 'dock-right': {
      const lean = id === 'dock-left' ? up : -up;
      return { bones: { spine: [0, 0, 9 * lean], head: [0, 13 * lean, -5 * lean] }, gaze: [.65 * lean, 0] };
    }
    case 'dock-bottom':
    case 'sit': {
      const thigh = (id === 'sit' ? -72 : -34) * up, knee = -thigh;
      const lean = 4 * up * (1 - up);
      const back = thigh * Math.PI / 180;
      return {
        bones: { leftUpperLeg: [thigh, 0, 0], rightUpperLeg: [thigh, 0, 0],
          leftLowerLeg: [knee, 0, 0], rightLowerLeg: [knee, 0, 0],
          skirt0_0: [thigh * .9, 0, 0], skirt1_0: [thigh * .7, 0, 0], skirt7_0: [thigh * .7, 0, 0],
          chest: [7 * up + 12 * lean, 0, 0], head: [-9 * up - 5 * lean, 0, 0],
          leftUpperArm: [-30 * up - 18 * lean, 0, -8 * up], rightUpperArm: [-30 * up - 18 * lean, 0, 8 * up] },
        offset: [0, reach(thigh, knee) - reach(0, 0), .1892 * Math.sin(back) + .0138 * (Math.cos(back) - 1)],
      };
    }
  }
  if (t === 1) return {};
  const pulse = ease(t / .32) * ease((1 - t) / .5);
  const blink = ease(t / .14) * ease((.32 - t) / .13);
  switch (id) {
    case 'head': {
      const duck = ease(t / .22) * ease((.58 - t) / .36);
      const smile = ease((t - .14) / .32) * ease((1 - t) / .32);
      return {
        bones: { head: [12 * duck - 5 * smile, 5 * smile, 8 * smile], neck: [3 * duck, 0, 0],
          leftShoulder: [0, 0, 8 * duck], rightShoulder: [0, 0, -8 * duck] },
        face: { blink, smile, joyEyeL: .55 * smile, joyEyeR: .55 * smile },
        gaze: [0, .6 * smile],
      };
    }
    case 'belly': return {
      bones: { chest: [11 * pulse, 0, 0], head: [-9 * pulse, 0, 0],
        leftLowerArm: [-27 * pulse, 0, -48 * pulse], rightLowerArm: [-27 * pulse, 0, 48 * pulse] },
      face: { joy: pulse },
    };
    case 'tail': return {
      bones: { chest: [0, -17 * pulse, 0], head: [8 * pulse, -29 * pulse, 5 * pulse] },
      gaze: [-pulse, -.4 * pulse], face: { surprised: pulse },
    };
    case 'burst': {
      const bend = ease(t / .15) * ease((.25 - t) / .1) + ease((t - .63) / .11) * ease((1 - t) / .26);
      const { legs, height } = crouch(bend);
      const flight = Math.max(0, 1 - ((t - .44) / .19) ** 2);
      const cheer = ease((t - .14) / .22) * ease((1 - t) / .38);
      return {
        bones: { ...legs, chest: [8 * bend, 0, 4 * cheer],
          head: [-7 * cheer, 0, -9 * cheer], leftUpperArm: [0, 0, 72 * cheer],
          rightUpperArm: [0, 0, -62 * cheer], leftLowerArm: [0, -12 * cheer, 18 * cheer],
          rightLowerArm: [0, 12 * cheer, -24 * cheer] },
        offset: [0, .038 * flight + height, 0],
        face: { surprised: .8 * bend * (1 - cheer), happy: cheer, blink },
      };
    }
    case 'poke': return {
      bones: { spine: [-4 * pulse, 0, -6 * pulse], head: [0, -10 * pulse, -8 * pulse] },
      face: { winkR: blink, pout: pulse },
    };
    case 'praise': return {
      bones: { leftShoulder: [0, 0, 11 * pulse], rightShoulder: [0, 0, -11 * pulse],
        head: [6 * pulse, 8 * pulse, -10 * pulse] }, face: { joy: pulse },
    };
    case 'clap': {
      const open = 19 * Math.cos(Math.PI * t) ** 2 * pulse;
      return {
        bones: { leftUpperArm: [-64 * pulse, -18 * pulse, -6 * pulse + open],
          rightUpperArm: [-64 * pulse, 18 * pulse, 6 * pulse - open],
          leftLowerArm: [-43 * pulse, -22 * pulse, -35 * pulse],
          rightLowerArm: [-43 * pulse, 22 * pulse, 35 * pulse],
          leftHand: [-13 * pulse, -31 * pulse, 16 * pulse], rightHand: [-13 * pulse, 31 * pulse, -16 * pulse] },
        face: { joy: pulse },
      };
    }
    case 'coffee': {
      const hold = ease(t / .18) * ease((1 - t) / .18);
      const sip = ease((t - .22) / .22) * ease((.78 - t) / .22);
      const pose = coffeePose(hold, sip);
      if (sip === 1) pose.holdUntil = .56 * duration.coffee;
      return pose;
    }
    case 'peace': {
      const v = ease(t / .32) * ease((1 - t) / .32);
      const wink = ease((t - .28) / .15) * ease((.69 - t) / .15);
      return {
        bones: { head: [0, -5 * v, 9 * v], rightShoulder: [13 * v, 34 * v, -16 * v],
          rightUpperArm: [-35 * v, -3 * v, -47 * v], rightLowerArm: [-31 * v, 19 * v, -28 * v],
          rightHand: [-10 * v, 12 * v, -31 * v], rightIndexProximal: [-17 * v, 0, 0],
          rightMiddleProximal: [17 * v, 0, 0], rightRingProximal: [0, 0, 53 * v],
          rightRingIntermediate: [0, 0, 76 * v], rightLittleProximal: [0, 0, 53 * v],
          rightLittleIntermediate: [0, 0, 76 * v], rightThumbProximal: [42 * v, 0, -9 * v] },
        face: { winkR: wink, joy: v },
        holdUntil: wink === 1 ? .54 * duration.peace : undefined,
      };
    }
    case 'cold': {
      const hold = ease(t / .24) * ease((1 - t) / .24);
      const rub = 12 * hold * Math.sin(10 * Math.PI * t);
      return {
        bones: { head: [9 * hold, 0, 0], leftUpperArm: [-64 * hold + rub * .35, -18 * hold, -6 * hold],
          rightUpperArm: [-64 * hold - rub * .35, 18 * hold, 6 * hold],
          leftLowerArm: [-43 * hold + rub, -22 * hold, -35 * hold],
          rightLowerArm: [-43 * hold - rub, 22 * hold, 35 * hold],
          leftHand: [-13 * hold - rub, -31 * hold, 16 * hold], rightHand: [-13 * hold + rub, 31 * hold, -16 * hold] },
        face: { pout: .55 * hold, browSad: .7 * hold, blink },
        gaze: [0, -.65 * hold],
      };
    }
    case 'feed': {
      const hold = ease(t / .28) * ease((1 - t) / .28);
      const bite = ease((t - .3) / .16) * ease((.72 - t) / .2);
      return {
        bones: { leftUpperArm: [-67 * hold, 4 * hold, -7 * hold], rightUpperArm: [-67 * hold, -4 * hold, 7 * hold],
          leftLowerArm: [-16 * hold, 41 * hold, -49 * hold], rightLowerArm: [-16 * hold, -41 * hold, 49 * hold],
          leftHand: [23 * hold, 61 * hold, -37 * hold], rightHand: [23 * hold, -61 * hold, 37 * hold],
          head: [16 * bite, 0, 0] },
        face: { aa: bite, smile: pulse }, gaze: [0, -.8 * hold], prop: hold === 1 ? 'cake' : undefined,
      };
    }
    case 'high-five-hit': return raisedHand(ease((1 - t) / .66), pulse);
  }
}
