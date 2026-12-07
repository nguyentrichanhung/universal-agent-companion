# Rose dialogue validation — 7 December 2026

**Release sign-off: withheld.** On the real Linux display, both the integrated G1 baseline and G2 showed **“Không tải được nhân vật”** instead of Rose. The G2 native bubble worked when invoked through preview on disposable Xvfb, but no live interaction mapped it on `:0`. Neither release performance criterion is verified.

## Environment and builds

- Ubuntu 22.04.5, GNOME Xorg `:0` (X.Org 1.21.1.4), WebKitGTK 4.1 runtime 2.50.4, Xeon Gold 6230 (40 logical CPUs), 125 GiB RAM. Shared host (sampled load average around 33–41 during the runs); continuous background load and power draw were not controlled. One DP-0 output, 1920×1080 at ~60 Hz, identity XRandR transform, 320 logical px measured 320 physical px. Work area `(70,27)` to `(1920,1080)`; the reserved left/top margins and display settings were left alone.
- G1: `ae73655`, the revision integrated into G2. Reused the optimized amd64 executable extracted by G1 Task 9 from its initial `.deb` (binary SHA-256 `8c8d6f817570a9e9576796d32b45afecc079f9487881e4869e2d633e4789e0c4`), not the installed v0.2.0 or a later G1 follow-up. G2: `aa36168`, built via `cargo build --release --locked -p u2ac-desktop -p u2ac-character-pack --features u2ac-desktop/custom-protocol` after the desktop build. G2 executable SHA-256 `2448f87302f5641294407d85a33f8a24c76a78c6387df96438a66dce5fda93c7`.
- Ran only one private app at a time, with temporary `HOME`, XDG config/data/cache/state/runtime, and ingress socket rooted at `/tmp/u2ac-live-g2/`. The owner's app/package, config/data dirs, and display settings were not changed. Installed Rose into private profiles using each revision's repo installer, using the freshly built `u2ac-pack` on `PATH` for G2 and with no private app running. Both Rose installations contained the same 92 WebPs (all 512×512; per-file SHA-256 lists match), one avatar at scale `1.0`, reduced motion on, parked at `(850,380)` for performance. G2 uses the release dialogue corpus and default `Nói nhiều`/`anh` for the resting run.
- `xdotool` (owned PID **and** exact window name), `xprop`, `xwininfo`, ImageMagick `import`, and an `ffmpeg` window-only clip provided evidence. Art, captures and raw logs are private under `/tmp/u2ac-live-g2/` (`evidence/` for captures); none are committed. All private instances were stopped after testing; the X11 foreground stayed `65011722` at the recorded checks. The debug pilot's overbroad window-selector captures in `evidence/rejected-debug-window-selector/` are **not evidence**.

## Automated gates

Full gate exited 0 with Node 22.23.3: desktop build, `cargo fmt --check`, Clippy workspace/all targets with `-D warnings`, Rust workspace tests (384 passed, 2 ignored), `npm test` (180 passed), explicit notice Vitest (1 passed), and typecheck. Task 9 fixture, bubble generation/expiry, notice placement priority, caller validation, disconnected hold, X11 idle throttle/unsupported result, pack replacement, and reducer activity are covered by the merged tests. The checker’s Python unit suite passed 4/4 with `U2AC_PACK_CLI` set (`pack-unittest.log`). Full gate logs: `gate-node22.{log,exit}` and the review rerun `r1-gate.{log,exit}`.

The release corpus check was rerun separately against the checked-in Rose manifest and dialogue with a freshly built release `u2ac-pack`:

```sh
python3 tools/check-rose-dialogue.py \
  schemas/examples/rose-chibi.manifest.v1.json \
  characters/rose-chibi/dialogue.vi.json \
  --pack-cli /home/workspace/u2ac-wt/target-g2/release/u2ac-pack
```

Result: **exit 0**, stdout 0 bytes, stderr 0 bytes (the checker is silent on success). `/tmp/u2ac-live-g2/release-corpus-r1.log` records the exact command, both input SHA-256 hashes and the checker’s own exit status.

## Smoke and acceptance

| Check | Observation |
|---|---|
| Legacy and Task 9 variant (`:0`, G2 release) | Legacy copy (distinct private pack ID, otherwise no dialogue) had no bubble XID at startup or after click. Task 9 variant had a bubble XID but it was unmapped at startup and after real clicks, including rapid replacement/expiry attempts. Approval reached Rust `waiting` and mapped a 360×44 notice; bubble stayed unmapped, so this does not establish that a previously visible live bubble hides. Tray `Ẩn/hiện` unmapped/remapped the avatar. Toggling click-through did not map a bubble. |
| Preview and attention (supplementary Xvfb, G2 release) | `Thử câu` showed text in a 260×200 native bubble for both Task 9 and Rose. Keyboard traversal was confined to the disposable display because the preview intentionally focuses itself. In both packs a second key replaced the first, an injected approval unmapped the visible bubble and mapped the notice, and pressing `Thử câu` again while waiting reported “Không hiển thị được câu thoại.” Separate fixture preview run: replacement was still mapped after the first line’s expiry and unmapped after its own expiry; enabling avatar click-through or hiding the avatar also unmapped an active preview bubble. The mapped bubble advertised non-input focus in `WM_HINTS` and had zero X11 input-shape rectangles. These checks do not substitute for a real-display pointer or rendering test. Foreground XID on `:0` remained `65011722` before/after. |
| Rose live clicks and burst (`:0`) | Head, belly, skirt/legs, and three rapid clicks reached `CLICK` handling without taking focus, but no pose or line was visible. `rose-startup.png` and `rose-startup.mkv` capture the error panel. This matches the G1 Task 9 renderer symptom; the same unbound `createSwapper` timer calls are still present in both checked revisions. The prior G1 diagnosis identified a WebKitGTK Window receiver error; no fix was applied or claimed in Task 12. |
| Modes and address (`:0`) | All three tray modes (`Nói nhiều`, `Ít nói`, `Im lặng`) and `anh`/`chị` could be selected; tray checkmarks followed selections. `Ít nói` and `chị` persisted in private prefs and were checked after process restart. The live speech effect of those settings could not be exercised with the failed overlay. |
| Drag, edges and size (`:0`) | Pointer drag reported `DRAG result=ok` and moved the window `(850,380)` → `(930,390)`. A separate left-edge drag settled at `(70,380)` with `docked=left` in private prefs; no dock line mapped. Window moves requested top `(850,27)`, left `(70,370)` and right `(1600,380)` and reached those coordinates. Mini selected at the right edge moved the window to `(1600,540)` but stayed 320×320, as did `Vừa`. No live bubble mapped at an edge or either size. Right-click was attempted, but popup capture failed, so menu selection and speech were not verified. With no rendered sprite/bubble, badge/notice overlap, bubble flipping, real-display click passage, reduced-motion timing and ghosting/stray pixels on pose changes were not verified. |
| Synthetic interruption vs. error (`:0`) | In the corrected fixture, Rust reported `processing → interrupted → idle` and separately `processing → error → idle`. No bubble mapped for either; the failed live overlay means this does not distinguish interruption speech from error suppression. The first exploratory invalid event payloads are not counted. A disposable startup with a deliberately occupied ingress path produced `STATE disconnected` and no mapped bubble. The transition from a visible live bubble into disconnect was not verified. |
| Idle/return (`:0`) | XScreenSaver confirmed at least 190 seconds without input (threshold only, no individual idle samples logged). A one-pixel pointer move returned input; the bubble was not mapped in any of the next 12 one-second checks. No comeback speech was observed. |
| Real agent, macOS, owner acceptance | **Pending owner:** real Claude turn with normal tool use, approval and completion; owner-run acceptance; live macOS (no build counted as live). No account or prompt/log contents used. Pure Wayland was **not run**: no native Wayland test compositor/session available here; the unsupported display path passed its automated check. Multi-monitor / different-DPI transitions were **not run** on the single fixed-scale output. |

## Performance

Per [PERFORMANCE.md](PERFORMANCE.md): 30 s warm-up, then three 60 s runs per app using `python3 tools/perf/perf.py tree PID --workload idle --duration 60 --interval 1`. In parallel, sampled every 5 s (12 per run) from full descendant-tree `/proc/PID/smaps_rollup`, including WebKitWebProcess and WebKitNetworkProcess. Scanned readable process maps before/after each run for foreign WebKitGTK 4.1/JSC mappings. Numbers below are **exploratory resting error-panel measurements only**, without notice and without a mapped bubble. G1 runs overlapped host build activity; a foreign 4.1/JSC mapping was observed after G1 run 1 and before run 2. No Xvfb measurement enters the table. MB is decimal; CPU is percent of one core, with the tool's counter uncertainty shown.

| Build / run | Mean PSS MB (min–max) | CPU % (low–high) |
|---|---:|---:|
| G1 1 | 139.05 (137.33–139.76) | 0.35 (0.25–0.45) |
| G1 2 | 139.04 (138.88–139.10) | 0.23 (0.13–0.33) |
| G1 3 | 139.11 (139.10–139.13) | 0.27 (0.17–0.37) |
| G2 1 | 141.12 (140.88–141.38) | 0.45 (0.35–0.55) |
| G2 2 | 141.31 (141.11–141.40) | 0.42 (0.32–0.52) |
| G2 3 | 141.35 (141.09–141.41) | 0.38 (0.28–0.48) |

Mean PSS was 139.07 → 141.26 MB (about **+2.19 MB**); run averages spanned 139.04–139.11 and 141.12–141.35 MB. Mean CPU was 0.28% → 0.42% (about **+0.13 percentage points** before rounding); run averages spanned 0.23–0.35% and 0.38–0.45%, with overlapping per-run uncertainty ranges and no sampled child exits. G2's higher measured mean is not a pass. See `g1-{1,2,3}.cpu`, `g2-{1,2,3}.cpu`, `g1.pss`, `g2.pss`, and `idle.log`.

The matched 2 s alternating-zone workload precondition failed: live clicks produced no mapped G2 bubble and G1 did not display Rose. There is no admissible visible-bubble PSS delta against **≤40,000,000 bytes**. G2’s normal 10 s active idle-probe workload could not be shown to run with the failed overlay. Do not interpret the error-panel samples or the perf script's separate absolute CPU threshold as a pass for **no detectable idle CPU increase**. Repeat both gates with supported rendering and matched, uncontested workloads before release.
