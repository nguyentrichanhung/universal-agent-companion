#!/usr/bin/env python3
"""Draw Rose's handheld lion and render the one-shot dance sheet."""
import json
import sys
from pathlib import Path

import cv2
import numpy as np
from build import PACK, SIZE, SOURCE, mask  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, LION_DANCE, LION_HOPS, premultiplied, render, warp
from PIL import Image, ImageDraw
from walk_arms import clean_cheeks, upper_body
from walk_standing import SKIRT, STRETCH, cut, load, over, rgba

COLUMNS = 6
FRAME = 256
SHEET = PACK / "assets/clips/lion-dance.webp"
SPRING = SOURCE.with_name("dsh-whale-state-festival-spring.webp")
AUTUMN = SOURCE.with_name("dsh-whale-state-festival-mid-autumn.webp")
# Positions of the two raised fists in daily-stretch.
GRIPS = ([(102, 170), (114, 156), (129, 153), (142, 161), (146, 178),
          (138, 188), (124, 195), (109, 190), (101, 183)],
         [(367, 149), (376, 139), (386, 135), (399, 141), (405, 151),
          (406, 158), (399, 167), (386, 172), (368, 168)])


def pigment(art, select):
    r, g, b, a = np.moveaxis(art.astype(int), -1, 0)
    return tuple(int(v) for v in np.median(art[(a >= 250) & select(r, g, b), :3], axis=0))


def palette():
    spring, autumn = load(SPRING), load(AUTUMN)
    return (
        pigment(spring[265:361, 325:430], lambda r, g, b: (r > 210) & (g < 110) & (b < 98) & (r > g * 2)),
        pigment(autumn[266:352, 262:338], lambda r, g, b: (r > 220) & (g > 142) & (g < 193) & (b < 106)),
    )


INK = "#633329"
CREAM = "#fff4dc"
FUR_SHADE = "#edcaa5"


def lion_head(open_mouth, red, gold):
    # Draw at full source scale; the walk overlay downsamples the whole canvas once.
    art = Image.new("RGBA", SIZE)
    d = ImageDraw.Draw(art)

    def oval(bounds, fill, width=3):
        d.ellipse(bounds, fill=fill, outline=INK if width else None, width=width)

    def line(points, fill=INK, width=3):
        d.line(points, fill=fill, width=width, joint="curve")

    # Rounded lacquer shell: the darker lower rim gives the head real depth.
    for x in (111, 401):
        oval((x - 33, 68, x + 33, 132), "#ab3e33")
        oval((x - 25, 75, x + 25, 121), gold, 2)
        oval((x - 13, 84, x + 13, 111), CREAM, 2)
    for j, x in enumerate(range(160, 353, 32)):
        length = 40 - 5 * abs(j - 3)
        y = 169 + 2 * (3 - abs(j - 3))
        d.rounded_rectangle((x - 16, y, x + 16, y + length), 14, fill=FUR_SHADE, outline=INK, width=2)
        d.rounded_rectangle((x - 12, y + 2, x + 11, y + length - 5), 10, fill=CREAM)
    d.rounded_rectangle((106, 29, 406, 187), 49, fill="#94372e", outline=INK, width=3)
    d.rounded_rectangle((110, 31, 402, 173), 44, fill=red, outline=gold, width=4)
    d.rounded_rectangle((122, 38, 390, 154), 35, fill="#ed6950")
    d.arc((126, 40, 386, 151), 194, 346, fill="#ffb372", width=5)
    d.arc((115, 23, 397, 173), 11, 167, fill="#bf493b", width=5)

    # Cream crown/side trim, short horn and inset mirror.
    for x, y in ((116, 133), (109, 112), (109, 91), (116, 70), (127, 52), (144, 39),
                 (165, 31), (187, 28), (209, 28), (231, 28), (281, 28), (303, 28),
                 (325, 28), (347, 31), (368, 39), (385, 52), (396, 70), (403, 91), (403, 112), (396, 133)):
        oval((x - 12, y - 11, x + 12, y + 11), FUR_SHADE, 2)
        oval((x - 9, y - 8, x + 9, y + 5), CREAM, 0)
    horn = [(231, 31), (235, 19), (245, 16), (251, 7), (262, 7),
            (272, 15), (278, 28), (280, 32)]
    d.polygon(horn, fill=gold)
    line(horn + horn[:1])
    line([(242, 25), (254, 16), (264, 14)], "#ffdfa0", 3)
    oval((228, 31, 284, 88), gold)
    oval((237, 40, 275, 79), "#80b6c5", 2)
    oval((241, 43, 269, 73), "#a3d2dc", 0)
    oval((243, 46, 253, 53), "#fffdf2", 0)

    for x in (175, 337):
        oval((x - 47, 63, x + 47, 145), gold)
        oval((x - 40, 67, x + 40, 141), CREAM, 2)
        oval((x - 29, 70, x + 30, 138), "#452829", 0)
        oval((x - 20, 90, x + 23, 134), "#8e4c35", 0)
        oval((x - 16, 76, x + 4, 96), "#fffaf3", 0)
        oval((x + 10, 105, x + 20, 114), "#fffaf3", 0)
        brow = [(x - 41, 61), (x - 30, 52), (x - 15, 48), (x + 2, 49), (x + 19, 56), (x + 30, 66)]
        for points, fill, width in ((brow, INK, 20), (brow, FUR_SHADE, 15), ([(xx, yy - 2) for xx, yy in brow], CREAM, 11)):
            line(points, fill, width)
            radius = width // 2
            for xx, yy in (points[0], points[-1]):
                oval((xx - radius, yy - radius, xx + radius, yy + radius), fill, 0)
        side = -1 if x < 256 else 1
        cheek = x + 27 * side
        d.arc((cheek - 26, 134, cheek + 12, 161), 14, 312, fill=gold, width=3)
        oval((cheek - 11, 141, cheek - 4, 149), "#ffc779", 0)

    # Upper lip and six teeth stay put while the lower lip and tongue open.
    bottom = 158 + round(25 * open_mouth)
    d.rounded_rectangle((183, 126, 329, bottom + 5), 24, fill=gold, outline=INK, width=3)
    d.rounded_rectangle((190, 131, 322, bottom), 20, fill="#532a2d", outline=INK, width=2)
    if open_mouth > .28:
        oval((230, bottom - 19, 282, bottom - 2), "#ed7267", 0)
        line([(256, bottom - 15), (256, bottom - 9)], "#b74440", 2)
    for x in range(204, 300, 17):
        d.rounded_rectangle((x, 138, x + 13, 150), 4, fill=CREAM, outline="#b78568", width=1)
    for x in (223, 289):
        oval((x - 30, 117, x + 30, 141), CREAM)
        d.arc((x - 20, 123, x + 20, 136), 18, 164, fill=FUR_SHADE, width=3)
    oval((234, 102, 278, 135), "#ed883f")
    oval((238, 104, 272, 127), gold, 0)
    oval((244, 107, 257, 113), "#ffdfab", 0)
    return premultiplied(np.asarray(art))


def cape_art(red, gold):
    art = Image.new("RGBA", SIZE)
    d = ImageDraw.Draw(art)
    cloth = [(277, 234), (324, 233), (358, 246), (389, 258), (424, 264), (470, 259),
             (454, 291), (466, 324), (437, 338), (413, 335), (390, 349), (348, 332), (302, 292)]
    d.polygon(cloth, fill="#9f3934")
    d.polygon(cloth[:9] + [(433, 321), (402, 327), (356, 312), (311, 280)], fill=red)
    d.line(cloth + cloth[:1], fill=INK, width=3, joint="curve")
    d.line([(452, 277), (441, 298), (452, 322), (433, 331), (413, 329), (388, 342)], fill=gold, width=4)
    for x, y in [(376, 276), (399, 279), (422, 281), (441, 275),
                 (386, 300), (410, 304), (433, 304)]:
        d.arc((x - 10, y - 7, x + 10, y + 7), 8, 172, fill=gold, width=2)
    return premultiplied(np.asarray(art))


def local_pose(cx: float, cy: float, angle: float = 0, scale: float = 1, origin=(256, 502)):
    matrix = cv2.getRotationMatrix2D(origin, angle, scale)
    matrix[:, 2] += [cx - origin[0], cy - origin[1]]
    return matrix


def idle_frame():
    layers = json.loads((PACK / "manifest.json").read_text())["motion"]["rig"]["layers"]
    images = {layer["id"] if layer["id"] != "eyes" else "eyes-open": load(PACK / layer["asset"])
              for layer in layers}
    return Image.fromarray(render(layers, images)[0]).resize((FRAME, FRAME), Image.Resampling.LANCZOS)


# Rise amount, reaching hand, and the lion's (x, y, size, tilt) once grasped.
REVEAL = (
    (.22, (337, 357), None),
    (.48, (369, 332), None),
    (.69, (375, 306), (331, 287, .45, -6)),
    (.88, (369, 284), (309, 253, .60, -5)),
    (1., (358, 248), (282, 208, .76, -3)),
    (1., (359, 202), (259, 157, .90, 0)),
)


def transition(index, head, body, arms, skirt_legs, cape, rail, red, gold):
    rise, right, prop = REVEAL[index]
    # Lower the hips without moving the planted sandals. The head drops only slightly.
    sink = (1 - rise) * 60
    chest = np.array([[.89, .024, 26], [0, .89, -4 + sink], [0, 0, 1]])
    y, x = np.indices(SIZE, dtype=np.float32)
    lower_y = (502 + (y - 502) * (180 / (180 - sink))).astype(np.float32)
    # Splay the knees briefly while she rises; the foot positions do not move.
    knee = np.maximum(1 - np.abs(lower_y - 435) / 36, 0) * (1 - rise) * 10
    lower = cv2.remap(skirt_legs, x - np.sign(x - 253) * knee, lower_y, cv2.INTER_LINEAR)
    pose = over(warp(head, chest), lower)
    pose = over(pose, warp(body, chest))
    left = (184, 347 + sink) if index < 4 else (160, 292 if index == 4 else 223)
    if prop is not None:
        cx, cy, scale, angle = prop
        pose = over(warp(cape, local_pose(cx + 8, cy, angle, scale, (256, 109))), pose)
        handle = local_pose(cx, cy, angle, scale, (256, 109))
        pose = over(pose, warp(rail, handle))
        pose = over(pose, warp(lion_head(.65, red, gold), handle))
        right = tuple(handle @ [368, 155, 1])
        if index == 5:
            left = tuple(handle @ [128, 175, 1])
    # Turn the cutout around its shoulder so its fist meets the handle, not the lion's face.
    for side, (goal, source, shoulder) in enumerate(zip((left, right), ((192, 397), (319, 397)),
                                                        ((209, 315), (302, 315)), strict=True)):
        root = chest[:2] @ [*shoulder, 1]
        direction = np.asarray(goal) - root
        original = np.asarray(source) - shoulder
        a, b = np.linalg.solve([[original[0], -original[1]], [original[1], original[0]]], direction)
        arm_matrix = np.array([[a, -b, 0], [b, a, 0]])
        arm_matrix[:, 2] = root - arm_matrix[:, :2] @ shoulder
        pose = over(pose, warp(arms[side], arm_matrix))
    return pose


def dance_frames():
    stretch = load(STRETCH)
    dancer = premultiplied(stretch)
    fists = dancer * mask(*GRIPS)[..., None]
    head, _ = clean_cheeks(load(PACK / "assets/rig/head.webp"))
    head = over(head, premultiplied(load(PACK / "assets/rig/eyes-open.webp")))
    body, arms = upper_body(stretch)
    with Image.open(PACK / "assets/clips/walk.webp") as walk:
        skirt_legs = premultiplied(np.array(walk.crop((0, 0, FRAME, FRAME)).resize(SIZE, Image.Resampling.BICUBIC)))
    # Use the original skirt cut above the leg donor, so no baked-in hands remain.
    skirt_legs[:396] = 0
    skirt = cut(stretch, SKIRT)
    skirt *= np.clip((stretch[..., 0].astype(np.float32) - 113) / 50, 0, 1)[..., None]
    skirt_legs = over(skirt_legs, warp(skirt, np.array([[.97, .035, -4], [0, .92, 29]])))
    red, gold = palette()
    cape = cape_art(red, gold)
    rail = Image.new("RGBA", SIZE)
    beam = ImageDraw.Draw(rail)
    beam.line([(108, 178), (405, 152)], fill=INK, width=13)
    beam.line([(108, 177), (405, 151)], fill="#bd7950", width=8)
    beam.line([(108, 174), (405, 148)], fill="#f5bd79", width=2)
    grip_rail = premultiplied(np.asarray(rail))
    idle = idle_frame()
    stow = (5, 4, 3, 2, 0)
    frames = [idle]
    for i in range(1, 31):
        if i in LION_DANCE:
            t = (i - LION_DANCE.start) * 4 * np.pi / (len(LION_DANCE) - 1)
            sway = float(np.sin(t))
            hop = 10 if i in LION_HOPS else 0
            body_matrix = local_pose(256 - 9 * sway, 502 - hop, 3.3 * sway, .91)
            cx, cy, size, angle = 256 + 12 * sway, 109 - hop, 1, -7 * sway
            mouth = float((1 + np.cos(t + .5)) / 2)
            actor = warp(dancer, body_matrix)
            prop = warp(lion_head(mouth, red, gold), local_pose(cx, cy, angle, size, (256, 109)))
            trail_x = min(cx + 12, 500 - 214 * size)
            pose = over(warp(cape, local_pose(trail_x, cy + 9, angle * .65, size, (256, 109))), actor)
            pose = over(pose, warp(grip_rail, body_matrix))
            pose = over(pose, prop)
            pose = over(pose, warp(fists, body_matrix))
        else:
            index = i - 1 if i < LION_DANCE.start else stow[i - LION_DANCE.stop]
            pose = transition(index, head, body, arms, skirt_legs, cape, grip_rail, red, gold)
        frame = rgba(pose).resize((FRAME, FRAME), Image.Resampling.LANCZOS)
        if i not in LION_HOPS:
            # Anchor the planted pose after resampling, including the sandal's soft edge.
            bounds = frame.getchannel("A").getbbox()
            assert bounds is not None
            baseline = bounds[3] - 1
            planted = Image.new("RGBA", frame.size)
            planted.paste(frame, (0, 253 - baseline))
            frame = planted
        frames.append(frame)
    return [*frames, idle]


def save(output):
    output.mkdir(parents=True, exist_ok=True)
    frames = dance_frames()
    side = COLUMNS * FRAME
    sheet = Image.new("RGBA", (side, side))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i % COLUMNS * FRAME, i // COLUMNS * FRAME))
    sheet.save(SHEET, lossless=True, method=6)
    plate = Image.new("RGBA", sheet.size, "#f5e6dd")
    plate.alpha_composite(sheet)
    plate.save(output / "task-15b-frames.png")
    clip = json.loads((PACK / "manifest.json").read_text())["motion"]["clips"]["lion-dance"]
    for name, background in (("light", "#f5e6dd"), ("dark", "#40333e")):
        gif = [Image.alpha_composite(Image.new("RGBA", frame.size, background), frame).convert("RGB") for frame in frames]
        gif[0].save(output / f"task-15b-dance-{name}.gif", save_all=True, append_images=gif[1:],
                    duration=clip["durations_ms"], loop=0)
    zoom = Image.new("RGBA", (576 * 3, 405), "#40333e")
    for j, i in enumerate((6, 11, 16)):
        crop = frames[i].crop((32, 0, 224, 135)).resize((576, 405), Image.Resampling.NEAREST)
        zoom.alpha_composite(crop, (576 * j, 0))
    zoom.save(output / "task-15b-zoom-3x.png")


if __name__ == "__main__":
    save(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
