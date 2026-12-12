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

    def contour(start, *segments):
        points = [start]
        for c1, c2, end in segments:
            p0 = points[-1]
            for step in range(1, 17):
                t = step / 16
                points.append(tuple(round((1-t)**3*a + 3*t*(1-t)**2*b + 3*t*t*(1-t)*c + t**3*e)
                                    for a, b, c, e in zip(p0, c1, c2, end, strict=True)))
        return points

    for x in (102, 410):
        oval((x - 34, 66, x + 34, 136), "#ab3e33")
        oval((x - 26, 74, x + 26, 124), gold, 2)
        pom = x + (-9 if x < 256 else 9)
        oval((pom - 12, 85, pom + 12, 110), FUR_SHADE, 2)
        oval((pom - 9, 86, pom + 9, 102), CREAM, 0)
    for j, x in enumerate(range(160, 353, 32)):
        tip = 222 - 8 * abs(j - 3)
        tuft = contour((x - 19, 167), ((x - 24, 178), (x - 19, tip - 10), (x - 14, tip - 7)),
                       ((x - 11, tip + 2), (x - 5, tip - 3), (x - 2, tip - 4)),
                       ((x + 4, tip + 3), (x + 11, tip + 1), (x + 14, tip - 7)),
                       ((x + 22, tip - 8), (x + 21, 180), (x + 18, 167)))
        d.polygon(tuft, fill=CREAM, outline=INK, width=2)
        d.arc((x - 15, tip - 20, x + 14, tip - 4), 8, 170, fill=FUR_SHADE, width=3)
    shell = contour((106, 96), ((106, 48), (137, 24), (199, 24)),
                    ((235, 17), (278, 17), (313, 24)), ((375, 24), (406, 48), (406, 96)),
                    ((407, 149), (386, 179), (343, 188)), ((302, 201), (210, 201), (169, 188)),
                    ((126, 179), (105, 149), (106, 96)))
    d.polygon(shell, fill="#94372e", outline=INK, width=3)
    face = [(round(256 + .97 * (x - 256)), round(23 + .91 * (y - 20))) for x, y in shell]
    d.polygon(face, fill=red, outline=gold, width=4)
    sheen = [(round(256 + .87 * (x - 256)), round(38 + .72 * (y - 20))) for x, y in shell]
    d.polygon(sheen, fill="#ed6950")
    d.arc((126, 34, 386, 151), 194, 346, fill="#ffb372", width=5)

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
        oval((x - 49, 60, x + 49, 147), gold)
        oval((x - 42, 64, x + 42, 143), CREAM, 2)
        oval((x - 31, 67, x + 32, 140), "#452829", 0)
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
    bottom = 159 + round(29 * open_mouth)
    smile = contour((179, 134), ((203, 111), (227, 133), (256, 131)),
                    ((285, 133), (309, 111), (333, 134)),
                    ((326, bottom - 6), (299, bottom), (256, bottom)),
                    ((213, bottom), (186, bottom - 6), (179, 134)))
    d.polygon(smile, fill="#532a2d", outline=gold, width=5)
    line(smile + smile[:1], INK, 2)
    if open_mouth > .28:
        d.pieslice((224, bottom - 26, 288, bottom + 12), 180, 360, fill="#f48682")
        line([(256, bottom - 23), (256, bottom - 17)], "#b74440", 2)
    for x, y in zip(range(201, 303, 18), (131, 134, 136, 136, 134, 131), strict=True):
        d.rounded_rectangle((x, y, x + 16, y + 13), 6, fill=CREAM, outline="#b78568", width=1)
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


def reveal_grip(pose, shoulder, hand, angle):
    # Bend the elbow below the lion so the sleeve, wrist and hand stay connected.
    hx, hy = (round(v) for v in hand)
    sx, sy = (round(v) for v in shoulder)
    elbow = (round(.41 * sx + .59 * hx), max(sy + 27, hy + 24))
    wrist = (hx + 8, hy + 13)
    arm = Image.new("RGBA", SIZE)
    d = ImageDraw.Draw(arm)
    path = [(sx, sy + 4), elbow, wrist, (hx, hy + 3)]
    d.line(path, fill=INK, width=22, joint="curve")
    d.line(path, fill="#e7a68a", width=17, joint="curve")
    d.line([(x - 2, y - 2) for x, y in path], fill="#fbd5be", width=11, joint="curve")
    pose = over(pose, premultiplied(np.asarray(arm)))

    # Draw a short handle in front of the cheek, then the closed fist above the wood.
    detail = Image.new("RGBA", SIZE)
    d = ImageDraw.Draw(detail)
    d.rounded_rectangle((hx - 36, hy - 6, hx + 35, hy + 7), 6, fill="#6d3b2a", outline="#42251e", width=3)
    d.line([(hx - 31, hy - 2), (hx + 30, hy - 2)], fill="#ba8050", width=2)
    d.rounded_rectangle((hx - 13, hy - 11, hx + 13, hy + 13), 9, fill="#f1b99e", outline=INK, width=2)
    d.rounded_rectangle((hx - 10, hy - 10, hx + 9, hy + 6), 6, fill="#fbd5be")
    d.line([(hx - 6, hy - 8), (hx - 7, hy - 3)], fill="#9f5748", width=2)
    d.line([(hx, hy - 9), (hx - 1, hy - 4)], fill="#9f5748", width=2)
    d.rounded_rectangle((hx + 2, hy - 5, hx + 11, hy + 11), 4, fill="#ffd8be", outline=INK, width=2)
    return over(pose, warp(premultiplied(np.asarray(detail)), local_pose(hx, hy, angle, origin=(hx, hy))))


def transition(index, head, jaw, body, arms, skirt_legs, cape, rail, red, gold):
    rise, right, prop = REVEAL[index]
    # Lower the hips without moving the planted sandals. The head drops only slightly.
    crouch = 1 - rise
    sink = crouch * 82
    chest = np.array([[.89, .024 - .40 * crouch, 26 + 140 * crouch],
                      [0, .89, -4 + sink], [0, 0, 1]])
    head_pose = np.array([[.89, .024, 26], [0, .89, -4 + sink], [0, 0, 1]])
    head_pose[:2] = local_pose(256 + 27 * crouch, 276 + 12 * crouch, -9 * crouch,
                              origin=(256, 276)) @ head_pose
    y, x = np.indices(SIZE, dtype=np.float32)
    lower_y = (502 + (y - 502) * (180 / (180 - sink))).astype(np.float32)
    # Splay the knees briefly while she rises; the foot positions do not move.
    knee = np.maximum(1 - np.abs(lower_y - 443) / 32, 0) * crouch * 23
    lower = cv2.remap(skirt_legs, x - np.sign(x - 253) * knee, lower_y, cv2.INTER_LINEAR)
    pose = over(warp(head, head_pose), lower)
    pose = over(pose, warp(body, chest))
    pose = over(pose, warp(jaw, head_pose))
    left = (184, 347 + sink) if index < 4 else (160, 292 if index == 4 else 223)
    layers = []
    if prop is not None:
        cx, cy, scale, angle = prop
        pose = over(warp(cape, local_pose(cx + 8, cy, angle, scale, (256, 109))), pose)
        handle = local_pose(cx, cy, angle, scale, (256, 109))
        layers.append(warp(lion_head(.65, red, gold), handle))
        # Shift the transition rail under the cheek; the fist crosses its end in front.
        handle[:, 2] += handle[:, :2] @ [0, 40]
        if index == 5:
            layers.append(warp(rail, handle))
        right = tuple(handle @ [372, 144, 1])
        if index == 5:
            left = tuple(handle @ [128, 175, 1])
    # The forearms pass behind the head; only the hands close over the rail.
    grips = []
    for side, (goal, source, shoulder) in enumerate(zip((left, right), ((192, 397), (319, 397)),
                                                        ((209, 315), (302, 315)), strict=True)):
        if prop is not None and side == 1:
            continue
        root = chest[:2] @ [*shoulder, 1]
        direction = np.asarray(goal) - root
        original = np.asarray(source) - shoulder
        a, b = np.linalg.solve([[original[0], -original[1]], [original[1], original[0]]], direction)
        arm_matrix = np.array([[a, -b, 0], [b, a, 0]])
        arm_matrix[:, 2] = root - arm_matrix[:, :2] @ shoulder
        pose = over(pose, warp(arms[side], arm_matrix))
        if prop is not None and index == 5:
            grip = arms[side].copy()
            grip[:380] = 0
            grips.append(warp(grip, arm_matrix))
    for layer in (*layers, *grips):
        pose = over(pose, layer)
    if prop is not None:
        sleeve = arms[1].copy()
        sleeve[333:] = 0
        pose = reveal_grip(pose, chest[:2] @ [302, 315, 1], right, prop[3])
        pose = over(pose, warp(sleeve, chest))
    return pose


def dance_frames():
    stretch = load(STRETCH)
    dancer = premultiplied(stretch)
    fists = dancer * mask(*GRIPS)[..., None]
    head, jaw = clean_cheeks(load(PACK / "assets/rig/head.webp"))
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
    stow = (5, 4, 3, 2, 1, 0)
    frames = [idle]
    for i in range(1, 31):
        if i in LION_DANCE:
            t = (i - LION_DANCE.start) * 4 * np.pi / (len(LION_DANCE) - 1)
            sway = float(np.sin(t))
            hop = 10 if i in LION_HOPS else 0
            body_matrix = local_pose(256 - 9 * sway, 502 - hop, 3.3 * sway, .91)
            cx, cy, size, angle = 256 + 12 * sway, 119 if hop else 114, 1, -7 * sway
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
            pose = transition(index, head, jaw, body, arms, skirt_legs, cape, grip_rail, red, gold)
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

    grips = Image.new("RGBA", (360 * 4, 270), "#f5e6dd")
    for j, (index, top) in enumerate(zip(range(3, 7), (115, 105, 90, 70), strict=True)):
        crop = frames[index].crop((105, top, 225, top + 90)).resize((360, 270), Image.Resampling.NEAREST)
        grips.alpha_composite(crop, (360 * j, 0))
    grips.save(output / "task-15c-grip-3x.png")


if __name__ == "__main__":
    save(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
