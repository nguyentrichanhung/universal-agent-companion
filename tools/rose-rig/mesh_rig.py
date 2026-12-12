"""Premultiplied texture meshes, bind-space skinning and 2D pose math."""
import cv2
import numpy as np
from scipy.spatial import Delaunay
from shapely import contains_xy
from shapely.geometry import MultiPoint


def smooth(value):
    t = np.clip(value, 0., 1.)
    return t * t * (3 - 2 * t)


def joint_weights(axis, joints, radius):
    """Adjacent bones share a smooth band across each joint, in bind pixels."""
    steps = [np.ones_like(axis), *(smooth((axis - joint + radius) / (2 * radius)) for joint in joints),
             np.zeros_like(axis)]
    return np.column_stack(steps[:-1]) - np.column_stack(steps[1:])


def skin(points, weights, matrices):
    transforms = np.asarray([matrix[:2] for matrix in matrices])
    homogeneous = np.column_stack((points, np.ones(len(points))))
    return np.einsum('vi,vb,bji->vj', homogeneous, weights, transforms)


def affine(pivot, angle=0., offset=(0., 0.)):
    c, s = np.cos(angle), np.sin(angle)
    linear = np.array([[c, -s], [s, c]])
    return np.vstack((np.column_stack((linear, np.asarray(pivot) + offset - linear @ pivot)), [0, 0, 1]))


def point(matrix, xy):
    return matrix[:2, :2] @ xy + matrix[:2, 2]


def segment(start, end, posed_start, posed_end):
    """Map the bind segment onto the posed segment without scaling its width."""
    axis = np.asarray(end) - start
    target = np.asarray(posed_end) - posed_start
    unit = axis / np.linalg.norm(axis)
    along = target / np.linalg.norm(axis)
    across = np.array([-target[1], target[0]]) / np.linalg.norm(target)
    linear = np.column_stack((along, across)) @ np.array([unit, [-unit[1], unit[0]]])
    return np.column_stack((linear, np.asarray(posed_start) - linear @ start))


def limb(root, tip, upper, lower, bend):
    """Solve a two-bone elbow/knee; extend proportionally only beyond reach."""
    direction = np.asarray(tip) - root
    length = np.linalg.norm(direction)
    distance = max(length, abs(upper - lower) + .01)
    axis = direction / length if length > 1e-6 else np.array([0., 1.])
    along = min(distance * upper / (upper + lower), distance) if distance >= upper + lower else (
        (upper**2 - lower**2 + distance**2) / (2 * distance))
    height = np.sqrt(max(0., upper**2 - along**2)) if distance < upper + lower else 0.
    return root + along * axis + bend * height * np.array([-axis[1], axis[0]])


def spring(position, velocity, target, frequency, damping, dt):
    """Exact constant-target damped oscillator step (critical or underdamped)."""
    decay = np.exp(-damping * frequency * dt)
    delta = position - target
    omega = frequency * np.sqrt(1 - damping**2)
    sine = np.sin(omega * dt) / omega if omega else dt
    cosine = np.cos(omega * dt)
    return (target + decay * (delta * cosine + (velocity + damping * frequency * delta) * sine),
            decay * (velocity * cosine - (frequency**2 * delta + damping * frequency * velocity) * sine))


class Mesh:
    def __init__(self, texture, weights, pitch=11):
        self.texture = texture
        coverage = (texture[..., 3] > .003).astype(np.uint8)
        # Put a transparent collar outside the contour so interpolation can reach the soft edge.
        collar = cv2.dilate(coverage, np.ones((7, 7), dtype=np.uint8))
        contours, _ = cv2.findContours(collar, cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
        rim = np.concatenate([contour[::5, 0, :] for contour in contours])
        domain = MultiPoint(rim.tolist()).convex_hull.buffer(4)
        x, y, w, h = cv2.boundingRect(collar)
        gx, gy = np.meshgrid(np.arange(x - 4, x + w + 4, pitch), np.arange(y - 4, y + h + 4, pitch))
        grid = np.column_stack((gx.ravel(), gy.ravel()))
        inside = contains_xy(domain, grid[:, 0], grid[:, 1])
        shell = np.asarray(domain.exterior.coords)[::3]
        self.vertices = np.unique(np.concatenate((grid[inside], rim, shell)), axis=0)
        triangles = Delaunay(self.vertices).simplices
        self.triangles = triangles
        self.weights = weights(self.vertices)

    def draw(self, canvas, matrices, texture=None):
        """Fill a shared inverse UV map before sampling, so triangles don't alpha-crack."""
        self.draw_vertices(canvas, skin(self.vertices, self.weights, matrices), texture)

    def draw_vertices(self, canvas, moved, texture=None):
        height, width = canvas.shape[:2]
        x0, y0 = np.maximum(0, np.floor(moved.min(axis=0))).astype(int)
        x1, y1 = np.minimum([width, height], np.ceil(moved.max(axis=0)) + 1).astype(int)
        if x0 >= x1 or y0 >= y1:
            return
        texture = self.texture if texture is None else texture
        alpha = np.pad(texture[..., 3], 1)

        def coverage(uv):
            x, y = (np.rint(uv).astype(int) + 1).T
            return alpha[np.clip(y, 0, alpha.shape[0] - 1), np.clip(x, 0, alpha.shape[1] - 1)]

        remap = np.full((y1 - y0, x1 - x0, 2), -1, dtype=np.float32)
        for ids in self.triangles:
            src = self.vertices[ids].astype(np.float32)
            dst = moved[ids].astype(np.float32)
            a, b = dst[1:] - dst[0]
            area = float(a[0] * b[1] - a[1] * b[0])
            if abs(area) < .02:
                continue
            lo = np.maximum([x0, y0], np.ceil(dst.min(axis=0))).astype(int)
            hi = np.minimum([x1, y1], np.floor(dst.max(axis=0)) + 1).astype(int)
            if np.any(hi <= lo):
                continue
            x = np.arange(lo[0], hi[0]) - dst[0, 0]
            y = np.arange(lo[1], hi[1])[:, None] - dst[0, 1]
            u = (x * b[1] - y * b[0]) / area
            v = (y * a[0] - x * a[1]) / area
            use = (u >= -1e-5) & (v >= -1e-5) & (u + v <= 1.00001)
            uv = src[0] + u[use, None] * (src[1] - src[0]) + v[use, None] * (src[2] - src[0])
            block = remap[lo[1] - y0:hi[1] - y0, lo[0] - x0:hi[0] - x0]
            previous = block[use]
            # During a fold, a transparent collar must not overwrite solid skin.
            both = np.all(previous >= 0, axis=1)
            if both.any():
                keep = coverage(previous[both]) > coverage(uv[both])
                uv[np.flatnonzero(both)[keep]] = previous[both][keep]
            block[use] = uv
        front = cv2.remap(texture, remap, None, cv2.INTER_LINEAR)
        region = canvas[y0:y1, x0:x1]
        region[:] = front + region * (1 - front[..., 3:])
