# Rose growth — Linux X11 validation and macOS smoke

Release acceptance: **pending owner**. The Task 6f visual and avatar-menu fixes passed the private real-X11 retest below. This does not replace the owner-run installed `.deb` session, art review, or release sign-off.

**Gói cuối vòng 2 (`33fcc8b`): đạt (PASS) ngân sách hiệu năng tổng hợp do chủ dự án chốt.** So với 0.2.0 đã cài trên Xvfb riêng, USS lúc rảnh **+15,05 MB** (trần **+20 MB**), CPU **+0,71 điểm phần trăm** (trần **+1,0 điểm**). So tổng hợp vẫn vượt mốc +15 MB và CPU vẫn tăng; [trạng thái theo đặc tả từng nhóm](PERFORMANCE.md#ngân-sách-theo-từng-đặc-tả-rose) không thay đổi.

Riêng G3, PSS khi Sổ tay đóng quan sát **đạt** trần +5 MB so với G1+G2 (+1,12 MB ở lượt đo gốc; −1,74 MB ở sàng lọc vòng 2, không phải nghiệm thu gói cuối).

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
| Khôi phục dữ liệu sau mất điện thật | **Chưa kiểm** | Chủ dự án miễn phép thử này ([`DECISIONS.md`](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md)). Kết quả `SIGKILL` và khôi phục tệp hỏng bên dưới là các phép thử riêng, không mô phỏng mất điện. |
| `assert pss_closed - pss_baseline <= 5_000_000 bytes` | untested | Compare raw-byte means for G3 closed/cold vs. G1+G2 baseline. |
| `assert pss_open - pss_closed <= 80_000_000 bytes` | untested | Compare G3 open vs. closed; also report open vs. baseline. |
| `assert pss_after_30s - pss_closed <= 10_000_000 bytes` | untested | After each close, sample at 30 s and note whether notebook resource/process disappeared. |
| Notebook meters render with no gradients | untested | After Task 6 fixes the meters, open Tổng quan in the installed build on X11 with each meter partly filled (use a disposable profile). Check that the tracks and fills of Tâm trạng, Độ thân and Độ no are flat and their labels and numeric values are still available. Installed-build verification: pending owner. |
## Kiểm tra nhanh trên macOS

| Mục | Kết quả | Bằng chứng và phạm vi |
|---|---|---|
| Mở Sổ tay và số nguyên (macOS) | **PASS** | Từ khay, cửa sổ 760×560 và cây trợ năng có `70 / 100`, `0 / 10000`, `80 / 100`. [`notebook-probe.log`](/home/workspace/u2ac-evidence/release-checks/macos/notebook-probe.log), [`notebook-ax.log`](/home/workspace/u2ac-evidence/release-checks/macos/notebook-ax.log). |
| Thanh chỉ số phẳng trên macOS | **NOT VERIFIED** | Ba `AXLevelIndicator` không cho biết màu hoặc gradient; không có ảnh hợp lệ. [`notebook-ax.log`](/home/workspace/u2ac-evidence/release-checks/macos/notebook-ax.log). |
| Kết quả một ván Hứng bánh (macOS) | **PASS** | Hòa, 226 điểm, còn 2 lượt nhận thưởng. [`game-retry.log`, dòng 243–250](/home/workspace/u2ac-evidence/release-checks/macos/game-retry.log#L243-L250). Không thay thế phép thử cả ba trò với chuột và bàn phím. |

Lượt macOS ngày 08/12/2026 trên `e85f4de`: **FAIL** toàn lượt do [hai lỗi cửa sổ avatar](ROSE_BODY_EFFECTS.md#kiểm-tra-trực-tiếp-trên-macos--08122026), không phải do các mục Sổ tay đã đạt. Xem [`MACOS.md`](/home/workspace/u2ac-evidence/release-checks/macos/MACOS.md). [Lượt kiểm tra lại sau khi sửa](ROSE_BODY_EFFECTS.md#kiểm-tra-lại-sau-khi-sửa-trên-macos) xác nhận hai lỗi cửa sổ đã được xử lý, không mở rộng phạm vi kiểm tra Sổ tay.

## Original build and automated checks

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

The live smoke used a copy of the built G3 release binary, not an installed `.deb`. The owner's installation, save and configuration were left alone. Host-local logs and scripts under `/tmp/u2ac-live-g3/` may expire; the historical notebook screenshots and round-four visual checks are preserved at `/home/workspace/u2ac-evidence/live-g3/evidence/`. The PSS method, checkpoint results, and sanitized byte samples below are the durable record; they do not require those files to audit the published figures. Art was read from the local out-of-Git `/home/workspace/universal-agent-companion/character-pack` source; neither art, saves nor screenshots are committed.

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

## Original private Linux smoke observations

- **Observed (tray entry / window geometry):** the G3 tray exported a `Sổ tay` item. Selecting it on the private process's `com.canonical.dbusmenu` opened `Sổ tay Rose`; `xdotool getwindowgeometry` reported 760×560 and `xprop` reported a 37 px top frame, `WM_DELETE_WINDOW` and the private PID. The window took focus for a brief keyboard smoke; the prior X11 focus was restored immediately afterward. This did not prove end-to-end keyboard play, WCAG AA, or ghosting during pose changes. The avatar context-menu attempt did not produce an observable menu; the second native entry point still needs an owner check, not a confirmed defect.
- **Observed (notebook display; route to Task 6):** The solid Vietnamese overview with Rose art was captured with `import -window "$book"` and is preserved at `/home/workspace/u2ac-evidence/live-g3/evidence/notebook.png`. Native GTK/WebKit meters rendered glossy gradients despite the no-gradient constraint, and satiety showed an unrounded decimal (`79.39128249999959 / 100`). The overview renders native `<meter>` elements in `apps/desktop/src/notebook.ts`, and `apps/desktop/src/notebook.css` only sets their width, leaving the track and fill to WebKit’s default theme. This is a notebook presentation defect, not a growth-rule error; Task 6 owns the fix. The raw fractional satiety text is a separate observation, not part of the no-gradient release check. The desktop session also reported an unavailable AT-SPI bus; assistive-technology validation remains untested.

- **Observed (reopen / continued ingress):** a second tray request focused the same notebook XID (`102760491`). After a `WM_DELETE_WINDOW`, its XID disappeared and a synthetic `turn.started` sent only to the private socket advanced the next durable `prompts` counter from 0 to 1. No real agent prompts were used.
- **Observed (process kill / restart):** after that save, a synthetic `turn.completed` reached `STATE completed source=live`; the private process received `SIGKILL` 0.637 s after the preceding write. Restart and a new durable write kept `prompts=1` and `successes=0` while `companion_ms` advanced. The newer, unflushed completion was lost within the allowed 10 s interval.
- **Observed (clean stop, separate test):** a synthetic `turn.started` reached `STATE processing source=live`; the disk still held `prompts=1` before the tray `Thoát` request. After the app exited normally, `prompts=2` was durable.
- **Observed (malformed private save):** replaced only the disposable `growth.json` with invalid JSON. The next launch showed the avatar and bound the private socket, quarantined the broken file as `growth.corrupt-<timestamp>.json`, and wrote a fresh `schema_version: 1` save with `prompts=0`. Both files were mode `0600`. The notebook recovery message and full owner checklist remain pending owner.

The scripted smoke was run as `bash /tmp/u2ac-live-g3/persistence-smoke.sh` (private app PID/XID checks, synthetic ingress, `SIGKILL`, and tray Quit). See `/tmp/u2ac-live-g3/persistence.log`. Private instances were stopped when the runs ended.

**Round 4 retest (2026-12-07):** ran `npm run tauri -w @u2ac/desktop -- build --no-bundle` with the same `CARGO_TARGET_DIR`, then `bash /tmp/u2ac-live-g3/r4-smoke.sh`. The script used fresh HOME/XDG directories under `/tmp/u2ac-live-g3/r4`, the same private socket `/tmp/u2ac-live-g3/ingress.sock`, and the repo Rose installer before launching the new release binary from the Cargo target. On `:0` (one monitor), the PID-checked tray opened the 760×560 notebook for one keyboard `Tab`, and the previous focus was restored before capture. Closing the notebook left the avatar running; the private tray Quit exited normally. No owner profile or installed package was used.

**No-gradient check: observed fail (Task 6).** `/home/workspace/u2ac-evidence/live-g3/evidence/r4-notebook.png` reproduced the glossy tracks and fills on Tổng quan. As a spot check, `convert /home/workspace/u2ac-evidence/live-g3/evidence/r4-notebook.png -crop '1x8+200+267' +repage -format '%k' info:` found seven colors in the interior of the Tâm trạng fill, where a flat fill would give one. See `/home/workspace/u2ac-evidence/live-g3/evidence/r4-smoke.log` and `/home/workspace/u2ac-evidence/live-g3/evidence/r4-meter-pixel-check.log`. This retest did not repeat the PSS trials or replace any owner checklist verdict.

## Original tree PSS (`fb3b5bc` vs. `aa36168`)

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

## Task 6f retest — 2026-12-07

- Base `60549e7`; tested `379c022385fcf3dc840638a7653c9ff2570cd57d` after merging the earlier Task 11 record. Worktree `/home/workspace/u2ac-wt/g3-t11b`. Same Ubuntu 22.04.5 / GTK 3.24.33 / WebKitGTK 2.50.4 host, GNOME X11 `:0`, 1920×1080, one monitor; avatar at `(1460,240)`, outside the left dock. The first live check was a PID-verified `import -window` of the 320×320 avatar. `initial-avatar.png` shows the Rose art, not an error panel. No preview/notebook live check ran before that was inspected.
- Durable evidence: `/home/workspace/u2ac-evidence/live-g3/20261207-175400/`. `profile.sh` sets private HOME and XDG config/data/cache/state/runtime under `/tmp/u2ac-live-g3/t11b` with `DISPLAY=:0`, the existing X authority, and `U2AC_SOCKET=/tmp/u2ac-live-g3/ingress.sock`. Used the repo installer and out-of-Git art, then ran a private copy of the built binary. No sudo, owner profile changes, or system installation. Released focus immediately after keyboard checks. The supplementary game and portable-save runs used separate isolated Xvfb displays, profiles, X authorization and session buses; they did not use the owner's focus or clipboard.

```sh
npm ci --no-audit --no-fund --loglevel=error
export CARGO_TARGET_DIR=/home/workspace/u2ac-wt/target-g3
npm run build -w apps/desktop && cargo fmt --check && \
  cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && \
  npm test && npx --no-install vitest run apps/desktop/src/notice.test.ts && npm run typecheck
cargo test --workspace --locked && cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --locked -p u2ac-character-pack --bin u2ac-pack
npm run tauri -w @u2ac/desktop -- build --bundles deb
# With the private environment sourced, before running the test app:
PATH="$CARGO_TARGET_DIR/debug:$PATH" tools/install-rose-chibi.sh /home/workspace/universal-agent-companion/character-pack
```

Full gate and locked gate passed, with no compiler warnings: 436 Rust tests passed per run (3 default-ignored), 271 Vitest tests passed, focused notice file 1 passed. `gate.log`, `gate.status`, `locked.status`, `install.log` and `deb.log` record the runs. Linux package (`u2ac` `0.2.0` `amd64`): `/home/workspace/u2ac-wt/target-g3/release/bundle/deb/U2AC_0.2.0_amd64.deb`; evidence contains a copy (5,272,818 bytes; SHA-256 `e3e6fb1f45f4b8f904ebbbe17734adeacf752a414dfd9c454792eaacd056a83a`). Live binary SHA-256 `2464a032e492e5f5b5f719edb1b9bc275180aab78d41eba9e4c237d965b61b67`.

### Real X11 observations

| Scenario | Retest verdict and evidence |
|---|---|
| Task 6f: flat meters, whole-number stats | **Observed pass.** With the private app stopped, set affinity to `2500` (level `6`) and satiety to `63.714` in the disposable save. `overview-partial-all.png` shows `70 / 100`, `2500 / 10000`, `64 / 100`. One interior `1×8` pixel strip in each fill and track: all six strips had exactly one color (`#693c36` fill, `#e4ddd9` track). See `meter-pixels.log`; earlier gradient/decimal failures above are historical. |
| Preview, avatar menu, tray and notebook lifecycle | **Observed.** Closed preview first; the test process survived. Right-clicked the PID-verified avatar; `avatar-context.png` shows the native `Sổ tay` item. Selecting it opened a solid 760×560 notebook with frame extents `0,0,37,0`. Reopening from the avatar menu focused the *same* XID, and the previous window regained focus after the keyboard check (`seeded.log`). A synthetic private tray event opened a fresh notebook in the recovery run; in `live.log` the tray request reused the XID but did not show focus during that one attempt. After `WM_DELETE_WINDOW` destroyed the notebook, a private synthetic turn still advanced the durable counter. |
| Keyboard focus and contrast | **Observed spot check.** `Tab`, `Left`, `Left`, `Left` selected Nhật ký and showed its blue focus outline (`recovery-journal-focus.png`). Sampled contrast ratios: body 13.73:1, text on active tab 9.13:1, focus outline against notebook background 6.55:1. Not a full WCAG audit. AT-SPI was unavailable on the real session. |
| Visible time vs. hidden counters | **Observed pass.** Live `Ẩn/hiện` check: visible `companion_ms` 32,016 → 42,037; hidden snapshot 44,705 → 44,705 with accepted synthetic `prompts` 0 → 1 (`seeded.log`). |
| Attention and deferred unlock | **Observed pose pass** for synthetic `waiting`. Injected approval plus first `tool.started` via the private socket. `first-tool` was durable while `STATE waiting source=live`; the two captures of that pose were pixel-identical. After `session.ended`, `STATE idle source=live` and the medal pose appeared in the capture sequence before returning to idle (`attention.log`, `attention-sequence.png`). The solid notebook showed no visible ghosting in the captures; prolonged overlay transitions, speech/notification behavior and real-agent prompt/privacy checks remain pending owner. No prompt/tool content was sent by this harness. |
| Clean stop | **Observed pass.** Private tray Quit flushed a queued turn (durable `prompts` 2 → 3). Separate from the kill case (`persistence.log`). |
| Kill and malformed save | **Observed pass.** Sent a completion then `SIGKILL` 0.310 s after the last write. On restart `prompts=2`, `successes=0`, and visible time resumed. Corrupted only the private `growth.json`; relaunch rendered Rose, quarantined it with mode `0600`, and started a fresh v1 save with `prompts=0`. `recovery-journal.png` shows the recovery message and journal entry. |

### Supplementary checks on isolated X11 displays

Also ran two default-ignored Rust tests under disposable `xvfb-run -a dbus-run-session`: `growth_delivery_excludes_preview_even_with_an_any_listener` and `companion_notice_dispatch_does_not_log_private_data`. In `xvfb-direct.log`, preview delivery passed, the desktop portal warned that PipeWire was unavailable, and the first direct privacy run failed because the private HOME lacked a configured Rust toolchain. With the existing build toolchain paths exported, the privacy test passed in `xvfb-ingress.log`. The real Claude Code/Codex installer test remains pending owner.

These checks drove the same release binary with XTest pointer and keyboard input under Xvfb/Xfwm4 and read only that session's UI/accessibility tree and disposable saves. They do not replace testing on the owner's real GNOME session. In particular, round timers require notebook focus; the longer gameplay runs did not take that focus from the owner on `:0`.

| Scenario | Retest verdict and evidence |
|---|---|
| Complete each game with pointer and keyboard | **Observed in isolation.** Activated tiles in Bong bóng and Lật hình and moved the basket in Hứng bánh with each input method; all six rounds produced a result. `games.log`, `bubble-pointer.log` and the `pointer-*`/`keyboard-*` captures show results (including timeout losses, not six wins). |
| Fourth round, blur | **Observed in isolation.** First three rounds consumed one reward each. The fourth returned `Không có thưởng`; rewards remained `3` and mood/affinity stayed `66/8` as the completed-round counter advanced. While Lật hình was blurred with a mismatched pair up, the same two cards and `60` s were displayed across a 3 s pause. After resuming, there was exactly one submission. |
| Sign-in, quest, achievement journal | **Observed in isolation.** First avatar head pat signed in once. A keyboard retry in Tổng quan did not add a day; claiming the completed sign-in quest added exactly `+8` affinity and `+2` mood, then the claim button was disabled. The durable journal had one `first-pat` and one `quest-first` achievement entry, including after relaunch with the imported save (`portable4.log`, `quest-claimed.png`, `journal-after-relaunch.png`). From a separate 15-entry chronological fixture, the notebook showed the 12 newest in order (`motion2-*.log`). |
| Export, confirmed reset, confirmed import | **Observed pass in isolation.** Copied the `U2AC1-` code into the private clipboard, used both reset confirmations, pasted, checked the preview, then confirmed import. Level, achievements and original `first_seen` matched the export; the `0600` backup contained the reset state. Evidence: `portable4.log`, `reset-confirmation.png`, `import-preview-redacted.png` (no save code). |
| Reduced motion | **Observed spot check in isolation.** With private reduced motion enabled, the first playable bubble appeared at 0.576 s vs. 0.403 s and the first catch item at 1.305 s vs. 0.899 s; Memory’s first tick was 0.917 s vs. 0.902 s. These are UI-observation timings, not precision benchmarks; they agree with the automated 0.7× simulation-rate check. At the same 12-point Bubble score, the normal HUD had visible spark pixels and the reduced HUD did not (`motion2-*.log`, `motion-particles.log`, `*-motion-bubble-play.png`). |

### Notebook resource spot check and remaining gates

On real `:0`, `resource.sh` found the open notebook added one `WebKitWebProcess`; the notebook XID and that PID were absent at close + 30 s. Raw single samples: closed 160,450,560 bytes, open 196,543,488, reclosed 159,780,864; all three map scans reported no external WebKitGTK/JSC 4.1 matches among readable `/proc` entries. This was a quick lifecycle check, **not** a warm, three-trial budget comparison. The four matched PSS states and limits above are historical (`fb3b5bc`/`aa36168`); the budgets for `379c022` are not requalified by these samples.

**Pending owner:** installed Linux `.deb` acceptance (including native tray refocus), real-focus pointer/keyboard games and reduced-motion soak, assistive technology and full accessibility review, speech/notification and prompt/privacy acceptance with real agents, and release sign-off. Repeat the matched PSS trials on the release candidate before relying on the three budgets for that build.

### Review round 1 — 2026-12-07

Rebuilt the release binary from `cd2a2bbf73dd4e50a42d280b8e0806111f8fa8bf` with `npm run tauri -w @u2ac/desktop -- build --no-bundle`. With Rose installed by the repo installer in a fresh private profile, the first and only live check captured Rose on X11 `:0`: `/home/workspace/u2ac-evidence/live-g3/20261207-181258/rose-render.png`. The capture shows the character, not an error panel. The existing focus was unchanged and the test process was stopped (`render.log` in the same directory). The product binary hash matched the Task 6f retest; no UI, PSS or installed-package verdicts were changed in this documentation round.

The full Task 11 gate also passed on this SHA (436 Rust tests, 3 default-ignored; 271 Vitest tests and 1 focused notice test). See `gate.log` in the review-round evidence directory.
