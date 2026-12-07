# Rose growth — Linux X11 validation

Release acceptance: **pending owner**. Automated checks and a private-profile smoke do not replace the owner-run `.deb` session, art review, or release sign-off. The notebook meter-gradient defect is an open Task 6 release issue; do not sign off until that fix is validated on Linux X11.

## Acceptance checklist

| Assertion | Owner verdict | Owner procedure |
|---|---|---|
| `assert reopen_notebook_focuses_existing AND after_close_main_still_accepts_events` | untested | First close `preview` and confirm the app survives. Open Sổ tay from the tray and avatar context menu; verify repeated open focuses the same window, then close and send an event to the main avatar. Repeat. Inspect the 760×560 logical, solid decorated window, focus indicators, contrast, and ghosting. |
| `assert all_three_games_finish_with_pointer AND all_three_finish_with_keyboard` | untested | Finish Bong bóng, Hứng bánh and Lật hình separately with pointer and with Tab, Enter and arrows (fresh disposable profiles as needed). |
| `assert fourth_round_no_reward AND blur_does_not_spend_time` | untested | Finish four rounds across the three games on one local day; compare the fourth round's growth and reward counter before/after. Lose focus mid-round, including mid-flip, and check that time does not advance while blurred or cause a duplicate submission. Check reduced motion (Bong bóng/Hứng bánh 30% slower and no particles; Lật hình unchanged). |
| `assert signin_once AND quest_claim_once AND achievement_journal_once` | untested | Sign in via first interaction and retry via the notebook, claim a completed daily quest twice, and reopen after unlocking an achievement. Check points, one journal entry per achievement, and latest 12 entries shown. Compare visible companion time to hidden time; accepted agent counters continue while hidden. |
| `assert attention_pose_unobstructed AND unlock_presented_after_clear` | untested | Trigger an unlock with `waiting`, `error`, or `disconnected` active. Check the pose and speech do not interrupt attention, and the unlock presents after a live clear. Check no spontaneous care window/OS notification and no prompt or tool content in notebook, growth persistence/IPC or logs. Real agent prompt checks: pending owner. |
| `assert export_then_confirm_reset_then_confirm_import_restores_summary AND backup_exists` | untested | Copy a `U2AC1-` code from a disposable profile. Confirm reset, review import preview, confirm import and verify level, achievement count and first-seen date restored. Check the private `growth.before-import-<timestamp>.json` backup; never overwrite a real save. |
| Clean stop — graceful tray quit flushes pending changes | untested | Make a change, use Quit before the next scheduled write, then reopen and check it was flushed. Record this independently of a process kill. |
| `assert after_kill_last_durable_save_reloads AND malformed_save_quarantined_without_startup_failure` | untested | Wait for a durable write, record the known-good fields, make another change, and kill during the next interval. Reopen and check the last durable state; record any expected unsaved interval under 10 s. Stop the private instance, corrupt only its `growth.json`, relaunch and verify a fresh state, quarantine file and notebook notice. |
| `assert pss_closed - pss_baseline <= 5_000_000 bytes` | untested | Compare raw-byte means for G3 closed/cold vs. G1+G2 baseline. |
| `assert pss_open - pss_closed <= 80_000_000 bytes` | untested | Compare G3 open vs. closed; also report open vs. baseline. |
| `assert pss_after_30s - pss_closed <= 10_000_000 bytes` | untested | After each close, sample at 30 s and note whether notebook resource/process disappeared. |
| Notebook meters render with no gradients | untested | After Task 6 fixes the meters, open Tổng quan in the installed build on X11 with each meter partly filled (use a disposable profile). Check that the tracks and fills of Tâm trạng, Độ thân and Độ no are flat and their labels and numeric values are still available. Installed-build verification: pending owner. |
| macOS optional smoke | untested | Pending owner; Linux results do not cover macOS. |

## Build and automated checks

- Tested product source: G3 `fb3b5bc` (G3 Tasks 1–10 plus G1/G2); baseline source: G1+G2 `aa36168`, the G2 parent of merge `be89452`. The later G2 tip `8aba572` differs from `aa36168` only in the dialogue-validation document.
- Run date: 2026-12-07 local time. Host: Ubuntu 22.04.5 LTS, Linux 5.15.0-204-generic, x86-64, GTK 3.24.33, WebKitGTK 4.1 (2.50.4). Xeon Gold 6230, 40 logical CPUs, 125 GiB RAM. Real X11 `:0`, 1 monitor at 1920×1080, X server reports 96 DPI. Shared host; background load not controlled. One avatar, Rose Chibi `0.1.0`, 92 unique 512×512 images; G2 and G3 manifests reference the same image paths from the same source directory. Installed asset checksum lists matched (`db29c2e17b5a8ee862c83df7ed3f8c554b2c7e2f59c695d0d42cc75025a6f76e`, SHA-256 of sorted path/checksum lines).
- Working directory: `/home/workspace/u2ac-wt/g3-t11`. Ran:

```sh
npm ci --no-audit --no-fund --loglevel=error
export CARGO_TARGET_DIR=/home/workspace/u2ac-wt/target-g3
npm run build -w apps/desktop && cargo fmt --check && \
  cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && \
  npm test && npx --no-install vitest run apps/desktop/src/notice.test.ts && npm run typecheck
cargo test --workspace --locked && cargo clippy --workspace --all-targets --locked -- -D warnings
npm run tauri -w @u2ac/desktop -- build --bundles deb
cargo build --locked -p u2ac-character-pack --bin u2ac-pack
```

Full gate and locked checks passed: 434 Rust tests passed, 3 ignored by default; 265 Vitest tests passed, focused notice selection 2 passed. Format, Clippy (`-D warnings`), type check and production frontend build passed. The ignored tests require disposable Xvfb or real Claude Code/Codex integration; the default run does not exercise them. Host-local logs: `/tmp/u2ac-live-g3/gate.log` (full gate), `/tmp/u2ac-live-g3/locked.log` (locked checks and pack CLI build). Review-round gates: `/tmp/u2ac-live-g3/r1-gate.log`, `/tmp/u2ac-live-g3/r2-gate.log`, `/tmp/u2ac-live-g3/r3-gate.log`, and `/tmp/u2ac-live-g3/r4-gate.log`.

Linux release package (`u2ac` `0.2.0` `amd64`, 5,266,732 bytes) built without sudo or system installation. A copy was retained in `/tmp/u2ac-live-g3/g3-release/`:

```text
/home/workspace/u2ac-wt/target-g3/release/bundle/deb/U2AC_0.2.0_amd64.deb
SHA-256 d7ef299b82943bbe147d823d52880c5dd2b5fbf4976e8780182c428898c8dd09
```

## Private X11 setup and owner handoff

The live smoke used a copy of the built G3 release binary, not an installed `.deb`. The owner's installation, save and configuration were left alone. Host-local logs, scripts and visual evidence under `/tmp/u2ac-live-g3/` may expire. The PSS method, checkpoint results, and sanitized byte samples below are the durable record; they do not require those files to audit the published figures. Art was read from the local out-of-Git `/home/workspace/universal-agent-companion/character-pack` source; neither art, saves nor screenshots are committed.

```sh
umask 077
R=/tmp/u2ac-live-g3
export XAUTHORITY="${XAUTHORITY:-$HOME/.Xauthority}" # keep the current X11 session authority
export HOME="$R/home" XDG_CONFIG_HOME="$R/config" XDG_DATA_HOME="$R/data"
export XDG_CACHE_HOME="$R/cache" XDG_STATE_HOME="$R/state" XDG_RUNTIME_DIR="$R/run"
export U2AC_SOCKET="$R/ingress.sock" DISPLAY=:0
mkdir -p -m 700 "$HOME" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" "$XDG_RUNTIME_DIR"
PATH="$CARGO_TARGET_DIR/debug:$PATH" tools/install-rose-chibi.sh /home/workspace/universal-agent-companion/character-pack
"$R/g3-release/u2ac-companion"
```

The installer reported `Đã cài: U2AC Rose Chibi 0.1.0`. For the baseline, used `git archive aa36168 | tar -x -C target/t11-g2`, then from `target/t11-g2` ran `npm ci --no-audit --no-fund --loglevel=error` and `npm run tauri -w @u2ac/desktop -- build --no-bundle` with the same `CARGO_TARGET_DIR`. Copied each release binary to a separate private directory before reusing the build target. For G2 used the same profile and installer commands with `R=/tmp/u2ac-live-g3/g2` and the G2 installer/manifest, running `/tmp/u2ac-live-g3/g2-release/u2ac-companion`. For both, set only the private avatar position `(1460,240)` and speech mode `silent` for the measurement; motion stayed at its default.

**Pending owner:** approve and run the installed `.deb` on Linux X11 `:0` with a **fresh** disposable profile and approved art. Use the same environment layout above with a new private root and separate socket; build the branch's `u2ac-pack` with `cargo build --locked -p u2ac-character-pack --bin u2ac-pack`, then use `PATH="$CARGO_TARGET_DIR/debug:$PATH" tools/install-rose-chibi.sh /path/to/owner-art` (`$PWD/target/debug` if not overriding Cargo's target dir). Keep the installer process guard intact. Close `preview` first and verify the app survives; then run the checklist. Owner-controlled installation, prompts, visual review and release sign-off remain pending owner.

## Private Linux smoke observations

- **Observed (tray entry / window geometry):** the G3 tray exported a `Sổ tay` item. Selecting it on the private process's `com.canonical.dbusmenu` opened `Sổ tay Rose`; `xdotool getwindowgeometry` reported 760×560 and `xprop` reported a 37 px top frame, `WM_DELETE_WINDOW` and the private PID. The window took focus for a brief keyboard smoke; the prior X11 focus was restored immediately afterward. This did not prove end-to-end keyboard play, WCAG AA, or ghosting during pose changes. The avatar context-menu attempt did not produce an observable menu; the second native entry point still needs an owner check, not a confirmed defect.
- **Observed (notebook display; route to Task 6):** `import -window "$book" /tmp/u2ac-live-g3/evidence/notebook.png` captured the solid Vietnamese overview with Rose art. Native GTK/WebKit meters rendered glossy gradients despite the no-gradient constraint, and satiety showed an unrounded decimal (`79.39128249999959 / 100`). The overview renders native `<meter>` elements in `apps/desktop/src/notebook.ts`, and `apps/desktop/src/notebook.css` only sets their width, leaving the track and fill to WebKit’s default theme. This is a notebook presentation defect, not a growth-rule error; Task 6 owns the fix. The raw fractional satiety text is a separate observation, not part of the no-gradient release check. The desktop session also reported an unavailable AT-SPI bus; assistive-technology validation remains untested.

- **Observed (reopen / continued ingress):** a second tray request focused the same notebook XID (`102760491`). After a `WM_DELETE_WINDOW`, its XID disappeared and a synthetic `turn.started` sent only to the private socket advanced the next durable `prompts` counter from 0 to 1. No real agent prompts were used.
- **Observed (process kill / restart):** after that save, a synthetic `turn.completed` reached `STATE completed source=live`; the private process received `SIGKILL` 0.637 s after the preceding write. Restart and a new durable write kept `prompts=1` and `successes=0` while `companion_ms` advanced. The newer, unflushed completion was lost within the allowed 10 s interval.
- **Observed (clean stop, separate test):** a synthetic `turn.started` reached `STATE processing source=live`; the disk still held `prompts=1` before the tray `Thoát` request. After the app exited normally, `prompts=2` was durable.
- **Observed (malformed private save):** replaced only the disposable `growth.json` with invalid JSON. The next launch showed the avatar and bound the private socket, quarantined the broken file as `growth.corrupt-<timestamp>.json`, and wrote a fresh `schema_version: 1` save with `prompts=0`. Both files were mode `0600`. The notebook recovery message and full owner checklist remain pending owner.

The scripted smoke was run as `bash /tmp/u2ac-live-g3/persistence-smoke.sh` (private app PID/XID checks, synthetic ingress, `SIGKILL`, and tray Quit). See `/tmp/u2ac-live-g3/persistence.log`. Private instances were stopped when the runs ended.

**Round 4 retest (2026-12-07):** ran `npm run tauri -w @u2ac/desktop -- build --no-bundle` with the same `CARGO_TARGET_DIR`, then `bash /tmp/u2ac-live-g3/r4-smoke.sh`. The script used fresh HOME/XDG directories under `/tmp/u2ac-live-g3/r4`, the same private socket `/tmp/u2ac-live-g3/ingress.sock`, and the repo Rose installer before launching the new release binary from the Cargo target. On `:0` (one monitor), the PID-checked tray opened the 760×560 notebook for one keyboard `Tab`, and the previous focus was restored before capture. Closing the notebook left the avatar running; the private tray Quit exited normally. No owner profile or installed package was used.

**No-gradient check: observed fail (Task 6).** `/tmp/u2ac-live-g3/evidence/r4-notebook.png` reproduced the glossy tracks and fills on Tổng quan. As a spot check, `convert /tmp/u2ac-live-g3/evidence/r4-notebook.png -crop '1x8+200+267' +repage -format '%k' info:` found seven colors in the interior of the Tâm trạng fill, where a flat fill would give one. See `evidence/r4-smoke.log` and `evidence/r4-meter-pixel-check.log` under the same private root. This retest did not repeat the PSS trials or replace any owner checklist verdict.

## Tree PSS

Method: the Linux PSS section of [PERFORMANCE.md](PERFORMANCE.md). Same release build mode, compatible Rose manifests using the same image files, only one private app at a time, with the existing notice window hidden and no input events during sampling. No OS cache flush; **closed/cold** means a fresh process in which no notebook has been opened, not a cold host cache. Settled 20 s before sampling each state. Read each recursive app tree member's `/proc/PID/smaps_rollup` `Pss:` and multiply KiB by 1024. Check readable external process maps for `libwebkit2gtk-4.1.so` or `libjavascriptcoregtk-4.1.so` at the first and last samples of a trial (and at each 30 s point). No mass process stop or modification was performed to obtain an exclusive measurement.

Sampler invocation: `python3 /tmp/u2ac-live-g3/pss.py "$pid" 12 3` for baseline and closed, `python3 /tmp/u2ac-live-g3/pss.py "$pid" 12 1` for each open trial, and `python3 /tmp/u2ac-live-g3/pss.py "$pid" 1 1` 30 s after each `WM_DELETE_WINDOW`. This takes twelve samples (0–55 s at 5 s intervals) in each 60 s trial, and a separate point on each close. `python3 /tmp/u2ac-live-g3/summary.py` summarizes the raw JSONL in `evidence/`. The open/close trials used a fresh G3 process with the same disposable profile after the initial closed run ended; no attempt was made to recreate a cold OS disk cache.

`observed`: zero external WebKitGTK/JavaScriptCoreGTK 4.1 matches at all 21 checkpoints (six each for baseline, closed and open, plus three post-close points). For reproduction, take the process tree from `/proc/PID/stat` parent IDs and check the root start time against the value recorded when the sampler starts. Search `/proc/PID/maps` only for processes outside that tree; unreadable maps or processes that exited during the scan are not covered, so the result does not establish system-wide absence. The baseline and closed trees each contained the app, `WebKitNetworkProcess` and one `WebKitWebProcess`. Open added one `WebKitWebProcess` (a new PID on each opening). At each 30 s point the closed notebook's XID was gone and the extra process was absent; this does not imply that every cached page was reclaimed.

All numbers below are **bytes**. Per-trial cells show mean (min–max), or the single point for `closed + 30 s`. Means shown to 3 decimals; verdicts use exact means of the byte samples.

| State | Trial 1 | Trial 2 | Trial 3 | Overall mean |
|---|---:|---:|---:|---:|
| G1+G2 baseline | 140,918,101.333 (140,610,560–141,772,800) | 140,839,168.000 (140,833,792–140,845,056) | 140,695,808.000 (140,637,184–140,844,032) | 140,817,692.444 |
| G3 closed/cold | 141,887,829.333 (141,652,992–142,011,392) | 141,943,040.000 (141,497,344–142,248,960) | 141,983,402.667 (141,508,608–142,213,120) | 141,938,090.667 |
| G3 open | 183,620,949.333 (182,879,232–184,365,056) | 184,306,005.333 (183,534,592–184,988,672) | 184,183,381.333 (183,272,448–185,359,360) | 184,036,778.667 |
| G3 closed + 30 s | 145,685,504 | 146,264,064 | 146,632,704 | 146,194,090.667 |

| Comparison | Mean delta (bytes) | Limit (bytes) | Private-run verdict |
|---|---:|---:|---|
| Closed − baseline | +1,120,398.222 | ≤ 5,000,000 | observed pass |
| Open − closed | +42,098,688.000 | ≤ 80,000,000 | observed pass |
| Open − baseline | +43,219,086.222 | — | observed, for context |
| Closed + 30 s − closed | +4,256,000.000 | ≤ 10,000,000 | observed pass |

These readings are from one shared host and the built binaries, not owner acceptance of the installed package.

<details>
<summary>Sanitized PSS samples for independent audit (bytes)</summary>

Only elapsed offsets and whole-tree totals are retained here: 108 periodic samples in the CSV plus 3 post-close points in the table. The three 30 s point samples are the values in the table above. For each state, use the arithmetic mean of its 36 samples (3 for the 30 s points); subtract the unrounded means to reproduce the deltas.

```csv
second,baseline_1,baseline_2,baseline_3,closed_1,closed_2,closed_3,open_1,open_2,open_3
0,141053952,140837888,140843008,141941760,142230528,141967360,182896640,183871488,183272448
5,141772800,140840960,140843008,141940736,142248960,142213120,182879232,183534592,183460864
10,140913664,140833792,140844032,141948928,141904896,142062592,183212032,183911424,183452672
15,140610560,140834816,140651520,141652992,141497344,141727744,183211008,183936000,183715840
20,140622848,140836864,140653568,142011392,141736960,141508608,183484416,184213504,185359360
25,140613632,140833792,140650496,141974528,141906944,142032896,183431168,184173568,183943168
30,140919808,140835840,140647424,141974528,141947904,142032896,183812096,184491008,184579072
35,140916736,140845056,140647424,141912064,141953024,142032896,183870464,184374272,184424448
40,140917760,140844032,140647424,141952000,141957120,142059520,184272896,184770560,184476672
45,140919808,140841984,140647424,141713408,142002176,142062592,184099840,184583168,184468480
50,140920832,140840960,140637184,141686784,141965312,142066688,183916544,184988672,184742912
55,140834816,140844032,140637184,141944832,141965312,142033920,184365056,184823808,184304640
```

</details>
