import { readFileSync } from 'node:fs';
import { afterEach, expect, it, vi } from 'vitest';
import * as THREE from 'three';
import { createStage } from '../src/rose3d/stage';

const { load, render, dispose, size } = vi.hoisted(() => ({
  load: vi.fn(), render: vi.fn(), dispose: vi.fn(), size: vi.fn(),
}));
vi.mock('three/addons/loaders/GLTFLoader.js', () => ({ GLTFLoader: class { register() { return this; } loadAsync = load; } }));
vi.mock('three', async importOriginal => ({
  ...await importOriginal<typeof THREE>(),
  WebGLRenderer: class {
    constructor(options: { alpha: boolean }) { expect(options.alpha).toBe(true); }
    setSize = size;
    render = render;
    dispose = dispose;
  },
}));

afterEach(() => vi.unstubAllGlobals());

it('draws absolute v19 poses on demand, clamps gaze, mixes eyelids and speech, then releases the stage', async () => {
  vi.stubGlobal('fetch', async (url: URL) => new Response(readFileSync(url)));
  const scene = new THREE.Group();
  const head = new THREE.Bone();
  head.name = 'head';
  const chest = new THREE.Bone();
  chest.name = 'upperChest';
  scene.add(chest);
  chest.add(head);
  head.position.y = 0.75;
  const strand = [new THREE.Bone(), new THREE.Bone()];
  strand[0].name = 'hair0_0';
  strand[1].name = 'hair0_1';
  head.add(strand[0]);
  strand[0].position.x = 0.2;
  strand[0].add(strand[1]);
  strand[1].position.y = -0.1;
  const hairUpdates = vi.spyOn(strand[0].quaternion, 'copy');
  const arm = new THREE.Bone(), eye = new THREE.Bone(), face = new THREE.Mesh();
  arm.name = 'leftUpperArm';
  arm.rotation.z = 0.25;
  eye.name = 'leftEye';
  face.morphTargetDictionary = { blinkL: 0, joyEyeL: 1, mouthHappy: 2, mouthSmile: 3 };
  face.morphTargetInfluences = [0, 0, 0, 0];
  scene.add(arm, eye, face);
  const rose = {
    chains: [{ kind: 'hair', joints: strand.map(bone => bone.name) }],
    lookAt: { yawOuterMaxDeg: 2.6, yawInnerMaxDeg: 2.8, pitchDownMaxDeg: 2.1, pitchUpMaxDeg: 2.4 },
    expressions: { happy: { joyEyeL: 1, mouthHappy: 1 }, aa: { a: 1 } },
    mix: {
      lidFollow: { up: {}, down: { blinkL: 0.22 } }, blinkSuppresses: [],
      vowels: ['a'], vowelScales: { mouthHappy: 0.2 }, vowelKeepsSmile: { mouthHappy: 0.8 },
    },
  };
  load.mockResolvedValue({ scene, asset: { extras: { rose } } });
  const canvas = { clientWidth: 160, clientHeight: 160 };
  const stage = await createStage(canvas as HTMLCanvasElement);
  expect(render).not.toHaveBeenCalled();
  stage.draw({ gaze: [3, -2], bones: { leftUpperArm: [0, 0, 45] }, face: { happy: 1, blinkL: 1, aa: 1 } });
  expect(arm.rotation.z).toBeCloseTo(0.25 + Math.PI / 4);
  expect(eye.quaternion.angleTo(new THREE.Quaternion().setFromEuler(
    new THREE.Euler(2.1 * Math.PI / 180, 2.6 * Math.PI / 180, 0, 'YXZ'),
  ))).toBeCloseTo(0);
  expect(face.morphTargetInfluences).toEqual([0.5, 0.5, expect.closeTo(0.2), 0.8]);
  canvas.clientWidth = 240;
  stage.draw({});
  expect(size).toHaveBeenLastCalledWith(240, 160, false);
  expect(render).toHaveBeenCalledTimes(2);
  expect(arm.rotation.z).toBeCloseTo(0.25);
  expect(eye.rotation.x).toBeCloseTo(0);
  expect(face.morphTargetInfluences).toEqual([0, 0, 0, 0]);
  expect(hairUpdates).toHaveBeenCalledOnce();
  stage.draw({ bones: { head: [8, 0, 0] }, prop: 'lion', lion: { jaw: 1, blink: 1, gaze: 1, sway: -.5 } });
  expect(hairUpdates).toHaveBeenCalledTimes(2);
  const jaw = head.getObjectByName('lion-jaw')!;
  const lids = head.getObjectByName('lion-lids')!;
  const pupil = head.getObjectByName('lion-eye-1')!;
  const tassel = head.getObjectByName('lion-tassel-1')!;
  expect(pupil.rotation.y).toBeGreaterThan(0);
  expect(tassel.rotation.z).toBeLessThan(0);
  expect(jaw.rotation.x).toBeGreaterThan(0);
  expect(lids.rotation.x).toBeGreaterThan(0);
  stage.draw({ prop: 'lion' });
  expect(tassel.rotation.z).toBe(0);
  expect(jaw.rotation.x).toBe(0);
  expect(lids.rotation.x).toBeLessThan(0);
  stage.draw({});
  expect(head.getObjectByName('lion-jaw')).toBeUndefined();
  expect(hairUpdates).toHaveBeenCalledTimes(3);
  stage.dispose();
  expect(dispose).toHaveBeenCalledOnce();
});
