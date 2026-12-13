import unittest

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

    def test_imports_all_owner_cells_and_preserves_hop(self):
        frames = sheets.lion_frames(sheets.idle_frame())
        self.assertEqual(len(frames), 64)
        self.assertEqual(np.flatnonzero(np.asarray(frames[30])[..., 3].any(axis=1))[-1], 243)
        self.assertNotEqual(frames[15].tobytes(), frames[16].tobytes())
        self.assertTrue(all(frames[i].tobytes() == frames[0].tobytes() for i in (62, 63)))

    def test_all_walk_candidates_keep_the_same_baseline(self):
        for name in sheets.WALKS:
            with self.subTest(name=name):
                for frame in sheets.normalize(sheets.read(name), name):
                    self.assertEqual(frame.getbbox()[3], 254)
