import { describe, expect, it } from 'vitest';
import { gestureDuration, gesturePose, type Gesture } from '../src/rose3d/gestures';

const end = (id: Gesture) => gesturePose(id, gestureDuration(id));

describe('Rose v19 gestures', () => {
  it('settles after each reaction and distinguishes contact regions', () => {
    const reactions = ['head', 'belly', 'tail', 'burst', 'feed', 'poke', 'praise', 'clap'] as const;
    const peaks = reactions.map(id => {
      expect(gesturePose(id, 0)).toEqual({});
      expect(end(id)).toEqual({});
      expect(gesturePose(id, 9000)).toEqual({});
      return gesturePose(id, gestureDuration(id) / 2);
    });
    expect(new Set(peaks.map(pose => JSON.stringify(pose.bones))).size).toBe(reactions.length);
    expect(peaks[4].prop).toBe('cake');
    expect(peaks[6].bones?.rightShoulder).toBeDefined();
    expect(peaks[7].bones?.leftHand).toBeDefined();
  });

  it('shows the cake only when both hands are holding it', () => {
    for (const ms of [34, 360, 1340, 1666]) expect(gesturePose('feed', ms).prop).toBeUndefined();
    for (const ms of [500, 850, 1200]) expect(gesturePose('feed', ms).prop).toBe('cake');
  });

  it('ducks into a pat before looking up, and springs up on a triple tap', () => {
    const duck = gesturePose('head', 160), smile = gesturePose('head', 520);
    expect(duck.face!.blink).toBeGreaterThan(.7);
    expect(duck.bones!.head[0]).toBeGreaterThan(smile.bones!.head[0]);
    expect(smile.face!.smile).toBeGreaterThan(duck.face!.smile);
    expect(smile.gaze![1]).toBeGreaterThan(0);
    expect(gesturePose('burst', 140).offset![1]).toBeLessThan(0);
    const jump = gesturePose('burst', 410);
    expect(jump.offset![1]).toBeGreaterThan(.03);
    expect(jump.bones!.leftUpperArm[2]).toBeGreaterThan(50);
    expect(jump.face!.happy).toBeGreaterThan(.5);
    expect(gesturePose('burst', 700).offset![1]).toBeLessThan(0);
  });

  it('lets the feet trail, tucks the knees, lands and regains balance once', () => {
    const lifted = gesturePose('drag', 125), held = end('drag');
    expect(lifted.offset![1]).toBeGreaterThan(0);
    expect(lifted.bones!.rightLowerLeg[0]).toBeLessThan(held.bones!.rightLowerLeg[0] / 3);
    expect(held.bones!.rightLowerLeg[0]).toBeGreaterThan(held.bones!.leftLowerLeg[0]);
    expect(gesturePose('drag', 8000)).toEqual(held);
    const landing = gesturePose('drop', 225), recovery = gesturePose('drop', 420);
    expect(landing.offset![1]).toBeLessThan(0);
    expect(landing.bones!.rightLowerLeg[0]).toBeGreaterThan(recovery.bones!.rightLowerLeg[0]);
    expect(landing.bones!.chest[2] * recovery.bones!.chest[2]).toBeLessThan(0);
  });

  it('leans forward for balance between seated and standing poses', () => {
    const middle = gesturePose('sit', 330);
    expect(middle.bones!.chest[0]).toBeGreaterThan(end('sit').bones!.chest[0]);
    expect(middle).toEqual(gesturePose('stand', 330));
    for (const ms of [65, 165, 330, 495, 660]) {
      const { bones, offset } = gesturePose('sit', ms);
      const a = bones!.leftUpperLeg[0] * Math.PI / 180;
      expect(bones!.leftLowerLeg[0]).toBe(-bones!.leftUpperLeg[0]);
      expect(offset![1] - .1892 * Math.cos(a) + .0138 * Math.sin(a)).toBeCloseTo(-.1892, 5);
      expect(offset![2] - .1892 * Math.sin(a) - .0138 * Math.cos(a)).toBeCloseTo(-.0138, 5);
    }
  });

  it('raises the cup with both hands, takes one sip and lowers it before release', () => {
    for (const id of ['coffee', 'cold', 'peace'] as const) {
      expect(gestureDuration(id)).toBeGreaterThanOrEqual(1500);
      expect(gestureDuration(id)).toBeLessThanOrEqual(3000);
      expect(gesturePose(id, 0)).toEqual({});
      expect(end(id)).toEqual({});
      expect(gesturePose(id, 6000)).toEqual({});
    }
    const frames = [.2, .5, .8].map(t => gesturePose('coffee', t * gestureDuration('coffee')));
    expect(frames.map(f => f.sip)).toEqual([0, 1, 0]);
    for (const frame of frames) {
      expect(frame.prop).toBe('cup');
      expect(frame.bones!.rightHand[2]).toBe(-frame.bones!.leftHand[2]);
    }
    expect(frames[1].bones!.head[0]).toBe(5);
    expect(frames[1].bones!.rightUpperArm[0]).toBeLessThan(frames[0].bones!.rightUpperArm[0]);
    expect(frames[0]).toEqual(frames[2]);
  });

  it('separates two fingers for the wink and rubs palms in opposing directions', () => {
    const peace = gesturePose('peace', gestureDuration('peace') / 2);
    expect(peace.face!.winkR).toBeGreaterThan(.8);
    expect(peace.bones!.rightRingIntermediate[2]).toBeGreaterThan(50);
    expect(peace.bones!.rightIndexProximal[0] * peace.bones!.rightMiddleProximal[0]).toBeLessThan(0);
    const cold = (t: number) => gesturePose('cold', t * gestureDuration('cold')).bones!;
    const a = cold(.35), b = cold(.45);
    expect(a.leftLowerArm[0]).toBeCloseTo(b.rightLowerArm[0]);
    expect(a.leftLowerArm[0]).not.toBeCloseTo(a.rightLowerArm[0]);
  });

  it('waits with the right hand up before curling the fingers and lowering it', () => {
    const raised = end('high-five');
    expect(raised.bones!.rightUpperArm[2]).toBeLessThan(-45);
    expect(gesturePose('high-five', 5000)).toEqual(raised);
    expect(gesturePose('high-five-hit', 0)).toEqual(raised);
    const hit = gesturePose('high-five-hit', 180);
    expect(hit.bones!.rightIndexIntermediate[2]).toBeGreaterThan(0);
    expect(hit.face!.joy).toBeGreaterThan(0);
    expect(end('high-five-hit')).toEqual({});
  });

  it('connects held poses to their release and mirrors the side lean', () => {
    expect(gesturePose('drop', 0)).toEqual(end('drag'));
    expect(end('drop')).toEqual({});
    expect(gesturePose('stand', 0)).toEqual(end('sit'));
    expect(end('sit').offset![1]).toBeLessThan(-0.1);
    expect(end('stand')).toEqual({});
    expect(end('dock-left').bones!.spine[2]).toBeGreaterThan(0);
    expect(end('dock-right').bones!.spine[2]).toBe(-end('dock-left').bones!.spine[2]);
    expect(end('dock-bottom').offset![1]).toBeLessThan(0);
  });

  it('cycles facing right, alternates steps and keeps the supporting sole level on the floor', () => {
    const cycle = gestureDuration('walk');
    expect(end('walk')).toEqual(gesturePose('walk', 0));
    for (let i = 0; i < 24; i++) {
      const { bones, offset } = gesturePose('walk', cycle * i / 24);
      expect(bones!.hips[1]).toBeGreaterThan(0);
      const heights = ['left', 'right'].map(side => {
        const a = bones![side + 'UpperLeg'][0];
        const b = a + bones![side + 'LowerLeg'][0];
        expect(b + bones![side + 'Foot'][0]).toBeCloseTo(0);
        const x = a * Math.PI / 180, y = b * Math.PI / 180;
        return offset![1] + .3333 - .1892 * Math.cos(x) + .0138 * Math.sin(x)
          - .1441 * Math.cos(y) + .0327 * Math.sin(y);
      });
      expect(Math.min(...heights)).toBeCloseTo(0, 3);
      expect(heights[i < 12 ? 1 : 0]).toBeCloseTo(0, 3);
      if (i % 12 === 0) expect(Math.max(...heights)).toBeCloseTo(0, 3);
      if (i === 6) expect(heights[0]).toBeGreaterThan(.015);
      if (i === 18) expect(heights[1]).toBeGreaterThan(.015);
    }
  });
});
