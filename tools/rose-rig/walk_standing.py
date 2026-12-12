#!/usr/bin/env python3
"""Build the standing walk from Rose's idle rig and standing state artwork."""
import json
import sys
from pathlib import Path

import cv2
import numpy as np
from build import PACK, SIZE, SOURCE, mask  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, local, premultiplied, warp
from PIL import Image, ImageDraw, ImageOps
from walk_arms import BOSS, clean_cheeks, swing_arm, upper_body

STRETCH = SOURCE.with_name("dsh-whale-state-daily-stretch.webp")
MEETING = SOURCE.with_name("dsh-whale-state-work-meeting.webp")
WIN = SOURCE.with_name("dsh-whale-state-game-win.webp")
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
# Include the dark outline below the cloth, not the pale ruffle above it.
LEGS = (
    [(195, 411), (236, 411), (237, 425), (216, 460), (217, 473), (224, 485),
     (224, 504), (172, 504), (172, 480), (179, 470), (181, 456), (185, 429)],
    [(258, 411), (298, 405), (298, 449), (298, 459), (306, 470), (313, 481),
     (313, 504), (259, 504), (259, 478), (265, 465), (261, 445), (257, 428)],
)
BENT = [(236, 366), (248, 373), (256, 383), (259, 387), (252, 403), (241, 415),
        (225, 421), (211, 421), (199, 415), (187, 408), (181, 401), (177, 412),
        (169, 419), (157, 420), (148, 414), (145, 404), (146, 397), (150, 385),
        (155, 379), (158, 374), (164, 369), (171, 367), (181, 366), (194, 371), (203, 377),
        (213, 379), (220, 376), (228, 370)]
Y, X = np.indices(SIZE, dtype=np.float32)


def rgba(array):
    alpha = array[..., 3:]
    rgb = np.divide(array[..., :3], alpha, out=np.zeros_like(array[..., :3]), where=alpha > 0)
    return Image.fromarray(np.rint(np.concatenate((rgb, alpha), axis=2) * 255).astype(np.uint8))


def over(back, front):
    return front + back * (1 - front[..., 3:])


def place_arm(pose, arm, core):
    # Check the solid arm before compositing; an opaque background would hide bad alpha.
    assert core.any() and np.all(arm[..., 3][core] >= .95), "walk: translucent arm interior"
    return over(pose, arm)


def cut(image, outline):
    return premultiplied(image) * mask(outline)[..., None]


def load(path):
    with Image.open(path) as image:
        return np.array(image.convert("RGBA"))


def leg_rows(image):
    opaque = image[..., 3] >= .5
    rows = np.flatnonzero(opaque.any(axis=1))
    left = opaque[rows].argmax(axis=1)
    right = SIZE[0] - 1 - opaque[rows, ::-1].argmax(axis=1)
    return np.vstack([np.interp(np.arange(SIZE[1]), rows, edge) for edge in (left, right)])


def draw_leg(standing, passing, lift):
    straight, straight_edges = standing
    bent, bent_edges = passing
    if not lift:
        return straight

    # Register hip, knee, ankle and sandal before blending; the two silhouettes do not ghost.
    weight = lift / 18
    rows = [403, 429 - lift * .35, 460 - lift, 481 - lift, 501 - lift]
    stand_y = np.interp(Y[:, 0], rows, [403, 429, 460, 481, 501])
    bent_y = np.interp(Y[:, 0], rows, [403, 424, 452, 474, 495])
    # Extend past the first and last mesh rows without repeating the last sample.
    for src_y in (stand_y, bent_y):
        src_y += np.minimum(Y[:, 0] - rows[0], 0) + np.maximum(Y[:, 0] - rows[-1], 0)
    stand_l, stand_r = [np.interp(stand_y, Y[:, 0], edge)[:, None] for edge in straight_edges]
    bent_l, bent_r = [np.interp(bent_y, Y[:, 0], edge)[:, None] for edge in bent_edges]
    left = stand_l * (1 - weight) + bent_l * weight
    right = stand_r * (1 - weight) + bent_r * weight
    across = (X - left) / np.maximum(right - left, 1)

    def sample(image, y, lo, hi):
        xx = (lo + across * np.maximum(hi - lo, 1)).astype(np.float32)
        yy = np.broadcast_to(y.astype(np.float32)[:, None], SIZE).copy()
        return cv2.remap(image, xx, yy, cv2.INTER_LINEAR)

    return sample(straight, stand_y, stand_l, stand_r) * (1 - weight) + sample(bent, bent_y, bent_l, bent_r) * weight


def draw_frames():
    layers = {layer["id"]: layer for layer in json.loads((PACK / "manifest.json").read_text())["motion"]["rig"]["layers"]}
    head, jaw = clean_cheeks(load(PACK / layers["head"]["asset"]))
    head = over(head, premultiplied(load(PACK / layers["eyes"]["variants"]["open"])))
    stretch = load(STRETCH)
    body, arms = upper_body(stretch)
    arm_cores = [(arm[..., 3] >= .99).astype(np.float32) for arm in arms]
    skirt = cut(stretch, SKIRT)
    # Feather away traces of the donor's brown hair, keeping the warm lace ink.
    skirt *= np.clip((stretch[..., 0].astype(np.float32) - 113) / 50, 0, 1)[..., None]
    meeting, win = load(MEETING), load(WIN)
    standing = []
    for side, outline in enumerate(LEGS):
        # Extend the skin and outline under our separate hem; discard the donor's lace.
        foot = cut(meeting, outline)
        foot[395:430] = foot[430]
        foot[:395] = 0
        align = np.array([[1, 0, (15, -7)[side]], [0, 1.1, (-52, -50)[side]], [0, 0, 1]])
        foot = warp(foot, align)
        standing.append((foot, leg_rows(foot)))
    turn = cv2.getRotationMatrix2D((229, 385), 72, 1)
    turn[:, 2] += [-3, 26]
    near = warp(cut(win, BENT), turn)
    near[385:413] = near[413]
    near[:385] = 0
    far = np.ascontiguousarray(near[:, ::-1])
    passing = [(foot, leg_rows(foot)) for foot in (near, far)]
    upper = np.array([[.89, .024, 27], [0, .89, -4], [0, 0, 1]])
    frames = []
    # Paint the antialiased transition where pale donor lace meets darker leg ink.
    hem_ink = {0: (152, 203), 1: (145, 204), 4: (155, 205), 7: (155, 203),
               12: (124, 206), 15: (124, 204)}
    # Contact, down, passing, up; leave the opposite sandal at the idle baseline.
    swing = [0, 2, 7, 13, 18, 14, 8, 3]
    for i in range(16):
        lift = swing[i % 8]
        feet = [draw_leg(standing[side], passing[side], lift if i // 8 == side else 0) for side in range(2)]
        bob = lift * .22
        phase = i * np.pi / 8
        sway = float(np.sin(phase))
        swing_skirt = float(np.sin(phase - np.pi / 8))
        dress = local([.51, .65], 1.8 * swing_skirt)
        dress[0, 2] += 2.5
        dress[1, 2] += bob + 2
        dress = dress @ np.array([[.97, .035, -6], [0, .92, 20], [0, 0, 1]])
        chest = local([.5, .64], 1.6 * sway) @ upper
        chest[1, 2] += bob
        hair = chest @ local(layers["head"]["pivot"], -1.1 * swing_skirt)
        pose = warp(head, hair)
        pose = over(pose, feet[1])
        pose = over(pose, feet[0])
        back = int(sway < 0)
        front = 1 - back
        arm_matrices = [chest @ swing_arm(side, sway) for side in (0, 1)]
        arm_layers = [warp(arms[side], matrix) for side, matrix in enumerate(arm_matrices)]
        # Exclude the antialiased edge from the solid-interior check.
        solid = [warp(arm_cores[side], matrix) >= .999 for side, matrix in enumerate(arm_matrices)]
        pose = place_arm(pose, arm_layers[back], solid[back])
        pose = over(pose, warp(skirt, dress))
        pose = over(pose, warp(body, chest))
        pose = place_arm(pose, arm_layers[front], solid[front])
        pose = over(pose, warp(jaw, hair))
        frame = rgba(pose).resize((256, 256), Image.Resampling.LANCZOS)
        if i in hem_ink:
            pixel = frame.getpixel(hem_ink[i])
            assert isinstance(pixel, tuple)
            frame.putpixel(hem_ink[i], (221, 190, 182, pixel[3]))
        frames.append(frame)
    return frames


def previews(sheet, frames, output):
    output.mkdir(parents=True, exist_ok=True)
    light, dark = "#f4e7e4", "#39323b"
    plate = Image.new("RGBA", sheet.size, light)
    plate.alpha_composite(sheet)
    plate.save(output / "task-12e-frames.png")
    for name, background in (("light", light), ("dark", dark)):
        pairs = []
        for frame in frames:
            pair = Image.new("RGBA", (512, 256), background)
            pair.alpha_composite(frame)
            pair.alpha_composite(ImageOps.mirror(frame), (256, 0))
            pairs.append(pair.convert("RGB"))
        pairs[0].save(output / f"task-12e-walk-{name}.gif", save_all=True, append_images=pairs[1:], duration=60, loop=0)
    zoom = Image.new("RGBA", (390 * 4, 330), dark)
    for i, index in enumerate((0, 4, 8, 12)):
        crop = frames[index].crop((63, 100, 193, 210)).resize((390, 330), Image.Resampling.NEAREST)
        zoom.alpha_composite(crop, (i * 390, 0))
    zoom.save(output / "task-12e-zoom-3x.png")
    scale = Image.new("RGBA", (1024, 256), light)
    for i, (reference, frame) in enumerate(((MEETING, frames[0]), (WIN, frames[4]))):
        with Image.open(reference) as donor:
            scale.alpha_composite(donor.convert("RGBA").resize((256, 256), Image.Resampling.LANCZOS), (512 * i, 0))
        scale.alpha_composite(frame, (512 * i + 256, 0))
    scale.save(output / "task-12e-vs-standing.png")

    with Image.open(BOSS) as boss, Image.open(SOURCE.with_name("dsh-whale-state-work-idea.webp")) as idea:
        references = [art.convert("RGBA").resize((256, 256), Image.Resampling.LANCZOS) for art in (boss, idea)]
    compare = Image.new("RGBA", (1024, 276), light)
    labels = ImageDraw.Draw(compare)
    for i, (frame, label) in enumerate(zip([*references, frames[4], frames[12]],
                                          ("Work boss", "Work idea", "Walk: step 1", "Walk: step 2"), strict=True)):
        compare.alpha_composite(frame, (256 * i, 0))
        labels.text((256 * i + 12, 257), label, fill="#5c3d38")
    compare.save(output / "task-12e-arm-compare.png")


def main(output):
    frames = draw_frames()
    sheet = Image.new("RGBA", (1024, 1024))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i % 4 * 256, i // 4 * 256))
    sheet.save(PACK / "assets/clips/walk.webp", lossless=True, method=6)
    previews(sheet, frames, output)


if __name__ == "__main__":
    main(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
