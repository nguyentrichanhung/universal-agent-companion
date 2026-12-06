import unittest
import perf
import io
from contextlib import redirect_stdout
from unittest import mock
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
        self.assertIn('CPU_verdict=inconclusive', output.getvalue())

    def run_samples(self, snapshots, limit=1.0):
        output = io.StringIO()
        ticks = iter([0] + [x for n in range(1, len(snapshots)) for x in (n - 1, n - 1, n)] + [len(snapshots) - 1])
        with patch.object(perf, 'snapshot', side_effect=snapshots), \
             patch.object(perf.time, 'monotonic', side_effect=lambda: next(ticks)), \
             patch.object(perf.time, 'sleep'), redirect_stdout(output):
            perf.sample(10, len(snapshots) - 1, 1, limit)
        return output.getvalue()

    def test_idle_one_second_samples_pass(self):
        output = self.run_samples([{10: (1, 100, 0, 'start', .01)}] * 61)
        self.assertIn('CPU_verdict=pass', output)

    def test_borderline_one_second_samples_inconclusive(self):
        snapshots = [{10: (1, 100, n / 100, 'start', .01)} for n in range(61)]
        self.assertIn('CPU_verdict=inconclusive', self.run_samples(snapshots))

    def linux_snapshot(self, missing):
        ps = '10 1 100 00:00 Mon Jan  1 00:00:00 2024\n11 10 100 00:00 Mon Jan  1 00:00:00 2024'
        stat = '10 (test) S 1 ' + ' '.join(['0'] * 20)
        process = mock.Mock(pid=99, returncode=0)
        process.communicate.return_value = (ps, '')
        def fake_open(path, *args, **kwargs):
            if path == f'/proc/{missing}/stat':
                raise FileNotFoundError(path)
            return mock.mock_open(read_data=stat)()
        with patch.object(perf.sys, 'platform', 'linux'), \
             patch.object(perf.subprocess, 'Popen', return_value=process), \
             patch('builtins.open', side_effect=fake_open):
            return perf.snapshot(10)

    def test_child_exiting_after_ps_is_counted_as_lost(self):
        before = perf.DROPPED
        self.assertEqual(set(self.linux_snapshot(11)), {10})
        self.assertEqual(perf.DROPPED, before + 1)

    def test_root_exiting_after_ps_reports_not_running(self):
        with self.assertRaisesRegex(RuntimeError, 'root process is not running'):
            self.linux_snapshot(10)

    def test_dropped_child_during_sampling_never_passes(self):
        root = {10: (1, 100, 0, 'root', .0001)}
        calls = iter(range(61))
        def snap(_):
            if next(calls) == 30:
                perf.DROPPED += 1
            return root
        output = io.StringIO()
        ticks = iter([0] + [x for n in range(1, 61) for x in (n - 1, n - 1, n)] + [60])
        with patch.object(perf, 'snapshot', side_effect=snap), \
             patch.object(perf.time, 'monotonic', side_effect=lambda: next(ticks)), \
             patch.object(perf.time, 'sleep'), redirect_stdout(output):
            perf.sample(10, 60, 1)
        self.assertIn('CPU_verdict=inconclusive', output.getvalue())

    def test_exited_child_makes_pass_inconclusive(self):
        root = (1, 100, 0, 'root', .01)
        snapshots = [{10: root, 11: (10, 100, 0, 'child', .01)}] + [{10: root}] * 60
        output = self.run_samples(snapshots)
        self.assertIn('CPU_verdict=inconclusive', output)
        self.assertIn('child_exited=true', output)

    def test_animation_limit_is_five_percent(self):
        def steady(pct):
            return [{10: (1, 100, n * pct / 100, 'start', .0001)} for n in range(61)]
        self.assertIn('CPU_verdict=pass', self.run_samples(steady(3), 5.0))
        self.assertIn('CPU_verdict=fail', self.run_samples(steady(3), 1.0))
        self.assertIn('CPU_verdict=fail', self.run_samples(steady(5.5), 5.0))

    def test_reused_child_is_counted(self):
        output = self.run_samples([
            {10: (1, 100, 0, 'root', .01), 11: (10, 100, 0, 'old', .01)},
            {10: (1, 100, 0, 'root', .01), 11: (10, 100, .5, 'new', .01)},
        ])
        self.assertIn('CPU_percent=50.00', output)

    def test_reappearing_process_aborts_instead_of_double_counting(self):
        root = (1, 100, 0, 'root', .01)
        child = (10, 100, .5, 'child', .01)
        with self.assertRaisesRegex(RuntimeError, 'process reappeared'):
            self.run_samples([{10: root, 11: child}, {10: root},
                              {10: root, 11: child}])

    def test_reused_root_aborts(self):
        with self.assertRaisesRegex(RuntimeError, 'root process identity'):
            self.run_samples([{10: (1, 100, 0, 'old', .01)},
                              {10: (1, 100, 0, 'new', .01)}])

    def test_snapshot_excludes_its_own_ps_process(self):
        ps = '10 1 100 00:00 Mon Jan  1 00:00:00 2024\n11 10 100 00:00 Mon Jan  1 00:00:00 2024'
        stat = '10 (test) S 1 ' + ' '.join(['0'] * 20)
        process = mock.Mock(pid=11, returncode=0)
        process.communicate.return_value = (ps, '')
        with patch.object(perf.sys, 'platform', 'linux'), \
             patch.object(perf.subprocess, 'Popen', return_value=process), \
             patch('builtins.open', mock.mock_open(read_data=stat)):
            self.assertEqual(set(perf.snapshot(10)), {10})

    def test_ram_strict_decimal_byte_boundary(self):
        self.assertEqual(perf.ram_verdict(149_999_999), 'pass')
        self.assertEqual(perf.ram_verdict(150_000_000), 'fail')
        self.assertEqual(perf.ram_verdict(152_043_520), 'fail')


if __name__ == '__main__':
    unittest.main()
