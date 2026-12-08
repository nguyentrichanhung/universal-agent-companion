# Rose dialogue validation — 7 December 2026

**Release sign-off withheld.** The post-render-fix Group 2 build draws Rose and shows live dialogue on Linux X11. This supersedes the failed-render run on `aa36168` (see Git history). Read the performance limitations below before using these results for release.

## Environment and provenance

- **G2 tested SHA:** `6cb909a418244c1dd24ec3b675c82432a464be46`. Built the frontend with Node 22.23.3, then `cargo build --release --locked -p u2ac-desktop -p u2ac-character-pack --features u2ac-desktop/custom-protocol`; copied the resulting executables into the private run directory. **G1 baseline:** optimized executable from the G1 Task 9 `.deb` built from `2e92e6d14a0d2ad75f70864f7ba73c467ab9946d`; G2's merged G1 parent `897d324` differs from that revision only in documentation. Neither executable is the owner's installed app. Binary hashes: `binaries.sha256`.
- Ubuntu 22.04.5, GNOME Xorg `:0`, WebKitGTK 4.1 runtime 2.50.4, Xeon Gold 6230 (40 logical CPUs), 125 GiB RAM. Shared, mains-powered host. One 1920×1080 DP-0 output at 59.96 Hz; 320 logical px measured 320 physical px. Work area `(70,27)` to `(1920,1080)`; the dock, profile and display settings were left alone.
- Only one test app at a time. Each build had private `HOME` and XDG config/data/cache/state/runtime dirs under `/tmp/u2ac-live-g2/` and used `/tmp/u2ac-live-g2/ingress.sock` on `:0`. Installed Rose with the matching repo installer and pack CLI with the test app stopped. The 92 WebPs (512×512) have identical per-file SHA-256 lists for both installs. No owner app, config, installed pack or real agent was changed. Raw evidence (private, outside Git): `/home/workspace/u2ac-evidence/live-g2/20261207-164704/`. File references below are relative to that directory.
- **First X11 check:** `rose-first-startup.png` shows the rendered character, not the error panel. Only then ran live interactions. Foreground XID `65011722` remained unchanged at the logged checks. The test apps were stopped after use.

## Automated verification

Full gate exited 0 (`gate.log`, `gate.exit`): desktop build, `cargo fmt --check`, workspace/all-targets Clippy with `-D warnings`, Rust workspace tests (**385 passed**, 2 ignored), `npm test` (**183 passed**), explicit notice Vitest (**1 passed**), and typecheck. The optimized build also exited 0 (`build-retry.exit`); an initial shared-target link failed after its output directory disappeared, so it was rebuilt without changing the source. No live result uses the failed build.

```sh
python3 tools/check-rose-dialogue.py \
  schemas/examples/rose-chibi.manifest.v1.json \
  characters/rose-chibi/dialogue.vi.json \
  --pack-cli /tmp/u2ac-live-g2/g2-t12b/bin/u2ac-pack
```

Exit 0 (silent); both input hashes in `corpus.sha256`, and the checker's Python suite passed 4/4 (`corpus-unit.log`). Wave-specific tests cover expiry generation, negative-origin placement and notice priority, unknown idle continuity, unsafe pack replacement, same-state activity, and unsupported idle probing.

## Smoke and acceptance

| Check | Observation |
|---|---|
| No-dialogue pack and Task 9 variant, X11 | Installed a private copy of each. Legacy had no bubble XID after startup/click. Variant: head then belly replaced the visible line on the same XID; it was still mapped after the old deadline and was gone after its own deadline. A subsequent active bubble disappeared on approval and a click while waiting did not remap it. `fixture.log`, `fixture-{first,replaced,past-first-expiry,approval-notice}.png`. |
| Rose click zones and burst | Head, belly and skirt/legs each showed a zone line and a distinct pose. A repeat with three presses at 220 ms spacing showed a `click.burst` line (`extra-burst.png`). The first faster burst attempt did not capture the burst-specific line. |
| Menu, drag/drop, dock | The private native menu opened from right-click without a foreground change. Selected **Cho ăn** (`POSE_MENU pick=feed`), producing a visible line. Real pointer drag/drop moved `(850,380)` → `(926,390)`; a second drag settled at `(70,390)` with `docked=left` and a bubble inward at `(398,502)`. The captured docked bubble was a `drag.start` line; no distinct drop or dock-enter line was confirmed in this short sequence. `extra.log`, `extra.app.log`, `extra-{menu-popup,menu-line,docked,dock-line}.png`. |
| Attention and disconnect | A visible bubble unmapped on synthetic approval; the notice mapped at `(1178,380)` at 360×44, and the bubble stayed hidden on click. A separate `processing → error` trial hid an already-visible work-start line. `processing → interrupted → idle` was observed with a work-start line still present; no distinct `work.failure` line was confirmed. Replacing **only the private ingress path** caused `STATE disconnected` and unmapped a previously visible bubble. `live-smoke.log`, `rose-smoke.app.log`, `rose-restart.app.log`, `extra.log`. |
| Focus, passthrough and visibility | The bubble advertised `Input=False` and had an empty X11 input shape. A real `ButtonPress` delivered to a private input-only X11 probe stacked below the visible bubble, without changing foreground. Tray click-through and hide each unmapped an active bubble; show remapped Rose. `live-smoke.log`, `click-through.c`. |
| Modes, address and restart | Selected all three modes through the private tray and checked **anh** and **chị**. Im lặng still replied to a direct click, as specified; mode cadence was not timed. A dedicated retry waited for the private prefs to save: `speech_mode: quiet` and `speech_address: chị` persisted across restart, confirmed in the tray and on disk. `live-smoke.log`, `rose-smoke-setting-*.png`, `prefs-retest.log`. |
| Edges, size and visual checks | At avatar `(850,27)` the bubble flipped left to `(582,139)` with a side tail. At `(70,365)` and `(1600,385)` it was above the avatar anchor. Mini was **160×160**, Vừa **320×320**; a visible bubble was checked at both sizes. Bubble mapped at **260×200** despite the 260×96 placement size: e.g. `(880,276)` extends down to y=476, overlapping the top 96 px of the avatar at y=380. So the nominal geometry does not establish visual clearance on GTK. No persistent old-pose pixels were visible in the sampled window captures, but this did not measure per-frame ghosting or exact reduced-motion show/hide latency. The approval notice and bubble were not simultaneously mapped in the tested transition; badge overlap on a multi-agent run was not checked. `rose-restart-edge-*.png`, `rose-restart-size-*.png`, `live-smoke.log`. |
| Preview (supplementary Xvfb) | To avoid moving the owner's focus, opened private preview on disposable `:82` for both the variant and Rose. **Thử câu** mapped a line; an adjacent key replaced it; approval unmapped it and showed the notice. Foreground on `:0` did not change. This is preview evidence only. `preview.log`, `preview-*-{try,second,attention}.png`. |
| Polling-triggered comeback, X11 | After the G2 resting runs, XScreenSaver confirmed ≥190 s without input (threshold only; no idle samples logged). A one-pixel pointer move, no click, produced a visible `greet.comeback` line within the 12.5 s check window. `g2-perf.log`, `g2-idle-idle-return.png`. |
| Claude Code thật | **Đạt** cho đọc tệp, chạy shell, chờ duyệt và hoàn tất trong hồ sơ riêng; xem kết quả phát hành bên dưới. |
| Các mục còn chờ | Nghiệm thu của chủ dự án chưa thực hiện; đã có [kiểm tra cài gói trong Ubuntu sạch](ROSE_EXTENDED.md) và kết quả macOS riêng bên dưới. Chưa chạy Wayland thuần (không có phiên phù hợp; kiểm thử tự động cho trường hợp không hỗ trợ đã đạt). Các lượt Linux ở bảng này không kiểm nhiều màn hình hoặc đổi DPI. |

**Chưa kiểm khả năng phục hồi sau mất điện thật:** chủ dự án miễn phép thử này ([`DECISIONS.md`](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md)).

## Kiểm tra thoại trên macOS — 08/12/2026

Bản `e85f4de`, macOS 15.7.7 arm64, với fixture qua socket riêng. Báo cáo [`MACOS.md`](/home/workspace/u2ac-evidence/release-checks/macos/MACOS.md): **FAIL** toàn lượt do [hai lỗi bám mép và mở lại trên Retina](ROSE_BODY_EFFECTS.md#kiểm-tra-trực-tiếp-trên-macos--08122026). [Lượt kiểm tra lại sau khi sửa](ROSE_BODY_EFFECTS.md#kiểm-tra-lại-sau-khi-sửa-trên-macos) xác nhận hai lỗi cửa sổ đã được xử lý; kết quả thoại dưới đây vẫn thuộc lượt ban đầu.

| Mục | Kết quả | Bằng chứng và phạm vi |
|---|---|---|
| Bong bóng không đè avatar trên 1× và 2× | **PASS** | Khung 260×96 điểm và cây trợ năng xác nhận lời thoại; bong bóng hở 8 điểm phía trên avatar ở 1× và 8 điểm bên trái ở 2×. Cả hai cửa sổ ở trong màn Retina khi đo ở 2×. [`retina-live.log`, dòng 3–25 (1×)](/home/workspace/u2ac-evidence/release-checks/macos/retina-live.log#L3-L25), [`shared-retina2.log` (2×)](/home/workspace/u2ac-evidence/release-checks/macos/shared-retina2.log), [`voice-off.log`](/home/workspace/u2ac-evidence/release-checks/macos/voice-off.log). Chỉ xác nhận các vị trí đã đo, không xác minh điểm ảnh hay chuyển động. |
| Thoại chữ khi tắt giọng | **PASS** cho giao diện | Câu thoại vẫn hiện trong cây trợ năng, không có điều khiển media trong mẫu. Xem [kết quả trình phát và giới hạn kiểm tra âm thanh](ROSE_EXTENDED.md). |
| Chờ duyệt và lỗi | **NOT VERIFIED** | Không thử các trạng thái này trên macOS. |

## Kiểm tra phát hành với Claude Code — 07/12/2026 (UTC)

**Đạt.** Trên X11 `:0`, bản `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065` chạy từ `.deb` giải nén, với HOME/XDG và socket riêng. Ba phiên Claude Code 2.1.337 (`claude -p`, `--model haiku`, `--no-session-persistence`) đều thoát `0`. Rose nhận **18 sự kiện thật** (6/phiên), chuyển qua đọc tệp (`reading`), chạy shell (`terminal`, `tool_kind=review`), chờ duyệt (`waiting`) và hoàn tất (`completed`). Ca phê duyệt sinh `approval.requested`; Claude từ chối lệnh khi không có người duyệt.

Thu được **53 ảnh Rose** (320×320) và **13 ảnh lời thoại** (260×96); trạng thái đọc tệp chỉ kéo dài 67 ms, có trong log nhưng không có ảnh riêng. Tìm từ đánh dấu cho **0 kết quả trong 5.715 tệp cục bộ** đã kiểm tra; kết quả không bao phủ dịch vụ Claude hay dữ liệu không chứa chuỗi rõ. Kiểm tra cuối không thấy tiến trình U2AC. Lệnh chính xác (`setup.sh`, `run.sh`, `verify.sh`), SHA-256 của gói, nhật ký và ảnh: [`CLAUDE.md`](/home/workspace/u2ac-evidence/release-checks/claude/CLAUDE.md).

## Performance

Followed [PERFORMANCE.md](PERFORMANCE.md) on real `:0`, not Xvfb. Same art, scale 1, reduced motion on, one avatar at `(850,380)` and no notice. Fresh process per workload, 30 s warm-up, then three 60 s runs per workload and build. PSS sums all descendant `/proc/PID/smaps_rollup` `Pss:` values, including WebKit web and network workers, every 5 s (12 samples/run). Resting CPU uses `python3 tools/perf/perf.py tree PID --workload idle --duration 60 --interval 1`; no synthetic input during those runs, and G2's normal idle probe was left enabled. The click workload alternated real head and belly presses every 2 s (30/run), with nominal samples 0.65 or 1.65 s after a scheduled press. Actual input and sample timestamps, PIDs, PSS and mapped XIDs are in the `g{1,2}-*.jsonl` files.

### Resting CPU

| Build / run | PSS MB, mean (min–max) | CPU % of one core [counter range] |
|---|---:|---:|
| G1 1 | 148.27 (146.03–151.29) | 0.38 [0.28–0.48] |
| G1 2 | 151.24 (150.88–151.49) | 0.38 [0.28–0.48] |
| G1 3 | 153.66 (151.33–154.27) | 0.52 [0.42–0.62] |
| G2 1 | 153.58 (151.89–155.11) | 0.88 [0.78–0.98] |
| G2 2 | 155.52 (154.96–156.74) | 0.60 [0.50–0.70] |
| G2 3 | 156.68 (155.80–156.85) | 0.50 [0.40–0.60] |

No bubble mapped during resting samples; no app clicks/drags or sampled child exits. Resting PSS means were 151.06 → 155.26 MB (not the visible-workload budget). CPU means were **0.43% → 0.66%**, an observed **+0.23 percentage points**; run means spanned 0.38–0.52% and 0.50–0.88%. Counter-only mean ranges were 0.33–0.53% and 0.56–0.76%; they do not include shared-host variance (one-minute load at resting run boundaries 34–82). **The idle CPU budget was not met in this run.** The tool's absolute idle threshold of 1% is a separate metric and does not change that verdict.

### Visible-bubble PSS — exploratory, not a release pass

| Build / run | Full-tree PSS MB, mean (min–max) | Bubble mapped at sample |
|---|---:|---:|
| G1 1 | 156.53 (153.06–157.20) | No bubble (baseline) |
| G1 2 | 157.20 (157.16–157.22) | No bubble (baseline) |
| G1 3 | 157.17 (156.56–157.38) | No bubble (baseline) |
| G2 1 | 159.46 (155.65–160.12) | 12/12 |
| G2 2 | 160.32 (159.73–160.80) | 12/12 |
| G2 3 | 160.39 (160.16–160.57) | 12/12 |

Both app logs show 90 clicks with no drags during the click workload; geometry stayed fixed. Actual sample offsets from the last recorded input command completion were 0.61–1.91 s (G1) and 0.62–1.76 s (G2). Verified G2's mapped XID at every sample and captured a visible line in each run (`g2-click-*-bubble.png`). Observed means: 156.97 → 160.05 MB (decimal); run means spanned 156.53–157.20 and 159.46–160.39 MB. The unrounded delta, **+3,088,128 bytes**, is numerically below **+40,000,000 bytes**.

This comparison is **not exclusive**. The owner app was left alone, not stopped to satisfy the PSS procedure. Before and after each 60 s run, checked readable `/proc/*/maps` outside the test tree for WebKitGTK 4.1 and JavaScriptCoreGTK 4.1. The G1 click run 2 end scan found a foreign `rust-lld` JSC mapping; other endpoint scans found no readable matching foreign mapping. Each scan also had 462–542 unreadable process maps; transient mappings between scans are unknown. No owner mapping was identified in the readable snapshots, but that does not prove the owner's mappings were absent throughout or that no PSS was apportioned outside the test trees. See `g1-perf.log` and `g2-perf.log`; no speculative adjustment was applied to PSS. Không dùng lượt đo PSS lịch sử này để chấm ngân sách phát hành; xem kết quả đo USS trên Xvfb riêng bên dưới.

## Final-review geometry retest

On the integrated fix, an optimized custom-protocol build with the installed Rose pack ran on a disposable single-monitor Xvfb X11 display (1440×920, scale factor 1). `xwininfo` reproduced the old **260×200** GTK bubble against the pre-fix build. With the fix, the mapped size was **260×96** both at Vừa (avatar **320×320**) and Mini (**160×160**). At both sizes the bubble cleared Rose above the initial position, moved to a non-overlapping side slot when Rose moved to `y=5`, and was unmapped when a synthetic approval mapped the **360×44** notice. A dialogue fixture with fallback attention art also showed its badge with the bubble unmapped. These are sampled geometry checks, not compositor frame-timing or multi-monitor tests.

## Kiểm tra hiệu năng phát hành

Các số CPU/PSS phía trên là dữ liệu lịch sử, không phải kết quả nghiệm thu. Mức PSS +5,03 MB trong lần thăm dò sau đó cũng chỉ so ứng viên hiện bong bóng với chính nó lúc rảnh, không phải phép so với baseline cùng tải để chấm trần +40 MB.

Phép đo trước khi sửa ngày 08/12/2026 (UTC+09:00) trên bản `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065`: **không đạt (FAIL)** trên Xvfb riêng `:97`. Đủ 3 cặp hợp lệ, cả 6 lượt đo CPU ≥600 giây. Trung vị chênh lệch theo cặp: USS lúc rảnh **+27,96 MB** [+27,31 đến +30,20] — FAIL (trần +15 MB); CPU lúc rảnh **+1,3617 điểm phần trăm** [+0,9950 đến +1,8517] — FAIL (nhiễu baseline 0,2900 điểm); USS khi ứng viên hiện lời thoại so với 0.2.0 đã cài cùng tải **+28,48 MB** [+27,99 đến +32,01] — chỉ là đối chiếu lịch sử, không phải kết luận đặc tả thoại §6.

Theo [quyết định của chủ dự án](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md), dùng USS để chấm bộ nhớ khi phát hành; PSS vẫn dùng để chấm đặc tả thoại §6. Xvfb kết xuất phần mềm và không có compositor của phiên thật; không suy rộng kết quả CPU sang `:0`. Máy vẫn có tải chung. Xem [phương pháp đối chiếu](PERFORMANCE.md#kiểm-tra-phát-hành--08122026-utc0900) và [`PERF.md`](/home/workspace/u2ac-evidence/release-checks/perf/PERF.md).

Đăng ký trước 1.272 đường dẫn MP3 tốn 10,7 MB heap riêng dù tắt giọng; `3e00c1a` chỉ cấp quyền khi cần phát clip. `ea73b99` bỏ các lần gửi phần lẻ độ no và đồng hồ chỉ dùng trong Sổ tay sang WebKit khoảng mỗi giây khi Sổ tay đóng; phép thử có kiểm soát giảm CPU 0,56 điểm phần trăm. Chưa cô lập được phần hồi quy CPU còn lại. Xem [nguyên nhân và bản sửa](PERFORMANCE.md#nguyên-nhân-và-bản-sửa).

**Lượt đo lịch sử sau khi sửa (`bbec487`): không đạt theo ngân sách cũ (FAIL).** Ba cặp xen kẽ cho mỗi phép so sánh, cả 9 lượt đo CPU lúc rảnh ≥600 giây trên Xvfb riêng. So với binary đã cài 0.2.0, USS lúc rảnh **+15,83 MB** (trần +15 MB) và CPU **+0,5100 điểm phần trăm** (nhiễu baseline 0,2433 điểm). Bong bóng so với bản sau Nhóm 1 (`5414954`) cùng tải: **+9,72 MB USS — PASS** (trần +40 MB); PSS quan sát **+10,68 MB**, dưới +40 MB nhưng **chưa xác minh nghiệm thu PSS theo §6** vì cây WebKitGTK 4.1 của chủ dự án vẫn chạy. Xvfb kết xuất phần mềm; không suy rộng CPU sang màn hình thật. Xem [SHA-256, phương pháp và dữ liệu đo lại](PERFORMANCE.md#đo-lại-sau-khi-sửa).

**Gói cuối vòng 2 (`33fcc8b`): đạt (PASS) ngân sách hiệu năng tổng hợp do chủ dự án chốt.** So với 0.2.0 đã cài trên Xvfb riêng, USS lúc rảnh **+15,05 MB** (trần **+20 MB**), CPU **+0,71 điểm phần trăm** (trần **+1,0 điểm**). So tổng hợp vẫn vượt mốc +15 MB và CPU vẫn tăng; [trạng thái theo đặc tả từng nhóm](PERFORMANCE.md#ngân-sách-theo-từng-đặc-tả-rose) không thay đổi.

Bong bóng so với bản sau Nhóm 1 `5414954` cùng tải: **+11,40 MB USS — PASS** (trần +40 MB); PSS quan sát **+12,18 MB**, dưới +40 MB nhưng **chưa xác minh nghiệm thu PSS theo §6** vì cây WebKitGTK 4.1 của chủ dự án vẫn chạy. Kết quả này không xác nhận yêu cầu CPU idle không tăng của §6. Gate gói cuối đạt ngay lượt đầu. Xem [nguồn baseline, quy kết và dữ liệu vòng 2](PERFORMANCE.md#vòng-2-gói-cuối-33fcc8b).

**Phát âm thanh gói cuối (`33fcc8b`): đạt trên Ubuntu 22.04 sạch.** Voice ON **24/24**; cả hai lượt voice OFF hiện thoại chữ, PCM bằng 0 và không mở clip. Xem [kết quả cuối](ROSE_EXTENDED.md#phát-âm-thanh-gói-cuối--vòng-2); số 25/25 là [lượt lịch sử trên `bfe17bd`](ROSE_EXTENDED.md#lịch-sử-kiểm-tra-trên-ubuntu-sạch--07122026-utc).
