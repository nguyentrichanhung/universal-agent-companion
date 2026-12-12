import type { LayerPose, PackView, Pose } from '@u2ac/character-engine';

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

export interface RigView { show(poses: LayerPose[]): void; hide(): void; visible(): boolean }

export function createRigView(root: HTMLElement): RigView & { prepare(poses: LayerPose[]): Promise<unknown>; clear(): void } {
  const layers = new Map<string, { image: HTMLImageElement; previous?: LayerPose; transform?: string }>();
  function paint(poses: LayerPose[]) {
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
      if (p.url !== previous?.url) image.src = p.url;
      if (p.z !== previous?.z) image.style.zIndex = String(p.z);
      if (!previous) image.style.transformOrigin = layerOrigin(p);
      if (width > 0) {
        const transform = layerTransform(p, width);
        if (transform !== layer.transform) image.style.transform = layer.transform = transform;
      }
      if (p.hidden !== previous?.hidden) image.hidden = p.hidden;
      layer.previous = p;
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
    show(poses) {
      if (root.hidden) root.hidden = false;
      paint(poses);
    },
    hide() { if (!root.hidden) root.hidden = true; },
    visible: () => root.hidden === false,
  };
}
