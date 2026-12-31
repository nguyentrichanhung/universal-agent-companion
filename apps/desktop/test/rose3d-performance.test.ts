import { Euler, Vector3 } from 'three';
import { expect, it } from 'vitest';
import { drumBeats, performanceDuration, performancePose } from '../src/rose3d/performance';

it('demonstrates two alternating strikes, then holds the drum for the user', () => {
  const [first, second] = drumBeats('drum-demo');
  expect(second).toBeGreaterThan(first);
  const waiting = performancePose('drum-wait', 0);
  expect(waiting.prop).toBe('drum');
  expect(performanceDuration('drum-wait')).toBe(0);
  expect(performancePose('drum-demo', first).bones!.rightLowerArm[0]).toBeGreaterThan(waiting.bones!.rightLowerArm[0]);
  expect(performancePose('drum-demo', second).bones!.leftLowerArm[0]).toBeGreaterThan(waiting.bones!.leftLowerArm[0]);
  expect(performancePose('drum-demo', performanceDuration('drum-demo'))).toEqual(waiting);
  expect(performancePose('drum-wait', 60_000)).toEqual(waiting);
});

it.each([90, 310, 1250])('repeats a %i ms gap exactly and bows after both strikes', gap => {
  const [first, second] = drumBeats('drum-echo', gap);
  const pose = (ms: number) => performancePose('drum-echo', ms, gap);
  expect(second - first).toBe(gap);
  expect(pose(0)).toEqual(performancePose('drum-wait', 0));
  for (const [time, arm] of [[first, 'rightLowerArm'], [second, 'leftLowerArm']] as const) {
    const pitch = (ms: number) => pose(ms).bones![arm][0];
    expect(pitch(time)).toBeGreaterThan(pitch(time - 40));
    expect(pitch(time)).toBeGreaterThan(pitch(time + 40));
  }
  expect(pose(second + 450).bones!.chest[0]).toBeGreaterThan(10);
  const end = performanceDuration('drum-echo', gap);
  expect(pose(end)).toEqual({});
  expect(pose(end + 60_000)).toEqual({});
});

it.each(['lion-dance', 'hum', 'sway', 'glasses', 'stretch', 'yawn'] as const)(
  '%s moves once and settles at rest', id => {
    const end = performanceDuration(id);
    const middle = performancePose(id, end / 2);
    expect(middle.bones).toBeDefined();
    expect(middle.prop).toBe(id === 'lion-dance' ? 'lion' : undefined);
    expect(performancePose(id, 0)).toEqual({});
    expect(performancePose(id, end)).toEqual({});
    expect(performancePose(id, end + 60_000)).toEqual({});
  },
);

const lion = (ms: number) => performancePose('lion-dance', ms);

it('greets, searches both sides and closes with a deeper bow', () => {
  const end = performanceDuration('lion-dance');
  expect(end).toBe(6000);
  expect(lion(600).bones!.chest[0]).toBeGreaterThan(8);
  expect(lion(1350).bones!.head[1]).toBeLessThan(-8);
  expect(lion(2100).bones!.head[1]).toBeGreaterThan(8);
  expect(lion(5400).bones!.chest[0]).toBeGreaterThan(lion(600).bones!.chest[0]);
});

it('looks ahead of the turn, transfers weight and flicks the wrists with the mane', () => {
  expect(lion(1000).lion!.gaze).toBeLessThan(-.5);
  expect(lion(1000).offset![0]).toBeCloseTo(0);
  expect(lion(1450).offset![0]).toBeLessThan(-.025);
  expect(lion(2150).offset![0]).toBeGreaterThan(.025);
  expect(lion(1450).bones!.rightHand).not.toEqual(lion(2150).bones!.rightHand);
  expect(lion(3160).lion!.jaw).toBeGreaterThan(.85);
  expect(lion(3440).lion!.jaw).toBeLessThan(.1);
});

it('plants both ankles through weight shifts and landing and tucks one knee in flight', () => {
  for (let ms = 25; ms < 6000; ms += 25) {
    if (ms > 3000 && ms < 3320) continue;
    const { bones, offset } = lion(ms);
    for (const side of ['left', 'right']) {
      const sign = side === 'left' ? 1 : -1;
      const rotation = (bone: string) => {
        const [x, y, z] = bones![side + bone].map(v => v * Math.PI / 180);
        return new Euler(x, y, z, 'YXZ');
      };
      const up = new Vector3(0, 1, 0).applyEuler(rotation('Foot'))
        .applyEuler(rotation('LowerLeg')).applyEuler(rotation('UpperLeg'));
      expect(up.y).toBeCloseTo(1, 6);
      const ankle = new Vector3(-.00043 * sign, -.14405, -.03268).applyEuler(rotation('LowerLeg'))
        .add(new Vector3(.00817 * sign, -.1892, -.01376)).applyEuler(rotation('UpperLeg'))
        .add(new Vector3(...offset!));
      expect(ankle.distanceTo(new Vector3(.00774 * sign, -.33325, -.04644))).toBeLessThan(.0015);
    }
  }
  expect(lion(2820).offset![1]).toBeLessThan(-.04);
  expect(lion(3160).offset![1]).toBeCloseTo(.125);
  expect(lion(3160).bones!.rightLowerLeg[0]).toBeGreaterThan(lion(3160).bones!.leftLowerLeg[0]);
  expect(lion(3440).offset![1]).toBeLessThan(-.04);
});

it('keeps the jaw, eyelids, gaze and tassels within their mechanical limits', () => {
  const frames = Array.from({ length: 179 }, (_, i) => lion((i + 1) * 1000 / 30));
  for (const channel of ['gaze', 'sway'] as const) {
    const values = frames.map(frame => frame.lion![channel]!);
    expect(Math.min(...values)).toBeLessThan(-.5);
    expect(Math.max(...values)).toBeGreaterThan(.5);
    expect(Math.max(...values.map(Math.abs))).toBeLessThanOrEqual(1);
  }
  for (const channel of ['jaw', 'blink'] as const) {
    const values = frames.map(frame => frame.lion![channel]);
    expect(Math.min(...values)).toBe(0);
    expect(Math.max(...values)).toBeGreaterThan(.9);
    expect(Math.max(...values)).toBeLessThanOrEqual(1);
  }
});
