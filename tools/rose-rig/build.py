#!/usr/bin/env python3
"""Rebuild Rose's three-layer idle cutout from the shipped source art."""
from pathlib import Path

import cv2
import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import distance_transform_edt

ROOT = Path(__file__).resolve().parents[2]
PACK = ROOT / "characters/rose-chibi"
SOURCE = PACK / "assets/generated/dsh-whale-state-idle-cute.webp"
RIG = PACK / "assets/rig"
SIZE = (512, 512)

# Trace the foreground in source pixels: left hand, chin/neck, right hand,
# right sleeve and skirt, feet, left skirt and sleeve. Ink stays on the body.
BODY = [
    (200, 284), (201, 278), (207, 274), (212, 272), (218, 273), (224, 272),
    (229, 273), (232, 275), (236, 274), (240, 276), (242, 282), (247, 286),
    (253, 292), (261, 295), (272, 298), (282, 300), (290, 296), (298, 295),
    (304, 294), (307, 291), (312, 288), (317, 287), (322, 289), (327, 293),
    (330, 297), (330, 302), (328, 307), (324, 311), (328, 312), (332, 316),
    (333, 320), (332, 323), (339, 324), (343, 326), (344, 329), (342, 335),
    (339, 338), (345, 341), (350, 346), (351, 350), (346, 354), (339, 356),
    (341, 361), (342, 366), (337, 368), (334, 373), (330, 371), (324, 375),
    (323, 378), (331, 384), (335, 388), (338, 393), (348, 393), (358, 396),
    (366, 400), (370, 404), (370, 408), (368, 413), (377, 416), (387, 419),
    (393, 424), (393, 428), (391, 433), (388, 437), (395, 442), (406, 450),
    (409, 507), (105, 507), (111, 475), (121, 459), (116, 455), (112, 451),
    (114, 445), (123, 437), (135, 429), (131, 425), (128, 421), (129, 416),
    (137, 412), (145, 408), (142, 402), (142, 396), (145, 392), (151, 390),
    (162, 388), (165, 383), (170, 378), (179, 373), (173, 371), (169, 367),
    (169, 364), (162, 362), (157, 359), (156, 356), (159, 350), (153, 348),
    (149, 345), (149, 342), (153, 337), (158, 334), (151, 330), (147, 325),
    (146, 320), (148, 316), (154, 313), (161, 311), (167, 310), (165, 304),
    (165, 300), (168, 297), (173, 296), (180, 295), (183, 299), (188, 305),
    (197, 312), (207, 318), (215, 322), (218, 318), (222, 307), (213, 305),
    (205, 298), (202, 294),
]
# Keep the small ruffle behind the left hair lock; cut the long lock on the bodice.
RUFFLE = [(194, 299), (198, 299), (203, 302), (208, 306), (210, 310), (205, 308), (199, 304)]
LOCK = [
    (248, 339), (251, 346), (252, 351), (255, 360), (255, 368), (252, 374),
    (247, 377), (241, 379), (236, 383), (229, 385), (234, 380), (239, 373),
    (243, 364), (245, 354),
]

# The wisps over the left ruffle carry a few isolated lace-coloured pixels.
# Trace only the lower hair ribbon, leaving the connected lace below it intact.
LEFT_SHOULDER_WISPS = [
    [(178, 293), (183, 293), (188, 298), (193, 303), (199, 307),
     (206, 311), (214, 314), (220, 318), (221, 323), (220, 324),
     (214, 322), (207, 318), (199, 314), (191, 310), (185, 305), (181, 299)],
    [(189, 293), (192, 292), (196, 295), (196, 298), (193, 298), (190, 296)],
]

# The underpainting ends in rounded locks, not along the dress's scalloped edge.
LEFT_HEM = [(83, 361), (190, 366), (185, 443), (170, 442), (157, 436),
            (151, 436), (148, 433), (145, 431), (141, 432), (138, 436),
            (134, 438), (131, 437), (127, 434), (125, 431), (125, 426),
            (131, 417), (129, 412), (124, 411), (116, 413), (108, 415),
            (98, 414), (90, 409)]
# Small porous marks in the flattened source: sunglasses, hairlines and strands.
ALPHA_REPAIRS = [(204, 71, 4), (149, 140, 4), (394, 207, 4), (126, 270, 5),
                 (107, 373, 4), (84, 374, 6), (113, 314, 4)]

# Draw round the lash tips, sclera and iris; brows, cheek hatching and hair stay in head.
EYES = [
    [(192, 212), (198, 208), (201, 204), (205, 201), (208, 199), (213, 197),
     (223, 195), (235, 195), (250, 196), (262, 200),
     (269, 214), (270, 227), (263, 237), (259, 243), (250, 248), (237, 247),
     (222, 242), (211, 241), (203, 242), (201, 237), (199, 231), (197, 223), (192, 220)],
    [(297, 246), (300, 236), (304, 227), (314, 220), (323, 219), (337, 222),
     (350, 232), (354, 228), (357, 226), (357, 234), (365, 235), (363, 242),
     (358, 245), (355, 251), (350, 253), (346, 260), (341, 266), (335, 270),
     (327, 269), (315, 265), (304, 262), (299, 258)],
]
# Beyond the visible jaw, keep a short cheek under each fixed hand and hair below it.
JAW = [(180, 215), (365, 198), (365, 265), (349, 281), (335, 298), (316, 308),
       (289, 308), (269, 306), (241, 305), (218, 296), (202, 288), (191, 262)]


def mask(*polygons):
    plate = Image.new("1", SIZE)
    draw = ImageDraw.Draw(plate)
    for polygon in polygons:
        draw.polygon(polygon, fill=1)
    return np.asarray(plate, dtype=bool)


def source_regions(source):
    dress = mask(BODY, RUFFLE)
    # Include the pale antialiased ruffle edges, without picking up dark hair.
    y, x = np.indices(SIZE)
    near = cv2.dilate(dress.astype(np.uint8), np.ones((5, 5), np.uint8)) != 0
    rim = near & (source[..., 0] > 143) & (y >= 296)
    knuckles = near & (y < 289) & (x >= 201) & (x <= 242)
    lace_openings = mask([(188, 291), (195, 293), (217, 311), (221, 321),
                          (215, 324), (201, 315), (188, 304)]) & (source[..., 0] > 162)
    body = (dress | rim | knuckles | lace_openings) & ~mask(LOCK, *LEFT_SHOULDER_WISPS) & (source[..., 3] > 0)
    return body, (source[..., 3] > 0) & ~body


def cut(source, keep):
    return np.where(keep[..., None], source, 0)


def curve(draw, controls, width, color):
    # Smooth cubic upper lid, drawn supersampled by the caller.
    t = np.linspace(0, 1, 33)[:, None]
    a, b, c, d = np.asarray(controls)
    points = (1 - t)**3 * a + 3 * (1 - t)**2 * t * b + 3 * (1 - t) * t**2 * c + t**3 * d
    draw.line([tuple(p * 4) for p in points], fill=color, width=width * 4)
    for x, y in points[[0, -1]] * 4:
        r = width * 2
        draw.ellipse((x - r, y - r, x + r, y + r), fill=color)


def eye_variant(source, eye_masks, closed):
    # Replace the covered iris and lashes with nearby warm skin, retaining the brow
    # and cheek detail outside the patches. Half lids retain the lower iris/sclera.
    yy, xx = np.indices(source.shape[:2])
    repaint = np.logical_or.reduce(eye_masks)
    colors = source[..., :3].copy()
    lashes = Image.new("RGBA", (SIZE[0] * 4, SIZE[1] * 4))
    draw = ImageDraw.Draw(lashes)
    specs = [
        (231, 246, (200, 222), (218, 230), (237, 236), (254, 229)),
        (330, 262, (304, 243), (319, 251), (337, 256), (351, 244)),
    ]
    for region, (cx, cy, a, b, c, d) in zip(eye_masks, specs, strict=True):
        # Match the warm cheek gradient. Blend into clean skin only; sampling an
        # old lash tip at the boundary would paint a dark streak across the lid.
        blush = np.exp(-((xx - cx) / 23)**2 - ((yy - cy) / 15)**2)
        side = np.clip((231 - xx) / 40, 0, 1) if cx < 250 else np.clip((xx - 337) / 21, 0, 1)
        skin = np.stack((252 + 0 * blush, 226 - 27 * blush - 14 * side,
                         213 - 25 * blush - 13 * side), axis=2)
        depth = np.asarray(distance_transform_edt(region))
        clean_skin = (source[..., 0] > 235) & (source[..., 1] > 171)
        blend = np.clip(depth / 4, 0, 1)
        blend = np.where(clean_skin, blend, 1)[..., None]
        if cx < 250:
            # End the paint at the temple without clipping the hair above the lash.
            temple = np.interp(yy, [195, 203, 211, 223, 240], [202, 198, 191, 193, 201])
            blend *= np.clip((xx - temple) / 3, 0, 1)[..., None]
        else:
            # Preserve the hairline beside the right eye, even over the lash tips.
            hairline = 359 - 0.69 * (yy - 240)
            blend *= np.clip((hairline - xx + 1) / 4, 0, 1)[..., None]
        tint = skin * blend + colors * (1 - blend)
        paint = region.copy()
        if closed:
            line = (a, b, c, d)
        else:
            t = np.clip((xx - a[0]) / (d[0] - a[0]), 0, 1)
            lower = a[1] + (d[1] - a[1]) * t - 5 * np.sin(np.pi * t)
            paint &= (yy <= lower) | (xx < a[0]) | (xx > d[0])
            line = (a, (a[0] + 15, a[1] - 6), (d[0] - 12, d[1] - 6), d)
        colors[paint] = np.rint(tint[paint]).astype(np.uint8)
        curve(draw, line, 2 if closed else 3, (87, 40, 38, 255))
        tip = line[-1]
        curve(draw, ((tip[0] - 3, tip[1] + 1), tip, (tip[0] + 3, tip[1] - 1),
                     (tip[0] + 4, tip[1] - 4)), 1, (106, 50, 46, 255))
    base = Image.fromarray(np.dstack((colors, source[..., 3])))
    base.alpha_composite(lashes.resize(SIZE, Image.Resampling.LANCZOS))
    return cut(np.array(base), repaint), colors


def build():
    source = np.array(Image.open(SOURCE).convert("RGBA"))
    assert source.shape == (512, 512, 4)
    body, head = source_regions(source)
    eye_masks = [mask(poly) for poly in EYES]
    eyes = np.logical_or.reduce(eye_masks) & head
    # Keep an opaque backing under the co-moving eye patches for subpixel sampling.
    head_art = cut(source, head)
    half, _ = eye_variant(source, eye_masks, False)
    closed, skin = eye_variant(source, eye_masks, True)
    head_art[eyes, :3] = skin[eyes]
    y, x = np.indices(SIZE)
    for cx, cy, radius in ALPHA_REPAIRS:
        distance = np.hypot(x - cx, y - cy)
        repair = head & (distance <= radius + 1)
        weight = np.clip(radius + 1 - distance[repair], 0, 1)
        a = head_art[..., 3][repair]
        head_art[..., 3][repair] = np.rint(a + weight * (255 - a)).astype(np.uint8)

    # Continue hair/skin into the opaque foreground only. Use nearest matching
    # hair/cheek colour for the deep overlap and inpaint the first pixels at the cut.
    face = mask(JAW)
    distance = np.asarray(distance_transform_edt(~(head & (source[..., 3] >= 240))))
    skirt_depth = np.maximum(0, y - 424) * 0.75
    hem = (x < 170) & (y >= 376)
    overlap = body & (source[..., 3] >= 240) & (distance <= 34 - skirt_depth)
    hem_shape = mask(LEFT_HEM)
    hem_fade = cv2.GaussianBlur(hem_shape.astype(np.float32), (0, 0), 1.35)
    overlap &= ~hem | (hem_fade > 0.04)
    outside = np.asarray(distance_transform_edt(~body))
    dress_edge = (y >= 294) & (y < 453) & ~face & (outside <= 3.1)
    skin_tone = (source[..., 0] > 207) & (source[..., 1] > 139)
    hair_tone = (source[..., 0] < 155) & ~dress_edge
    for is_hair, region, pigment in [(False, face, skin_tone), (True, ~face, hair_tone)]:
        known = head & ~eyes & region & pigment & (source[..., 3] >= 240)
        near = np.asarray(distance_transform_edt(~known, return_distances=False, return_indices=True))
        # Follow the strand's tangent instead of projecting one colour along the
        # ruffle. A second, deeper sample carries texture across the left hem.
        dy = y - near[0]
        dx = x - near[1]
        reflect = np.where(hem, 0.85, 0.55)
        sample_y = np.rint(near[0] - reflect * dy + 0.45 * dx).astype(int).clip(0, 511)
        sample_x = np.rint(near[1] - reflect * dx - 0.45 * dy).astype(int).clip(0, 511)
        continuation = source[tuple(near[:, sample_y, sample_x])][..., :3]
        if is_hair:
            # Bring in a coherent section of the neighbouring curl at the hem.
            curl_x = np.clip(x - 22 - (y - 410) // 7, 0, 511)
            curl_y = np.clip(y + 2 - (x - 120) // 4, 0, 511)
            strand = source[tuple(near[:, curl_y, curl_x])][..., :3]
            clone = np.clip((y - 374) / 17, 0, 1) * np.clip(distance / 6, 0, 1)
            clone *= hem
            continuation = np.rint(continuation * (1 - clone[..., None]) + strand * clone[..., None]).astype(np.uint8)
        colors = cv2.GaussianBlur(continuation, (0, 0), 0.95)
        fill = overlap & region
        # Old white dress antialiasing must not rotate with the hair. Repaint
        # inside the cut and just outside it where the traced edge picked up lace.
        fringe = head & region & dress_edge
        edge = fill & (distance <= 3)
        head_art[fill, :3] = colors[fill]
        head_art[fill, 3] = np.where(hem[fill], 255 * hem_fade[fill], 255).astype(np.uint8)
        head_art[edge, :3] = cv2.inpaint(colors, edge.astype(np.uint8), 3, cv2.INPAINT_TELEA)[edge]
        fade = np.clip((3.4 - outside[fringe]) / 2.4, 0, 1)[:, None]
        head_art[fringe, :3] = np.rint(head_art[fringe, :3] * (1 - fade) + colors[fringe] * fade).astype(np.uint8)

    wisp = head & mask(*LEFT_SHOULDER_WISPS)
    # Remove lace contamination using nearby strand colours, not lace donors.
    light = source[..., 0] > 124
    bright = wisp & light
    core = head & ~light & (x >= 176) & (x < 222) & (y >= 290) & (y < 325)
    near = np.asarray(distance_transform_edt(~core, return_distances=False, return_indices=True))
    strand_color = cv2.GaussianBlur(source[tuple(near)][..., :3], (0, 0), 0.85)
    head_art[bright, :3] = strand_color[bright]

    # Carry the warm hair ink around the exposed inner curl at the left hem.
    strands = Image.new("RGBA", (SIZE[0] * 4, SIZE[1] * 4))
    ink = ImageDraw.Draw(strands)
    curve(ink, ((127, 394), (139, 402), (148, 416), (133, 433)), 2, (129, 84, 71, 82))
    curve(ink, ((134, 395), (148, 407), (150, 419), (138, 429)), 1, (146, 98, 82, 67))
    strands = strands.resize(SIZE, Image.Resampling.LANCZOS)
    strand_pixels = overlap & hem
    inked = Image.alpha_composite(Image.fromarray(head_art), strands)
    head_art[strand_pixels, :3] = np.array(inked)[strand_pixels, :3]

    layers = {"body": cut(source, body), "head": head_art, "eyes-open": cut(source, eyes),
              "eyes-half": half, "eyes-closed": closed}
    RIG.mkdir(exist_ok=True)
    for name, image in layers.items():
        Image.fromarray(image).save(RIG / f"{name}.webp", lossless=True, method=6)


if __name__ == "__main__":
    build()
