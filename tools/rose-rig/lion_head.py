"""Southern lion: gilded paper shell, looking glass, rolling eyes and silk fringe."""
from functools import lru_cache

import numpy as np
from drawing import Drawing, paint
from mesh_rig import affine

INK = '#54202b'
RUBY = '#aa1032'
RED = '#f23128'
GOLD = '#ffb623'
LEMON = '#fff195'
JADE = '#088374'
FUR = '#fffae6'
SHADOW = '#f2b793'
GRIPS = np.array([[-202, 154], [202, 154]])


def fluff(d, centres, color=FUR):
    for inset, dy, c in ((0, 0, INK), (3, 0, SHADOW), (5, -3, color)):
        for x, y, r in centres:
            d.disk(x, y+dy, r-inset, c)
    for x, y, r in centres:
        d.path((x-r*.65, y), [((x-r*.6, y-r*.55), (x-r*.45, y-r*.7), (x, y-r*.7))], None, 'white', 3)


def coin(d, x, y, r, color=JADE):
    d.disk(x, y, r, GOLD, INK, 2)
    d.disk(x, y-1, r*.68, color, LEMON, 1.5)
    d.disk(x-r*.18, y-r*.29, r*.18, FUR)


def cloud(d, x, y, sign):
    d.path((x-34*sign, y-5), [((x-10*sign, y+4), (x-16*sign, y-16), (x+6*sign, y-14)),
                               ((x+31*sign, y-10), (x+20*sign, y+17), (x+3*sign, y+10)),
                               ((x-7*sign, y+6), (x+2*sign, y-6), (x+8*sign, y+1))], None, LEMON, 4)


@lru_cache(maxsize=1)
def shell():
    d = Drawing((-224, -148, 224, 131))
    d.ellipse((-173, -94, 173, 115), RUBY, INK, 5)
    d.ellipse((-163, -91, 163, 95), RED, GOLD, 5)
    for sign in (-1, 1):
        fluff(d, [(sign*x, y, r) for x, y, r in [(82, 103, 22), (118, 96, 28), (150, 86, 27),
              (171, 67, 22), (183, 41, 24), (185, 9, 21), (173, -17, 25)]])
        x = 138*sign
        d.ellipse((x-41, 14, x+41, 91), JADE, INK, 4)
        d.ellipse((x-35, 18, x+35, 84), RED, GOLD, 5)
        cloud(d, x, 62, sign)
        coin(d, 163*sign, 26, 13)
        coin(d, 42*sign, -71, 14, RUBY)
    # Single swept horn and a bronze sunburst bezel.
    d.path((-27, -90), [((-38, -120), (-7, -144), (25, -142)),
                         ((-7, -116), (30, -126), (25, -83)), ((5, -74), (-14, -78), (-27, -90))], GOLD, INK, 4)
    d.path((-19, -102), [((-17, -119), (-4, -130), (12, -136))], None, LEMON, 5)
    for a in np.arange(16)*np.pi/8:
        d.disk(38*np.cos(a), -57+38*np.sin(a), 8, GOLD, INK, 2)
    for r, c in ((39, INK), (36, LEMON), (32, GOLD), (29, JADE), (25, '#93edfa')):
        d.disk(0, -57, r, c)
    d.path((-21, -54), [((-22, -72), (-8, -81), (9, -77)), ((1, -66), (-9, -61), (-21, -54))], 'white')
    d.line([(-10, -41), (17, -60)], 'white', 5)
    return d.texture()


@lru_cache(maxsize=1)
def ear():
    d = Drawing((-46, -91, 90, 51))
    fluff(d, [(1, -35, 27), (22, -54, 27), (47, -62, 23), (64, -40, 23), (60, -16, 24), (41, 6, 29)])
    d.path((-18, 8), [((-9, -20), (27, -69), (58, -56)), ((72, -20), (30, 31), (-18, 8))], RUBY, INK, 4)
    d.path((4, 2), [((15, -37), (34, -49), (51, -47)), ((49, -22), (26, -7), (4, 2))], RED, GOLD, 5)
    coin(d, 32, -24, 14)
    fluff(d, [(37, 14, 23), (19, 23, 21), (14, 5, 21)], '#ff7939')
    return d.texture()


def eye(shut):
    d = Drawing((-82, -116, 94, 74))
    for r, color in ((69, INK), (65, GOLD), (59, JADE), (52, LEMON), (49, INK), (45, FUR)):
        d.disk(0, 0, r, color)
    for a in np.arange(14)*np.pi/7:
        d.disk(56*np.cos(a), 56*np.sin(a), 2.4, FUR)
    d.disk(-6, 1, 36, INK)
    d.disk(-5, 4, 28, '#171423')
    d.path((-28, 13), [((-16, 30), (10, 27), (16, 11))], None, RED, 5)
    d.disk(-16, -12, 11, 'white')
    d.disk(11, 5, 5, 'white')
    # A real lid wipes down over the pupil rather than squashing it.
    y = -46 + 71*shut
    x = np.sqrt(46**2-y**2)
    a = np.linspace(np.arcsin(y/46), -np.pi-np.arcsin(y/46), 50)
    rim = list(zip(46*np.cos(a), 46*np.sin(a), strict=True))
    d.draw.polygon(d.xy(rim), RED)
    d.path((-x, y), [((-x*.55, y+16*shut), (x*.55, y+16*shut), (x, y))], RED, INK, 5)
    brow = -52+shut*25
    fluff(d, [(-39, brow+10, 23), (-15, brow-7, 26), (14, brow-14, 28),
              (44, brow-17, 24), (67, brow-30, 21), (46, brow+2, 22)])
    d.path((-43, brow+17), [((-13, brow-22), (33, brow+18), (65, brow-21))], None, SHADOW, 4)
    return d.texture()


@lru_cache(maxsize=1)
def snout():
    d = Drawing((-126, -23, 126, 106))
    for x in range(-70, 80, 20):
        y = 88-abs(x)*.13
        d.ellipse((x-11, y-19, x+11, y+13), FUR, '#a65a37', 2)
    d.path((-105, 59), [((-65, 69), (-46, 7), (0, 26)), ((46, 7), (65, 69), (105, 59)),
                        ((99, 95), (-99, 95), (-105, 59))], RED, INK, 4)
    d.path((-98, 67), [((-55, 83), (55, 83), (98, 67))], None, GOLD, 6)
    for s in (-1, 1):
        fluff(d, [(s*37, 49, 21), (s*60, 58, 19), (s*79, 57, 16), (s*96, 48, 18), (s*103, 35, 16)])
        d.disk(s*23, 25, 25, GOLD, INK, 3)
        d.disk(s*25, 25, 15, RUBY, LEMON, 3)
        d.disk(s*23, 28, 9, INK)
    d.disk(0, 11, 24, RED, INK, 3)
    d.disk(-5, 4, 8, '#ffa154')
    d.disk(-8, 1, 4, FUR)
    return d.texture()


def jaw(opening, beard):
    d = Drawing((-127, 44, 127, 187))
    y = 103+opening*28
    for i in range(-6, 7):
        x = i*14
        top = y-10-i*i*.55
        dx = np.sin(beard)*32+i*1.3
        tip = top+46-abs(i)*2
        d.path((x-10, top), [((x-12, top+16), (x+dx-10, tip), (x+dx, tip+3)),
                             ((x+dx+5, tip-11), (x+13, top+18), (x+10, top))], FUR, INK, 2)
        d.line([(x+1, top+8), (x+dx, tip-7)], SHADOW, 2)
    for width, offset, color in ((114, 12, INK), (110, 8, GOLD), (106, 2, RED), (101, -5, INK)):
        bottom = y+offset
        d.path((-width, 59), [((-width+4, bottom), (-54, bottom), (0, bottom)),
                               ((54, bottom), (width-4, bottom), (width, 59))], color)
    d.ellipse((-44, y-24, 44, y-7), '#fd6070')
    return d.texture()


@lru_cache(maxsize=1)
def profile():
    d = Drawing((-130, -109, 75, 125))
    d.path((52, -91), [((-23, -110), (-117, -47), (-114, 32)), ((-113, 98), (-18, 114), (49, 92)),
                       ((67, 45), (68, -67), (52, -91))], RUBY, INK, 5)
    d.path((36, -83), [((-38, -66), (-103, -17), (-98, 54)), ((-52, 23), (-4, 56), (46, 58))], RED, GOLD, 5)
    coin(d, -40, -10, 32)
    cloud(d, -59, 48, -1)
    fluff(d, [(-86, 70, 22), (-55, 85, 24), (-24, 92, 22), (8, 91, 20)])
    return d.texture()


@lru_cache(maxsize=1)
def loop():
    d = Drawing((130, 48, 226, 170))
    for color, width in ((INK, 14), (RUBY, 10), (GOLD, 3)):
        d.path((143, 84), [((179, 104), (189, 158), tuple(GRIPS[1])),
                           ((219, 149), (191, 90), (177, 60))], None, color, width)
    return d.texture()


def lion(canvas, matrix, mouth, blink, flop, beard, catch=1.):
    # The free loop folds under the fringe until the other hand catches it.
    paint(canvas, loop(), matrix)
    paint(canvas, loop(), matrix @ np.diag([-1, 1, 1]) @ affine((143, 84), 1.5*(1-catch)))
    for sign in (-1, 1):
        paint(canvas, ear(), matrix @ affine((0, 0), flop*sign, (sign*151, -29)) @ np.diag([sign, 1, 1]))
    paint(canvas, shell(), matrix)
    paint(canvas, jaw(mouth, beard), matrix)
    eyes = eye(blink)
    for sign in (-1, 1):
        paint(canvas, eyes, matrix @ affine((0, 0), offset=(sign*92, -5)) @ np.diag([sign, 1, 1]))
    paint(canvas, snout(), matrix)


@lru_cache(maxsize=1)
def cloth():
    d = Drawing((80, -60, 412, 272))
    d.path((99, -41), [((286, -35), (282, 178), (378, 105)), ((351, 178), (365, 187), (389, 213)),
                        ((253, 297), (215, 119), (95, 92)), ((86, 36), (87, 5), (99, -41))], RUBY, INK, 6)
    d.path((116, -24), [((257, -36), (296, 179), (373, 111)), ((271, 192), (239, 41), (112, 40))], RED)
    for i in range(3):
        for x in range(190, 356, 34):
            y = 52+80*np.sin((x-190)*.01)+29*i
            d.path((x-17, y-8), [((x-14, y+17), (x+10, y+22), (x+16, y+3))], JADE if i == 1 else RED, GOLD, 4)
    d.path((181, 104), [((231, 131), (283, 269), (377, 209))], None, GOLD, 8)
    fluff(d, [(177, 110, 21), (206, 137, 22), (232, 164, 19), (259, 194, 23), (285, 218, 22),
              (313, 233, 20), (344, 235, 20), (371, 225, 19), (391, 211, 16)])
    cloud(d, 293, 111, 1)
    return d.texture()
