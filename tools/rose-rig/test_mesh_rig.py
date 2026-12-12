"""Math and texture coverage regressions for the offline mesh rig."""
import unittest

import numpy as np
from mesh_rig import Mesh, affine, joint_weights, limb, skin, spring


class MeshRigTest(unittest.TestCase):
    def test_skinning_blends_joint_and_pins_ends(self):
        points = np.array([[0., 0.], [5., 0.], [10., 0.]])
        matrices = np.array([[[1., 0., 0.], [0., 1., 0.]], [[1., 0., 0.], [0., 1., 4.]]])
        weights = joint_weights(points[:, 0], [5], 4)
        expected = [[0, 0], [5, 2], [10, 4]]
        np.testing.assert_allclose(skin(points, weights, matrices), expected)
        np.testing.assert_allclose(skin(points, weights, [matrices[0], affine((0, 0), offset=(0, 4))]), expected)

    def test_limb_reaches_grip_and_selects_elbow_side(self):
        for side in [-1, 1]:
            elbow = limb((0, 0), (6, 0), 5, 5, side)
            np.testing.assert_allclose(elbow, [3, 4 * side])
        np.testing.assert_allclose(limb((0, 0), (14, 0), 5, 5, 1), [7, 0])

    def test_spring_lags_overshoots_and_settles(self):
        position = velocity = 0.
        values = []
        for _ in range(240):
            position, velocity = spring(position, velocity, 1., 12., .65, 1 / 24)
            values.append(position)
        self.assertTrue(0 < values[0] < 1)
        self.assertGreater(max(values), 1.01)
        self.assertAlmostEqual(position, 1.)
        self.assertAlmostEqual(velocity, 0.)

    def test_triangle_rasterizer_leaves_no_internal_cracks(self):
        texture = np.zeros((80, 80, 4), dtype=np.float32)
        texture[9:60, 10:52] = [0.8, 0.4, 0.2, 1.]
        mesh = Mesh(texture, lambda xy: joint_weights(xy[:, 1], [30], 13))
        moved = np.zeros_like(texture)
        mesh.draw(moved, [[[1, 0, 1], [.12, 1, 0]], [[1, 0, 10], [0, 1, 0]]])
        np.testing.assert_allclose(moved[18:52, 24:49, 3], 1.)
        self.assertEqual(moved[5, 5, 3], 0.)

    def test_fold_does_not_overwrite_solid_texture_with_transparent_collar(self):
        texture = np.zeros((48, 56, 4), dtype=np.float32)
        texture[8:40, 8:38] = [0.8, 0.4, 0.2, 1.]
        mesh = Mesh(texture, lambda xy: joint_weights(xy[:, 0], [24], 2), pitch=5)
        bind = [[1, 0, 0], [0, 1, 0]]
        folded = [[-1, 0, 48], [0, 1, 0]]
        for triangles in (mesh.triangles, mesh.triangles[::-1]):
            mesh.triangles = triangles
            moved = np.zeros_like(texture)
            mesh.draw(moved, [bind, folded])
            np.testing.assert_allclose(moved[12:36, 9:20, 3], 1.)
