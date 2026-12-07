import json
import os
import socket
import subprocess
import sys
import tempfile
import time
import unittest
import uuid
from pathlib import Path

from hook_extended import (CaptureError, capture, cases, p95_ms, private_receiver,
                           set_flags, validate_wire, within_budget)


class HookExtendedTests(unittest.TestCase):
    def test_p95_budget(self):
        self.assertEqual(p95_ms(list(range(1000))), 949)
        self.assertIs(within_budget(4.0, 6.0), True)
        self.assertIs(within_budget(4.0, 6.001), False)
        with self.assertRaises(ValueError):
            p95_ms([])
        with tempfile.TemporaryDirectory() as directory, socket.socket(socket.AF_UNIX) as receiver:
            address = str(Path(directory) / "socket")
            receiver.bind(address)
            receiver.listen(1)
            receiver.settimeout(0.05)
            for script in ("pass", "import socket; s=socket.socket(socket.AF_UNIX); "
                           f"s.connect({address!r}); s.sendall(b'{{}}')"):
                with self.subTest(script=script), self.assertRaises(CaptureError):
                    capture(receiver, [sys.executable, "-c", script], b"{}", {})

    def test_wire_assertions(self):
        event = {
            "schema_version": "1.1",
            "event_id": "0a5bd8ea-83a8-4b6b-bbcc-028edcbf471f",
            "occurred_at": "2026-12-07T00:00:00.000Z",
            "payload": {"tool_category": None},
        }

        def line(value):
            return json.dumps(value, separators=(",", ":")).encode() + b"\n"

        baseline = line(event)
        changed = dict(event, event_id="bb91d481-2d53-4d19-b046-a08e09a7a4c7",
                       occurred_at="2026-12-07T00:00:01Z")
        validate_wire(baseline, line(changed), {})
        with self.assertRaises(CaptureError):
            validate_wire(baseline, baseline.replace(b'":"', b'": "'), {})
        hints = {"topic": "deploy", "keywords": ["thanks"]}
        enabled = dict(changed, schema_version="1.2", payload=changed["payload"] | hints)
        validate_wire(baseline, line(enabled), hints)
        with self.assertRaises(CaptureError):
            validate_wire(baseline, line(enabled), {})
        for invalid in (
            line(dict(enabled, payload=enabled["payload"] | {"prompt": "raw"})),
            line(enabled).replace(b'"topic":"deploy"', b'"topic":"raw","topic":"deploy"'),
        ):
            with self.assertRaises(CaptureError):
                validate_wire(baseline, invalid, hints)

    @unittest.skipUnless(os.environ.get("U2AC_WIRE_OLD") and os.environ.get("U2AC_WIRE_NEW"),
                         "set U2AC_WIRE_OLD/NEW to release binary directories under private Xvfb")
    def test_wire_matrix(self):
        old, new = (Path(os.environ[name]).resolve() for name in ("U2AC_WIRE_OLD", "U2AC_WIRE_NEW"))
        display = os.environ.get("DISPLAY", "")
        self.assertRegex(display, r"^:[1-9][0-9]*(?:\.\d+)?$")
        # One synthetic prompt across builds; the benchmark covers both provider adapters.
        raw, hints = next(cases("claude", "prompt"))
        payload = json.dumps(raw).encode()
        with private_receiver() as (listener, address):
            def emit(directory, enabled):
                set_flags(address, enabled)
                line, _ = capture(listener, [directory / "u2ac-hook", "--provider", "claude"],
                                  payload, os.environ | {"U2AC_SOCKET": str(address)})
                return line

            legacy, missing, enriched, restored = (emit(old, None), emit(new, None),
                                                    emit(new, True), emit(old, None))
        validate_wire(legacy, missing, {})
        validate_wire(legacy, enriched, hints)
        validate_wire(legacy, restored, {})
        v10 = json.loads(legacy)
        del v10["session_label"]
        v10["schema_version"] = "1.0"
        v10["event_id"] = str(uuid.uuid4())
        replay = json.dumps(v10).encode() + b"\n"

        with self.subTest(build="old"):
            self.check_ingress(old, [(missing, 1), (enriched, 1), (restored, 2)])
        with self.subTest(build="new"):
            self.check_ingress(new, [(legacy, 1), (enriched, 2)], replay=replay)

    def check_ingress(self, directory, checks, replay=None):
        with tempfile.TemporaryDirectory(prefix="u2ac-wire-", dir="/tmp") as profile:
            root = Path(profile)
            address = root / "ingress.sock"
            env = os.environ | {"HOME": profile, "U2AC_SOCKET": str(address),
                                "U2AC_PACK_DIR": str(Path("characters/test-pack").resolve()),
                                "GDK_BACKEND": "x11", "GTK_USE_PORTAL": "0",
                                "NO_AT_BRIDGE": "1", "GIO_USE_VFS": "local",
                                "XAUTHORITY": os.environ.get("XAUTHORITY", str(Path.home() / ".Xauthority"))}
            for name, subdir in (("XDG_CONFIG_HOME", "config"), ("XDG_DATA_HOME", "data"),
                                 ("XDG_CACHE_HOME", "cache"), ("XDG_RUNTIME_DIR", "run"),
                                 ("XDG_STATE_HOME", "state")):
                (root / subdir).mkdir(mode=0o700)
                env[name] = str(root / subdir)
            env.pop("WAYLAND_DISPLAY", None)
            if replay is not None:
                config = root / "config/io.u2ac.companion"
                config.mkdir(mode=0o700)
                enabled = {"prompt_topics": True, "shell_kinds": True}
                (config / "prefs.json").write_text(json.dumps(dict(features=enabled,
                                                                   feature_consents=enabled)))
            with subprocess.Popen([directory / "u2ac-companion"], env=env,
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL) as app:
                try:
                    for _ in range(900):
                        ready = address.is_socket() and (replay is None or address.with_name("features.json").is_file())
                        if ready or app.poll() is not None:
                            break
                        time.sleep(0.05)
                    self.assertTrue(ready, "desktop ingress did not become ready")
                    if replay is not None:
                        self.assertEqual(json.loads(address.with_name("features.json").read_bytes()),
                                         dict(schema_version=1, **enabled))

                    def event_count(line=b""):
                        with socket.socket(socket.AF_UNIX) as peer:
                            peer.settimeout(2)
                            peer.connect(str(address))
                            # Status is ordered behind validation of the event on this peer.
                            peer.sendall(line + b'{"query":"status"}\n')
                            with peer.makefile("rb") as response:
                                reply = json.loads(response.readline())
                            return reply["providers"]["claude"]["events"]

                    for line, expected in checks:
                        self.assertEqual(event_count(line), expected)
                    if replay is not None:
                        fixture = root / "legacy.jsonl"
                        fixture.write_bytes(replay)
                        run = subprocess.run([directory / "u2ac-replay", fixture, "--delay-ms", "0"],
                                             env=env, timeout=5, capture_output=True)
                        self.assertEqual(run.returncode, 0, "legacy replay failed")
                        for _ in range(100):
                            if event_count() == 3:
                                break
                            time.sleep(0.02)
                        self.assertEqual(event_count(), 3)
                finally:
                    app.terminate()
                    try:
                        app.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        app.kill()
