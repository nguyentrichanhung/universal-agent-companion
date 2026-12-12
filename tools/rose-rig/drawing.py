"""Supersampled paths and local premultiplied painting."""
import cv2
import numpy as np
from check import premultiplied
from mesh_rig import point
from PIL import Image, ImageDraw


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

    def disk(self, x, y, r, fill, outline=None, width=2.5):
        self.ellipse((x-r, y-r, x+r, y+r), fill, outline, width)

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
    canvas[y:v, x:u] = front + canvas[y:v, x:u] * (1 - front[..., 3:])
