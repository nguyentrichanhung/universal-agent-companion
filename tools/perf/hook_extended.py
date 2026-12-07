#!/usr/bin/env python3
"""Measure release hooks against a private Unix receiver with synthetic input only."""

import argparse
import hashlib
import itertools
import json
import math
import os
import re
import socket
import subprocess
import tempfile
from contextlib import contextmanager
from pathlib import Path
from time import perf_counter_ns


class CaptureError(RuntimeError):
    pass


def p95_ms(samples_ms: list[float]) -> float:
    if not samples_ms or any(not math.isfinite(x) or x < 0 for x in samples_ms):
        raise ValueError("missing or invalid latency samples")
    return sorted(samples_ms)[math.ceil(len(samples_ms) * 0.95) - 1]


def within_budget(baseline_ms: float, candidate_ms: float) -> bool:
    return candidate_ms <= baseline_ms + 2.0


@contextmanager
def private_receiver():
    # Keep below the Unix socket path limit even when TMPDIR is long.
    with tempfile.TemporaryDirectory(prefix="u2ac-perf-", dir="/tmp") as directory:
        address = Path(directory) / "ingress.sock"
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as listener:
            listener.bind(str(address))
            address.chmod(0o600)
            listener.listen(1)
            listener.settimeout(1)
            yield listener, address


def set_flags(address: Path, enabled: bool | None):
    flags = address.with_name("features.json")
    flags.unlink(missing_ok=True)
    if enabled is not None:
        fd = os.open(flags, os.O_WRONLY | os.O_CREAT | os.O_EXCL, 0o600)
        with os.fdopen(fd, "w") as file:
            os.fchmod(file.fileno(), 0o600)
            json.dump(dict(schema_version=1, prompt_topics=enabled, shell_kinds=enabled), file)


def capture(listener, command, payload, env):
    # Each invocation emits one compact line that fits the socket buffer. Time
    # launch through exit; drain to EOF before the next invocation, outside timing.
    started = perf_counter_ns()
    try:
        result = subprocess.run(command, input=payload, capture_output=True, env=env, timeout=2)
    except (OSError, subprocess.TimeoutExpired):
        raise CaptureError("hook launch failed or timed out") from None
    elapsed_ms = (perf_counter_ns() - started) / 1_000_000
    if result.returncode or result.stdout or result.stderr:
        raise CaptureError("hook did not exit cleanly and silently")
    try:
        connection, _ = listener.accept()
        with connection:
            connection.settimeout(1)
            with connection.makefile("rb") as stream:
                line = stream.read(4097)
    except OSError:
        raise CaptureError("missing or incomplete socket capture") from None
    if not line.endswith(b"\n") or line.count(b"\n") != 1 or len(line) > 4096:
        raise CaptureError("expected exactly one complete event line")
    listener.setblocking(False)
    try:
        extra, _ = listener.accept()
    except BlockingIOError:
        pass
    else:
        extra.close()
        raise CaptureError("unexpected second connection")
    finally:
        listener.settimeout(1)
    return line, elapsed_ms


def parsed(line):
    def unique(pairs):
        fields = dict(pairs)
        if len(fields) != len(pairs):
            raise ValueError
        return fields

    try:
        value = json.loads(line, object_pairs_hook=unique)
        if not isinstance(value, dict):
            raise ValueError
        return value
    except (ValueError, UnicodeError):
        raise CaptureError("invalid event JSON") from None


def legacy_bytes(line):
    # Leave all formatting, field order, and the trailing newline untouched.
    for key, pattern in (
        (b"event_id", rb"[0-9a-f]{8}(?:-[0-9a-f]{4}){3}-[0-9a-f]{12}"),
        (b"occurred_at", rb"[0-9]{4}-[0-9]{2}-[0-9]{2}T[0-9:.]+(?:Z|\+00:00)"),
    ):
        line, replaced = re.subn(rb'("' + key + rb'":")' + pattern + rb'(")', rb"\1*\2", line)
        if replaced != 1:
            raise CaptureError("missing or malformed sampled identity/timestamp")
    return line


def validate_wire(baseline, candidate, hints):
    old = parsed(baseline)
    if old.get("schema_version") != "1.1" or set(old.get("payload", {})) != {"tool_category"}:
        raise CaptureError("baseline is not a legacy event")
    if not hints:
        if legacy_bytes(baseline) != legacy_bytes(candidate):
            raise CaptureError("legacy wire bytes changed")
        return
    new = parsed(candidate)
    legacy_bytes(candidate)  # Check sampled fields before excluding their values.
    expected = old | dict(schema_version="1.2", payload=old["payload"] | hints)
    expected.update(event_id=new["event_id"], occurred_at=new["occurred_at"])
    if new != expected:
        raise CaptureError("enabled event differs from the allowed typed hint envelope")


def cases(provider, path):
    """Return ordinary and max-prefix cases, with exact expected hints."""
    common = dict(session_id="perf-session", turn_id="perf-turn", cwd="/synthetic/perf")
    if path == "prompt":
        for text in ("cảm ơn, deploy", "cảm ơn, deploy " + "z" * 4096):
            yield common | dict(hook_event_name="UserPromptSubmit", prompt=text), {
                "topic": "deploy", "keywords": ["thanks"],
            }
    else:
        common |= dict(hook_event_name="PreToolUse", tool_use_id="perf-tool",
                       tool_name="Bash" if provider == "claude" else "shell")
        for command, kind in (("git diff", "review"), ("docker ps " + "z" * 1024, "deploy")):
            yield common | dict(tool_input={"command": command}), {"tool_kind": kind}


def validate_baseline(line, provider, path):
    def short_hash(text):
        return hashlib.sha256(text.encode()).hexdigest()[:16]

    shell = path == "shell"
    expected = dict(schema_version="1.1", event_id="*", provider=provider, host_id="local",
                    session_id=short_hash("perf-session"),
                    turn_id=short_hash("perf-turn") if provider == "codex" else None,
                    tool_call_id=short_hash("perf-tool") if shell else None,
                    event="tool.started" if shell else "turn.started", occurred_at="*",
                    payload={"tool_category": "shell" if shell else None}, session_label="perf")
    if parsed(legacy_bytes(line)) != expected:
        raise CaptureError("baseline differs from the allowed legacy envelope")


def benchmark(baseline, candidate, runs):
    failed = False
    with private_receiver() as (listener, address):
        for provider, path in itertools.product(("claude", "codex"), ("prompt", "shell")):
            print(f"{provider} {path} (n={runs} per comparison)", flush=True)
            env = os.environ | {"U2AC_SOCKET": str(address)}
            inputs = [(json.dumps(raw, ensure_ascii=False).encode(), hints)
                      for raw, hints in cases(provider, path)]

            def invoke(binary, index):
                return capture(listener, [binary, "--provider", provider], inputs[index][0], env)

            set_flags(address, None)
            reference = [invoke(baseline, i)[0] for i in range(len(inputs))]
            for i, line in enumerate(reference):
                validate_baseline(line, provider, path)
                validate_wire(line, invoke(candidate, i)[0], {})

            stats = []
            for binary, enabled in ((baseline, None), (candidate, False), (candidate, True)):
                set_flags(address, enabled)
                samples = []
                for step in range(-20, runs):
                    i = step % len(inputs)
                    line, ms = invoke(binary, i)
                    validate_wire(reference[i], line, inputs[i][1] if enabled else {})
                    if step >= 0:
                        samples.append(ms)
                stats.append(p95_ms(samples))
            old, off, on = stats
            passed = within_budget(old, on)
            failed |= not passed
            print(f"  p95 ms: baseline={old:.3f} current-off={off:.3f} current-on={on:.3f}; "
                  f"on−baseline={on - old:+.3f} ms {'PASS' if passed else 'FAIL'}", flush=True)
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", type=Path, required=True)
    parser.add_argument("--candidate", type=Path, required=True)
    parser.add_argument("--runs", type=int, default=1000)
    args = parser.parse_args()
    if args.runs < 1:
        parser.error("--runs must be positive")
    try:
        return benchmark(args.baseline.resolve(), args.candidate.resolve(), args.runs)
    except CaptureError as error:
        parser.exit(1, f"capture failed: {error}\n")


if __name__ == "__main__":
    raise SystemExit(main())
