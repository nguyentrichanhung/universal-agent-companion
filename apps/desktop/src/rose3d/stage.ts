import * as THREE from 'three';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { createProp, poseCup, poseLion } from './props';
import type { Pose3D, Prop, Vec3 } from './types';

export interface RoseStage {
  draw(pose: Pose3D): void;
  hit(x: number, y: number): 'hand' | 'drum' | null;
  dispose(): void;
}

type Weights = Record<string, number>;
interface RoseMetadata {
  expressions: Record<string, Weights>;
  lookAt: { yawInnerMaxDeg: number; yawOuterMaxDeg: number; pitchUpMaxDeg: number; pitchDownMaxDeg: number };
  mix: {
    lidFollow: { up: Weights; down: Weights };
    blinkSuppresses: string[];
    vowels: string[];
    vowelScales: Weights;
    vowelKeepsSmile: Weights;
  };
  chains: { kind: string; joints: string[] }[];
}

function expressionWeights({ expressions, mix }: RoseMetadata, face: Weights = {}, gazeY: number) {
  const weights: Weights = {};
  for (const [key, amount] of Object.entries(face)) {
    for (const [name, scale] of Object.entries(expressions[key] ?? { [key]: 1 })) {
      weights[name] = (weights[name] ?? 0) + scale * amount;
    }
  }
  const closed: Weights = {};
  for (const side of ['L', 'R']) {
    const blink = 'blink' + side, joy = 'joyEye' + side;
    const sum = (weights[blink] ?? 0) + (weights[joy] ?? 0);
    closed[side] = Math.min(1, sum);
    if (sum > 1) {
      weights[blink] = (weights[blink] ?? 0) / sum;
      weights[joy] = (weights[joy] ?? 0) / sum;
    }
  }
  const both = Math.max(closed.L, closed.R);
  for (const [name, scale] of Object.entries(gazeY > 0 ? mix.lidFollow.up : mix.lidFollow.down)) {
    const open = 1 - (closed[name.slice(-1)] ?? both);
    weights[name] = (weights[name] ?? 0) + open * Math.abs(gazeY) * scale;
  }
  for (const name of mix.blinkSuppresses) if (weights[name]) weights[name] *= 1 - both;
  const speech = Math.min(1, mix.vowels.reduce((sum, name) => sum + (weights[name] ?? 0), 0));
  for (const [name, scale] of Object.entries(mix.vowelScales)) {
    const amount = weights[name];
    if (!amount) continue;
    weights[name] *= 1 - speech * (1 - scale);
    weights.mouthSmile = (weights.mouthSmile ?? 0) + amount * speech * (mix.vowelKeepsSmile[name] ?? 0);
  }
  return weights;
}

// v19 equilibrium pose. Hair roots follow the head while the ends rest against the chest.
function bindHair(bones: Record<string, THREE.Object3D>, meta: RoseMetadata) {
  const { head, upperChest } = bones;
  const chains = meta.chains.filter(c => c.kind === 'hair').map(({ joints }) => {
    const strand = joints.map(name => bones[name]);
    const points = strand.map(b => b.getWorldPosition(new THREE.Vector3()));
    points.push(points.at(-1)!.clone().multiplyScalar(2).sub(points.at(-2)!));
    const { x, z } = points[0];
    const side = THREE.MathUtils.smoothstep(Math.abs(x) / Math.hypot(x, z + 0.06), 0.5, 0.95);
    const blend = [0, 0.42, 0.74, 0.92, 1].map((w, i) => THREE.MathUtils.lerp(w, [0, 0.75, 1, 1, 1][i], side));
    const local = (parent: THREE.Object3D) => points.map(p => parent.worldToLocal(p.clone()));
    return { strand, blend, headLocal: local(head), chestLocal: local(upperChest),
      segments: strand.map((_, i) => points[i + 1].clone().sub(points[i])) };
  });
  const lastHead = new THREE.Matrix4(), lastChest = new THREE.Matrix4();
  return () => {
    if (!chains.length) return;
    head.updateWorldMatrix(true, false);
    if (lastHead.equals(head.matrixWorld) && lastChest.equals(upperChest.matrixWorld)) return;
    lastHead.copy(head.matrixWorld);
    lastChest.copy(upperChest.matrixWorld);
    const headQ = head.getWorldQuaternion(new THREE.Quaternion());
    const chestQ = upperChest.getWorldQuaternion(new THREE.Quaternion());
    for (const { strand, blend, headLocal, chestLocal, segments } of chains) {
      const pos = headLocal[0].clone().applyMatrix4(head.matrixWorld);
      const dy = pos.y - chestLocal[0].clone().applyMatrix4(upperChest.matrixWorld).y;
      let parent = headQ;
      strand.forEach((bone, i) => {
        const chestPoint = chestLocal[i + 1].clone().applyMatrix4(upperChest.matrixWorld);
        chestPoint.y += dy;
        const target = headLocal[i + 1].clone().applyMatrix4(head.matrixWorld).lerp(chestPoint, blend[i + 1]);
        const q = headQ.clone().slerp(chestQ, (blend[i] + blend[i + 1]) / 2);
        const direction = segments[i].clone().applyQuaternion(q).normalize();
        q.premultiply(new THREE.Quaternion().setFromUnitVectors(direction, target.sub(pos).normalize()));
        bone.quaternion.copy(parent).invert().multiply(q);
        pos.add(segments[i].clone().applyQuaternion(q));
        parent = q;
      });
    }
  };
}

function release(root: THREE.Object3D) {
  root.removeFromParent();
  const resources = new Set<{ dispose(): void }>();
  root.traverse(node => {
    if (!(node instanceof THREE.Mesh)) return;
    resources.add(node.geometry);
    if (node instanceof THREE.SkinnedMesh) resources.add(node.skeleton);
    for (const material of Array.isArray(node.material) ? node.material : [node.material]) {
      resources.add(material);
      for (const value of Object.values(material)) if (value instanceof THREE.Texture) resources.add(value);
    }
  });
  for (const resource of resources) resource.dispose();
}

// RoomEnvironment r188, sigma .02. Each monochrome PMREM mip was box-filtered 8:1 and stored as float16.
async function loadRoom() {
  const response = await fetch(new URL('./room.bin', import.meta.url));
  if (!response.ok) throw new Error('Cannot load Rose lighting');
  const samples = new Uint16Array(await response.arrayBuffer());
  let offset = 0;
  const faces = Array.from({ length: 6 }, () => ({
    width: 32, height: 32,
    mipmaps: [32, 16, 8, 4, 2, 1].map(size => {
      const data = new Uint16Array(size * size * 4);
      for (let i = 0; i < data.length; i += 4) data.fill(samples[offset++], i, i + 4);
      return { data, width: size, height: size };
    }),
  }));
  if (offset !== samples.length) throw new Error('Invalid Rose lighting');
  const map = new THREE.CompressedCubeTexture(faces, undefined, THREE.HalfFloatType);
  map.isPMREMTexture = true;
  map.needsUpdate = true;
  return map;
}

export async function createStage(canvas: HTMLCanvasElement): Promise<RoseStage> {
  const loader = new GLTFLoader();
  // Keep embedded images on the WebView's img-src path, including on platforms with ImageBitmap.
  loader.register(parser => {
    parser.textureLoader = new THREE.TextureLoader();
    return { name: 'RoseEmbeddedImages' };
  });
  const [gltf, environment] = await Promise.all([
    loader.loadAsync(new URL('./rose-desktop.glb', import.meta.url).href), loadRoom(),
  ]);
  const root = gltf.scene;
  const meta: RoseMetadata = gltf.asset.extras!.rose;
  const bones: Record<string, THREE.Object3D> = {};
  const rest: Record<string, THREE.Quaternion> = {};
  const morphs: { weights: number[]; channels: [string, number][] }[] = [];
  root.traverse(node => {
    if (node instanceof THREE.Mesh) {
      node.frustumCulled = false;
      if (node.morphTargetDictionary && node.morphTargetInfluences) {
        morphs.push({ weights: node.morphTargetInfluences, channels: Object.entries(node.morphTargetDictionary) });
      }
    } else if (node.name) {
      bones[node.name] = node;
      rest[node.name] = node.quaternion.clone();
    }
  });
  const followHair = bindHair(bones, meta);
  const renderer = new THREE.WebGLRenderer({ canvas, antialias: true, alpha: true });
  const scene = new THREE.Scene();
  scene.environment = environment;
  scene.environmentIntensity = 0.75;
  const key = new THREE.DirectionalLight(0xfff4ea, 1.1);
  key.position.set(0.6, 2.2, 2);
  scene.add(root, key);
  const camera = new THREE.PerspectiveCamera(20, 1, 0.02, 50);
  const ray = new THREE.Raycaster();
  const radians = Math.PI / 180;
  const rotated = new Set<string>();
  const euler = new THREE.Euler(0, 0, 0, 'YXZ'), rotation = new THREE.Quaternion();
  function rotate(name: string, [x, y, z]: Vec3) {
    if (!bones[name]) return;
    rotated.add(name);
    euler.set(x * radians, y * radians, z * radians);
    bones[name].quaternion.multiply(rotation.setFromEuler(euler));
  }
  let width = 0, height = 0, prop: THREE.Group | undefined, current: Prop | undefined;
  return {
    draw(pose) {
      const dpr = Math.min(2, globalThis.devicePixelRatio || 1);
      const w = Math.round(canvas.clientWidth * dpr), h = Math.round(canvas.clientHeight * dpr);
      if (!w || !h) return;
      if (width !== w || height !== h) {
        width = w;
        height = h;
        renderer.setSize(w, h, false);
      }
      const lion = pose.prop === 'lion';
      const center = lion ? 0.75 : 0.62;
      if (camera.aspect !== w / h || camera.position.y !== center) {
        camera.aspect = w / h;
        const half = (lion ? 0.86 : 0.72) * Math.max(1, 0.62 / camera.aspect);
        camera.position.set(0, center, half / Math.tan(10 * radians) - 0.05);
        camera.updateProjectionMatrix();
      }
      if (pose.prop !== current) {
        if (prop) release(prop);
        current = pose.prop;
        prop = current && createProp(current);
        if (prop) (current === 'lion' ? bones.head : root).add(prop);
      }
      if (lion && prop) poseLion(prop, pose.lion?.jaw ?? 0, pose.lion?.blink ?? 0, pose.lion?.gaze, pose.lion?.sway);
      if (current === 'cup' && prop) poseCup(prop, pose.sip ?? 0);
      root.position.set(...(pose.offset ?? [0, 0, 0] as Vec3));
      for (const name of rotated) bones[name].quaternion.copy(rest[name]);
      rotated.clear();
      for (const [name, angles] of Object.entries(pose.bones ?? {})) rotate(name, angles);
      const [x, y] = (pose.gaze ?? [0, 0]).map(v => THREE.MathUtils.clamp(v, -1, 1));
      const look = meta.lookAt;
      const pitch = -y * (y > 0 ? look.pitchUpMaxDeg : look.pitchDownMaxDeg);
      rotate('leftEye', [pitch, x * (x > 0 ? look.yawOuterMaxDeg : look.yawInnerMaxDeg), 0]);
      rotate('rightEye', [pitch, x * (x > 0 ? look.yawInnerMaxDeg : look.yawOuterMaxDeg), 0]);
      const weights = expressionWeights(meta, pose.face, y);
      for (const { weights: influences, channels } of morphs) {
        for (const [name, index] of channels) {
          influences[index] = THREE.MathUtils.clamp(weights[name] ?? 0, 0, 1);
        }
      }
      followHair();
      renderer.render(scene, camera);
    },
    hit(x, y) {
      if (!width || x < 0 || x > 1 || y < 0 || y > 1) return null;
      ray.setFromCamera(new THREE.Vector2(2 * x - 1, 1 - 2 * y), camera);
      const drum = prop?.getObjectByName('drum-head');
      if (drum && ray.intersectObject(drum).length) return 'drum';
      const palm = bones.rightHand.getWorldPosition(new THREE.Vector3())
        .lerp(bones.rightMiddleProximal.getWorldPosition(new THREE.Vector3()), 0.6);
      return ray.ray.distanceToPoint(palm) <= 0.075 ? 'hand' : null;
    },
    dispose() {
      release(root);
      environment.dispose();
      renderer.dispose();
    },
  };
}
