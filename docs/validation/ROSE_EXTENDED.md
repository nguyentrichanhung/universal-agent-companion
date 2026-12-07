# Rose extended features — release validation

Run date: 2026-12-07. Shared Ubuntu 22.04.5 x86-64 host, Linux
`5.15.0-204-generic`, Xeon Gold 6230 (40 logical CPUs), 125 GiB RAM,
WebKitGTK 4.1 `2.50.4`. Pre-Group-4 baseline `5d092dd`, candidate code
`10869e4` plus Task 12 and the audio URL fix, U2AC `0.2.0`. Desktop smoke
checks used separate HOME/XDG/socket directories, private Xvfb and synthetic
input. No real desktop, account, system packages or user profile changed. Packaging,
wire checks and playback checks have separate results below.

| Check | Result | Evidence / scope |
|---|---|---|
| Build, lint, unit and integration gate | Pass | 485 Rust tests (4 designated ignored), 307 workspace Vitest tests, 2 explicit desktop notice tests, 10 voice pytest tests (9 subtests); desktop TypeScript/Vite build and typechecks passed. |
| Missing/truncated capture, exact `1.1` bytes, typed hint allowlist | Pass | `python3 -m unittest discover -s tools/perf -p 'test_hook_extended.py'`; missing/partial socket captures rejected, duplicate keys rejected, p95 boundary tested. |
| Old hook → new app (`1.1`); new hook with missing flags → old app (`1.1`) | Pass (isolated ingress) | Actual binaries, private Unix sockets, desktop ingress status counters. See matrix command below. |
| Both switches enabled, new hook → new app (`1.2`); old app rejects the same `1.2` | Pass (isolated ingress) | New app published true/true from seeded disposable prefs; status incremented on the new app and did not increment on the old app. |
| Restore the old hook (`1.1`); replay `1.0` → new app | Pass (isolated ingress); **pending owner** (provider reinstall) | Switching the emitter back to the compiled old hook incremented the old app's count. New `u2ac-replay` replayed the generated `1.0` fixture to the new app. This did not run `u2ac-setup install` with real providers. |
| Hook performance (12,000 measured calls) | Pass (observed); **pending owner** (exclusive session) | [Workloads, command, p95 and deltas](PERFORMANCE.md#rose-nhóm-4--chi-phí-hook-opt-in). |
| Enabled live Claude/Codex: prompts, tools, pose/voice, reward and badge; all-off fallback | **pending owner** | Real provider sessions and UI checklist below; wire fixtures are not live providers. |
| Weather hidden, stale or disabled | Pass (automated); **pending owner** (live) | Rust mock-transport polling, invalidation and stale-ticket tests; targeted private-Xvfb Tauri delivery test passed (main only). Run the live city/visibility checklist below. |
| Weather disabled, app and descendant network trace | Pass (private debug run); **pending owner** (installed release) | Full 600 s trace with WebKit descendants; zero traced Internet-family sockets/addresses. |
| Ubuntu package dependency metadata | Pass (built artifact); **pending owner** (system install) | `dpkg-deb -f` verified the dependency in the rebuilt `.deb`; no system installation performed. |
| Local mono MP3 + missing codec | Pass (standalone WebKitGTK); **pending owner** (fresh VM package-only baseline) | Synthetic 1 s/440 Hz MP3, 24 kHz mono 48 kb/s. Real WebKitGTK playback reached `ended`, zero player errors with a private null sink. With the MP3 decoders excluded from the test process's registry, two start requests produced one failure callback from the actual `createVoicePlayer`. The first standalone harness attempt failed with `NotAllowedError`; setting the WebKit website autoplay policy to Allow, as Wry does, fixed the probe. This is not a clean VM, not the Tauri asset protocol, and not proof of installed playback. |
| Candidate `.deb` local MP3 (`asset://`) | **Mixed / provisional** (extracted release); fresh install **pending owner** | Query-free asset URLs fixed the filename error. The original fixture produced PCM on retry but several post-fix runs opened the asset and captured silence. See the repeat-run conditions below. |
| macOS WKWebView local MP3 | **pending owner** | Not run; check with the same fixture, no added macOS dependency. |
| Approved Rose voice on a freshly installed `.deb` | **pending owner** | The extracted release delivered PCM for five approved lines across both addresses; a fresh VM install and human listening/UI gate are still required. |

## Reproduce release checks

From a checkout with Node/Rust and project Linux build dependencies. Keep
both builds' binary directories; never replace the test baseline in place.
The archive command avoids changing the branch under test.

```sh
BASE=5d092dd
mkdir -p .qa/rose-old
(git archive "$BASE" | tar -xf - -C .qa/rose-old)
(cd .qa/rose-old && export CARGO_TARGET_DIR="$PWD/target" &&
  npm ci --no-audit --no-fund --loglevel=error && npm run build -w @u2ac/desktop &&
  cargo build --locked --release -p u2ac-hook-bridge -p u2ac-setup -p u2ac-desktop)
export OLD_BIN="$PWD/.qa/rose-old/target/release" NEW_BIN="$PWD/target/release"
export CARGO_TARGET_DIR="$PWD/target"
cargo build --locked --release -p u2ac-hook-bridge -p u2ac-character-pack -p u2ac-setup
for bin in u2ac-hook u2ac-setup u2ac-pack; do
  cp "$NEW_BIN/$bin" "$NEW_BIN/$bin-x86_64-unknown-linux-gnu"
done
npm run tauri -w @u2ac/desktop -- build --bundles deb \
  --config '{"bundle":{"externalBin":["../../../target/release/u2ac-hook","../../../target/release/u2ac-setup","../../../target/release/u2ac-pack"]}}' \
  -- --locked
DEB="$NEW_BIN/bundle/deb/U2AC_0.2.0_amd64.deb"
dpkg-deb -f "$DEB" Package Version Architecture Depends
U2AC_WIRE_OLD="$OLD_BIN" U2AC_WIRE_NEW="$NEW_BIN" dbus-run-session -- xvfb-run -a -n 130 \
  python3 -m unittest discover -s tools/perf -p 'test_hook_extended.py' -v
# Owner: rerun on a quiet, exclusive host without builds or other workload.
python3 tools/perf/hook_extended.py --baseline "$OLD_BIN/u2ac-hook" \
  --candidate "$NEW_BIN/u2ac-hook" --runs 1000
```

The rebuilt `U2AC_0.2.0_amd64.deb` (`u2ac`, `0.2.0`, `amd64`;
SHA-256 `85e080a6d3ef31c1689f5336086a1dea07f3a0095a11cadf7693040df635ff8e`)
reported:

```text
Depends: gstreamer1.0-plugins-good, libayatana-appindicator3-1, libwebkit2gtk-4.1-0, libgtk-3-0
```

`dpkg-deb -x` found the app, hook, setup and pack CLI under `usr/bin` and
`usr/lib/U2AC/gstreamer-1.0/libgsttauriasset.so`. The host's pre-existing
`gstreamer1.0-plugins-good` (`1.20.3-0ubuntu1.12`) exposed `mpg123audiodec`
via `gst-inspect-1.0`; this host already had other decoders and cannot be
used as the dependency-only baseline.

### Clean package baseline and after (pending owner)

Build the pre-dependency `.deb` using the same recipe on `10869e4`, which
already contains the playback code, and save it as `OLD_DEB`. On a clean
Ubuntu 22.04 VM snapshot with a working sound sink, install only the old
package and dependencies, check the fixture, then revert the VM snapshot
and repeat with `DEB`. Record the first actual failure, or note that it
played before the change. Do not preinstall codecs; installing the
inspection tool is a **separate** diagnostic step after the playback test.

```sh
D="$OLD_DEB"  # use D="$DEB" on the reverted candidate VM
sudo apt-get install --no-install-recommends "$D"
dpkg-deb -f "$D" Package Version Architecture Depends
dpkg-query -W 'gstreamer1.0-*' > gst-packages.txt
# After trying playback (install this only for diagnosis):
sudo apt-get install --no-install-recommends gstreamer1.0-tools
gst-inspect-1.0 mpg123audiodec
```

Create and transfer the fixture from the **build machine**, not by adding
FFmpeg to the minimal VM. A normal install uses `gstreamer1.0-plugins-good`
for `mpg123audiodec`; no other decoder dependency was added.

```sh
mkdir -p .qa/audio-fixture
cp -R characters/test-pack/. .qa/audio-fixture/
mkdir -p .qa/audio-fixture/voice/{anh,chi}
ffmpeg -v error -f lavfi -i sine=frequency=440:duration=1 -ar 24000 -ac 1 \
  -c:a libmp3lame -b:a 48k .qa/audio-fixture/voice/anh/tone.mp3
cp .qa/audio-fixture/voice/{anh,chi}/tone.mp3
python3 - <<'PY'
from pathlib import Path
import json
p = Path('.qa/audio-fixture')
m = json.loads((p / 'manifest.json').read_bytes())
m.update(id='audio-fixture', dialogue={'file': 'dialogue.vi.json', 'lang': 'vi'})
(p / 'manifest.json').write_text(json.dumps(m))
(p / 'dialogue.vi.json').write_text(json.dumps({
    'schema_version': '1.0', 'address': {'default': 'anh', 'choices': ['anh', 'chị']},
    'lines': {'work.start': [{'text': 'Thử âm thanh', 'audio': {
        'anh': 'voice/anh/tone.mp3', 'chị': 'voice/chi/tone.mp3'}}],
        'work.success': [{'text': 'Dòng không có âm thanh'}]},
}, ensure_ascii=False))
PY
```

In a disposable desktop account/profile, run
`U2AC_PACK_DIR=/abs/path/to/audio-fixture /usr/bin/u2ac-companion` on Linux
or `U2AC_PACK_DIR=/abs/path/to/audio-fixture /Applications/U2AC.app/Contents/MacOS/u2ac-companion`
on macOS. In the app, accept **Đọc thoại thành tiếng**, set **Nói nhiều**
and use daytime outside quiet hours. From the same isolated environment,
run the matching hook (`/usr/bin/u2ac-hook` on Linux,
`/Applications/U2AC.app/Contents/MacOS/u2ac-hook` on macOS):

```sh
printf '%s\n' '{"hook_event_name":"UserPromptSubmit","session_id":"audio-fixture","prompt":"synthetic"}' \
  | "$HOOK" --provider claude
```

Confirm the text bubble and a single audible tone. Restart or wait out speech
cooldown before retrying. In a throwaway VM copy without an MP3 decoder,
trigger two eligible voiced bubbles; ensure the fixed failure message occurs
only once and the text still shows. The standalone probe here used a
process-only `GST_PLUGIN_SYSTEM_PATH_1_0` and fresh `GST_REGISTRY`, excluding
`libgstmpg123`, `libgstlibav` and `libgstflump3dec`, not package removal.

### Original packaged Linux audio failure (before fix round 1)

Ran the extracted candidate executable under private Xvfb with the synthetic
fixture and voice enabled in the test prefs. The synthetic prompt advanced to
`STATE processing source=live`; the WebKitGTK pipeline requested the versioned
snapshot clip `asset://localhost/…/tone.mp3?v=1`. The bundled `tauriasset`
plugin (`0.0.2-17eb91d+`) decoded the URL to a file path ending in
`tone.mp3?v=1`, and the pipeline failed before playback. A private PulseAudio
sink monitor recorded 152,262 samples, peak 0. The MP3 decoder is present;
adding more decoders cannot fix a nonexistent filename. The package dependency
is still needed, but it does not make this release playable by itself.

Reproduced against the **bundled** plugin outside WebKitGTK, holding the
fixture and decoder constant:

```sh
mkdir -p .qa/deb-audio
dpkg-deb -x "$DEB" .qa/deb-audio
export GST_PLUGIN_PATH="$PWD/.qa/deb-audio/usr/lib/U2AC/gstreamer-1.0"
export GST_REGISTRY="$PWD/.qa/deb-audio/registry.bin"
URI=$(python3 -c 'import sys, urllib.parse; print("asset://localhost/" + urllib.parse.quote(sys.argv[1], safe=""))' \
  "$PWD/.qa/audio-fixture/voice/anh/tone.mp3")
strace -f -e openat gst-launch-1.0 -q uridecodebin "uri=$URI" ! audioconvert ! fakesink
strace -f -e openat gst-launch-1.0 -q uridecodebin "uri=$URI?v=1" ! audioconvert ! fakesink
```

Without the query: `openat(…/tone.mp3)` succeeds, exit 0. With the query:
`openat(…/tone.mp3?v=1) = -1 ENOENT`, exit 255. The follow-up fix omits the
query for voice URLs; each snapshot already has a unique directory. Image
cache-busting and the asset allowlist are unchanged. See the fix-round
results below.

### Live providers and weather (pending owner)

Use a fresh test account with provider access, an isolated profile and a
scratch Git repository. Do not capture raw provider events or paste real
prompts, commands or project paths into evidence. Start the installed app,
then run the installed setup and open each CLI from that profile:

```sh
P=$(mktemp -d)
export HOME="$P/home" XDG_CONFIG_HOME="$P/config" XDG_DATA_HOME="$P/data"
export XDG_CACHE_HOME="$P/cache" XDG_STATE_HOME="$P/state" CODEX_HOME="$P/codex"
export U2AC_SOCKET="$P/socket/ingress.sock"
install -d -m 0700 "$HOME" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" \
  "$XDG_STATE_HOME" "$CODEX_HOME" "$P/socket" "$P/project"
(cd "$P/project" && git init -q)
u2ac-companion &
u2ac-setup install
u2ac-setup status
# Separate interactive sessions from "$P/project", with disposable logins:
(cd "$P/project" && claude)
(cd "$P/project" && codex)  # use /hooks and approve the U2AC hooks
```

1. Verify defaults off and Cancel has no effect. Enable both hook switches
   individually and read their first-enable notices. Submit `cảm ơn`, `lỗi`,
   `deploy` in each CLI; have each run `git diff` and `docker ps` in the
   scratch project (the Docker check can fail if no test daemon is available;
   observe start independently from command outcome). Note poses/speech and
   that a thanks prompt awards progress once, not once per keyword.
2. Enable weather and search `Hà Nội` in Sổ tay; select the intended result.
   Check only the visible character effects, never over the badge. Hide and
   show, switch city while a forecast is pending, then disable/close while
   a search is pending. No stale result or effect should reappear.
3. Disable all four; retry and check pre-feature poses/presentation, no
   keyword reward, weather or voice, with basic events still accepted.
4. Exit the new app, clean stale flags if present and run
   `"$OLD_BIN/u2ac-setup" install` per [rollback instructions](../INSTALL.md).
   Launch `"$OLD_BIN/u2ac-companion"` and repeat a synthetic prompt in each
   provider; `"$OLD_BIN/u2ac-setup" status` should show activity again.

Local off-state evidence: debug candidate under Xvfb with a new profile and
no provider processes connecting to it. `timeout 600s strace -f` returned
124. `ps` confirmed `WebKitNetworkPr` and `WebKitWebProces` children;
2,572 trace lines contained no `AF_INET`/`AF_INET6` socket/address, only
local IPC among the address-bearing network calls. A mid-run `ss -tuapn`
snapshot had no TCP/UDP row matching the app or WebKit. This is not a
trace of the system-installed release.

For the disabled-weather test use a **new** profile (same setup of HOME/XDG
and private socket, no providers needed). Trace the release app and all
children for ten minutes; `124` is the normal timeout exit. Take `ss`
snapshots while the trace is running, matching only app and WebKit PIDs
identified via `ps`; system/portal processes outside the traced tree are
not evidence about the app.

```sh
timeout 600s strace -f -e trace=connect,sendto,sendmsg,socket \
  -o "$P/extended-off.trace" /usr/bin/u2ac-companion
# In a second terminal during the run:
ss -tuapn
# After timeout, inspect any Internet address families (including DNS):
grep -nE 'sa_family=AF_INET6?|socket\(AF_INET6?' "$P/extended-off.trace"
```

Record Internet destinations if any; distinguish Unix IPC/X11/D-Bus from
Internet connections. Keep raw traces outside Git and use only disposable
synthetic sessions.

## Approved Rose audition

Rose uses the **approved clone of the OmniVoice main voice** (voice ID 3),
not a designed voice. The owner is responsible for distribution rights for
the reference voice. The reference audio and transcript are not in Git;
only the generated clips are present (asset commit `1ec7204`).

Clean Ubuntu `.deb` install and human audition: **pending owner**. In a
fresh profile with the app closed, use the matching release `u2ac-pack`
with approved local art, then start the installed app:

```sh
PATH="/usr/bin:$PATH" sh tools/install-rose-chibi.sh /absolute/path/to/approved-rose-art
/usr/bin/u2ac-companion
```

Confirm the installed pack reports Rose Chibi `0.1.0`. Enable voice from
Sổ tay and set volume to 60%, then compare a lower value and 0%. In normal
live sessions (not preview/demo), hear at least five distinct lines across
both `anh` and `chị`. Record result and selected addresses in order. Verify
one utterance at a time; interruption, hide, **Im lặng**, click-through
and voice off silence the player. Check **Ít nói** separately: the dialogue
spec defines it as reduced cadence, not mute; the extended voice spec names
**Im lặng** for suppression. For a line with no audio, also run the
synthetic fixture and accept a `work.success` text bubble without a clip;
missing audio must not suppress the text.

### Original post-gate observation (2026-12-07)

The rebuilt `u2ac` `0.2.0` amd64 artifact was extracted, not installed into
Ubuntu. Using its `u2ac-pack`, installed Rose Chibi `0.1.0` into a disposable
data directory with synthetic 512×512 art in place of the private images.
The installer accepted the versioned manifest and all 1,272 approved clips.
Five installed `work.start` clip selections decoded end-to-end (`ffmpeg -v
error -xerror -i CLIP -f null -`); that checks media bytes, not audition:

| Selected line | Address | File decode | Human audition |
|---|---|---|---|
| `work.start` #1 | anh | Pass | Not heard |
| `work.start` #2 | chị | Pass | Not heard |
| `work.start` #3 | anh | Pass | Not heard |
| `work.start` #4 | chị | Pass | Not heard |
| `work.start` #5 | anh | Pass | Not heard |

In the extracted release app under private Xvfb, the installed Rose pack was
loaded and a synthetic work start made the player request an approved `anh`
clip. The same versioned-asset pipeline failure occurred and the private
sink recorded 152,268 samples, peak 0. No successful five-line audition,
volume check or silence/lifecycle check can be claimed from a silent run.
This was the pre-fix result. No reference recording or transcript was
accessed for these checks.

### Fix round 1: packaged playback retest (2026-12-07)

Rebuilt and extracted `U2AC_0.2.0_amd64.deb`; `dpkg-deb -f` still lists
`gstreamer1.0-plugins-good`. Ran its `u2ac-companion` and `u2ac-hook` in
private profiles under Xvfb with consent and daytime set. For each
synthetic `UserPromptSubmit`, checked the `GST_DEBUG` player log for one
query-free `asset://` media load, and captured the private PulseAudio null
sink monitor as 24 kHz mono signed 16-bit PCM. The recorded repeats were:

| Condition | Asset outcome | Private PCM capture |
|---|---|---|
| Original 440 Hz fixture, pre-fix URL with query | `Resource not found` | 152,244 samples, peak **0** |
| Query-free post-fix attempts, including a tag-free variant | File opened | Silence (peak **0**); per-attempt sample counts not recorded here |
| Query-free retry, original MP3, detailed GStreamer tracing | File opened, no file-open error | 229,274 samples, peak **2,343** |
| Separate query-free process with decoder rank selecting `mpg123audiodec` | Same fixture played | Peak **2,342** |

These are mixed results on the shared host. Neither the traced retry nor
changing decoder rank explains the intermittent silence. No new playback
was performed in the final review fix wave. Treat the extracted release as
provisional; keep the fresh-VM package-only baseline and human listening
checks pending.

The rebuilt `u2ac-pack` also installed the full Rose Chibi `0.1.0` pack
into a private data directory. The release app selected it from prefs and
played an `anh` greeting (peak 13,349). For deterministic coverage, five
disposable copies of the pack each kept one original `work.start` line,
without changing its MP3s. The extracted release loaded one clip per
prompt:

| Line | Address | Peak (60%) |
|---|---|---:|
| `work.start` #1 | anh | 15,916 |
| `work.start` #2 | chị | 15,981 |
| `work.start` #3 | anh | 10,731 |
| `work.start` #4 | chị | 11,018 |
| `work.start` #5 | anh | 13,541 |

On repeat with the same #1 clip, peak was 15,943 at 60%, 5,305 at 20%
and 0 at 0%. Starting in **Im lặng** produced no media load and peak 0.
Activating **Im lặng**, turning voice off from the tray, enabling
click-through, closing the avatar window, and interrupting with demo mode
each stopped an active clip. The monitor was silent from one second after
each action, with no second clip load. With voice disabled from startup,
the text bubble still appeared and no media loaded. A fixture line with
no clip also showed a bubble with voice enabled and no media load.
**Ít nói** still played the immediate `work.start` cue, as expected for reduced cadence
rather than mute. The workspace gate also covers playback acknowledgement
and keyed bubble-close handling.

This is packaged WebKitGTK output evidence, not a human audition, a clean
VM package-only baseline, or macOS validation. Those checks remain pending.
