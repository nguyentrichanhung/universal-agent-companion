import unittest

import cv2
import import_sheets as sheets
import numpy as np


class SheetTest(unittest.TestCase):
    def test_centroid_keeps_stray_hair_over_grid_line_and_detached_spark(self):
        sheet = np.zeros((160, 160, 4), np.uint8)
        for x in range(0, 160, 40):
            for y in range(0, 160, 40):
                sheet[y+3:y+37, x+10:x+30] = (80, 40, 40, 252)
        sheet[9, 30:44] = (80, 40, 40, 100)
        sheet[6:8, 5:7] = (220, 180, 70, 195)
        sheet[0, 1] = (255, 255, 255, 7)
        frames = sheets.split(sheet)
        self.assertEqual(len(frames), 16)
        self.assertEqual(frames[0].shape, (34, 39, 4))
        self.assertEqual(frames[0][3, 0, 3], 195)
        self.assertEqual(frames[0][6, -1, 3], 100)
        self.assertEqual(frames[1].shape, (34, 20, 4))
        sheet[1:38, :48] = 0
        with self.assertRaisesRegex(ValueError, 'cell 1'):
            sheets.split(sheet)

    def test_lion_repairs_blended_eyes_and_double_mouths(self):
        frames = sheets.lion_frames(sheets.idle_frame())
        for number, donor in ((21, 19), (26, 25), (27, 19), (28, 29)):
            with self.subTest(frame=number):
                self.assertEqual(frames[number-1].tobytes(), frames[donor-1].tobytes())
        patched = set(range(22, 27)) | set(range(28, 41)) | set(range(45, 49))
        self.assertEqual(set(sheets.MOUTHS), patched - {26, 28})
        for number, (x, y, donor) in sheets.MOUTHS.items():
            with self.subTest(frame=number):
                sx, sy = sheets.SMILES[donor]
                mouth = frames[number-1].crop((x-5, y-5, x+6, y+6)).convert('RGB')
                clean = frames[donor-1].crop((sx-5, sy-5, sx+6, sy+6)).convert('RGB')
                self.assertEqual(mouth.tobytes(), clean.tobytes())

    def test_lion_keeps_idle_handoff_and_hop(self):
        frames = sheets.lion_frames(sheets.idle_frame())
        self.assertEqual(len(frames), 64)
        self.assertEqual(np.flatnonzero(np.asarray(frames[30])[..., 3].any(axis=1))[-1], 243)
        self.assertNotEqual(frames[15].tobytes(), frames[16].tobytes())
        self.assertTrue(all(frames[i].tobytes() == frames[0].tobytes() for i in (62, 63)))

        # Mean opaque width over the eye-height band, ignoring gaps between curls.
        def head_width(index, eye_y):
            band = np.asarray(frames[index])[eye_y-10:eye_y+11, :, 3]
            return (band >= 200).sum(axis=1).mean()

        idle = head_width(0, 120)
        for index, y in ((1, 110), (2, 134), (61, 110)):
            with self.subTest(frame=index+1):
                self.assertAlmostEqual(head_width(index, y), idle, delta=.03*idle)

    def test_lion_eases_at_most_two_percent_per_frame(self):
        scales = np.array([sheets.lion_scale(i) for i in range(1, 65)])
        self.assertLessEqual(abs(np.diff(scales)/scales[:-1]).max(), .02)
        self.assertEqual(scales[0], scales[-1])
        self.assertGreater(scales[1], scales[9])
        # Leave room to lower the eyes toward idle without distorting the torso.
        self.assertLessEqual(round(203*scales[1]), 249)
        self.assertLessEqual(round(203*scales[61]), 249)
        self.assertTrue(np.all(scales[9:54] == scales[9]))
        # Check actual horizontal and vertical zoom after rounding to whole pixels.
        shapes = np.array([f.shape[:2] for i in range(1, 5) for f in sheets.read(f'lion-{i}')])
        applied = np.rint(shapes*scales[:, None])/shapes
        zoom = applied[1:62]  # 1, 63 and 64 are exact idle, not resized sources.
        self.assertLessEqual(abs(np.diff(zoom, axis=0)/zoom[:-1]).max(), .02)

    def test_stand_bridges_idle_and_walk_with_bounded_zoom_in_both_directions(self):
        idle = sheets.idle_frame()
        walk = sheets.normalize(sheets.read(sheets.DEFAULT_WALK), sheets.DEFAULT_WALK)
        placements = {}
        stand = sheets.stand_frames(idle, walk[0], placements=placements)
        self.assertEqual(len(stand), 16)
        self.assertEqual(stand[0].tobytes(), idle.tobytes())
        self.assertEqual(stand[-1].tobytes(), walk[0].tobytes())
        self.assertTrue(all(frame.getbbox()[3] == 254 for frame in stand))
        poses = sheets.read('stand')[1:14]
        shapes = np.array([f.shape[:2][::-1] for f in [*poses, poses[-1]]])
        sizes = np.array([placements[n][2] for n in range(2, 16)])
        zoom = sizes / shapes
        for order in (zoom, zoom[::-1]):
            self.assertLessEqual(abs(np.diff(order, axis=0)/order[:-1]).max(), .02)

    def test_stand_eases_into_walk_contact(self):
        walk = sheets.normalize(sheets.read(sheets.DEFAULT_WALK), sheets.DEFAULT_WALK)
        stand = sheets.stand_frames(sheets.idle_frame(), walk[0])
        landmarks = []
        for frame in stand:
            r, g, b, alpha = np.asarray(frame, dtype=int).transpose(2, 0, 1)
            irises = (alpha >= 200) & (r-g > 90) & (r > 130) & (b < 165)
            _, _, stats, centers = cv2.connectedComponentsWithStats(irises.astype(np.uint8))
            largest = np.argsort(stats[1:, cv2.CC_STAT_AREA])[-2:] + 1
            eye_x, eye_y = centers[largest].mean(axis=0)
            foot_x = np.nonzero(alpha[-10:] > 128)[1].mean()
            landmarks.append((eye_x, eye_y, foot_x))
        steps = abs(np.diff(landmarks, axis=0))
        self.assertLess(steps[:, 2].max(), 10, 'foot centre')
        self.assertLess(steps[:, 0].max(), 10, 'eye centre')
        self.assertLess(steps[:, 1].max(), 10, 'eye line')
        self.assertLess(steps[-5:, 1].max(), 4, 'eye line into walk')

    def test_speckle_cleanup_keeps_strands_and_sparks(self):
        frame = np.zeros((48, 48, 4), np.uint8)
        frame[12:36, 12:36, 3] = 255
        frame[4:12, 20, 3] = 50
        frame[4:9, 36:40, 3] = 210
        frame[42, 12:14, 3] = 80
        frame[44:46, 30:32, 3] = 32
        sheets.remove_speckles(frame)
        self.assertTrue(np.all(frame[12:36, 12:36, 3] == 255))
        self.assertTrue(np.all(frame[4:12, 20, 3] == 50))
        self.assertTrue(np.all(frame[4:9, 36:40, 3] == 210))
        self.assertFalse(frame[40:].any())

    def test_typing_keeps_aha_marks(self):
        frames = sheets.normalize(sheets.read('typing'), 'typing')
        self.assertEqual(len(frames), 16)
        for i in (6, 10):
            r, g, b, a = np.asarray(frames[i]).transpose(2, 0, 1)
            gold = (a > 160) & (r > 210) & (g > 135) & (b < 100)
            self.assertGreater(np.count_nonzero(gold[:110, 180:]), 75)

    def test_all_walk_candidates_keep_the_same_baseline(self):
        for name in sheets.WALKS:
            with self.subTest(name=name):
                for frame in sheets.normalize(sheets.read(name), name):
                    self.assertEqual(frame.getbbox()[3], 254)
