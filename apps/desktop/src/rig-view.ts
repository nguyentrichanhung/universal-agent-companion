import { busyStates } from '@u2ac/character-engine';
import type { LayerPose, PackView, Pose } from '@u2ac/character-engine';

const MATRIX_STEP = 0.002;
const RIG_TICK_MS = 100;

// Snap sub-step changes back to the last written matrix, not to a fixed grid boundary.
function quantisedMatrix(matrix: LayerPose['matrix'], previous: LayerPose['matrix']): LayerPose['matrix'] {
  return matrix.some((value, i) => value > previous[i] + MATRIX_STEP || value < previous[i] - MATRIX_STEP)
    ? matrix : previous;
}

export function shouldWrite(p: LayerPose, previous: LayerPose): boolean {
  return p.url !== previous.url || p.hidden !== previous.hidden || p.z !== previous.z
    || quantisedMatrix(p.matrix, previous.matrix) !== previous.matrix;
}

export function nextRigDelay(tMs: number, blinkEdge: number | null, animate: boolean): number | null {
  if (blinkEdge === null) return animate ? RIG_TICK_MS : null;
  return animate ? Math.min(RIG_TICK_MS, blinkEdge - tMs) : blinkEdge - tMs;
}

export function layerTransform(p: LayerPose, width: number): string {
  const [a, b, c, d, e, f] = p.matrix;
  return `matrix(${a}, ${b}, ${c}, ${d}, ${e * width}, ${f * width})`;
}

export function layerOrigin(_p: LayerPose): string { return '0 0'; }

// Reduced motion still displays the rig; evaluateRig limits it to blinking.
export function usesRig(pack: PackView | undefined, pose: Pose, _reduced: boolean): boolean {
  return !!pack?.motion?.idle_rig && !!pack.motion.rig?.layers.length && pose.reason === 'state'
    && (pose.state === 'idle' || pose.state === 'greet' || pose.state === 'sleeping');
}

export function usesClip(pack: PackView | undefined, pose: Pose, reduced: boolean): boolean {
  const motion = pack?.motion;
  const id = motion?.state_clips?.[pose.state];
  return !reduced && busyStates.has(pose.state) && (pose.reason === 'state' || pose.reason === 'variant' || pose.reason === 'tool-kind')
    && !!id && !!motion?.clips[id];
}

export interface RigView { show(poses: LayerPose[], exact?: boolean): void; hide(): void; visible(): boolean }

export function createRigView(root: HTMLElement): RigView & { prepare(poses: LayerPose[]): Promise<unknown>; clear(): void } {
  const layers = new Map<string, { image: HTMLImageElement; previous?: LayerPose; transform?: string; width?: number }>();
  function paint(poses: LayerPose[], exact = false) {
    const width = root.clientWidth;
    for (const p of poses) {
      let layer = layers.get(p.id);
      if (!layer) {
        const image = root.ownerDocument.createElement('img');
        image.alt = '';
        image.draggable = false;
        root.append(image);
        layer = { image };
        layers.set(p.id, layer);
      }
      const { image, previous } = layer;
      if (previous && !exact && layer.width === width && !shouldWrite(p, previous)) continue;
      if (p.url !== previous?.url) image.src = p.url;
      if (p.z !== previous?.z) image.style.zIndex = String(p.z);
      if (!previous) image.style.transformOrigin = layerOrigin(p);
      const matrix = previous && !exact ? quantisedMatrix(p.matrix, previous.matrix) : p.matrix;
      if (width > 0) {
        const transform = layerTransform({ ...p, matrix }, width);
        if (transform !== layer.transform) image.style.transform = layer.transform = transform;
      }
      if (p.hidden !== previous?.hidden) image.hidden = p.hidden;
      layer.previous = { ...p, matrix: width > 0 ? matrix : previous?.matrix ?? matrix };
      layer.width = width;
    }
  }
  return {
    prepare(poses) {
      paint(poses);
      return Promise.all([...layers.values()].map(({ image }) => image.decode()));
    },
    clear() {
      root.replaceChildren();
      layers.clear();
    },
    show(poses, exact) {
      if (root.hidden) root.hidden = false;
      paint(poses, exact);
    },
    hide() { if (!root.hidden) root.hidden = true; },
    visible: () => root.hidden === false,
  };
}
