"""Volume checks use isolated limbs, before hair, hands or dress can hide a pinch."""
import unittest

import check
import numpy as np
from limbs import stroke


class LimbTest(unittest.TestCase):
    def test_round_joint_keeps_width_even_when_folded(self):
        path = np.array([[30., 30.], [45., 85.], [64., 33.]])
        limb = stroke(path, (11, 10, 10))
        check.check_thickness(limb[..., 3], path, (20, 20, 20))
        self.assertTrue(np.all(limb[78:91, 40:51, 0] > .8), 'ink through the elbow')

    def test_detects_thin_joints_even_with_opaque_centre(self):
        for widths in ((20, 20, 20), (40, 36, 30)):
            path = np.array([[64., 40.], [64., 90.], [64., 140.]])
            limb = stroke(path, np.array(widths) / 2)
            check.check_thickness(limb[..., 3], path, widths)
            for i, (_, y) in enumerate(path.astype(int)):
                with self.subTest(widths=widths, joint=i):
                    alpha = limb[..., 3].copy()
                    alpha[y - 2:y + 3, 64 + int(widths[i] * .35):] = 0
                    with self.assertRaisesRegex(AssertionError, 'thin joint'):
                        check.check_thickness(alpha, path, widths)
