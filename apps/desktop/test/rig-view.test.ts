import { expect, it } from 'vitest';
import type { LayerPose } from '@u2ac/character-engine';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import type { PackView, Pose } from '@u2ac/character-engine';
import { layerOrigin, layerTransform, usesRig } from '../src/rig-view';

it('formats the layer transform and normalized pivot as CSS', () => {
  const layer: LayerPose = {
    id: 'body', url: 'body.webp', z: 0, hidden: false, pivot: [0.5, 0.8],
    rotateDeg: 5, dx: 2, dy: -1, sx: 1, sy: 1.01,
  };
  expect(layerTransform(layer)).toBe('translate(2px, -1px) rotate(5deg) scale(1, 1.01)');
  expect(layerOrigin(layer)).toBe('50% 80%');
});

const legacy = view as PackView;
const rigPack: PackView = {
  ...legacy,
  motion: {
    rig: { layers: [{ id: 'body', asset: 'body.webp', parent: null, z: 0, pivot: [0.5, 0.8], role: 'body', variants: {} }] },
    clips: {}, idle_rig: true, walk: null, state_clips: {},
  },
};
const rest: Pose = {
  reason: 'state', state: 'idle', asset: 'idle.webp', animation: 'none',
  settle: true, badge: null, label: null, inset: 0, dock: null,
};

it('uses the opt-in rig for ordinary resting states, including blink-only reduced motion', () => {
  for (const state of ['idle', 'greet', 'sleeping'] as const) {
    for (const reduced of [false, true]) expect(usesRig(rigPack, { ...rest, state }, reduced)).toBe(true);
  }
  expect(usesRig(undefined, rest, false)).toBe(false);
  expect(usesRig(legacy, rest, false)).toBe(false);
  expect(usesRig({ ...rigPack, motion: { ...rigPack.motion!, idle_rig: false } }, rest, false)).toBe(false);
  expect(usesRig({ ...rigPack, motion: { ...rigPack.motion!, rig: null } }, rest, false)).toBe(false);
});

it('keeps special poses and non-resting states on the static renderer', () => {
  for (const reason of ['reaction', 'idle', 'night', 'calendar', 'drag', 'dock', 'variant', 'tool-kind'] as const) {
    expect(usesRig(rigPack, { ...rest, reason }, false)).toBe(false);
  }
  for (const state of ['working', 'completed', 'waiting', 'error', 'disconnected'] as const) {
    expect(usesRig(rigPack, { ...rest, state }, false)).toBe(false);
  }
});
