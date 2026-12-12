#!/usr/bin/env python3
"""Draw Rose's seated fidget using the approved rig art."""
import json
import sys
from pathlib import Path

import cv2
import numpy as np
from build import PACK, SIZE, mask  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, premultiplied, render
from PIL import Image, ImageOps
from scipy.ndimage import distance_transform_edt

SHEET = PACK / "assets/clips/fidget.webp"
FEET = (
    [(192, 425), (259, 425), (254, 441), (250, 455), (251, 468),
     (255, 480), (257, 491), (257, 510), (200, 510), (200, 479),
     (204, 476), (205, 471), (204, 465), (209, 460), (205, 453), (197, 449), (192, 441)],
    [(260, 425), (318, 425), (322, 434), (320, 442), (313, 450),
     (305, 455), (301, 462), (305, 467), (304, 475), (307, 479),
     (307, 510), (258, 510), (258, 485), (261, 471), (264, 460), (262, 447)],
)
Y, X = np.indices(SIZE, dtype=np.float32)


def cut_foot(body, points):
    region = mask(points)
    # Feather the top inside the shin; below the hem the foot is the whole silhouette.
    top = np.clip((Y - 425) / 16, 0, 1) * region
    foot = premultiplied(body) * top[..., None]
    hem = np.interp(X, [190, 208, 235, 258, 283, 303, 322], [478, 477, 474, 477, 474, 477, 478])
    backing = body.copy()
    backing[..., 3] = np.minimum(body[..., 3], 255 * np.clip(hem + 1 - Y, 0, 1))
    # Continue the neighbouring folds locally, without sampling transparent WebP pixels.
    known = (~region) & (body[..., 3] >= 224)
    nearest = np.asarray(distance_transform_edt(~known, return_distances=False, return_indices=True))
    colors = body[tuple(nearest)][..., :3]
    fill = region & (Y >= 441) & (hem + 1 >= Y)
    colors = cv2.inpaint(colors, fill.astype(np.uint8), 4, cv2.INPAINT_TELEA)
    backing[..., :3] = colors
    ground = body.copy()
    ground[region] = backing[region]
    ground[Y < 441] = body[Y < 441]
    # Delay displacement at the feathered joint so the ink and shading stay joined.
    bend = np.clip((Y - 441) / 38, 0, 1)
    bend = bend * bend * (3 - 2 * bend)
    return foot, premultiplied(ground), bend


def lift_foot(cutout, amount):
    foot, ground, bend = cutout
    lifted = cv2.remap(foot, X - 3 * amount * bend, Y + 9 * amount * bend, cv2.INTER_LINEAR)
    composite = lifted + ground * (1 - lifted[..., 3:])
    alpha = composite[..., 3:]
    rgb = np.divide(composite[..., :3], alpha, out=np.zeros_like(composite[..., :3]), where=alpha > 0)
    return np.rint(np.concatenate((rgb, alpha), axis=2) * 255).astype(np.uint8)


def previews(sheet, frames, output):
    output.mkdir(parents=True, exist_ok=True)
    contact = Image.new("RGBA", sheet.size, "#554d55")
    contact.alpha_composite(sheet)
    contact.save(output / "task-12-fidget-frames.png")
    pairs = []
    for frame in frames:
        # Left and right facing. Opaque background avoids GIF disposal/alpha artifacts.
        pair = Image.new("RGBA", (512, 256), "#554d55")
        pair.alpha_composite(frame)
        pair.alpha_composite(ImageOps.mirror(frame), (256, 0))
        pairs.append(pair.convert("RGB"))
    pairs[0].save(output / "task-12-fidget.gif", save_all=True, append_images=pairs[1:], duration=60, loop=0)
    crops = Image.new("RGBA", (4 * 270, 3 * 69), "#554d55")
    for i, index in enumerate((0, 4, 8, 12)):
        crop = frames[index].crop((83, 185, 173, 254)).resize((270, 207), Image.Resampling.NEAREST)
        crops.alpha_composite(crop, (270 * i, 0))
    crops.save(output / "task-12-fidget-feet-3x.png")


def main(output):
    layers = json.loads((PACK / "manifest.json").read_text())["motion"]["rig"]["layers"]
    images = {}
    for layer in layers:
        name = layer["id"]
        path = layer["variants"]["open"] if name == "eyes" else layer["asset"]
        with Image.open(PACK / path) as image:
            images["eyes-open" if name == "eyes" else name] = np.array(image)
    body = images["body"]
    cutouts = [cut_foot(body, points) for points in FEET]
    frames = []
    sheet = Image.new("RGBA", (1024, 1024))
    for index in range(16):
        sway = float(np.sin(index * 2 * np.pi / 16))
        amount = abs(sway)
        images["body"] = lift_foot(cutouts[0 if sway > 0 else 1], amount) if amount > 1e-6 else body
        pose, _ = render(layers, images, deg=-2 * sway, body_angle=-3.5 * sway, bob=-2.5 * amount)
        frame = Image.fromarray(pose).resize((256, 256), Image.Resampling.LANCZOS)
        frames.append(frame)
        sheet.paste(frame, (index % 4 * 256, index // 4 * 256))
    SHEET.parent.mkdir(parents=True, exist_ok=True)
    sheet.save(SHEET, lossless=True, method=6)
    previews(sheet, frames, output)


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
