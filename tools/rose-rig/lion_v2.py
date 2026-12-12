#!/usr/bin/env python3
"""Stage Rose's gentle lion dance on a textured 2D skeleton."""
import argparse
import json
from functools import lru_cache
from pathlib import Path

import cv2
import numpy as np
from build import PACK, SIZE  # pyright: ignore[reportAttributeAccessIssue]
from check import CAPTURES, halo_pixels, premultiplied, render, warp
from mesh_rig import Mesh, affine, joint_weights, limb, point, segment, smooth, spring
from PIL import Image, ImageDraw
from scipy.interpolate import PchipInterpolator
from walk_arms import clean_cheeks, upper_body
from walk_standing import (
    BENT,
    LEGS,
    MEETING,
    SKIRT,
    STRETCH,
    WIN,
    cut,
    leg_rows,
    load,
    over,
    rgba,
)

FRAME = 256
FPS = 12
COLUMNS = 8
FRAMES = 60
# 1000/12 ms; rounded at each GIF boundary to preserve the total runtime.
DURATIONS = np.diff(np.rint(np.arange(FRAMES + 1) * (1000 / FPS))).astype(int).tolist()
BASELINE = 253
INK = '#693d38'
PLUM = '#984446'
RED = '#de5652'
PEACH = '#f88e72'
CREAM = '#fff2d8'
SHADOW = '#e9ab92'
GOLD = '#f7bd6b'


class Drawing:
    """Local vector coordinates; cache the independent props at 4× AA."""
    def __init__(self, box):
        self.origin = np.array(box[:2])
        self.image = Image.new('RGBA', tuple(4 * (np.array(box[2:]) - self.origin)))
        self.draw = ImageDraw.Draw(self.image)

    def xy(self, points):
        return [tuple(value) for value in np.rint(4 * (np.asarray(points) - self.origin)).astype(int)]

    def ellipse(self, box, fill, outline=None, width=2.5):
        self.draw.ellipse(self.xy([box[:2], box[2:]]), fill, outline, round(4 * width))

    def path(self, start, curves, fill, outline=None, width=2.5):
        points = [start]
        t = np.arange(1, 17)[:, None] / 16
        for a, b, c in curves:
            points.extend((1 - t)**3 * points[-1] + 3 * (1 - t)**2 * t * a + 3 * (1 - t) * t**2 * b + t**3 * c)
        xy = self.xy(points)
        if fill:
            self.draw.polygon(xy, fill)
        if outline:
            self.draw.line(xy, outline, round(4 * width), joint='curve')

    def line(self, points, fill, width):
        xy = self.xy(points)
        self.draw.line(xy, fill, round(4 * width), joint='curve')
        r = 2 * width
        for x, y in (xy[0], xy[-1]):
            self.draw.ellipse((x - r, y - r, x + r, y + r), fill)

    def texture(self):
        size = (self.image.width // 4, self.image.height // 4)
        return premultiplied(np.asarray(self.image.resize(size, Image.Resampling.LANCZOS))), self.origin


def paint(canvas, asset, matrix):
    texture, origin = asset
    height, width = texture.shape[:2]
    corners = np.array([[0, 0], [width, 0], [0, height], [width, height]]) + origin
    bounds = corners @ matrix[:2, :2].T + matrix[:2, 2]
    lo = np.maximum(0, np.floor(bounds.min(axis=0)) - 1).astype(int)
    hi = np.minimum(canvas.shape[:2][::-1], np.ceil(bounds.max(axis=0)) + 1).astype(int)
    if np.any(lo >= hi):
        return
    transform = matrix[:2].copy()
    transform[:, 2] = point(matrix, origin) - lo
    front = cv2.warpAffine(texture, transform, tuple(hi - lo))
    x, y = lo
    u, v = hi
    canvas[y:v, x:u] = over(canvas[y:v, x:u], front)


@lru_cache(maxsize=1)
def brow_shell():
    d = Drawing((81, 79, 432, 275))
    d.path((93, 206), [((91, 181), (113, 163), (127, 143)), ((148, 107), (189, 91), (228, 98)),
                       ((280, 83), (335, 93), (367, 124)), ((392, 148), (397, 170), (413, 185)),
                       ((437, 220), (398, 257), (349, 259)), ((309, 268), (203, 267), (158, 255)),
                       ((119, 249), (92, 236), (93, 206))], PLUM, INK, 4)
    d.path((102, 203), [((106, 183), (121, 164), (138, 140)), ((164, 104), (190, 101), (230, 108)),
                        ((276, 92), (333, 99), (361, 132)), ((382, 147), (388, 178), (406, 191)),
                        ((420, 212), (394, 235), (362, 240)), ((295, 253), (223, 249), (168, 241)),
                        ((125, 240), (97, 221), (102, 203))], RED)
    d.path((126, 173), [((147, 127), (185, 105), (231, 114)), ((272, 101), (313, 102), (346, 130)),
                        ((315, 114), (284, 114), (248, 130)), ((205, 116), (162, 138), (126, 173))], PEACH)
    for x, sign in [(147, -1), (365, 1)]:
        d.ellipse((x - 29, 202, x + 29, 234), GOLD, INK, 2)
        d.ellipse((x - 24, 205, x + 24, 228), '#f5a878')
        d.path((x - 13 * sign, 220), [((x + 2 * sign, 207), (x + 21 * sign, 215), (x + 10 * sign, 221)),
                                     ((x + 6 * sign, 226), (x - sign, 222), (x + 3 * sign, 218))], None, CREAM, 2.5)
        d.ellipse((x - 21 * sign - 2, 215, x - 21 * sign + 2, 219), CREAM)
    return d.texture()


@lru_cache(maxsize=1)
def crest():
    d = Drawing((221, 53, 285, 162))
    # The little apricot horn curls to one side instead of sitting like a crown.
    d.path((230, 109), [((226, 91), (237, 66), (263, 60)), ((273, 58), (272, 65), (266, 72)),
                        ((251, 98), (281, 91), (277, 109)), ((268, 123), (241, 120), (230, 109))], GOLD, INK, 3)
    d.path((237, 101), [((235, 88), (246, 72), (258, 68)), ((243, 82), (243, 91), (245, 100))], CREAM)
    d.ellipse((230, 104, 282, 157), GOLD, INK, 3)
    d.ellipse((236, 110, 276, 151), '#ad6253')
    d.ellipse((238, 111, 274, 148), '#94c7cc', INK, 2)
    d.path((242, 133), [((239, 117), (251, 113), (261, 116)), ((257, 120), (249, 124), (242, 133))], '#eefcf3')
    d.ellipse((264, 134, 269, 139), '#dcf8ec')
    return d.texture()


@lru_cache(maxsize=2)
def ear(sign):
    x = 109 if sign < 0 else 404
    d = Drawing((x - 38, 103, x + 38, 187))
    d.ellipse((x - 32, 110, x + 30, 180), PLUM, INK, 3)
    d.ellipse((x - 28, 113, x + 27, 171), PEACH)
    d.ellipse((x - 20, 121, x + 18, 164), '#ac5556', INK, 2)
    d.ellipse((x - 16, 123, x + 15, 153), '#f4a193')
    for dx, dy, radius in [(-10, 7, 11), (8, 8, 12), (0, -3, 12)]:
        d.ellipse((x + dx - radius, 150 + dy - radius, x + dx + radius, 150 + dy + radius),
                  CREAM if dy < 0 else SHADOW, INK, 1.7)
    return d.texture()


@lru_cache(maxsize=2)
def brow(sign):
    d = Drawing((106, 109, 230, 170))
    d.path((113, 155), [((104, 147), (116, 132), (131, 135)), ((126, 119), (144, 116), (155, 125)),
                        ((158, 110), (179, 110), (183, 126)), ((202, 119), (224, 137), (220, 152)),
                        ((215, 166), (199, 154), (189, 150)), ((168, 140), (149, 147), (139, 153)),
                        ((129, 161), (119, 162), (113, 155))], SHADOW, INK, 2.6)
    d.path((116, 150), [((112, 143), (126, 135), (137, 139)), ((132, 126), (145, 122), (158, 132)),
                        ((162, 117), (175, 114), (182, 130)), ((194, 125), (208, 132), (214, 145)),
                        ((204, 146), (192, 140), (179, 137)), ((156, 134), (138, 141), (129, 149)),
                        ((124, 153), (119, 153), (116, 150))], CREAM)
    texture, origin = d.texture()
    return (texture, origin) if sign < 0 else (np.ascontiguousarray(texture[:, ::-1]), np.array([512 - 230, 109]))


@lru_cache(maxsize=20)
def eye(sign, shut):
    x = 171 if sign < 0 else 341
    d = Drawing((x - 55, 136, x + 55, 229))
    d.ellipse((x - 49, 140, x + 49, 224), SHADOW, INK, 3)
    d.ellipse((x - 44, 143, x + 44, 216), CREAM)
    if shut < .93:
        a = 31 * (1 - shut)
        mid = 183 + 5 * shut
        d.ellipse((x - 34, mid - a, x + 34, mid + a), '#6a383d', INK, 2.5)
        d.ellipse((x - 27, mid - .64 * a, x + 28, mid + .88 * a), '#ad6560')
        d.ellipse((x - 22, mid - .8 * a, x + 17, mid + .65 * a), '#462933')
        d.ellipse((x - 20, mid - .76 * a, x - 6, mid - .24 * a), '#fffaf0')
        d.ellipse((x + 10, mid + .17 * a, x + 17, mid + .39 * a), '#ffd7be')
    else:
        d.path((x - 31, 193), [((x - 19, 175), (x + 15, 174), (x + 30, 192))], None, INK, 4)
    d.line([(x - 37, 167), (x - 43, 160)], INK, 2.8)
    d.line([(x + 37, 167), (x + 43, 160)], INK, 2.8)
    return d.texture()


@lru_cache(maxsize=23)
def jaw(opening):
    d = Drawing((169, 211, 343, 292))
    bottom = 258 + opening * 21
    d.path((180, 225), [((193, 217), (205, 218), (220, 219)), ((245, 222), (269, 221), (286, 219)),
                        ((307, 217), (322, 218), (332, 225)), ((331, bottom - 7), (294, bottom), (256, bottom)),
                        ((217, bottom), (180, bottom - 8), (180, 225))], GOLD, INK, 3)
    d.path((187, 228), [((196, 222), (208, 224), (227, 225)), ((254, 227), (279, 225), (302, 223)),
                        ((316, 222), (322, 224), (325, 228)), ((321, bottom - 11), (291, bottom - 6), (256, bottom - 6)),
                        ((221, bottom - 6), (191, bottom - 12), (187, 228))], '#633340', INK, 1.6)
    if opening > .18:
        d.path((222, bottom - 12), [((228, bottom - 22), (249, bottom - 23), (256, bottom - 18)),
                                   ((275, bottom - 24), (286, bottom - 19), (290, bottom - 12)),
                                   ((272, bottom - 5), (239, bottom - 5), (222, bottom - 12))], '#ec8989')
    for x in (213, 230, 247, 264, 281, 298):
        y = 224 - abs(x - 255) / 26
        d.ellipse((x - 8, y - 1, x + 8, y + 9), CREAM, '#ab685e', 1)
    return d.texture()


@lru_cache(maxsize=1)
def nose():
    d = Drawing((199, 187, 313, 233))
    d.path((204, 216), [((201, 202), (221, 198), (255, 207)), ((280, 198), (306, 202), (307, 213)),
                        ((306, 225), (275, 228), (256, 223)), ((234, 229), (205, 226), (204, 216))], CREAM, INK, 2.5)
    d.ellipse((233, 190, 279, 222), '#e79661', INK, 2.5)
    d.ellipse((237, 191, 274, 215), GOLD)
    d.ellipse((241, 193, 255, 201), CREAM)
    for x in (216, 224, 285, 293):
        d.ellipse((x, 212, x + 3, 215), '#c98e71')
    return d.texture()


@lru_cache(maxsize=7)
def tuft(index):
    x = 172 + 28 * index
    r = abs(index - 3)
    y = 270 - 4 * r
    d = Drawing((x - 24, y - 19, x + 24, y + 37 - r * 2))
    d.path((x - 16, y - 5), [((x - 10, y - 17), (x + 14, y - 13), (x + 17, y - 2)),
                              ((x + 25, y + 12), (x + 12, y + 20), (x + 11, y + 20 - r)),
                              ((x + 10, y + 23 - r * 2), (x - 7, y + 25 - r * 2), (x - 11, y + 22 - r)),
                              ((x - 22, y + 18), (x - 22, y + 5), (x - 16, y - 5))], SHADOW, INK, 2)
    d.path((x - 14, y - 4), [((x - 5, y - 14), (x + 12, y - 10), (x + 14, y - 1)),
                              ((x + 20, y + 11), (x + 6, y + 15), (x + 6, y + 18 - r)),
                              ((x + 5, y + 17 - r * 2), (x - 6, y + 19 - r * 2), (x - 8, y + 17 - r)),
                              ((x - 18, y + 14), (x - 19, y + 3), (x - 14, y - 4))], CREAM)
    return d.texture()


GRIPS = np.array([[124., 264.], [388., 264.]])


@lru_cache(maxsize=25)
def handles(span=0):
    d = Drawing((48, 217, 464, 282))
    for x, sign in zip(GRIPS[:, 0], (-1, 1), strict=True):
        x += sign * span
        d.line([(x - sign * (29 + span), 260), (x - sign * (31 + span), 230)], INK, 13)
        d.line([(x - sign * (29 + span), 260), (x - sign * (31 + span), 230)], '#ce8f61', 7)
        d.line([(x - 29, 265), (x + 29, 265)], INK, 13)
        d.line([(x - 29, 265), (x + 29, 265)], '#c38959', 8)
        d.line([(x - 26, 263), (x + 26, 263)], '#ffcb88', 2)
    return d.texture()


@lru_cache(maxsize=1)
def reveal_rail():
    d = Drawing((348, 251, 428, 278))
    d.line([(356, 265), (416, 265)], INK, 13)
    d.line([(356, 265), (416, 265)], '#c38959', 8)
    d.line([(359, 263), (413, 263)], '#ffcb88', 2)
    return d.texture()


@lru_cache(maxsize=1)
def neck_fill():
    d = Drawing((-23, -9, 23, 35))
    d.ellipse((-19, -6, 20, 30), '#f2c5af')
    d.ellipse((-17, -5, 14, 26), '#fad7c5')
    return d.texture()


@lru_cache(maxsize=1)
def fist():
    d = Drawing((-22, -22, 23, 25))
    d.path((-13, 10), [((-16, 5), (-16, -7), (-12, -12)), ((-9, -17), (5, -17), (12, -12)),
                       ((17, -8), (17, 4), (12, 10)), ((10, 19), (-4, 20), (-13, 10))], '#e5a489', INK, 2)
    d.ellipse((-14, -14, 14, 11), '#ffd6be')
    for x in (-8, -2, 4):
        d.path((x - 1, -12), [((x, -9), (x, -7), (x, -4))], None, '#b47766', 1.4)
    d.path((-3, 8), [((-10, 5), (-7, -2), (-1, -1)), ((4, 0), (10, 2), (11, 7)),
                     ((10, 13), (1, 13), (-3, 8))], '#fbd3b7', '#a06254', 1.6)
    return d.texture()


@lru_cache(maxsize=1)
def cape():
    d = Drawing((281, 213, 469, 354))
    d.path((290, 225), [((351, 222), (387, 288), (456, 252)), ((439, 282), (438, 305), (458, 323)),
                        ((389, 355), (351, 322), (328, 301)), ((304, 281), (288, 252), (290, 225))], PLUM, INK, 3)
    d.path((293, 229), [((349, 231), (393, 286), (448, 262)), ((425, 295), (435, 303), (450, 321)),
                        ((404, 332), (342, 308), (319, 271)), ((306, 254), (293, 244), (293, 229))], RED)
    d.path((337, 304), [((379, 337), (414, 344), (451, 323))], None, GOLD, 3)
    for x, y in [(349, 268), (369, 280), (392, 286), (416, 286), (370, 297), (393, 305), (417, 307)]:
        d.path((x - 8, y), [((x - 4, y + 8), (x + 5, y + 8), (x + 9, y))], None, GOLD, 2)
    return d.texture()


def lion(canvas, matrix, mouth, blink, flop, beard):
    for side, x in [(-1, 120), (1, 392)]:
        paint(canvas, ear(side), matrix @ affine((x, 152), flop * side + .05 * side))
    for i in sorted(range(7), key=lambda j: -abs(j - 3)):
        paint(canvas, tuft(i), matrix @ affine((172 + 28 * i, 268), beard * (1 - .12 * abs(i - 3))))
    paint(canvas, brow_shell(), matrix)
    paint(canvas, crest(), matrix)
    for side in (-1, 1):
        paint(canvas, eye(side, blink), matrix)
        paint(canvas, brow(side), matrix)
    paint(canvas, jaw(mouth), matrix)
    paint(canvas, nose(), matrix)


def idle_frame():
    layers = json.loads((PACK / 'manifest.json').read_text())['motion']['rig']['layers']
    images = {layer['id'] if layer['id'] != 'eyes' else 'eyes-open': load(PACK / layer['asset']) for layer in layers}
    return Image.fromarray(render(layers, images)[0]).resize((FRAME, FRAME), Image.Resampling.LANCZOS)


# Rig coordinates at 2× output resolution. The donor arm is initially hanging.
PELVIS = (255, 345)
CHEST = (258, 289)
NECK = (268, 265)
SHOULDERS = np.array([(219, 281), (296, 281)])
ELBOWS = np.array([(211, 318), (303, 318)])
WRISTS = np.array([(204, 348), (311, 348)])
KNUCKLES = np.array([(197, 364), (318, 364)])
HIPS = np.array([(216, 395), (292, 395)])
HIP_TARGETS = np.array([(225, 395), (280, 395)])
KNEES = np.array([(207, 447), (294, 447)])
ANKLES = np.array([(198, 476), (299, 476)])
FOOT_TARGETS = np.array([(201, 476), (292, 476)])
BACK = np.array([[.86, .012, 33], [0, .86, 4]])
DRESS = np.array([[.91, .016, 13], [0, .93, 20]])


def bend_weights(axis, joint, end):
    weights = joint_weights(axis, [joint, end], 14)
    cap = .92 * smooth(1 - np.abs(axis - joint) / 17)
    return np.column_stack((weights * (1 - cap[:, None]), cap))


def arm_weights(xy):
    return bend_weights(xy[:, 1], 318, 349)


def foot_weights(xy):
    return bend_weights(xy[:, 1], 447, 475)


def bend_cap(bind, root, joint, tip, bind_axis):
    """Keep the joint's cross section when the adjacent bones fold toward each other."""
    incoming, outgoing = joint - root, tip - joint
    angle = np.arctan2(incoming[1], incoming[0])
    turn = np.arctan2(incoming[0] * outgoing[1] - incoming[1] * outgoing[0], incoming @ outgoing)
    align = np.arctan2(bind_axis[1], bind_axis[0])
    return affine(bind, angle + .5 * turn - align, joint - bind)


def solid(vertices):
    return np.ones((len(vertices), 1))


def root_and_chains(vertices, centers, cutoff, halfband, spread):
    """Blend a pinned root into neighboring trailing chains, not cut strips."""
    x, y = vertices.T
    chains = np.maximum(0., 1 - np.abs(x[:, None] - centers) / spread)
    total = chains.sum(axis=1, keepdims=True)
    chains /= np.maximum(total, 1e-9)
    amount = smooth((y - cutoff) / halfband)[:, None] * (total > 0)
    return np.column_stack((1 - amount, chains * amount))


class Dancer:
    def __init__(self):
        stretch = load(STRETCH)
        head, face_edge = clean_cheeks(load(PACK / 'assets/rig/head.webp'))
        head = over(head, premultiplied(load(PACK / 'assets/rig/eyes-open.webp')))
        # Clear the hidden old hand underpaint between the hair locks.
        yy, xx = np.indices(SIZE)
        throat = (yy > 309) & (xx >= 220 + .16 * (yy - 309)) & (xx <= 315 - .08 * (yy - 309))
        head[throat] = 0
        self.hair = Mesh(warp(head, BACK), lambda xy: root_and_chains(xy, [111, 178, 345, 408], 242, 92, 73))
        self.face_edge = Mesh(warp(face_edge, BACK), solid)
        torso, arms = upper_body(stretch)
        self.torso = Mesh(warp(torso, BACK), lambda xy: joint_weights(xy[:, 1], [307], 22)[:, ::-1])
        skirt = cut(stretch, SKIRT)
        skirt *= np.clip((stretch[..., 0].astype(np.float32) - 113) / 50, 0, 1)[..., None]
        self.skirt = Mesh(warp(skirt, DRESS), lambda xy: root_and_chains(xy, [157, 219, 281, 343], 325, 57, 68))
        self.sleeves = []
        self.arms = []
        self.grasping = []
        self.legs = []
        self.lifted = []
        meeting, win = load(MEETING), load(WIN)
        turn = cv2.getRotationMatrix2D((229, 385), 72, 1)
        turn[:, 2] += [-3, 26]
        passing = warp(cut(win, BENT), turn)
        passing[385:413] = passing[413]
        passing[:385] = 0
        for side in range(2):
            src = warp(arms[side], BACK)
            sleeve = src.copy()
            sleeve[293:] *= np.clip((299 - yy[293:]) / 6, 0, 1)[..., None]
            self.sleeves.append(Mesh(sleeve, solid, pitch=7))
            # Extend the skin under the puff. The donor's lace ink must not cross the bend.
            src[271:305] = src[305]
            src[:271] = 0
            self.arms.append(Mesh(src, arm_weights, pitch=7))
            grab = src.copy()
            grab[352:] *= np.clip((360 - yy[352:]) / 8, 0, 1)[..., None]
            self.grasping.append(Mesh(grab, arm_weights, pitch=7))
            foot = cut(meeting, LEGS[side])
            foot[385:430] = foot[430]
            foot[:385] = 0
            foot = warp(foot, np.array([[1., 0., (3, 14)[side]], [0, 1.06, -29.5]]))
            self.legs.append(Mesh(foot, foot_weights, pitch=8))
            # Register the lifted sandal donor to the standing sole in UV space. Select it
            # only while that foot is in the air; the resting feet stay the meeting donor.
            alt = passing if side == 0 else np.ascontiguousarray(passing[:, ::-1])
            left, right = leg_rows(foot)
            alt_left, alt_right = leg_rows(alt)
            alt_y = np.interp(yy[:, 0], [402, 447, 474, 504], [402, 444, 471, 495]).astype(np.float32)
            alt_lo = np.interp(alt_y, yy[:, 0], alt_left)[:, None]
            alt_hi = np.interp(alt_y, yy[:, 0], alt_right)[:, None]
            alt_x = alt_lo + (xx - left[:, None]) * (alt_hi - alt_lo) / np.maximum(1, right - left)[:, None]
            alt = cv2.remap(alt, alt_x.astype(np.float32), np.broadcast_to(alt_y[:, None], SIZE).copy(), cv2.INTER_LINEAR)
            weight = .45 * smooth((yy - 454) / 24)[..., None] * alt[..., 3:]
            self.lifted.append((alt - foot) * weight)


# Seconds, crouch, pelvis travel, lean, prop grip midpoint x/y, foreshortening, roll.
# The grip midpoint (not the lion's face) is the prop's pivot.
KEYS = np.array([
    (0,    1.,    0,  .02, 320, 388, .46, .37),
    (.20,  1.,    1,  .04, 321, 386, .46, .40),
    (.43,  .90,   9, -.08, 267, 350, .50, .21),
    (.62,  .64,   6, -.08, 323, 343, .50, .18),
    (.83,  .27,   5, -.07, 384, 326, .51, .14),
    (.99,  .13,   7, -.07, 370, 289, .59, .12),
    (1.19, .16,   1,  .02, 302, 260, .73, .14),
    (1.38, .28,  -4,  .09, 261, 252, .77, .13),
    (1.67, .02,  -5,  .04, 251, 170, .74, -.05),
    (1.83, .06,   0,  .00, 256, 171, .74, .00),
    (3.83, .06,   0,  .00, 256, 171, .74, .00),
    (4.00, .08,  -6,  .07, 249, 175, .75, -.13),
    (4.12, .12,   8, -.06, 267, 192, .76, .13),
    (4.30, .26,   9, -.03, 312, 265, .72, .19),
    (4.48, .41,   8, -.09, 385, 324, .51, .14),
    (4.55, .50,   7, -.08, 359, 334, .51, .16),
    (4.62, .64,   5, -.06, 258, 350, .50, .18),
    (4.77, .90,   3, -.03, 265, 367, .49, .23),
    (4.91, 1.,    0,  .02, 320, 388, .46, .37),
])


# Shape-preserving cubic keys keep nonzero velocity through the reach and lower.
KEY_PATH = PchipInterpolator(KEYS[:, 0], KEYS[:, 1:], extrapolate=False)
ORIGIN = GRIPS.mean(axis=0)


def smoothstep(time, a, b):
    return float(smooth((time - a) / (b - a)))


def hop_height(time):
    return max(0., *(1 - ((time - peak) / .11)**2 for peak in (2.42, 3.42)))


def stage(time):
    t = min(time, KEYS[-1, 0])
    crouch, x, lean, px, py, size, tilt = KEY_PATH(t)
    phase = np.pi * 2 * (t - 1.83)
    envelope = smoothstep(t, 1.83, 2.05) * (1 - smoothstep(t, 3.62, 3.83))
    sway = np.sin(phase) * envelope
    hop = hop_height(t)
    opening = 1 - smoothstep(t, .16, .46)
    closing = smoothstep(t, 4.55, 4.70)
    resting_hands = opening + closing
    roll = lean - .19 * sway
    x += 28 * sway
    chest_roll = .05 * sway - lean * .4
    pelvis = affine(PELVIS, roll, (x, crouch * 39 - 10 * hop + 7 * abs(sway)))
    chest = pelvis @ affine(CHEST, chest_roll, (-5 * sway, -5 * abs(sway) + 13 * crouch))
    head = chest @ affine(NECK, -.045 * envelope * np.sin(2 * phase) + .12 * sway - .7 * lean, (7 * crouch, -8 * crouch + 7 * smoothstep(t, 1.46, 1.78) * (1 - smoothstep(t, 4.08, 4.35))))
    head[:2, :2] *= 1 + .13 * crouch
    head[:2, 2] -= head[:2, :2] @ (np.asarray(NECK) * (.13 * crouch / (1 + .13 * crouch)))
    head[1, 2] -= 12 * crouch
    px += 23 * sway + envelope * 7 * np.sin(2 * phase)
    py += 5 * np.cos(2 * phase) * envelope - 10 * hop - 2 * abs(sway)
    theta = tilt - .20 * sway + .085 * np.sin(2 * phase) * envelope
    prop = affine(ORIGIN, theta, (px - ORIGIN[0], py - ORIGIN[1]))
    prop[:2, 2] += prop[:2, :2] @ ORIGIN * (1 - size)
    prop[:2, :2] *= size
    get_left = smoothstep(t, 1.04, 1.38) * (1 - smoothstep(t, 4.22, 4.40))
    get_right = smoothstep(t, .32, .58) * (1 - smoothstep(t, 4.58, 4.69))
    # The shell starts buried behind the hair and changes depth as it rounds the outer curl.
    visible = .38 <= t < 4.67
    forward = .86 <= t < 4.49
    span = round(32 * smoothstep(t, 1.37, 1.63) * (1 - smoothstep(t, 4.02, 4.30)))
    blink = round((1 - min(1., abs(t - 2.92) / .145)) * 4) / 4
    mouth = round((.31 + .27 * np.sin(phase + .5) * envelope + .32 * hop + .35 * get_left) * 14) / 14
    return (pelvis, chest, head, prop, get_left, get_right, visible, forward, resting_hands, span,
            hop, sway, float(x), float(theta), float(mouth), float(blink), float(crouch))


PUFF_SCALE = {2: .37, 3: 1., 4: .50, 56: .46, 57: 1., 58: .30}
TRANSITION_HOP = {4: 3, 56: 2}


@lru_cache(maxsize=6)
def poof(index):
    canvas = np.zeros((FRAME, FRAME, 4), dtype=np.float32)
    scale = PUFF_SCALE.get(index)
    if scale is None:
        return canvas
    d = Drawing((57, 167, 200, 254))
    # Five overlapping cel shapes, with flatter undersides so the feet stay grounded.
    for x, y, rx, ry in ((89, 221, 23, 19), (164, 221, 24, 20),
                         (109, 210, 26, 23), (147, 207, 26, 24)):
        d.ellipse((x - rx, y - ry, x + rx, y + ry), '#f1cabb', INK, 1.35)
        d.ellipse((x - rx + 2, y - ry + 1.5, x + rx - 2, y + ry - 5), '#fff5de')
    d.path((82, 224), [((82, 214), (91, 207), (104, 209)),
                       ((110, 197), (135, 196), (143, 207)),
                       ((161, 203), (176, 214), (175, 229)),
                       ((174, 249), (154, 252), (130, 253)),
                       ((108, 253), (79, 246), (82, 224))], '#f1cabb', INK, 1.35)
    d.path((84, 223), [((87, 214), (95, 209), (105, 211)),
                       ((112, 199), (134, 199), (142, 209)),
                       ((158, 205), (172, 215), (172, 228)),
                       ((170, 242), (153, 247), (128, 248)),
                       ((107, 248), (83, 240), (84, 223))], '#fff5de')
    for x, y, size, color in ((74, 192, 7, GOLD), (96, 181, 5, '#f6a4ab'),
                              (160, 180, 6, GOLD), (185, 194, 8, '#f6a4ab')):
        d.path((x - size, y), [((x - 2, y - 1), (x - 1, y - 2), (x, y - size)),
                              ((x + 1, y - 2), (x + 2, y - 1), (x + size, y)),
                              ((x + 2, y + 1), (x + 1, y + 2), (x, y + size)),
                              ((x - 1, y + 2), (x - 2, y + 1), (x - size, y))], color, INK, 1)
    pivot = np.array([128., 238.])
    dimensions = (round(d.image.width * scale / 4), round(d.image.height * scale / 4))
    ink = d.image.resize(dimensions, Image.Resampling.LANCZOS)
    origin = np.rint(pivot + (d.origin - pivot) * scale - [0, TRANSITION_HOP.get(index, 0)]).astype(int)
    paint(canvas, (premultiplied(np.asarray(ink)), origin), np.eye(3))
    return canvas


def finish_frame(frame, index):
    if index in PUFF_SCALE:
        frame = rgba(over(premultiplied(np.asarray(frame)), poof(index)))
    return clean_fringe(frame)


def bridge_vertices(vertices, rise, body=False):
    """Drive the approved seated layers toward the standing rig's first crouch."""
    x, y = vertices.T
    xx = x.astype(float)
    yy = y + rise * 3.2 * np.sin(np.pi * np.clip(y / 176, 0, 1))
    if body:
        legs = smooth((y - 178) / 45)
        center = np.exp(-((x - 128) / 43)**4)
        xx += rise * legs * center * 12 * np.tanh((x - 128) / 11)
        # Pin the sandal sole and leave the toes rigid while the knee shortens.
        yy += rise * 12 * center * smooth((y - 167) / 30) * (1 - smooth((y - 201) / 29))
        for side, hx, hy in ((-1, 110, 146), (1, 156, 150)):
            hand = np.exp(-((x - hx) / 14)**4 - ((y - hy) / 22)**4)
            yy += rise * 16 * hand
            xx += rise * 5 * side * hand
    return np.column_stack((xx, yy))


def seated_meshes():
    head, _ = clean_cheeks(load(PACK / 'assets/rig/head.webp'))
    head = over(head, premultiplied(load(PACK / 'assets/rig/eyes-open.webp')))
    body = load(PACK / 'assets/rig/body.webp')
    return tuple(Mesh(premultiplied(np.asarray(image.resize((FRAME, FRAME), Image.Resampling.LANCZOS))), solid, pitch=4)
                 for image in (rgba(head), Image.fromarray(body)))


def clean_fringe(frame):
    # Repair pale donor fringe RGB without changing coverage.
    pixels = np.array(frame)
    rgb = pixels[..., :3]
    foreground = pixels[..., 3] >= 200
    for y, x in zip(*np.nonzero(halo_pixels(pixels)), strict=True):
        patch = rgb[y - 1:y + 2, x - 1:x + 2][foreground[y - 1:y + 2, x - 1:x + 2]]
        rgb[y, x] = patch[np.argmin(patch.min(axis=1))]
    return Image.fromarray(pixels)


def arm_face_overlap(arm, face):
    return int(np.count_nonzero((arm >= .50) & (face != 0)))


def pose_frames():
    dancer = Dancer()
    idle = idle_frame()
    seated_head, seated_body = seated_meshes()
    values = np.zeros(6)
    speeds = np.zeros(6)
    poses = []
    for tick in range(FRAMES * 2 - 1):
        pose = stage(tick / (2 * FPS))
        pelvis, chest, head, prop, left, right, visible, forward, resting_hands, span, hop, sway, x, theta, mouth, blink, crouch = pose
        goals = np.array([-x * .013, -x * .022, -x * .013 - .12 * sway,
                          -theta * 1.6 + .22 * hop, -theta * 1.8, -theta * 1.45])
        for i, frequency in enumerate((17, 12, 12, 19, 13, 11)):
            values[i], speeds[i] = spring(values[i], speeds[i], goals[i], frequency, .64, 1 / (2 * FPS))
        if tick % 2:
            continue
        index = tick // 2
        if index in (0, FRAMES - 1):
            poses.append((idle, {}, None))
            continue
        if index in (1, 2, FRAMES - 3, FRAMES - 2):
            rise = {1: .38, 2: 1., FRAMES - 3: 1., FRAMES - 2: .45}[index]
            canvas = np.zeros((FRAME, FRAME, 4), dtype=np.float32)
            seated_head.draw_vertices(canvas, bridge_vertices(seated_head.vertices, rise))
            seated_body.draw_vertices(canvas, bridge_vertices(seated_body.vertices, rise, body=True))
            cores = {'bodice': (130, 176), 'skirt': (86, 215), 'knee 0': (115, 211),
                     'knee 1': (144, 210), 'grip 0': (110, 147), 'grip 1': (155, 151)}
            xy = bridge_vertices(np.array(list(cores.values())), rise, body=True)
            joints = dict(zip(cores, xy, strict=True))
            joints['cheek'] = bridge_vertices(np.array([[133, 126]]), rise)[0]
            poses.append((finish_frame(rgba(canvas), index), joints, None))
            continue
        transition_hop = TRANSITION_HOP.get(index, 0)
        if transition_hop:
            # Stretch the torso away from the briefly raised sandals.
            chest[1, 2] -= transition_hop
            head[1, 2] -= 1.5 * transition_hop
        joints = {}
        canvas = np.zeros((*SIZE, 4), dtype=np.float32)
        if visible:
            paint(canvas, cape(), prop @ affine((313, 241), values[5]))
        if visible and not forward:
            paint(canvas, handles(span), prop)
            lion(canvas, prop, mouth, blink, values[3], values[4])
        curls = [head @ affine((hx, hy), values[i % 2] * (1. if i < 2 else .84))
                 for i, (hx, hy) in enumerate(((136, 248), (176, 254), (345, 252), (381, 242)))]
        dancer.hair.draw(canvas, [head, *curls])
        for side, sign in enumerate((-1, 1)):
            hip = point(pelvis, HIP_TARGETS[side])
            ankle = FOOT_TARGETS[side] + [sign * (-11 - 10 * resting_hands),
                                          -10 * hop - max(0., sway * -sign) * 6]
            # A compliant supporting knee; the opposite foot takes the small travelling step.
            knee = limb(hip, ankle, 46, 36, -(0.73 - .12 * smooth((crouch - .18) / .56)) * sign)
            foot = affine(ANKLES[side], .13 * hop * sign, ankle - ANKLES[side])
            leg = dancer.legs[side]
            texture = leg.texture + dancer.lifted[side] * smooth(max(hop, sway * -sign))
            leg.draw(canvas, [segment(HIPS[side], KNEES[side], hip, knee),
                              segment(KNEES[side], ANKLES[side], knee, ankle), foot,
                              bend_cap(KNEES[side], hip, knee, ankle, ANKLES[side] - HIPS[side])], texture)
            joints[f'hip {side}'] = hip
            joints[f'knee {side}'] = knee
        skirt = [pelvis @ affine((x0, 337), values[2] * a + .04 * hop * (i - 1.5),
                                   ((x0 - 250) * .20 * crouch, (8 if i in (0, 3) else -4) * crouch))
                 for i, (x0, a) in enumerate(zip((157, 219, 281, 343), (.33, .29, .25, .38), strict=True))]
        dancer.skirt.draw(canvas, [pelvis, *skirt])
        chin = point(head, (267, 253))
        collar = point(chest, (260, 283))
        paint(canvas, neck_fill(), np.vstack((segment((0, 0), (0, 24), chin, collar), [0, 0, 1])))
        dancer.torso.draw(canvas, [pelvis, chest])
        dancer.face_edge.draw(canvas, [head])
        joints['cheek'] = point(head, (260, 229))
        joints['bodice'] = point(chest, (263, 295))
        joints['skirt'] = point(pelvis, (252, 365))
        arms = []
        for side, (sign, amount) in enumerate(zip((-1, 1), (left, right), strict=True)):
            shoulder = point(chest, SHOULDERS[side])
            if side == 1:
                shoulder += np.array([4., 7.]) * smooth((span - 20) / 12)
            natural = point(chest, KNUCKLES[side] + [sign * (7 + 10 * sway), 0])
            cheek = point(head, (225 if side == 0 else 294, 254))
            natural = natural * (1 - resting_hands) + cheek * resting_hands
            grip = point(prop, GRIPS[side] + [span * sign, 0])
            target = natural * (1 - amount) + grip * amount
            # Move the wrist toward the elbow while keeping the grasp fixed on the rail.
            overhead = smooth((shoulder[1] - target[1] + 10) / 64)
            elbow = limb(shoulder, target, 40, 48, -sign * (1 - overhead))
            elbow += [sign * (25 + (21 if side else 5) * smooth((span - 20) / 12)) * overhead, 10 * overhead]
            if resting_hands:
                tucked = shoulder + [sign * 18, 25]
                elbow = elbow * (1 - resting_hands) + tucked * resting_hands
            toward = elbow - target
            wrist = target + toward * (14 / np.linalg.norm(toward))
            upper = segment(SHOULDERS[side], ELBOWS[side], shoulder, elbow)
            fore = segment(ELBOWS[side], WRISTS[side], elbow, wrist)
            hand = segment(WRISTS[side], KNUCKLES[side], wrist, target)
            sleeve_pose = affine(SHOULDERS[side], np.arctan2(-upper[0, 1], upper[1, 1]) * .65,
                                 shoulder - SHOULDERS[side])
            arm = dancer.grasping[side] if amount > .87 else dancer.arms[side]
            cap = bend_cap(ELBOWS[side], shoulder, elbow, wrist, WRISTS[side] - SHOULDERS[side])
            arms.append((arm, dancer.sleeves[side], [upper, fore, hand, cap], sleeve_pose, amount, grip))
            joints[f'shoulder {side}'] = shoulder
            joints[f'elbow {side}'] = elbow
        dance = 22 <= index <= 46
        arm_layer = np.zeros_like(canvas) if dance else canvas
        for arm, sleeve, matrices, sleeve_pose, _, _ in arms:
            arm.draw(arm_layer, matrices)
            sleeve.draw(arm_layer, [sleeve_pose])
        face_mask = None
        if dance:
            # Interior cheek/eye contour in head bind coordinates, inset from curls and jaw.
            cheek_core = np.array([(201, 190), (223, 159), (293, 155), (325, 181), (327, 215),
                                   (309, 246), (277, 256), (233, 249), (208, 225)])
            polygon = np.rint(cheek_core @ head[:2, :2].T + head[:2, 2]).astype(np.int32)
            face_mask = np.zeros(SIZE, dtype=np.uint8)
            cv2.fillConvexPoly(face_mask, polygon, 1)
            canvas = over(canvas, arm_layer)
        if visible:
            if forward:
                paint(canvas, handles(span), prop)
                lion(canvas, prop, mouth, blink, values[3], values[4])
            if right > .87 and not forward:
                paint(canvas, reveal_rail(), prop)
            for _, _, _, _, amount, grip in arms:
                if amount > .87:
                    grasp = affine((0, 0), theta, grip)
                    paint(canvas, fist(), grasp)
                    if dance:
                        paint(arm_layer, fist(), grasp)
            # A head can be off to the side or overhead; follow the actual rig for inspection.
            if forward:
                joints['lion forehead'] = point(prop, (256, 131))
                joints['lion face'] = point(prop, (256, 207))
                joints['lion eye L'] = point(prop, (172, 177))
                joints['lion eye R'] = point(prop, (341, 177))
            elif right > .93 and .60 <= tick / (2 * FPS) <= 4.66:
                joints['lion cheek R'] = point(prop, (365, 213))
            if right > .93:
                joints['grip 1'] = point(prop, GRIPS[1] + [span, 0])
            if left > .93:
                joints['grip 0'] = point(prop, GRIPS[0] - [span, 0])
        frame = rgba(canvas).resize((FRAME, FRAME), Image.Resampling.LANCZOS)
        box = frame.getchannel('A').getbbox()
        assert box is not None
        dy = BASELINE - box[3] + 1 - round(hop * 5) - transition_hop
        planted = Image.new('RGBA', frame.size)
        planted.paste(frame, (0, dy))
        poses.append((finish_frame(planted, index), {name: xy * .5 + [0, dy] for name, xy in joints.items()},
                      arm_face_overlap(arm_layer[..., 3], face_mask) if face_mask is not None else None))
    return poses


def previews(output, frames, joints, previous, sheet):
    light, dark = '#f4e7e4', '#39323b'
    plate = Image.new('RGBA', sheet.size, light)
    plate.alpha_composite(sheet)
    plate.save(output / 'task-16-frames.png')
    ticks = np.rint(np.arange(FRAMES + 1) * (100 / FPS)).astype(int) * 10
    for name, background in [('light', light), ('dark', dark)]:
        images = [Image.alpha_composite(Image.new('RGBA', frame.size, background), frame).convert('RGB') for frame in frames]
        images[0].save(output / f'task-16-dance-{name}.gif', save_all=True, append_images=images[1:],
                       duration=np.diff(ticks).tolist(), loop=0, disposal=2)
    sample = (8, 11, 16, 26, 32, 50)
    atlas = Image.new('RGBA', (192 * len(sample), 142 * 4), dark)
    for col, index in enumerate(sample):
        for row, name in enumerate(('shoulder 1', 'elbow 1', 'hip 0', 'knee 1')):
            x, y = np.rint(joints[index][name]).astype(int)
            crop = frames[index].crop((x - 32, y - 21, x + 32, y + 21)).resize((192, 126), Image.Resampling.NEAREST)
            atlas.alpha_composite(crop, (192 * col, 142 * row))
            ImageDraw.Draw(atlas).text((192 * col + 4, 142 * row + 126), f'{name}, frame {index}', fill=light)
    atlas.save(output / 'task-16-joints-3x.png')
    bridge = Image.new('RGBA', (5 * 510, 2 * 351), dark)
    for row, indices in enumerate((range(5), range(56, 60))):
        for col, index in enumerate(indices):
            crop = frames[index].crop((46, 140, 216, 254)).resize((510, 342), Image.Resampling.NEAREST)
            bridge.alpha_composite(crop, (col * 510, row * 351))
            ImageDraw.Draw(bridge).text((col * 510 + 4, row * 351 + 338), str(index), fill=light)
    bridge.save(output / 'task-16-sitstand-3x.png')
    faces = Image.new('RGBA', (3 * 390, 270), light)
    for i, (mouth, blink, name) in enumerate(((0., 0., 'Closed smile'), (1., 0., 'Open mouth'), (.4, 1., 'Blink'))):
        layer = np.zeros((*SIZE, 4), dtype=np.float32)
        paint(layer, handles(), np.eye(3))
        lion(layer, np.eye(3), mouth, blink, 0., 0.)
        faces.alpha_composite(rgba(layer).crop((61, 47, 451, 305)), (390 * i, 0))
        ImageDraw.Draw(faces).text((390 * i + 8, 255), name, fill=INK)
    faces.save(output / 'task-16-lion-head.png')
    if previous is None:
        return
    with Image.open(previous) as original:
        old = original.convert('RGBA')
    compare = Image.new('RGBA', (4 * FRAME, 2 * FRAME + 30), light)
    for col, (before, after) in enumerate(zip((3, 7, 11, 27), (10, 21, 29, 52), strict=True)):
        x, y = (before % 6) * FRAME, (before // 6) * FRAME
        compare.alpha_composite(old.crop((x, y, x + FRAME, y + FRAME)), (col * FRAME, 15))
        compare.alpha_composite(frames[after], (col * FRAME, FRAME + 30))
    draw = ImageDraw.Draw(compare)
    draw.text((8, 1), 'Previous cut-out', fill=INK)
    draw.text((8, FRAME + 16), 'Skinned mesh', fill=INK)
    compare.save(output / 'task-16-vs-old.png')


def main(output, old, destination):
    poses = pose_frames()
    frames, joints, _ = zip(*poses, strict=True)
    sheet = Image.new('RGBA', (COLUMNS * FRAME, COLUMNS * FRAME))
    for i, frame in enumerate(frames):
        sheet.paste(frame, (i % COLUMNS * FRAME, i // COLUMNS * FRAME))
    output.mkdir(parents=True, exist_ok=True)
    previews(output, frames, joints, old, sheet)
    sheet.save(destination, lossless=True, method=6)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=CAPTURES)
    parser.add_argument('--previous', type=Path, help='Task 15c sheet for the optional comparison preview')
    parser.add_argument('--sheet', type=Path, default=PACK / 'assets/clips/lion-dance.webp')
    args = parser.parse_args()
    main(args.output, args.previous, args.sheet)
