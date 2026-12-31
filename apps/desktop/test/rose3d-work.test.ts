import { expect, it } from 'vitest';
import type { PresentationState } from '@u2ac/character-engine';
import rose from '../../../characters/rose-chibi/manifest.json';
import { workDuration, workPose } from '../src/rose3d/work';

const states = Object.keys(rose.states) as PresentationState[];
const held = (state: PresentationState) => workPose(state, workDuration(state));

it('settles all 18 work states with finite joint angles and bounded facial weights', () => {
  expect(states).toHaveLength(18);
  for (const state of states) {
    const end = workDuration(state);
    expect(Number.isFinite(end) && end >= 0).toBe(true);
    for (let frame = 0; frame <= 24; frame++) {
      const pose = workPose(state, end * frame / 24);
      expect(Object.values(pose.bones ?? {}).flat().every(Number.isFinite)).toBe(true);
      expect(Object.values(pose.face ?? {}).every(w => w >= 0 && w <= 1)).toBe(true);
      expect(pose.gaze?.every(v => Math.abs(v) <= 1) ?? true).toBe(true);
    }
    expect(workPose(state, -1)).toEqual(workPose(state, 0));
    expect(workPose(state, end + 60_000)).toEqual(held(state));
  }
});

it('shows distinct approval, failure, interruption and connection signals immediately and at rest', () => {
  const signals = ['waiting', 'error', 'interrupted', 'disconnected'] as const;
  for (const t of [0, 5000]) {
    const poses = signals.map(state => workPose(state, t));
    expect(new Set(poses.map(p => JSON.stringify(p.bones))).size).toBe(4);
    expect(poses.every(p => !p.prop)).toBe(true);
  }
});

it('looks up before nodding, writes, scans a line and smiles on completion', () => {
  expect(workPose('processing', 150).bones!.head[0]).toBeLessThan(0);
  expect(held('processing').bones!.head[0]).toBeGreaterThan(0);
  expect(held('reading').prop).toBe('book');
  expect(workPose('planning', 600).bones!.rightHand).not.toEqual(held('planning').bones!.rightHand);
  expect(workPose('searching', 400).gaze![0]).not.toBe(workPose('searching', 950).gaze![0]);
  expect(held('completed').face!.smile).toBeGreaterThan(0);
});

it('holds both hands at the keyboard across identical commands and keeps a separate multi-session pose', () => {
  const keys = held('coding');
  expect(keys.prop).toBe('laptop');
  expect(workPose('coding', 325).bones!.leftHand).not.toEqual(keys.bones!.leftHand);
  expect(workPose('coding', 495).bones!.rightHand).not.toEqual(keys.bones!.rightHand);
  expect(workPose('coding', 2000)).toEqual(workPose('coding', 3000));
  expect(held('multi_agent').bones).not.toEqual(keys.bones);
});

it('pauses with one hand near the chin before returning to the notebook', () => {
  const thinking = workPose('planning', 600);
  const writing = held('planning');
  expect(thinking.gaze![1]).toBeGreaterThan(0);
  expect(thinking.bones!.rightUpperArm[0]).toBeLessThan(-45);
  expect(thinking.bones!.leftHand).toEqual(writing.bones!.leftHand);
  expect(writing.bones!.rightUpperArm).toEqual(held('reading').bones!.rightUpperArm);
  expect(writing.gaze![1]).toBeLessThan(0);
});

it('tracks a line, returns to the margin and reads lower on the page', () => {
  const start = workPose('reading', 350).gaze!;
  const finish = workPose('reading', 800).gaze!;
  const next = workPose('reading', 960).gaze!;
  expect(start[0]).toBeLessThan(0);
  expect(finish[0]).toBeGreaterThan(0);
  expect(next[0]).toBeLessThan(0);
  expect(next[1]).toBeLessThan(start[1]);
  expect(held('reading').gaze![0]).toBeGreaterThan(0);
});

it('distinguishes laptop activities and holds still while waiting for test results', () => {
  const poses = (['coding', 'working', 'testing', 'terminal', 'multi_agent'] as const)
    .map(state => JSON.stringify(held(state).bones));
  expect(new Set(poses).size).toBe(5);
  const tap = workPose('testing', 260);
  expect(tap.bones!.rightHand).not.toEqual(held('testing').bones!.rightHand);
  expect(tap.gaze![1]).toBeLessThan(held('testing').gaze![1]);
  expect(held('testing').face?.smile).toBeUndefined();
});

it('relaxes the shoulders after a small lift at completion and keeps alerts immediate', () => {
  expect(workPose('completed', 400).bones!.leftShoulder[2]).toBeGreaterThan(0);
  expect(held('completed').bones!.leftShoulder[2]).toBe(0);
  for (const state of ['waiting', 'error', 'disconnected'] as const) expect(workDuration(state)).toBe(0);
});

it('shows the typing rhythm above the lid, then settles at the original keyboard angle', () => {
  const rest = held('coding').bones!.head;
  expect(rest).toEqual([11, 0, 0]);
  for (const ms of [495, 940]) expect(workPose('coding', ms).bones!.head[0]).toBeGreaterThan(rest[0] + 1);
  expect(workPose('coding', 710).bones!.head[0]).toBeCloseTo(rest[0], 1);
  expect(workDuration('coding')).toBe(1450);
});

it('follows the writing hand with eyes and head and returns to the centre of the book', () => {
  const writing = workPose('planning', 1450);
  expect(writing.bones!.head[1]).toBeLessThan(-2);
  expect(writing.gaze![0]).toBeLessThan(-.2);
  expect(held('planning').bones!.head).toEqual([15, 0, 0]);
  expect(workDuration('planning')).toBe(1850);
});
