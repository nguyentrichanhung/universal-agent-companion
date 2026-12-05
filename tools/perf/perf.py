#!/usr/bin/env python3
"""Sample an existing process tree or timestamp the app's STATE lines."""
import argparse
import os
import re
import statistics
import subprocess
import sys
import time


def cpu_seconds(value):
    days, sep, clock = value.partition('-')
    if not sep:
        clock, days = days, '0'
    acc = 0.0
    for part in clock.split(':'):
        acc = acc * 60 + float(part)
    return int(days) * 86400 + acc


def parse_ps(text):
    result = {}
    for line in text.splitlines():
        pid, parent, rss, cpu, started = line.split(None, 4)
        resolution = 10 ** -len(cpu.rsplit('.', 1)[1]) if '.' in cpu else 1.0
        result[int(pid)] = (int(parent), int(rss), cpu_seconds(cpu), started, resolution)
    return result


def descendants(rows, root):
    found = {root} if root in rows else set()
    while True:
        more = {pid for pid, row in rows.items() if row[0] in found} - found
        if not more:
            return found
        found.update(more)


STATES = frozenset('idle greet processing planning working coding reading searching terminal testing waiting completed error interrupted sleeping multi_agent unknown disconnected'.split())


def state_line(line):
    match = re.fullmatch(r'STATE ([a-z_]+) source=(live|preview|demo)', line.strip())
    return match.groups() if match and match[1] in STATES else None


# Processes seen by `ps` that exited before their counters could be read.
DROPPED = 0

def snapshot(root):
    global DROPPED
    command = ['ps', '-axo', 'pid=,ppid=,rss=,time=,lstart=']
    process = subprocess.Popen(command, stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
    output, error = process.communicate()
    if process.returncode:
        raise subprocess.CalledProcessError(process.returncode, command, output, error)
    rows = parse_ps(output)
    rows.pop(process.pid, None)
    if root not in rows:
        raise RuntimeError('root process is not running')
    tree = {pid: rows[pid] for pid in descendants(rows, root)}
    if sys.platform.startswith('linux'):
        hz = os.sysconf('SC_CLK_TCK')
        for pid, row in list(tree.items()):
            try:
                with open(f'/proc/{pid}/stat') as f:
                    fields = f.read().rsplit(')', 1)[1].split()
            except (FileNotFoundError, ProcessLookupError):
                if pid == root:
                    raise RuntimeError('root process is not running')
                # Exited after `ps`: its CPU time is unknown, so the sampler must not pass.
                del tree[pid]
                DROPPED += 1
                continue
            tree[pid] = (int(fields[1]), row[1],
                         (int(fields[11]) + int(fields[12])) / hz,
                         fields[19], 2 / hz)
    return tree


def ram_verdict(mean_bytes):
    return 'pass' if mean_bytes < 150_000_000 else 'fail'


def sample(root, duration, interval, limit=1.0):
    dropped = DROPPED
    previous = snapshot(root)
    start = last = time.monotonic()
    rss = [sum(row[1] for row in previous.values()) / 1024]
    cpu = 0.0
    uncertainty = sum(row[4] if len(row) > 4 else 1 for row in previous.values())
    identities = {(pid, row[3]) for pid, row in previous.items()}
    root_identity = previous[root][3]
    lost = False
    while time.monotonic() - start < duration:
        time.sleep(min(interval, max(0, duration - (time.monotonic() - start))))
        current = snapshot(root)
        now = time.monotonic()
        if current[root][3] != root_identity:
            raise RuntimeError('root process identity changed')
        # A child that exits between samples takes its unseen CPU time with it.
        lost |= any(pid not in current or current[pid][3] != old[3] for pid, old in previous.items())
        for pid, row in current.items():
            old = previous.get(pid)
            identity = (pid, row[3])
            if not old and identity in identities:
                raise RuntimeError('process reappeared after leaving the tree')
            if old and old[3] == row[3]:
                cpu += max(0, row[2] - old[2])
            else:
                cpu += row[2]
            if identity not in identities:
                uncertainty += row[4] if len(row) > 4 else 1
                identities.add(identity)
        rss.append(sum(row[1] for row in current.values()) / 1024)
        previous, last = current, now
    lost |= DROPPED != dropped
    elapsed = last - start
    low = 100 * max(0, cpu - uncertainty) / elapsed
    high = 100 * (cpu + uncertainty) / elapsed
    verdict = 'fail' if low >= limit else 'inconclusive' if lost or high >= limit else 'pass'
    print(f'samples={len(rss)} seconds={elapsed:.2f} RSS_MiB_mean={statistics.mean(rss):.2f} RSS_MiB_min={min(rss):.2f} RSS_MiB_max={max(rss):.2f} RAM_mean={ram_verdict(statistics.mean(rss) * 1024 * 1024)} CPU_percent={100*cpu/elapsed:.2f} CPU_percent_range=[{low:.2f},{high:.2f}] CPU_limit={limit:g} CPU_verdict={verdict} child_exited={str(lost).lower()}')


def main():
    parser = argparse.ArgumentParser()
    sub = parser.add_subparsers(dest='command', required=True)
    tree = sub.add_parser('tree')
    tree.add_argument('pid', type=int)
    tree.add_argument('--duration', type=float, default=60)
    tree.add_argument('--interval', type=float, default=1)
    tree.add_argument('--workload', choices=['idle', 'animation'], required=True, help='CPU target: idle < 1%%, animation < 5%%')
    sub.add_parser('states')
    args = parser.parse_args()
    if args.command == 'tree':
        if args.pid <= 0 or args.duration <= 0 or args.interval <= 0:
            parser.error('pid, duration and interval must be positive')
        sample(args.pid, args.duration, args.interval, 1.0 if args.workload == 'idle' else 5.0)
    else:
        print('STATE lines are not ingress or visible-frame timestamps; latency cannot be computed.', file=sys.stderr)
        for line in sys.stdin:
            state = state_line(line)
            if state:
                print(f'{time.monotonic_ns()} STATE {state[0]} source={state[1]}', flush=True)


if __name__ == '__main__':
    try:
        main()
    except (OSError, subprocess.CalledProcessError, RuntimeError, ValueError) as error:
        sys.exit(str(error))
