"""Offline Rose limbs. Width is in 512 px art coordinates, independent of pose."""
from functools import lru_cache

import cv2
import numpy as np
from build import SIZE  # pyright: ignore[reportAttributeAccessIssue]
from check import check_thickness
from drawing import Drawing
from scipy.interpolate import CubicHermiteSpline


def stroke(path, radii):
    # Limit tangents near folds so a short bone can't inherit its neighbour's length.
    axis = np.arange(len(path))
    tangents = np.gradient(path, axis=0)
    tangents[1:-1] *= .65
    t = np.linspace(0, axis[-1], 1 + 32 * axis[-1])
    curve = CubicHermiteSpline(axis, path, tangents)(t)
    widths = np.interp(t, axis, radii)
    lo = np.floor((curve - widths[:, None]).min(axis=0) - 6).astype(int)
    hi = np.ceil((curve + widths[:, None]).max(axis=0) + 6).astype(int)
    w, h = hi - lo
    mask = np.zeros((4*h, 4*w), dtype=np.uint8)
    for xy, r in zip(curve, widths, strict=True):
        cv2.circle(mask, tuple(np.rint(4*(xy-lo)+1.5).astype(int)), round(4*r), 255, -1)
    # Round the inside crease, then ink the outside of the union only.
    mask = cv2.morphologyEx(mask, cv2.MORPH_CLOSE, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (31, 31)))
    depth = cv2.distanceTransform(mask, cv2.DIST_L2, 5)
    pixels = np.zeros((*mask.shape, 4), dtype=np.uint8)
    pixels[depth > 0] = (111, 59, 50, 255)
    pixels[depth > 6] = (244, 189, 166, 255)
    pixels[(depth > 7) & (np.roll(depth, (-9, -7), axis=(0, 1)) > 8)] = (255, 222, 204, 255)
    pixels[depth > 31] = (255, 226, 211, 255)
    layer = np.zeros((*SIZE, 4), dtype=np.float32)
    x, y = lo
    layer[y:y+h, x:x+w] = cv2.resize(pixels, (w, h), interpolation=cv2.INTER_AREA) / 255
    return layer


def arm(shoulder, elbow, wrist, fist):
    path = np.array([shoulder, elbow, wrist, fist])
    layer = stroke(path, [11, 10.5, 10, 9])
    silhouette = (layer[..., 3] > .5).astype(np.uint8)
    core = cv2.erode(silhouette, np.ones((3, 3), np.uint8)) > 0
    assert core.any() and np.all(layer[..., 3][core] >= .95), 'translucent arm interior'
    check_thickness(layer[..., 3], path[:3], [20, 20, 20])
    return layer


def leg(hip, knee, ankle):
    path = np.array([hip, knee, ankle])
    layer = stroke(path, [20, 18.5, 15.5])
    check_thickness(layer[..., 3], path, [40, 36, 30])
    return layer


@lru_cache(maxsize=1)
def sandal():
    d = Drawing((-28, -16, 28, 32))
    ink, gold = '#814534', '#efb46a'
    d.path((-20, 6), [((-21, -14), (19, -15), (20, 6)), ((25, 17), (25, 26), (12, 26)),
                     ((-20, 29), (-28, 25), (-20, 6))], '#f9c8b3', ink, 1.7)
    d.ellipse((-21, 10, 22, 27), '#fff4e9', ink, 1.6)
    for i, radius in enumerate((3, 3.5, 4, 4.5, 5)):
        x = -16+i*7.5
        d.ellipse((x-radius, 12-radius, x+radius, 22), '#ffdcca', '#c88574', 1.1)
    for y in (-4, 10):
        d.path((-19, y+8), [((-16, y-7), (15, y-8), (19, y+7)), ((19, y+9), (19, y+12), (18, y+13)),
                            ((6, y+1), (-9, y+1), (-19, y+14)), ((-21, y+14), (-21, y+10), (-19, y+8))], '#fff9ed', ink, 1.3)
    d.disk(-16, 1, 4.4, gold, ink, 1)
    d.disk(-16, 0, 2, '#fff9ed')
    return d.texture()


@lru_cache(maxsize=1)
def hand():
    # The knuckles wrap over the silk loop. Shadow sits below, not across the palm.
    d = Drawing((-19, -20, 20, 20))
    d.path((-13, 6), [((-16, -3), (-14, -11), (-10, -12)), ((-5, -17), (6, -16), (11, -11)),
                      ((18, -7), (15, 8), (10, 11)), ((5, 15), (-9, 15), (-13, 6))], '#f0b399', '#8a4838', 1.6)
    d.ellipse((-13, -13, 13, 9), '#ffdaca')
    for x, y in [(-9, -10), (-3, -12), (3, -12), (9, -9)]:
        d.ellipse((x-4, y-1, x+4, y+8), '#ffe9dc')
        d.line([(x+3, y), (x+3, y+4)], '#da9881', 1)
    d.path((-9, 2), [((-9, -3), (1, 0), (8, 1)), ((10, 7), (-5, 7), (-9, 2))], '#ffe4cf', '#d48e73', 1)
    return d.texture()


@lru_cache(maxsize=1)
def relaxed_hand():
    d = Drawing((-18, -16, 19, 24))
    d.path((-9, -10), [((-12, -6), (-15, 3), (-10, 11)), ((-7, 18), (-3, 17), (-2, 16)),
                       ((3, 20), (6, 16), (6, 15)), ((12, 15), (13, 9), (11, 6)),
                       ((19, 5), (12, -5), (8, -11))], '#f5bba6', '#85483d', 1.5)
    d.ellipse((-10, -12, 10, 13), '#ffe2d2')
    for x in (-5, 1, 7):
        d.path((x, 9), [((x+1, 12), (x+1, 14), (x+2, 15))], None, '#d2957d', 1)
    d.path((7, -3), [((11, 0), (7, 5), (12, 5))], '#ffdbc8', '#d2957d', 1.2)
    return d.texture()


@lru_cache(maxsize=1)
def sleeve():
    # Trace just the two overlapping rows of painted lace, not the arm behind it.
    from build import SOURCE, mask  # pyright: ignore[reportAttributeAccessIssue]
    from standing import cut, load

    boss = load(SOURCE.with_name('dsh-whale-state-work-boss.webp'))
    outline = [(194, 272), (193, 266), (196, 263), (200, 256), (212, 256), (217, 250),
               (225, 250), (235, 255), (240, 254), (246, 263), (252, 267), (255, 279),
               (256, 298), (250, 298), (244, 305), (235, 303), (228, 300), (231, 290),
               (228, 288), (223, 283), (228, 280), (220, 277), (219, 269), (211, 268), (209, 265)]
    lace = cut(boss, outline)
    back = mask([(214, 289), (225, 282), (231, 292), (229, 298), (221, 297), (218, 293)])
    lace[back] = boss[back]/255.
    return lace[244:310, 188:261].copy(), np.array([-34, -31])


@lru_cache(maxsize=1)
def yoke():
    d = Drawing((198, 248, 319, 314))
    d.path((204, 275), [((228, 262), (283, 265), (307, 274)), ((318, 277), (313, 292), (300, 295)),
                         ((272, 310), (236, 305), (209, 295)), ((201, 290), (200, 280), (204, 275))],
           '#ffede6', '#ab675a', 2)
    return d.texture()
