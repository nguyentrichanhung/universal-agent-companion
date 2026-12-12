#!/usr/bin/env python3
"""Cut and redraw a standing walk from Rose's idle rig and stretch pose."""
import json
import sys
from pathlib import Path

import cv2
import numpy as np
from build import PACK, SIZE, SOURCE, mask  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, local, premultiplied, warp
from PIL import Image, ImageOps

STRETCH = SOURCE.with_name("dsh-whale-state-daily-stretch.webp")
TORSO = [(136, 264), (358, 264), (358, 355), (337, 371), (327, 379),
         (320, 388), (309, 391), (299, 389), (286, 381), (275, 382),
         (262, 386), (248, 383), (233, 382), (224, 386), (212, 391),
         (201, 391), (190, 385), (178, 371), (157, 366), (136, 353)]
SKIRT = [(218, 315), (311, 315), (310, 322), (315, 329), (322, 337),
         (334, 342), (339, 348), (335, 355), (344, 363), (351, 369),
         (350, 376), (361, 383), (365, 390), (358, 397), (355, 399),
         (355, 405), (346, 409), (337, 411), (328, 418), (316, 419),
         (309, 416), (300, 419), (274, 419), (264, 415), (262, 411),
         (259, 418), (253, 420), (236, 419), (224, 416), (217, 413),
         (208, 419), (200, 418), (187, 415), (175, 415), (169, 409),
         (166, 405), (161, 408), (153, 403), (155, 398), (148, 394),
         (152, 388), (146, 381), (148, 376), (166, 369), (160, 363),
         (162, 356), (179, 350), (184, 349), (180, 342), (182, 336),
         (193, 331), (211, 326)]
LEGS = (
    [(195, 411), (246, 411), (243, 429), (239, 443), (238, 457), (242, 469),
     (247, 478), (252, 492), (252, 504), (198, 504), (198, 475), (193, 471),
     (193, 462), (196, 459), (192, 443), (193, 430)],
    [(262, 409), (302, 409), (306, 423), (310, 440), (310, 457), (314, 462),
     (315, 469), (313, 473), (313, 504), (256, 504), (256, 491), (260, 480),
     (266, 465), (269, 456), (267, 433)],
)
Y, X = np.indices(SIZE, dtype=np.float32)


def rgba(array):
    alpha = array[..., 3:]
    rgb = np.divide(array[..., :3], alpha, out=np.zeros_like(array[..., :3]), where=alpha > 0)
    return Image.fromarray(np.rint(np.concatenate((rgb, alpha), axis=2) * 255).astype(np.uint8))


def over(back, front):
    return front + back * (1 - front[..., 3:])


def cut(image, outline):
    return premultiplied(image) * mask(outline)[..., None]


def load(path):
    with Image.open(path) as image:
        return np.array(image.convert("RGBA"))


def draw_leg(image, center, offset, width, step, lift, knee):
    # Keep the thigh rooted under the skirt; bend the shin, then carry the sandal as one piece.
    ankle = 465 - lift
    y = np.where(ankle > Y, 412 + (Y - 412) * (53 / (ankle - 412)), Y + lift)
    dx = np.interp(y, [412, 443, 465, 501], [0, knee, step, step + 7])
    across = (X - center - offset - dx) / width
    toe = np.clip((y - 465) / 24, 0, 1)
    across /= 1 + np.where(across > 0, .16, -.15) * toe
    return cv2.remap(image, (center + across).astype(np.float32), y, cv2.INTER_LINEAR)


def draw_frames():
    layers = {layer["id"]: layer for layer in json.loads((PACK / "manifest.json").read_text())["motion"]["rig"]["layers"]}
    head = over(premultiplied(load(PACK / layers["head"]["asset"])),
                premultiplied(load(PACK / layers["eyes"]["variants"]["open"])))
    body = cut(load(PACK / layers["body"]["asset"]), TORSO)
    stretch = load(STRETCH)
    skirt = cut(stretch, SKIRT)
    # Feather away traces of the donor's brown hair, keeping the warm lace ink.
    skirt *= np.clip((stretch[..., 0].astype(np.float32) - 113) / 50, 0, 1)[..., None]
    near, far = [cut(stretch, outline) for outline in LEGS]
    far[..., :3] *= [.92, .87, .85]
    upper = np.array([[.89, .024, 27], [0, .89, -4], [0, 0, 1]])
    frames = []
    # Half-cycle keys: contact, down, passing, up. Feet alternate support across the join.
    stride = [33, 25, 15, 5, -6, -17, -25, -31]
    swing = [0, 3, 10, 19, 23, 18, 10, 4]
    bounce = [0, 2, 3, 1, -1, -3, -2, -1]
    for i in range(16):
        j = i % 8
        a, b = (j, 8 + j) if i < 8 else (8 + j, j)

        def foot(index, leg, center, offset, width):
            if index < 8:
                return draw_leg(leg, center, offset, width, stride[index], 0, stride[index] * .40)
            t = index - 8
            step = -stride[t]
            return draw_leg(leg, center, offset, width, step, swing[t], step * .45 + swing[t] * .30)

        bob = bounce[j]
        phase = i * np.pi / 8
        sway = float(np.sin(phase))
        swing_skirt = float(np.sin(phase - np.pi / 8))
        dress = local([.51, .65], 1.8 * swing_skirt)
        dress[0, 2] += 2.5
        dress[1, 2] += bob + 4
        dress = dress @ np.array([[.92, .045, 6], [0, .97, 9.5], [0, 0, 1]])
        chest = local([.5, .64], 1.6 * sway) @ upper
        chest[1, 2] += bob
        hair = chest @ local(layers["head"]["pivot"], -1.1 * swing_skirt)
        pose = warp(head, hair)
        pose = over(pose, foot(b, far, 289, -17, .86))
        pose = over(pose, foot(a, near, 220, 14, .98))
        pose = over(pose, warp(skirt, dress))
        pose = over(pose, warp(body, chest))
        frames.append(rgba(pose).resize((256, 256), Image.Resampling.LANCZOS))
    return frames


def previews(sheet, frames, output):
    output.mkdir(parents=True, exist_ok=True)
    light, dark = "#f4e7e4", "#39323b"
    plate = Image.new("RGBA", sheet.size, light)
    plate.alpha_composite(sheet)
    plate.save(output / "task-12b-frames.png")
    pairs = []
    for frame in frames:
        pair = Image.new("RGBA", (512, 256), light)
        pair.paste(dark, (256, 0, 512, 256))
        pair.alpha_composite(frame)
        pair.alpha_composite(ImageOps.mirror(frame), (256, 0))
        pairs.append(pair.convert("RGB"))
    pairs[0].save(output / "task-12b-walk.gif", save_all=True, append_images=pairs[1:], duration=60, loop=0)
    zoom = Image.new("RGBA", (330 * 4, 243), dark)
    for i, index in enumerate((0, 4, 8, 12)):
        crop = frames[index].crop((72, 173, 182, 254)).resize((330, 243), Image.Resampling.NEAREST)
        zoom.alpha_composite(crop, (i * 330, 0))
    zoom.save(output / "task-12b-zoom-3x.png")
    scale = Image.new("RGBA", (768, 256), light)
    with Image.open(SOURCE) as idle:
        scale.alpha_composite(idle.convert("RGBA").resize((256, 256), Image.Resampling.LANCZOS))
    scale.alpha_composite(frames[0], (256, 0))
    scale.alpha_composite(frames[4], (512, 0))
    scale.save(output / "task-12b-vs-idle.png")


def main(output):
    frames = draw_frames()
    sheet = Image.new("RGBA", (1024, 1024))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i % 4 * 256, i // 4 * 256))
    sheet.save(PACK / "assets/clips/walk.webp", lossless=True, method=6)
    previews(sheet, frames, output)


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
