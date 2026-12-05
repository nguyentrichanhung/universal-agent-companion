import unittest
import perf
import io
from contextlib import redirect_stdout
from unittest.mock import patch


class PerformanceTests(unittest.TestCase):
    def test_process_tree_includes_webkit_and_excludes_other_processes(self):
        rows = perf.parse_ps(''' 10 1 100 00:01 Mon Jan  1 00:00:00 2024
 11 10 200 00:02 Mon Jan  1 00:00:01 2024
 12 11 300 00:03 Mon Jan  1 00:00:02 2024
 13 1 900 00:10 Mon Jan  1 00:00:03 2024''')
        tree = perf.descendants(rows, 10)
        self.assertEqual(set(tree), {10, 11, 12})
        self.assertEqual(sum(rows[pid][1] for pid in tree), 600)
        self.assertEqual(perf.cpu_seconds('1-02:03:04'), 93784)

    def test_state_log_does_not_claim_frame_latency(self):
        self.assertEqual(perf.state_line('STATE waiting source=live'), ('waiting', 'live'))
        self.assertIsNone(perf.state_line('STATE project_canary source=live'))
        self.assertIsNone(perf.state_line('PACK source=bundled waiting=direct'))
        self.assertIsNone(perf.state_line('STATE waiting source=live extra=private'))

    def test_sample_near_cpu_threshold_is_inconclusive(self):
        snapshots = [{10: (1, 100, 0, 'start')}, {10: (1, 100, 1, 'start')}]
        output = io.StringIO()
        with patch.object(perf, 'snapshot', side_effect=snapshots), \
             patch.object(perf.time, 'monotonic', side_effect=[0, 0, 0, 60, 60]), \
             patch.object(perf.time, 'sleep'), redirect_stdout(output):
            perf.sample(10, 60, 60)
        self.assertIn('CPU_idle=inconclusive', output.getvalue())

    def test_ram_strict_decimal_byte_boundary(self):
        self.assertEqual(perf.ram_verdict(149_999_999), 'pass')
        self.assertEqual(perf.ram_verdict(150_000_000), 'fail')
        self.assertEqual(perf.ram_verdict(152_043_520), 'fail')


if __name__ == '__main__':
    unittest.main()
