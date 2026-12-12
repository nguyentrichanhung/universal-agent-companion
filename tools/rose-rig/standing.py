"""Rose's standing costume, head rig and offline compositing shared by both clips."""
from functools import lru_cache

import cv2
import numpy as np
from build import PACK, SIZE, SOURCE, mask  # pyright: ignore[reportAttributeAccessIssue]
from check import halo_pixels, premultiplied, warp
from drawing import Drawing
from mesh_rig import Mesh, joint_weights, smooth
from PIL import Image, ImageDraw

STRETCH = SOURCE.with_name("dsh-whale-state-daily-stretch.webp")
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

BODICE = [(253, 241), (291, 238), (294, 248), (305, 260), (317, 260),
         (323, 281), (319, 308), (310, 320), (319, 333), (295, 340),
         (244, 341), (231, 331), (237, 315), (241, 288), (237, 271), (245, 255)]


def cut(image, outline):
    return premultiplied(image) * mask(outline)[..., None]


def clean_cheeks(image):
    # Keep the approved eyes, blush, mouth and upper cheek. Restore only the hand overlap.
    paint = image.copy()
    area = mask([(188, 270), (201, 272), (226, 279), (260, 282), (280, 278),
                 (308, 272), (325, 280), (342, 275), (349, 305), (332, 325),
                 (268, 325), (217, 315), (187, 293)])
    y, x = np.indices(SIZE)
    colors = paint[..., :3].copy()
    skin = np.stack((253 - .023 * (y - 275), 226 - .16 * (x - 240), 213 - .17 * (x - 240)), axis=-1)
    blend = area * np.clip((y - (277 + .025 * (x - 250))) / 9, 0, 1)
    colors[:] = np.rint(colors * (1 - blend[..., None]) + skin * blend[..., None]).clip(0, 255).astype(np.uint8)

    # Recover the smooth jaw line behind both hands and continue hair below it.
    jaw_x = [190, 196, 205, 218, 233, 252, 276, 296, 310, 324, 335, 342, 347]
    jaw_y = [270, 278, 286, 293, 298, 303, 306, 306, 304, 299, 290, 280, 271]
    boundary = np.interp(x, jaw_x, jaw_y)
    region = area & (y >= boundary - 2)
    hair = image[np.minimum(y + 25, 511), np.clip(x + np.where(x < 270, -19, 22), 0, 511), :3]
    colors[region] = hair[region]
    rim = np.clip(boundary + 1 - y, 0, 1)
    shade = np.clip((y - boundary + 2) / 1.5, 0, 1)[..., None]
    skin_edge = skin * (1 - shade) + [114, 61, 50] * shade
    colors[region] = np.rint(colors[region] * (1 - rim[region, None]) + skin_edge[region] * rim[region, None]).astype(np.uint8)
    paint[..., :3] = colors
    paint[area & (y < boundary), 3] = 255
    # Continue the hair behind the exposed shoulder; the resting arm used to cover this cut.
    backing = image[np.clip(y + 19, 0, 511), np.maximum(x - 24, 0)]
    fill = mask([(193, 337), (209, 337), (220, 365), (212, 373), (195, 363)]) & (paint[..., 3] < 245)
    paint[fill] = backing[fill]
    face = premultiplied(paint)
    jaw = face * ((y <= boundary) & area)[..., None]
    return face, jaw


def upper_body(stretch):
    y, x = np.indices(SIZE)
    torso = warp(cut(stretch, BODICE), np.array([[1.06, 0, -18], [0, .70, 124]]))
    # Cover the donor's two tufts across the top corners of the neckline.
    neck = mask([(241, 296), (289, 296), (296, 308), (290, 312), (247, 312), (240, 305)])
    opacity = cv2.GaussianBlur(neck.astype(np.float32), (5, 5), 1.0)[..., None]
    skin = np.stack((.94 + 0 * x, .70 + .006 * (y - 292), .64 + .006 * (y - 292)), axis=-1).clip(0, 1)
    torso = (np.concatenate((skin * opacity, opacity), axis=-1) + torso * (1 - opacity)).astype(np.float32)
    return torso


def rgba(array):
    alpha = array[..., 3:]
    rgb = np.divide(array[..., :3], alpha, out=np.zeros_like(array[..., :3]), where=alpha > 0)
    return Image.fromarray(np.rint(np.concatenate((rgb, alpha), axis=2) * 255).astype(np.uint8))


def over(back, front):
    return front + back * (1 - front[..., 3:])


def load(path):
    with Image.open(path) as image:
        return np.array(image.convert("RGBA"))


@lru_cache(maxsize=1)
def neck_fill():
    d = Drawing((-23, -9, 23, 35))
    d.ellipse((-19, -6, 20, 30), '#f2c5af')
    d.ellipse((-17, -5, 14, 26), '#fad7c5')
    return d.texture()


# Rig coordinates at 2× output resolution.
PELVIS = (255, 345)
CHEST = (258, 289)
NECK = (268, 265)
SHOULDERS = np.array([(209, 286), (309, 286)])
HIP_TARGETS = np.array([(225, 395), (280, 395)])
BACK = np.array([[.86, .012, 33], [0, .86, 4]])
DRESS = np.array([[.91, .016, 13], [0, .93, 20]])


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
    def __init__(self, walking=False):
        stretch = load(STRETCH)
        head, face_edge = clean_cheeks(load(PACK / 'assets/rig/head.webp'))
        head = over(head, premultiplied(load(PACK / 'assets/rig/eyes-open.webp')))
        # Clear the hidden old hand underpaint between the hair locks.
        yy, xx = np.indices(SIZE)
        throat = (yy > 309) & (xx >= 220 + .16 * (yy - 309)) & (xx <= 315 - .08 * (yy - 309))
        head[throat] = 0
        # Continue the dark hair behind the lifted arms and the transparent lace.
        backing = mask([(176, 284), (344, 278), (384, 303), (397, 336), (410, 360), (348, 397), (187, 412)])
        if walking:
            # Fill the gaps behind the swinging hands, leaving the long outer curls clear.
            backing = backing | (((xx-178)/61)**2 + ((yy-398)/41)**2 < 1)
            backing |= ((xx-328)/63)**2 + ((yy-390)/55)**2 < 1
        head[backing] += (1 - head[backing, 3:]) * [.257, .157, .15, 1]
        self.hair = Mesh(warp(head, BACK), lambda xy: root_and_chains(xy, [111, 178, 345, 408], 242, 92, 73))
        self.face_edge = warp(face_edge, BACK)
        torso = upper_body(stretch)
        self.torso = Mesh(warp(torso, BACK), lambda xy: joint_weights(xy[:, 1], [307], 22)[:, ::-1])
        skirt = cut(stretch, SKIRT)
        skirt *= np.clip((stretch[..., 0].astype(np.float32) - 113) / 50, 0, 1)[..., None]
        self.skirt = Mesh(warp(skirt, DRESS), lambda xy: root_and_chains(xy, [157, 219, 281, 343], 325, 57, 68))


def clean_fringe(frame):
    # Repair pale donor fringe RGB without changing coverage.
    pixels = np.array(frame)
    rgb = pixels[..., :3]
    foreground = pixels[..., 3] >= 200
    for y, x in zip(*np.nonzero(halo_pixels(pixels)), strict=True):
        patch = rgb[y - 1:y + 2, x - 1:x + 2][foreground[y - 1:y + 2, x - 1:x + 2]]
        rgb[y, x] = patch[np.argmin(patch.min(axis=1))]
    return Image.fromarray(pixels)


def joint_preview(frames, joints, sample, output):
    light, dark = '#f4e7e4', '#39323b'
    atlas = Image.new('RGBA', (192 * len(sample), 142 * 6), dark)
    for col, index in enumerate(sample):
        for row, name in enumerate(('shoulder 1', 'elbow 1', 'wrist 1', 'hip 0', 'knee 1', 'ankle 0')):
            x, y = np.rint(joints[index][name]).astype(int)
            crop = frames[index].crop((x - 32, y - 21, x + 32, y + 21)).resize((192, 126), Image.Resampling.NEAREST)
            atlas.alpha_composite(crop, (192 * col, 142 * row))
            ImageDraw.Draw(atlas).text((192 * col + 4, 142 * row + 126), f'{name}, frame {index}', fill=light)
    atlas.save(output)
