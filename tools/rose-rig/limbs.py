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
    layer = stroke(path, [11, 10.5, 10, 17])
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
    d = Drawing((-22, -23, 22, 24))
    d.path((-16, 4), [((-21, -14), (-9, -16), (1, -16)), ((20, -17), (21, 7), (11, 13)),
                      ((1, 21), (-14, 17), (-16, 4))], '#f9bfaa', '#753c33', 1.8)
    d.ellipse((-15, -14, 15, 12), '#ffe1cf')
    for x in (-8, -1, 6):
        d.path((x-1, -14), [((x+1, -10), (x+1, -8), (x+1, -5))], None, '#bd7b68', 1.3)
    d.path((10, 8), [((3, 16), (-11, 9), (-7, 3)), ((-4, -2), (3, 5), (9, 3))], '#ffdfca', '#ad6757', 1.4)
    return d.texture()


@lru_cache(maxsize=1)
def sleeve():
    # Two fans of soft, overlapping organza folds like the work-boss sleeve.
    d = Drawing((-31, -26, 31, 30))
    for j in (-1, 1):
        for i in range(-2, 3):
            angle = i*.49+.12*j
            root = np.array([0., -6.*j])
            v = np.array([np.sin(angle), np.cos(angle)*j])
            u = np.array([-v[1], v[0]])
            a, b, tip = root+v*23-u*12, root+v*24+u*10, root+v*29
            d.path(root, [(root+v*4, a-u*3, a), (tip-u*7, tip+u*6, b),
                          (b+u*2, root+v*10, root)], '#ffede6', '#c88d7d', 1.1)
            d.path(root, [(root+v*3, a+u*5, a), (a+v*2, a+u*11, root)], '#e9bcab')
            d.path(root+v*7, [(tip-v*6-u*3, b-v*6, b-u*2)], None, '#fffdfa', 3)
    return d.texture()


@lru_cache(maxsize=1)
def yoke():
    d = Drawing((198, 248, 319, 314))
    d.path((204, 275), [((228, 262), (283, 265), (307, 274)), ((318, 277), (313, 292), (300, 295)),
                         ((272, 310), (236, 305), (209, 295)), ((201, 290), (200, 280), (204, 275))],
           '#ffede6', '#ab675a', 2)
    return d.texture()
