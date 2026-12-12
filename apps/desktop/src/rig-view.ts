import type { LayerPose, PackView, Pose } from '@u2ac/character-engine';

export function layerTransform(p: LayerPose): string {
  return `translate(${p.dx}px, ${p.dy}px) rotate(${p.rotateDeg}deg) scale(${p.sx}, ${p.sy})`;
}

export function layerOrigin(p: LayerPose): string {
  return `${p.pivot[0] * 100}% ${p.pivot[1] * 100}%`;
}

// Reduced motion still displays the rig; evaluateRig limits it to blinking.
export function usesRig(pack: PackView | undefined, pose: Pose, _reduced: boolean): boolean {
  return !!pack?.motion?.idle_rig && !!pack.motion.rig?.layers.length && pose.reason === 'state'
    && (pose.state === 'idle' || pose.state === 'greet' || pose.state === 'sleeping');
}

export interface RigView { show(poses: LayerPose[]): void; hide(): void; visible(): boolean }

export function createRigView(root: HTMLElement): RigView & { prepare(poses: LayerPose[]): Promise<unknown>; clear(): void } {
  const layers = new Map<string, { image: HTMLImageElement; previous?: LayerPose }>();
  function paint(poses: LayerPose[]) {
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
      if (p.pivot[0] !== previous?.pivot[0] || p.pivot[1] !== previous?.pivot[1]) image.style.transformOrigin = layerOrigin(p);
      if (p.rotateDeg !== previous?.rotateDeg || p.dx !== previous?.dx || p.dy !== previous?.dy
        || p.sx !== previous?.sx || p.sy !== previous?.sy) image.style.transform = layerTransform(p);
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
      paint(poses);
      if (root.hidden) root.hidden = false;
    },
    hide() { if (!root.hidden) root.hidden = true; },
    visible: () => root.hidden === false,
  };
}
