import { expect, it, vi } from 'vitest';
import type { LayerPose } from '@u2ac/character-engine';
import view from '../../../fixtures/golden/pack-view.test-pack.json';
import type { PackView, Pose } from '@u2ac/character-engine';
import { createRigView, layerOrigin, layerTransform, nextRigDelay, shouldWrite, usesRig } from '../src/rig-view';

const layer: LayerPose = {
  id: 'body', url: 'body.webp', z: 0, hidden: false, pivot: [0.5, 0.8],
  rotateDeg: 5, dx: 2, dy: -1, sx: 1, sy: 1.01, matrix: [1, 0, 0, 1, 0.1, -0.2],
};

it('formats the layer transform and normalized pivot as CSS', () => {
  expect(layerTransform(layer, 256)).toBe('matrix(1, 0, 0, 1, 25.6, -51.2)');
  expect(layerOrigin(layer)).toBe('0 0');
});

it('tests normalized matrix deltas against the last written pose, without missing blink or visibility changes', () => {
  const breath = (sy: number): LayerPose => ({ ...layer, matrix: [1, 0, 0, sy, 0.1, -0.2] });
  expect(shouldWrite(breath(1.0019), layer)).toBe(false);
  expect(shouldWrite(breath(1.002), layer)).toBe(false);
  expect(shouldWrite(breath(1.0021), layer)).toBe(true);
  expect(shouldWrite({ ...breath(1.0019), url: 'closed.webp' }, layer)).toBe(true);
  expect(shouldWrite({ ...layer, hidden: true }, layer)).toBe(true);
});

it('schedules the earlier tick or blink edge, with no periodic tick in blink-only mode', () => {
  expect(nextRigDelay(1000, 1099, true)).toBe(99);
  expect(nextRigDelay(1000, 1120, true)).toBe(100);
  expect(nextRigDelay(1000, null, true)).toBe(100);
  expect(nextRigDelay(1000, 1120, false)).toBe(120);
  expect(nextRigDelay(1000, null, false)).toBeNull();
});

it('reuses layer nodes and makes no DOM writes for unchanged poses', () => {
  const write = vi.fn(() => true);
  const style = new Proxy({}, { set: write });
  const image = new Proxy({ style }, { set: write });
  const root = {
    hidden: true, clientWidth: 256, append: vi.fn(), ownerDocument: { createElement: vi.fn(() => image) },
  };
  const rig = createRigView(root as unknown as HTMLElement);
  rig.show([layer]);
  expect(root.append).toHaveBeenCalledExactlyOnceWith(image);
  expect(write).toHaveBeenCalled();
  write.mockClear();
  rig.show([{ ...layer, pivot: [...layer.pivot] }]);
  expect(root.ownerDocument.createElement).toHaveBeenCalledExactlyOnceWith('img');
  expect(root.append).toHaveBeenCalledExactlyOnceWith(image);
  expect(write).not.toHaveBeenCalled();
  rig.show([{ ...layer, matrix: [1, 0, 0, 1.0015, 0.1, -0.2] }]);
  expect(write).not.toHaveBeenCalled();
  rig.show([{ ...layer, matrix: [1, 0, 0, 1.003, 0.1, -0.2] }]);
  expect(write).toHaveBeenCalledWith(style, 'transform', 'matrix(1, 0, 0, 1.003, 25.6, -51.2)', expect.anything());
  rig.show([{ ...layer, matrix: [1, 0, 0, 1, 0.2, -0.2] }]);
  expect(write).toHaveBeenCalledWith(style, 'transform', 'matrix(1, 0, 0, 1, 51.2, -51.2)', expect.anything());
  write.mockClear();
  root.clientWidth = 512;
  rig.show([layer]);
  expect(write).toHaveBeenCalledWith(style, 'transform', 'matrix(1, 0, 0, 1, 51.2, -102.4)', expect.anything());
});

it('defers transforms at zero width until the rig is measurable', async () => {
  const style: { transform?: string } = {};
  const image = { style, decode: async () => {} };
  const root = { hidden: true, clientWidth: 0, append: vi.fn(), ownerDocument: { createElement: () => image } };
  const rig = createRigView(root as unknown as HTMLElement);
  await rig.prepare([layer]);
  expect(style.transform).toBeUndefined();
  rig.show([layer]);
  expect(style.transform).toBeUndefined();
  root.clientWidth = 256;
  rig.show([layer]);
  expect(style.transform).toBe('matrix(1, 0, 0, 1, 25.6, -51.2)');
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

it('selects mapped state clips only for ordinary poses without reduced motion', async () => {
  const { usesClip } = await import('../src/rig-view');
  const pack = { ...rigPack, motion: { ...rigPack.motion!, clips: { typing: {
    sheet: 'typing.png', columns: 1, frames: 1, durations_ms: [100], loop_mode: 'loop' as const, anchor: [0, 0] as [number, number], locks: [],
  } }, state_clips: { coding: 'typing', working: 'typing' } } };
  for (const state of ['coding', 'working', 'processing', 'planning', 'reading', 'searching', 'terminal', 'testing', 'multi_agent'] as const) {
    const mapped = { ...pack, motion: { ...pack.motion, state_clips: { [state]: 'typing' } } };
    for (const reason of ['state', 'variant', 'tool-kind'] as const) {
      expect(usesClip(mapped, { ...rest, state, reason }, false)).toBe(true);
      expect(usesClip(mapped, { ...rest, state, reason }, true)).toBe(false);
    }
  }
  for (const state of ['idle', 'greet', 'waiting', 'completed', 'error', 'interrupted', 'sleeping', 'disconnected', 'unknown'] as const) {
    const mapped = { ...pack, motion: { ...pack.motion, state_clips: { [state]: 'typing' } } };
    expect(usesClip(mapped, { ...rest, state }, false)).toBe(false);
  }
  for (const reason of ['reaction', 'idle', 'night', 'calendar', 'drag', 'dock'] as const) {
    expect(usesClip(pack, { ...rest, state: 'working', reason }, false)).toBe(false);
  }
  expect(usesClip(pack, rest, false)).toBe(false);
  expect(usesClip(pack, { ...rest, state: 'working', reason: 'drag' }, false)).toBe(false);
  expect(usesClip(legacy, { ...rest, state: 'working' }, false)).toBe(false);
});
