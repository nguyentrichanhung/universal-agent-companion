# Kiểm chứng kỹ thuật U2AC — Phase 0

Báo cáo tại mốc Task 9, 2026-12-02. `verified` = có bằng chứng cho phát biểu và phạm vi ghi rõ (không đồng nghĩa mọi lần PASS); `untested` = chưa chạy phép thử tương ứng; `unknown` = chưa có kết quả để kết luận; `proposed` = đề xuất, không phải năng lực đã chứng minh.

## Đối chiếu G0 (Plan §9)

| Yêu cầu | Trạng thái | Bằng chứng và giới hạn |
|---|---|---|
| 1. Overlay trên macOS: trong suốt, kéo, click-through, khôi phục, HiDPI | `unknown` | Chờ người dùng chạy [MAC_CHECKLIST.md](MAC_CHECKLIST.md). Không thay bằng phép thử Linux hoặc build CI. |
| 1. Overlay trên Linux (bằng chứng bổ sung) | `verified` | GNOME Xorg: 2/3 lượt cuối đạt 8/8. Lượt còn lại mất click đầu, nên không xác nhận được click-through trong lượt đó. Chi tiết bên dưới. |
| 2. Fixture sanitized từ Codex CLI và Claude Code CLI thật | `verified` | Codex: headless 12, tương tác 13; Claude Code: headless 19, tương tác 16. `cargo test -p u2ac-protocol --test schema` kiểm schema; grep kiểm các mẫu dữ liệu nhạy cảm không phát hiện trùng. Xem [ma trận provider](../integration/PROVIDER_CAPABILITIES.md) và phụ lục. |
| 2. Codex Desktop và Claude Desktop | `untested` | Tài liệu có mô tả hook; không có capture Desktop. Chờ người dùng chạy [MAC_CHECKLIST.md](MAC_CHECKLIST.md); kết quả Mac `unknown`. |
| 3. Replay qua bridge → overlay | `verified` | Replay tổng hợp qua socket trên Xorg có `idle`, `processing`, hoạt động tool (`reading`, `coding`, `terminal`) và `completed`; không ghi nhận nhãn literal `working` trong chuỗi. Controller còn replay fixture Claude thật với `error`. Replay không phải live end-to-end từ cả hai provider. |
| 3. Duyệt, lỗi, ngắt | `verified` cho các tín hiệu đã thu | Cả hai CLI có `approval.requested`; `waiting` hiện trong replay tổng hợp. Claude có `tool.failed` thật, `error` hiện khi replay; `turn.failed` `untested`. Codex có `turn.interrupted` thật; pose `interrupted` không được xác nhận trong phép thử màn hình (`untested`). Kết quả duyệt trực tiếp không quan sát được; Claude từ chối không phát sự kiện trong phiên thử. |
| 4. Companion tắt/socket vắng, hook trung tính và latency | `verified` trong điều kiện đã thử | Bridge exit 0, stdout rỗng khi socket vắng/stale theo test. Phiên Codex TUI đi sai socket do env daemon vẫn chạy nhưng không thu được event ở listener riêng. Các percentile bên dưới không phải độ trễ toàn phiên hay từ event tới màn hình. |
| 4. Phiên live của cả hai provider khi chủ động đóng companion | `untested` riêng | Có phép thử bridge khi socket vắng và quan sát Codex nêu trên; không có trace đối chứng chạy phép thử đóng overlay cho cả hai CLI. |
| 5. Năm ADR kèm lựa chọn và rủi ro | `verified` có bản nháp, quyết định `proposed` | [Framework](../adr/ADR-001-framework.md), [sự kiện](../adr/ADR-002-event-interfaces.md), [reducer](../adr/ADR-003-authoritative-reducer.md), [cài hook](../adr/ADR-004-hook-installation.md), [pack](../adr/ADR-005-character-format.md). |
| 6. Review độc lập và duyệt người dùng | `untested` (R1 chưa diễn ra); `unknown` (duyệt G0) | Chưa có reviewer, verdict hoặc phê duyệt; tài liệu này không trình G0. Không coi G0 đạt, nhất là khi chưa có kiểm chứng macOS. |

## Linux — overlay và replay

`verified`: Ubuntu 22.04.5 x86_64, GNOME Shell trên Xorg `:0`, NVIDIA RTX A5000, WebKitGTK 4.1 phiên bản 2.50.4, Rust 1.99.1, Tauri 2.13.0 ([lockfile](../../spikes/Cargo.lock)). `untested`: Wayland, nhiều màn hình, tháo màn hình, sleep/wake; phép focus chỉ so cửa sổ active trước/sau replay, không chứng minh mọi trường hợp show/đổi pose.

`verified`: `DISPLAY=:0 bash spikes/overlay/linux-check.sh` ([script](../../spikes/overlay/linux-check.sh)), kết quả lượt cuối của người thực hiện:

| Phép thử | Kết quả đã quan sát | Ảnh/log cục bộ dưới `/tmp/u2ac-p0/linux/` |
|---|---|---|
| Trong suốt | PASS; góc 8×8 trùng nền (AE=0), cửa sổ 320×320 | `corner-unmapped.png`, `corner-visible.png`, `corner-diff.png` |
| Replay tổng hợp | PASS; `processing → reading → processing → coding → terminal → processing → waiting → processing → completed → idle` | `replay-01.png` đến `replay-11.png`, `overlay-1.log` |
| Click / click-through | PASS lượt này; click 0→1, bật click-through giữ 1→1 | `report.txt` |
| Khôi phục | PASS lượt này; tắt qua socket 1→2, qua tray 2→3 | `tray-menu.png`, `report.txt` |
| Kéo | PASS; dịch ngang 132 px | `report.txt` |
| HiDPI | PASS; 640×640 pixel; ảnh kiểm riêng sắc nét và trong suốt | `hidpi.png` |
| Focus | PASS; cửa sổ active không đổi trước/sau replay | `report.txt` |

`verified`: Controller chạy lại hai lần: lần 1 exit 1, Click 0→0 sau khi map (PASS ở các mục khác nhưng click-through không có đối chứng); lần 2 exit 0, 8/8 PASS. Lượt sớm hơn từng không tăng click sau khôi phục qua socket và có vấn đề stacking. Khi đo HiDPI lần cuối của worker, polling gặp `BadWindow` lúc cửa sổ cũ biến mất, thử lại thành công. Script dùng tọa độ tray cố định `(1714,13)`, không phải phép thử độc lập độ phân giải. Xem `linux-rerun-1.out` và `linux-rerun-2.out` tại `/tmp/u2ac-p0/`; không dùng bản `report.txt` sao từ lần FAIL vì chưa được ghi mới.

`verified`: Task 5 kiểm riêng fallback khi không có pack (process còn chạy sau 3 giây), kéo/click-through và hide/show/quit qua tray. Controller dùng `u2ac-replay` với `fixtures/claude/headless-linux.jsonl` trên `:0`: `idle → processing → reading → processing → coding → terminal → error → completed → idle`; `/tmp/u2ac-p0/verify5/ov.log`, `strip.png`. Ảnh có nội dung desktop người dùng, không commit hay chia sẻ mặc định.

## Capture CLI và giới hạn

`verified`: Trong project thử trên Linux, `codex exec --sandbox workspace-write` (Codex CLI 0.172.0) và `claude -p --permission-mode acceptEdits` (Claude Code 2.1.333) sinh fixture headless; phiên TUI `codex` và `claude` sinh fixture tương tác. `u2ac-listen` ghi metadata đã chuẩn hóa, người dùng trust hook Codex qua `/hooks`. [Kịch bản](INTERACTIVE_CAPTURE.md) dùng override socket ở lần đầu; lần thu Codex TUI thành công dùng socket mặc định do daemon không nhận env từ terminal. `codex exec` kiểm riêng với override nhận 6 sự kiện. Nguồn kết quả thực tế là [ma trận](../integration/PROVIDER_CAPABILITIES.md) và [fixtures](../../fixtures/), không phải các thao tác dự kiến trong kịch bản.

`verified`: `PermissionRequest` thiếu `tool_use_id` ở cả hai; liên hệ với tool mới nhất là suy ra. Cho phép dẫn đến `PostToolUse` của tool trong lần thử, không phải sự kiện `approval.resolved`. Codex từ chối hoặc Esc sinh `Interrupt`, nhưng `/exit` qua daemon không thấy `SessionEnd`. Claude từ chối không phát sự kiện; lượt mới dọn approval/tool cũ. Esc của Claude `untested` trong phiên vì hook có sẵn chặn tác vụ thử. `SubagentStop` sau `Stop` và `PreToolUse` không có kết thúc là nhiễu trong trace Claude; nguồn cụ thể `unknown`. Codex đọc qua Bash nên trace hiện `terminal` thay vì `reading`; `testing` không xuất hiện vì không phân loại nội dung lệnh.

## Độ trễ hook trên Linux

`verified`: Controller đo wall time bao gồm spawn, bản release trên Ubuntu 22.04 x86_64, 200 lần mỗi trường hợp. Build: `cd spikes && cargo build --release -p u2ac-hook-bridge`; mẫu lệnh: `target/release/u2ac-hook --provider claude < protocol/tests/data/claude/pre_tool_use.json` với socket theo từng trường hợp. Số liệu nguồn trong phụ lục; không dùng số 0,00 s từ `/usr/bin/time -f %e` của lượt worker do độ phân giải 0,01 s.

| Socket | p50 (ms) | p95 (ms) | Max (ms) | Kết quả |
|---|---:|---:|---:|---|
| Vắng | 3,56 | 4,32 | 4,89 | Fail-open |
| Stale (bind, không listen) | 3,60 | 4,59 | 5,31 | Fail-open |
| Listen, không accept (backlog đầy) | 3,49 | 4,02 | 4,43 | Không treo hook |
| Listener hoạt động | 3,54 | 4,33 | 10,27 | Nhận 200/200 |

`verified`: `cd spikes && cargo test -p u2ac-hook-bridge` đạt 7 test khi controller kiểm Task 4. Ngân sách connect/write 100 ms; stdin và raw I/O không nằm trong ngân sách. Capture thô qua `U2AC_RAW_DIR` hiện chỉ dùng trên Linux do canonicalization `/tmp` trên Mac. `untested`: hiệu năng overlay (event-to-frame, CPU/RAM), ngưỡng end-to-end và latency Mac.

## macOS — từng nhóm của checklist

Mọi kết quả runtime dưới đây `unknown` — **chờ người dùng chạy [MAC_CHECKLIST.md](MAC_CHECKLIST.md)**. Codex Desktop và Claude Desktop vẫn `untested`.

| Mục | Trạng thái |
|---|---|
| 0–1. Phiên bản macOS, chip/màn hình thực tế, giải nén và mở app | `unknown` |
| 2.1–2.5. Transparency/alpha, kéo, click-through, khôi phục menu bar, Retina | `unknown` |
| 3.1–3.5. Focus, màn hình thứ hai, Spaces, fullscreen, ẩn/hiện và thoát | `unknown` |
| 4. Replay, log STATE, pose không nháy | `unknown` |
| 5. Fail-open, exit/output và thời gian | `unknown` |
| 6. CLI, phiên bản provider và số sự kiện | `unknown` |
| 7. Desktop: listener mặc định, hook Codex/Claude, từ chối quyền | `unknown` (hai app `untested`) |
| 8. Log/ảnh người dùng gửi lại | `unknown` |

`verified`: [Workflow](../../.github/workflows/spike-macos.yml) chuyển từ `macos-14` đã nghỉ sang `macos-latest` sau lượt đầu không chạy được; lượt thứ hai fail ở test capture thô (chỉ dành cho Linux, đã giới hạn test về Linux). Lượt thứ ba thành công trên runner macOS 26.7.2 arm64: test protocol + bridge đạt, build `.app` arm64 chưa ký (binary `u2ac-overlay`) và các binary bridge Mach-O arm64; artefact `u2ac-spike-macos-arm64` đã tải về và kiểm nội dung. Build thành công không chứng minh runtime overlay trên Mac. `unknown`: cấu hình spike dùng `macOSPrivateApi`, không có bằng chứng ký/notarize hay phân phối App Store.

## Phụ lục bằng chứng và công việc còn mở

- `verified`: [Upstream audit](UPSTREAM_AUDIT.md) ghi mã MIT, đối chiếu path/symbol; `npm test` 209 PASS là test upstream, không phải tích hợp. Giấy phép art Rose Chibi `unknown`. Task 3 kiểm 9 test pack, gồm asset thật; schema/loader spike không kiểm giới hạn decode/tổng pack.
- `verified`: Ledger controller tại `/home/workspace/universal-agent-companion/.superpowers/sdd/2026-12-02-u2ac-phase0/` (`progress.md`, `task-1-report.md` đến `task-6-report.md`, `fix-turn-report.md`, `notes.md`, `latency.txt`). Ledger ghi Task 2 kiểm lại 21 test, Task 5 kiểm lại 38 test kèm fmt. Fix lượt mới: `cargo test --workspace` RED trước fix (`Waiting` thay vì `Processing`), GREEN sau fix với 13 test reducer và 4 test schema. Lệnh kiểm fixture nhạy cảm của Phase 0: `grep -E -c 'SECRET|/home/|/tmp/|calc|prompt|tool_input'` trên các capture headless, 0 khớp mỗi file; không phải chứng minh không thể rò dữ liệu.
- `verified`: Log CI cục bộ tại `/tmp/u2ac-p0/ci-watch.log` và `ci-watch2.log`; bằng chứng thời gian hook dùng `latency.txt` từ ledger. Raw capture và ảnh desktop chỉ dùng cục bộ, không cần để dựng lại test schema/reducer.
- `verified`: Overlay panic ở setup với thư mục socket không phải 0700. `proposed`: báo lỗi rõ ràng thay vì panic, bổ sung stale timeout cho Codex daemon và sửa phép thử khôi phục phụ thuộc timing/tọa độ; xem [backlog và rủi ro](../../TASKS.md).
