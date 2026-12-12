#!/usr/bin/env python3
"""Check the shipped rig and save owner-review PNGs."""
import json
import sys
from pathlib import Path

import cv2
import numpy as np

# Python resolves the sibling build.py; repo-root Pyright may pick the installed build package.
from build import EYES, PACK, ROOT, SIZE, SOURCE, mask, source_regions  # pyright: ignore[reportAttributeAccessIssue]
from PIL import Image
from scipy.ndimage import binary_erosion, binary_fill_holes, distance_transform_edt

CAPTURES = ROOT / ".superpowers/sdd/2026-12-12-rose-living-motion/captures"


def local(pivot, deg: float = 0, sy: float = 1):
    x, y = np.asarray(pivot) * SIZE
    c, s = np.cos(np.deg2rad(deg)), np.sin(np.deg2rad(deg))
    return np.array([[c, -s * sy, x - c * x + s * sy * y],
                     [s, c * sy, y - s * x - c * sy * y], [0, 0, 1]])


def warp(image, matrix):
    return cv2.warpAffine(image, matrix[:2], SIZE, flags=cv2.INTER_LINEAR)


def premultiplied(image):
    rgba = image.astype(np.float32) / 255
    rgba[..., :3] *= rgba[..., 3:]
    return rgba


def render(layers, images, deg: float = 0, sy: float = 1, eye="open", body_angle: float = 0, bob: float = 0):
    matrices = {}
    for layer in layers:  # Manifest lists parents before their children.
        name = layer["id"]
        angle = deg if name == "head" else body_angle if name == "body" else 0
        transform = local(layer["pivot"], angle, sy if name == "body" else 1)
        if name == "body":
            transform[1, 2] += bob
        parent = layer["parent"]
        matrices[name] = matrices[parent] @ transform if parent else transform
    composite = np.zeros((512, 512, 4), dtype=np.float32)
    for layer in sorted(layers, key=lambda layer: layer["z"]):
        name = layer["id"]
        image = images[f"eyes-{eye}" if name == "eyes" else name]
        front = warp(premultiplied(image), matrices[name])
        composite = front + composite * (1 - front[..., 3:])
    alpha = composite[..., 3:]
    colors = np.divide(composite[..., :3], alpha, out=np.zeros_like(composite[..., :3]), where=alpha > 0)
    return np.rint(np.concatenate((colors, alpha), axis=2) * 255).astype(np.uint8), matrices


def save(image, label, output):
    Image.fromarray(image).save(output / f"task-4-{label}.png")


def check_join(frame, label):
    alpha = frame[..., 3]
    opaque = alpha >= 200
    # Diagnose a pale seam before treating it as an enclosed alpha hole.
    rgb = frame[..., :3].astype(int)
    floor = rgb.min(axis=2)
    # Ignore nonopaque neighbours when finding the darkest nearby ink.
    nearby_ink = cv2.erode(np.where(opaque, floor, 255).astype(np.uint8), np.ones((3, 3), np.uint8))
    light = (floor >= 215) & (rgb.max(axis=2) - floor <= 15)
    halo = (alpha >= 64) & ~opaque & light & (floor - nearby_ink > 55)
    assert not halo.any(), f"{label}: light halo"
    holes = np.asarray(binary_fill_holes(opaque)) & ~opaque
    assert not holes.any(), f"{label}: transparent hole"


def check_clip(name, clip, idle_baseline):
    columns, frames = clip["columns"], clip["frames"]
    assert (columns, frames) == (4, 16), f"{name}: expected a full 4 × 4 grid"
    size = 256
    with Image.open(PACK / clip["sheet"]) as sheet:
        assert sheet.mode == "RGBA" and sheet.size == (columns * size,) * 2, f"{name}: wrong sheet format"
        rgba = np.asarray(sheet)
    baselines = []
    # Keep the intentional gaps between curls and between the legs outside the checked joins.
    joins = {
        "dress": (slice(149, 208), slice(96, 163)),
        "legs/sandals": (slice(205 if name == "walk" else 200, 256), slice(92, 164)),
    }
    if name == "walk":
        joins = {
            "cheeks/jaw": (slice(122, 145), slice(113, 153)),
            "left shoulder/arm": (slice(133, 204), slice(79, 127)),
            "right shoulder/arm": (slice(133, 204), slice(137, 187)),
            **joins,
        }
    else:
        joins["hands/cheeks"] = (slice(122, 173), slice(94, 168))
    for index in range(frames):
        x, y = index % columns * size, index // columns * size
        frame = rgba[y:y + size, x:x + size]
        rows = np.flatnonzero(frame[..., 3].any(axis=1))
        assert rows.size, f"{name}: empty frame {index}"
        baselines.append(int(rows[-1]))
        for label, region in joins.items():
            check_join(frame[region], f"{name} frame {index} {label}")
    low, high = min(baselines), max(baselines)
    assert high - low <= 2, f"{name}: planted foot varies by {high - low} px"
    assert max(abs(low - idle_baseline), abs(high - idle_baseline)) <= 2, f"{name}: foot jumps from idle"
    print(f"{name.title()} baseline: rows {low}–{high} (idle: {idle_baseline})")
    return rgba.nbytes


LION_DANCE = range(7, 26)
LION_HOPS = (11, 20)


def check_lion(clip, idle):
    assert (clip["columns"], clip["frames"]) == (6, 32), "lion dance: expected 32 frames in a 6 × 6 grid"
    with Image.open(PACK / clip["sheet"]) as sheet:
        assert sheet.mode == "RGBA" and sheet.size == (1536, 1536), "lion dance: wrong sheet format"
        rgba = np.asarray(sheet)
    baseline = np.flatnonzero(idle[..., 3].any(axis=1))[-1]
    for i in range(32):
        x, y = i % 6 * 256, i // 6 * 256
        frame = rgba[y:y + 256, x:x + 256]
        rows = np.flatnonzero(frame[..., 3].any(axis=1))
        assert rows.size, f"lion dance frame {i}: empty frame"
        if i in LION_HOPS:
            assert 2 <= baseline - rows[-1] <= 8, f"lion dance frame {i}: incorrect hop"
        else:
            assert rows[-1] == baseline, f"lion dance frame {i}: planted baseline shifted"
        if i in LION_DANCE:
            check_join(frame[2:89, 46:210], f"lion dance frame {i} lion head")
            for x0, x1 in ((48, 69), (171, 195)):
                check_join(frame[61:91, x0:x1], f"lion dance frame {i} rail grip")
        elif i in (3, 4, 5, 6, 26, 27, 28, 29):
            # Tighter crops follow the prop and right grip during the lift and stow.
            x, y, radius, grip_x, grip_y = {
                3: (166, 143, 40, 191, 154), 4: (155, 126, 52, 186, 141),
                5: (141, 104, 63, 183, 121), 6: (129, 78, 74, 180, 99),
                26: (129, 78, 74, 180, 99), 27: (141, 104, 63, 183, 121),
                28: (155, 126, 52, 186, 141), 29: (166, 143, 40, 191, 154),
            }[i]
            check_join(frame[y - radius // 2:y + radius // 2, x - radius:x + radius], f"lion dance frame {i} lion head")
            check_join(frame[grip_y - 9:grip_y + 9, grip_x - 10:grip_x + 10], f"lion dance frame {i} rail grip")
            if i in (6, 26):
                check_join(frame[98:120, 58:85], f"lion dance frame {i} rail grip")
        if i in (0, 31):
            assert np.array_equal(premultiplied(frame), premultiplied(idle)), f"lion dance frame {i}: idle handoff mismatch"
    print(f"Lion dance: planted baseline {baseline}, two hops, exact idle handoff")
    return rgba.nbytes


def main(output):
    source = np.array(Image.open(SOURCE).convert("RGBA"))
    motion = json.loads((PACK / "manifest.json").read_text())["motion"]
    assert {"walk", "fidget"} <= motion["clips"].keys(), "Rose must ship walk and fidget clips"
    layers = motion["rig"]["layers"]
    paths = {layer["id"]: layer["asset"] for layer in layers if layer["id"] != "eyes"}
    eye_layer = next(layer for layer in layers if layer["id"] == "eyes")
    paths.update({f"eyes-{name}": path for name, path in eye_layer["variants"].items()})
    images = {}
    for name, path in paths.items():
        with Image.open(PACK / path) as image:
            assert image.mode == "RGBA" and image.size == SIZE, f"{name}: not full-canvas RGBA"
            images[name] = np.asarray(image)
    output.mkdir(parents=True, exist_ok=True)
    neutral, _ = render(layers, images)
    idle = np.asarray(Image.fromarray(neutral).resize((256, 256), Image.Resampling.LANCZOS))
    idle_baseline = int(np.flatnonzero(idle[..., 3].any(axis=1))[-1])
    decoded = sum(image.nbytes for image in images.values())
    for name in ("walk", "fidget"):
        decoded += check_clip(name, motion["clips"][name], idle_baseline)
    decoded += check_lion(motion["clips"]["lion-dance"], idle)
    assert decoded <= 24 * 1024**2, f"rig and clips: {decoded} bytes decoded"
    print(f"Rig and clips: {decoded / 1024**2:g} MiB decoded")
    opaque = source[..., 3] == 255
    different = np.max(np.abs(neutral.astype(int) - source), axis=2) > 8
    mismatch = np.count_nonzero(different & opaque) / np.count_nonzero(opaque)
    assert mismatch <= 0.02, f"neutral mismatch: {mismatch:.2%}"
    print(f"Neutral opaque pixels beyond 8/255: {mismatch:.2%}")
    save(neutral, "neutral", output)

    body, head = source_regions(source)
    alpha = source[..., 3].astype(np.float32)
    erosion = np.ones((3, 3), dtype=bool)
    for angle, label in [(-6, "minus-6"), (6, "plus-6")]:
        pose, matrices = render(layers, images, deg=angle, sy=1.015)
        # Move each source region before taking the union and eroding it: fixed
        # source coverage would mistake the legitimately vacated silhouette for holes.
        moved_body = warp(body.astype(np.float32), matrices["body"]) >= 0.5
        moved_head = warp(head.astype(np.float32), matrices["head"]) >= 0.5
        interior = np.asarray(binary_erosion(moved_body | moved_head, erosion, iterations=6), dtype=bool)
        # The moved masks can separate at the joint. Also check the gap between
        # them across the hands, neck and shoulders, near opaque source regions.
        source_inside = np.asarray(binary_erosion(warp(alpha, matrices["body"]) >= 240, erosion, iterations=6), dtype=bool)
        opaque_body = warp(body * alpha, matrices["body"]) > 229.5
        opaque_head = warp(head * alpha, matrices["head"]) > 229.5
        near_body = np.asarray(distance_transform_edt(~opaque_body)) <= 9
        near_head = np.asarray(distance_transform_edt(~opaque_head)) <= 12
        joint = source_inside & near_body & near_head
        joint[:268] = joint[380:] = False
        checked = interior | joint
        holes = np.count_nonzero(checked & (pose[..., 3] <= 229.5))
        assert not holes, f"{angle:+}°: {holes} insufficiently opaque interior/joint pixels"
        print(f"{angle:+}° at sy=1.015: {holes} holes in {np.count_nonzero(checked):,} interior/joint pixels")
        save(pose, label, output)

    for name in ("half", "closed"):
        change = np.max(np.abs(premultiplied(images[f"eyes-{name}"]) - premultiplied(images["eyes-open"])), axis=2) > 8 / 255
        assert not np.any(change & ~mask(*EYES)), f"{name}: changed pixels outside the eyes"
        for eye in EYES:
            region = mask(eye)
            assert np.count_nonzero(change & region) >= 0.25 * np.count_nonzero(region), f"{name}: eye did not close"
    save(render(layers, images, eye="closed")[0], "blink", output)
    save(render(layers, images, eye="half")[0], "half", output)
    print("Half and closed variants differ in both eye patches only")


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
