#!/usr/bin/env python3
"""Check the shipped rig and save owner-review PNGs."""
import json
import sys
import tempfile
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


def check_fidget(clip, idle_baseline):
    columns, frames = clip["columns"], clip["frames"]
    assert (columns, frames) == (4, 16), "fidget: expected a full 4 × 4 grid"
    with Image.open(PACK / clip["sheet"]) as sheet:
        assert sheet.mode == "RGBA" and sheet.size == (1024, 1024), "fidget: wrong sheet format"
        rgba = np.asarray(sheet)
    baselines = []
    joins = {
        "dress": (slice(149, 208), slice(96, 163)),
        "legs/sandals": (slice(200, 256), slice(92, 164)),
        "hands/cheeks": (slice(122, 173), slice(94, 168)),
    }
    for index in range(frames):
        x, y = index % columns * 256, index // columns * 256
        frame = rgba[y:y + 256, x:x + 256]
        rows = np.flatnonzero(frame[..., 3].any(axis=1))
        assert rows.size, f"fidget: empty frame {index}"
        baselines.append(int(rows[-1]))
        for label, region in joins.items():
            check_join(frame[region], f"fidget frame {index} {label}")
    low, high = min(baselines), max(baselines)
    assert high - low <= 2, f"fidget: planted foot varies by {high - low} px"
    assert max(abs(low - idle_baseline), abs(high - idle_baseline)) <= 2, "fidget: foot jumps from idle"
    print(f"Fidget baseline: rows {low}–{high} (idle: {idle_baseline})")
    return rgba.nbytes


def source_coverage(source, placement):
    # Map raw alpha independently of the importer's cleanup and Lanczos resize.
    # Erode by the filter radius to exclude antialiasing and gaps between curls.
    x, y, size = placement
    alpha = cv2.resize(source[..., 3], size, interpolation=cv2.INTER_NEAREST_EXACT)
    mask = np.zeros((256, 256), np.uint8)
    mask[y:y+size[1], x:x+size[0]] = alpha
    return cv2.erode(mask, np.ones((7, 7), np.uint8))


def check_import_frame(name, index, frame, endpoint, expected):
    label = f"{name} frame {index + 1}"
    alpha = frame[..., 3]
    ys, xs = np.nonzero(alpha)
    assert ys.size, f"{label}: empty frame"
    assert ys.min() >= 2, f"{label}: not enough top clearance"
    assert xs.min() >= 2 and xs.max() < 254, f"{label}: clipped side"
    baseline = 243 if name == "lion-dance" and index == 30 else 253
    assert ys.max() == baseline, f"{label}: incorrect baseline"
    if name in ('stand', 'typing') and endpoint is None:
        count, labels, stats, _ = cv2.connectedComponentsWithStats((alpha > 0).astype(np.uint8))
        for i in range(1, count):
            peak = alpha[labels == i].max()
            assert peak >= 64 and (peak >= 128 or stats[i, cv2.CC_STAT_AREA] > 3), f"{label}: speckle"
    halo = halo_pixels(frame)
    if endpoint is not None:
        target = "walk" if name == "stand" and index else "idle"
        assert np.array_equal(premultiplied(frame), premultiplied(endpoint)), f"{label}: {target} handoff mismatch"
        halo &= ~halo_pixels(endpoint)  # Original sunglasses have two pale glints.
    assert not halo.any(), f"{label}: light halo"
    core = alpha[70:185, 108:148]
    assert core.min() >= 200 and np.all(alpha[expected >= 200] >= 200), f"{label}: transparent hole"
    assert core.min() >= 250 and np.all(alpha[expected >= 250] >= 250), f"{label}: semi-transparent core"


def check_typing_seam(first, last):
    delta = np.abs(premultiplied(first) - premultiplied(last)).mean()
    assert delta < 10/255, f"typing: loop seam {delta:.2%}"


def check_import(name, clip, idle):
    import import_sheets

    columns, count, ms = {"walk": (4, 16, 60), "stand": (4, 16, 65), "typing": (4, 16, 100), "lion-dance": (8, 64, 83)}[name]
    assert (clip["columns"], clip["frames"]) == (columns, count), f"{name}: wrong grid"
    assert clip["durations_ms"] == [ms] * count, f"{name}: wrong playback timing"
    path = PACK / clip["sheet"]
    with Image.open(path) as sheet:
        assert sheet.mode == "RGBA" and sheet.size == (columns * 256,) * 2, f"{name}: wrong sheet format"
        rgba = np.asarray(sheet)
    placements = {}
    endpoints = {}
    substitutions = {}
    if name in ("walk", "typing"):
        candidate = import_sheets.DEFAULT_WALK if name == "walk" else name
        frames = import_sheets.normalize(import_sheets.read(candidate), candidate, placements)
        sources = import_sheets.read(candidate)
    elif name == "stand":
        with Image.open(PACK / 'assets/clips/walk.webp') as walk:
            first_step = walk.crop((0, 0, 256, 256))
        frames = import_sheets.stand_frames(Image.fromarray(idle), first_step, placements)
        sources = import_sheets.read('stand')
        sources[14] = sources[13]  # S14 again, with cel 15's own placement.
        endpoints = {1: idle, count: np.asarray(first_step)}
    else:
        frames = import_sheets.lion_frames(Image.fromarray(idle), placements)
        sources = [f for i in range(1, 5) for f in import_sheets.read(f'lion-{i}')]
        endpoints = {1: idle, 63: idle, 64: idle}
        substitutions = import_sheets.LION_SUBSTITUTIONS
    assert len(frames) == len(sources) == count, f"{name}: wrong frame count"
    for index, reference in enumerate(frames):
        x, y = index % columns * 256, index // columns * 256
        number = substitutions.get(index+1, index+1)
        endpoint = endpoints.get(number)
        coverage = (endpoint[..., 3] if endpoint is not None
                    else source_coverage(sources[number-1], placements[number]))
        expected = np.maximum(np.asarray(reference)[..., 3], coverage)
        check_import_frame(name, index, rgba[y:y+256, x:x+256], endpoint, expected)
    if name == 'typing':
        check_typing_seam(rgba[:256, :256], rgba[-256:, -256:])
    with tempfile.TemporaryDirectory() as tmp:
        rebuilt = Path(tmp) / "sheet.webp"
        import_sheets.save_sheet(frames, rebuilt)
        assert rebuilt.read_bytes() == path.read_bytes(), f"{name}: regeneration differs from shipped sheet"
    print(f"{name}: {count} frames, baseline, clearance, opacity, halos and byte-identical regeneration OK")
    return rgba.nbytes


def check_decoded_budget(steady, lion):
    assert steady <= 24 * 1024**2, f"steady rig + walk/fidget/stand/typing: {steady} bytes decoded"
    assert lion <= 16 * 1024**2, f"transient lion sheet: {lion} bytes decoded"
    print(f"Steady rig + walk/fidget/stand/typing: {steady / 1024**2:g} MiB; transient lion sheet: {lion / 1024**2:g} MiB decoded")


def main(output):
    source = np.array(Image.open(SOURCE).convert("RGBA"))
    motion = json.loads((PACK / "manifest.json").read_text())["motion"]
    assert {"walk", "stand", "typing", "fidget", "lion-dance"} <= motion["clips"].keys(), "Rose must ship all five clips"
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
    decoded += check_fidget(motion["clips"]["fidget"], idle_baseline)
    for name in ("walk", "stand", "typing"):
        decoded += check_import(name, motion["clips"][name], idle)
    check_decoded_budget(decoded, check_import("lion-dance", motion["clips"]["lion-dance"], idle))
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
