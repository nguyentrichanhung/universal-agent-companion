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
from walk_standing import STRETCH, load, over, rgba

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

    # Ears, fur collar and lacquer shell, back to front.
    for x in (118, 394):
        oval((x - 36, 63, x + 36, 134), red)
        oval((x - 25, 75, x + 25, 121), gold, 2)
        oval((x - 14, 82, x + 14, 108), "#ce5944", 0)
    for x, y in [(136, 146), (155, 167), (180, 184), (208, 192), (238, 198),
                 (268, 198), (298, 193), (326, 184), (349, 168), (372, 145)]:
        oval((x - 22, y - 18, x + 22, y + 18), FUR_SHADE)
        oval((x - 17, y - 15, x + 18, y + 11), CREAM, 0)
    oval((114, 21, 398, 192), "#9e3e33")
    oval((119, 23, 393, 177), red, 0)
    oval((151, 29, 361, 141), "#f47e54", 0)
    d.arc((128, 29, 384, 182), 191, 344, fill=gold, width=5)
    d.arc((138, 36, 374, 170), 198, 342, fill="#ffe1a0", width=2)
    # Forehead mirror and the small forehead curls of a Vietnamese lion head.
    oval((224, 23, 288, 85), gold)
    oval((234, 32, 278, 75), "#fff0b8", 2)
    oval((240, 38, 272, 69), "#96ced3", 0)
    oval((244, 41, 255, 48), "#fffdf2", 0)
    for x in (207, 305):
        d.arc((x - 19, 41, x + 19, 69), 18, 327, fill=gold, width=4)
        oval((x - 3, 52, x + 3, 58), CREAM, 0)

    for x in (181, 331):
        oval((x - 42, 68, x + 42, 144), gold)
        oval((x - 33, 76, x + 33, 137), CREAM, 2)
        oval((x - 20, 80, x + 20, 131), "#49292e", 0)
        oval((x - 14, 97, x + 15, 129), "#a75339", 0)
        oval((x - 12, 85, x + 2, 100), "#fffaf3", 0)
        oval((x + 6, 107, x + 12, 113), "#fffaf3", 0)
        for dx in (-24, 0, 24):
            oval((x + dx - 15, 59 - abs(dx) // 5, x + dx + 15, 81), FUR_SHADE, 2)
            oval((x + dx - 11, 60 - abs(dx) // 5, x + dx + 11, 74), CREAM, 0)
        outer = -1 if x < 256 else 1
        line([(x + outer * 26, 80), (x + outer * 36, 73), (x + outer * 39, 66)])
        oval((x - 23, 137, x + 23, 162), "#f4866d", 2)
        for dx in (-10, 0, 10):
            oval((x + dx - 2, 146, x + dx + 2, 150), "#ffcb8b", 0)

    bottom = 165 + round(27 * open_mouth)
    oval((190, 138, 322, bottom + 9), gold)
    oval((200, 141, 312, bottom + 2), "#582c2f", 2)
    if open_mouth > .25:
        oval((231, bottom - 15, 281, bottom), "#ed655c", 0)
        d.arc((245, bottom - 12, 269, bottom - 3), 200, 340, fill="#b44042", width=2)
        for x in (223, 279):
            d.rounded_rectangle((x, 149, x + 11, 158), 3, fill=CREAM)
    for x in (224, 288):
        oval((x - 28, 126, x + 28, 157), CREAM)
        d.arc((x - 19, 135, x + 19, 151), 13, 164, fill=FUR_SHADE, width=3)
    oval((237, 115, 275, 141), "#f4a258")
    oval((246, 119, 258, 125), "#ffde9e", 0)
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
    for x, y in [(417, 281), (436, 273), (400, 303)]:
        d.arc((x - 10, y - 7, x + 10, y + 7), 178, 350, fill=gold, width=2)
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


def dance_frames():
    stretch = load(STRETCH)
    dancer = premultiplied(stretch)
    fists = dancer * mask(*GRIPS)[..., None]
    with Image.open(PACK / "assets/clips/walk.webp") as walk:
        standing = premultiplied(np.array(walk.crop((0, 0, FRAME, FRAME)).resize(SIZE, Image.Resampling.BICUBIC)))
    red, gold = palette()
    cape = cape_art(red, gold)
    rail = Image.new("RGBA", SIZE)
    beam = ImageDraw.Draw(rail)
    beam.line([(108, 178), (405, 152)], fill=INK, width=13)
    beam.line([(108, 177), (405, 151)], fill="#bd7950", width=8)
    beam.line([(108, 174), (405, 148)], fill="#f5bd79", width=2)
    grip_rail = premultiplied(np.asarray(rail))
    idle = idle_frame()
    # Prop paths are at its forehead pivot. The first beats come out from behind Rose.
    reveal = [(406, 292, .43, -16), (386, 269, .59, -11), (365, 233, .69, -8),
              (333, 202, .77, -6), (308, 175, .84, -3), (270, 144, .91, 2), (256, 116, 1, 0)]
    frames = [idle]
    for i in range(1, 31):
        dance = i in LION_DANCE
        raised = 3 <= i <= 29
        if dance:
            t = (i - 8) * np.pi / 5
            sway = float(np.sin(t))
            hop = 10 if i in LION_HOPS else 0
            body_matrix = local_pose(256 - 9 * sway, 502 - hop, 3.3 * sway, .91)
            cx, cy, size, angle = 256 + 12 * sway, 109 - hop, 1, -7 * sway
            mouth = float((1 + np.cos(t + .5)) / 2)
        else:
            path = i - 1 if i < 8 else (4, 2, 0)[i - 28]
            cx, cy, size, angle = reveal[path]
            body_matrix = local_pose(256, 502, 0, .91) if raised else local_pose(252, 502, -1.5)
            mouth = .65
        actor = warp(dancer if raised else standing, body_matrix)
        prop = warp(lion_head(mouth, red, gold), local_pose(cx, cy, angle, size, (256, 109)))
        if i in (1, 2, 30):
            pose = over(prop, actor)
        else:
            trail_x = min(cx + 12, 500 - 214 * size)
            pose = over(warp(cape, local_pose(trail_x, cy + 9, angle * .65, size, (256, 109))), actor)
            if raised and 7 <= i < 28:
                pose = over(pose, warp(grip_rail, body_matrix))
            pose = over(pose, prop)
            pose = over(pose, warp(fists, body_matrix))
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
    zoom = Image.new("RGBA", (540 * 3, 375), "#40333e")
    for j, i in enumerate((8, 11, 16)):
        crop = frames[i].crop((38, 2, 218, 127)).resize((540, 375), Image.Resampling.NEAREST)
        zoom.alpha_composite(crop, (540 * j, 0))
    zoom.save(output / "task-15b-zoom-3x.png")


if __name__ == "__main__":
    save(Path(sys.argv[1]) if len(sys.argv) > 1 else CAPTURES)
