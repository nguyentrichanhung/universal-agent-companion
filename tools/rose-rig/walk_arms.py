"""Cut Rose's walk arms and restore the jaw previously hidden by her hands."""
import cv2
import numpy as np
from build import SIZE, SOURCE, mask  # pyright: ignore[reportAttributeAccessIssue]
from check import local, premultiplied, warp
from PIL import Image

BOSS = SOURCE.with_name("dsh-whale-state-work-boss.webp")
ARM = [(103, 171), (112, 160), (121, 155), (132, 155), (139, 160),
       (145, 174), (145, 180), (179, 207), (168, 222), (131, 193),
       (118, 193), (109, 189), (103, 183)]
SLEEVE = [(191, 263), (197, 257), (202, 252), (210, 252), (218, 249),
          (227, 252), (232, 258), (239, 259), (241, 267), (239, 274),
          (235, 275), (232, 282), (228, 285), (227, 293), (221, 299),
          (213, 297), (209, 293), (209, 284), (205, 274), (198, 268)]
CHEST = [(253, 241), (291, 238), (294, 248), (305, 260), (317, 260),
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
    with Image.open(BOSS) as image:
        boss = np.array(image.convert("RGBA"))
    arm = cut(stretch, ARM)
    # Turn the cut fist down; lace covers the upper cut at the shoulder.
    turn = cv2.getRotationMatrix2D((171, 209), 112, .94)
    turn[:, 2] += [38, 111]
    arm = warp(arm, turn)
    # Trim donor hair at the wrist and fill the shoulder's overlap with the forearm.
    arm *= mask([(201, 312), (224, 316), (218, 339), (213, 356), (210, 365),
                 (213, 378), (208, 387), (199, 391), (188, 388), (181, 379),
                 (182, 372), (187, 367), (194, 362), (197, 349), (200, 332)])[..., None]
    sleeve = warp(cut(boss, SLEEVE), np.array([[.83, 0, 28], [0, .83, 95]]))
    sleeve *= mask([(183, 313), (190, 305), (199, 303), (209, 301), (220, 305),
                    (229, 312), (227, 322), (222, 329), (214, 336), (205, 339),
                    (202, 332), (196, 322)])[..., None]
    left = sleeve + arm * (1 - sleeve[..., 3:])
    y, x = np.indices(SIZE)
    # Warm the remaining dark donor folds at the sleeve/skin joint.
    joint = (x >= 202) & (x <= 217) & (y >= 330) & (y <= 343)
    dark = joint & (left[..., 0] < .58 * left[..., 3])
    left[dark, :3] = left[dark, :3] * .35 + left[dark, 3:] * [.56, .43, .40]
    # Match the donor references: about 73 px shoulder-to-wrist and a 34–38 px fist
    # at a roughly 190 px head width. Keep the sleeve pinned while lengthening the arm.
    stretch_arm = np.maximum(y - 326, 0) * (1 - 1 / 1.42)
    widen = 1 + .15 * np.clip((y - 326) / 27, 0, 1)
    left = cv2.remap(left, (208 + (x - 208) / widen).astype(np.float32),
                     (y - stretch_arm).astype(np.float32), cv2.INTER_LINEAR)
    alpha = left[..., 3]
    edge = np.clip(alpha - cv2.erode(alpha, np.ones((3, 3), np.uint8)), 0, 1)
    ink = edge * np.clip((y - 350) / 11, 0, 1) * .86
    left[..., :3] = left[..., :3] * (1 - ink[..., None]) + (ink * alpha)[..., None] * [.43, .24, .20]
    right = np.ascontiguousarray(left[:, ::-1])
    torso = warp(cut(stretch, CHEST), np.array([[1.06, 0, -18], [0, .70, 124]]))
    # Cover the donor's two tufts across the top corners of the neckline.
    neck = mask([(241, 296), (289, 296), (296, 308), (290, 312), (247, 312), (240, 305)])
    opacity = cv2.GaussianBlur(neck.astype(np.float32), (5, 5), 1.0)[..., None]
    skin = np.stack((.94 + 0 * x, .70 + .006 * (y - 292), .64 + .006 * (y - 292)), axis=-1).clip(0, 1)
    torso = (np.concatenate((skin * opacity, opacity), axis=-1) + torso * (1 - opacity)).astype(np.float32)
    return torso, (left, right)


def swing_arm(side, swing):
    return local([(209 if side == 0 else 302) / 512, 315 / 512], 29 * swing)
