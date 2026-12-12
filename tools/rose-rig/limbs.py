"""Offline Rose limbs. Width is in 512 px art coordinates, independent of pose."""
import cv2
import numpy as np
from build import SIZE  # pyright: ignore[reportAttributeAccessIssue]
from check import check_thickness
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
    check_thickness(layer[..., 3], path[:3], [20, 20, 20])
    return layer


def leg(hip, knee, ankle):
    path = np.array([hip, knee, ankle])
    layer = stroke(path, [20, 18.5, 15.5])
    check_thickness(layer[..., 3], path, [40, 36, 30])
    return layer
