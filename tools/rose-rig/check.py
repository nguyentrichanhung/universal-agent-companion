#!/usr/bin/env python3
"""Check the shipped rig and save owner-review PNGs."""
import json
import sys
from functools import lru_cache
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


def halo_pixels(frame):
    alpha = frame[..., 3]
    opaque = alpha >= 200
    # Diagnose a pale seam before treating it as an enclosed alpha hole.
    rgb = frame[..., :3].astype(int)
    floor = rgb.min(axis=2)
    # Ignore nonopaque neighbours when finding the darkest nearby ink.
    nearby_ink = cv2.erode(np.where(opaque, floor, 255).astype(np.uint8), np.ones((3, 3), np.uint8))
    light = (floor >= 215) & (rgb.max(axis=2) - floor <= 15)
    return (alpha >= 64) & ~opaque & light & (floor - nearby_ink > 55)


def check_join(frame, label):
    assert not halo_pixels(frame).any(), f"{label}: light halo"
    opaque = frame[..., 3] >= 200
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
    if name == 'walk':
        from walk_standing import draw_frames

        # Exercise isolated joint and arm opacity checks as well as the flattened WebP.
        for index, (_, joints) in enumerate(draw_frames()):
            x, y = index % columns * size, index // columns * size
            check_shipped_joints(rgba[y:y + size, x:x + size, 3], joints)
        assert set(baselines) == {253}, 'walk: planted baseline shifted'
    low, high = min(baselines), max(baselines)
    assert high - low <= 2, f"{name}: planted foot varies by {high - low} px"
    assert max(abs(low - idle_baseline), abs(high - idle_baseline)) <= 2, f"{name}: foot jumps from idle"
    print(f"{name.title()} baseline: rows {low}–{high} (idle: {idle_baseline})")
    return rgba.nbytes


@lru_cache(maxsize=1)
def lion_review_frames():
    from lion_dance import pose_frames

    # Only use the posed geometry; generated RGBA cannot define its own expected opacity.
    return [(joints, overlap) for _, joints, overlap in pose_frames()]


def check_thickness(alpha, joints, source_widths):
    # Require an inscribed disk, not just a wide bounding box along one axis.
    for (x, y), width in zip(joints, source_widths, strict=True):
        r = .85 * width / 2
        xx, yy = np.arange(np.ceil(x-r), x+r, dtype=int), np.arange(np.ceil(y-r), y+r, dtype=int)
        disk = (xx - x)**2 + (yy[:, None] - y)**2 <= r**2
        assert np.all(alpha[np.ix_(yy, xx)][disk] >= .95), f"thin joint at {x:.1f},{y:.1f}"


def check_shipped_joints(alpha, joints):
    # Anchors are halved from 512 coordinates; align pixel centres after downsampling.
    names = ('shoulder', 'elbow', 'wrist', 'hip', 'knee', 'ankle')
    for side in range(2):
        points = np.array([joints[f'{name} {side}'] for name in names]) - .25
        check_thickness(alpha / 255., points, (10, 10, 10, 20, 18, 15))


def check_joint_seam(patch, label):
    r, g, b = patch[..., :3].astype(int).transpose(2, 0, 1)
    opaque = patch[..., 3] >= 200
    skin = opaque & (r >= 182) & (g >= 113) & (r - g < 85) & (g - b < 62)
    ink = opaque & (r <= 156) & (g <= 116) & (b <= 117)
    # Outline is legal along a silhouette, not with solid skin on both sides.
    crossing = np.zeros((3, 3), dtype=bool)
    for dy, dx in ((0, 1), (1, 0), (1, 1), (1, -1)):
        crossing |= skin[2 + dy:5 + dy, 2 + dx:5 + dx] & skin[2 - dy:5 - dy, 2 - dx:5 - dx]
    assert np.count_nonzero(ink[2:5, 2:5] & crossing) < 3, f"{label}: joint seam"


def check_arm_clearance(overlap, label):
    assert not overlap, f"{label}: arm overlaps face ({overlap} pixels)"


def check_lion_opacity(alpha, cloud, core, label):
    assert np.all(alpha[core] >= 200), f"{label}: transparent hole"
    assert np.all(alpha[core & (cloud == 0)] >= 250), f"{label}: semi-transparent core"
    assert np.all(alpha[cloud >= 250] >= 250), f"{label}: semi-transparent poof"


def check_lion_frame(frame, index, idle, review):
    from lion_dance import (
        BASELINE,
        FPS,
        FRAMES,
        PUFF_SCALE,
        TRANSITION_HOP,
        hop_height,
        poof,
    )

    label = f"lion dance frame {index}"
    joints, overlap = review
    if overlap is not None:
        check_arm_clearance(overlap, label)
    ys, xs = np.nonzero(frame[..., 3])
    assert ys.size, f"{label}: empty frame"
    assert ys.min() >= 2, f"{label}: horn lacks top clearance"
    assert xs.min() >= 2 and xs.max() < 254, f"{label}: clipped side"
    hop = round(hop_height(index / FPS) * 5) + TRANSITION_HOP.get(index, 0)
    if hop:
        assert ys.max() == BASELINE - hop, f"{label}: incorrect hop"
    else:
        assert ys.max() == BASELINE, f"{label}: planted baseline shifted"
    if index in (0, FRAMES - 1):
        assert np.array_equal(premultiplied(frame), premultiplied(idle)), f"{label}: idle handoff mismatch"
    # The unmodified resting art has two pale specular pixels on the sunglasses.
    halo = halo_pixels(frame)
    inherited = halo_pixels(idle) & np.all(frame == idle, axis=2)
    assert not np.any(halo & ~inherited), f"{label}: light halo"
    # Narrow disks at bends avoid the silhouette and gaps between limbs. Larger
    # disks cover solid face/bodice/prop areas, not the cape fringe, curls or rail gaps.
    alpha = frame[..., 3]
    cloud = np.rint(poof(index)[..., 3] * 255).astype(np.uint8) if index in PUFF_SCALE else np.zeros_like(alpha)
    check_lion_opacity(alpha, cloud, np.zeros_like(alpha, dtype=bool), label)
    for name, (cx, cy) in joints.items():
        radius = 2 if name.startswith(("shoulder", "elbow", "wrist", "hip", "knee", "ankle", "grip")) else 4
        x, y = np.rint([cx, cy]).astype(int)
        gy, gx = np.ogrid[y - radius:y + radius + 1, x - radius:x + radius + 1]
        disk = (gx - cx)**2 + (gy - cy)**2 <= radius**2
        region = np.s_[y - radius:y + radius + 1, x - radius:x + radius + 1]
        check_lion_opacity(alpha[region], cloud[region], disk, f"{label} {name}")
        if name.startswith(("shoulder", "elbow", "hip", "knee")):
            seam = np.s_[y - 3:y + 4, x - 3:x + 4]
            patch = frame[seam].copy()
            patch[cloud[seam] > 0] = 0
            check_joint_seam(patch, f"{label} {name}")
    if 'ankle 0' in joints:
        check_shipped_joints(alpha, joints)


def check_lion(clip, idle):
    from lion_dance import COLUMNS, DURATIONS, FRAME, FRAMES

    assert (clip["columns"], clip["frames"]) == (COLUMNS, FRAMES), "lion dance: wrong grid"
    assert clip["durations_ms"] == DURATIONS, "lion dance: wrong playback timing"
    with Image.open(PACK / clip["sheet"]) as sheet:
        assert sheet.mode == "RGBA" and sheet.size == (COLUMNS * FRAME,) * 2, "lion dance: wrong sheet format"
        rgba = np.asarray(sheet)
    for i, review in enumerate(lion_review_frames()):
        x, y = i % COLUMNS * FRAME, i // COLUMNS * FRAME
        check_lion_frame(rgba[y:y + FRAME, x:x + FRAME], i, idle, review)
    print("Lion dance: baseline 253, dance and transition hops, exact idle handoff, joins and clearance")
    return rgba.nbytes


def check_decoded_budget(steady, lion):
    assert steady <= 24 * 1024**2, f"steady rig + walk/fidget: {steady} bytes decoded"
    assert lion <= 16 * 1024**2, f"transient lion sheet: {lion} bytes decoded"
    print(f"Steady rig + walk/fidget: {steady / 1024**2:g} MiB; transient lion sheet: {lion / 1024**2:g} MiB decoded")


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
    check_decoded_budget(decoded, check_lion(motion["clips"]["lion-dance"], idle))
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
