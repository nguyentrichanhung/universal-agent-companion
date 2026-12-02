# Kiểm chứng kỹ thuật U2AC — Phase 0

Báo cáo sau vòng sửa R1, 2026-12-02. `verified` = có bằng chứng cho phát biểu và phạm vi ghi rõ (không đồng nghĩa mọi lần PASS); `untested` = chưa chạy phép thử tương ứng; `unknown` = chưa có kết quả để kết luận; `proposed` = đề xuất, không phải năng lực đã chứng minh.

## Đối chiếu G0 (Plan §9)

| Yêu cầu | Trạng thái | Bằng chứng và giới hạn |
|---|---|---|
| 1. Overlay trên macOS: trong suốt, kéo, click-through, khôi phục, HiDPI | `unknown` | Chờ người dùng chạy [MAC_CHECKLIST.md](MAC_CHECKLIST.md). Không thay bằng phép thử Linux hoặc build CI. |
| 1. Overlay trên Linux (bằng chứng bổ sung) | `verified` | GNOME Xorg: cả 3/3 lượt kiểm chính thức sau sửa R1 đạt 9/9, gồm đối chứng click trên hai cửa sổ. Chi tiết và lượt chỉnh phép đo bên dưới. |
| 2. Fixture sanitized từ Codex CLI và Claude Code CLI thật | `verified` | Codex: headless 12, tương tác 13; Claude Code: headless 19, tương tác 16. `cargo test -p u2ac-protocol --test schema` kiểm schema; grep kiểm các mẫu dữ liệu nhạy cảm không phát hiện trùng. Xem [ma trận provider](../integration/PROVIDER_CAPABILITIES.md) và phụ lục. |
| 2. Codex Desktop và Claude Desktop | `untested` | Tài liệu có mô tả hook; không có capture Desktop. Chờ người dùng chạy [MAC_CHECKLIST.md](MAC_CHECKLIST.md); kết quả Mac `unknown`. |
| 3. Replay qua socket → overlay | `verified` | Replay tổng hợp có `working`; replay headless thật của Codex và Claude có chuỗi riêng bên dưới. Replay không phải live end-to-end. |
| 3. Duyệt, lỗi, ngắt | `verified` cho các tín hiệu đã thu | Cả hai CLI có `approval.requested`; `waiting` hiện trong replay tổng hợp. Claude có `tool.failed` thật, `error` hiện khi replay; `turn.failed` `untested`. Codex có `turn.interrupted` thật; pose `interrupted` không được xác nhận trong phép thử màn hình (`untested`). Kết quả duyệt trực tiếp không quan sát được; Không thấy sự kiện từ hook Claude đã đăng ký khi từ chối trong hộp thoại thủ công. |
| 4. Companion tắt/socket vắng, hook trung tính và latency | `verified` | Payload hợp lệ: exit 0, stdout rỗng khi socket vắng/stale. Đầu ghi stdin không đóng: hook vẫn tự thoát. Wall time và ngân sách socket tách riêng bên dưới. |
| 4. Phiên live của cả hai provider khi chủ động đóng companion | `verified` trên Linux, cả binary trước và sau sửa R1 | Controller chạy CLI thật, companion tắt, socket mặc định stale, project đã trust, quyền sẵn có, không thêm cờ. Claude Code 2.1.333 và Codex CLI 0.172.0 đều hoàn thành đọc/giải thích hàm, exit 0. Lần cuối dùng binary sau vòng sửa R1 thứ hai (đã đối chiếu `cmp`): mọi hook U2AC của Claude kết thúc status 0 (12–295 ms), mọi hook Codex `Completed`, 0 hook lỗi. Đối chứng ngay trước đó: listener ở socket mặc định nhận 5/5 sự kiện, file capture mode 600. |
| 5. Năm ADR kèm lựa chọn và rủi ro | `verified` có bản nháp, quyết định `proposed` | [Framework](../adr/ADR-001-framework.md), [sự kiện](../adr/ADR-002-event-interfaces.md), [reducer](../adr/ADR-003-authoritative-reducer.md), [cài hook](../adr/ADR-004-hook-installation.md), [pack](../adr/ADR-005-character-format.md). |
| 6. Review độc lập và duyệt người dùng | R1 `REQUEST_CHANGES` → đã sửa; duyệt G0 `unknown` | R1 (openai-codex/gpt-6.2-astra, độc lập với người viết) review toàn nhánh: 2 Critical, 9 Important, 5 Minor. Vòng sửa 1 + re-review của R1: 11 đã xử lý, 5 một phần, 4 Important mới. Controller sửa trực tiếp phần còn lại (ranh giới thư mục/endpoint, `host_id` = `local`, hook fail-open khi không tạo được thread, timeout đọc của listener, bước trust Codex, biến zsh trong checklist); 47 test và `linux-check` 9/9 sau sửa. Không có re-review thứ hai; R1 không phải duyệt G0. |

## Linux — overlay và replay

`verified`: Ubuntu 22.04.5 x86_64, GNOME Shell trên Xorg `:0`, NVIDIA RTX A5000, WebKitGTK 4.1 phiên bản 2.50.4, Rust 1.99.1, Tauri 2.13.0 ([lockfile](../../spikes/Cargo.lock)). `untested`: Wayland, nhiều màn hình, tháo màn hình, sleep/wake; phép focus chỉ so cửa sổ active trước/sau replay, không chứng minh mọi trường hợp show/đổi pose.

`verified`: `DISPLAY=:0 bash spikes/overlay/linux-check.sh` ([script](../../spikes/overlay/linux-check.sh)). Mỗi lượt lưu `check.log`, log overlay và ảnh chỉ cắt vùng overlay trên nền cửa sổ thử, trong thư mục riêng 0700, không lưu ảnh desktop toàn màn hình. Cột click ghi `(overlay / cửa sổ dưới)`.

| Lượt R1 | Exit / phép kiểm | Click đối chứng → xuyên → tray | Kéo / trong suốt / HiDPI |
|---|---|---|---|
| 1 | 0 / 9 PASS | `0/0 → 1/0 → 1/1 → 2/1` | 132 px / AE=0 / 640×640 |
| 2 | 0 / 9 PASS | `0/0 → 1/0 → 1/1 → 2/1` | 132 px / AE=0 / 640×640 |
| 3 | 0 / 9 PASS | `0/0 → 1/0 → 1/1 → 2/1` | 132 px / AE=0 / 640×640 |

Cả ba lượt: focus không đổi khi replay, cửa sổ gốc 320×320. HiDPI R1 đo kích thước vật lý; độ sắc nét chưa xem lại bằng mắt. Tọa độ tray cố định theo GNOME 1920×1080; không tổng quát hóa sang cấu hình khác. Log tổng hợp cục bộ: `/tmp/u2ac-p0/r1-linux-final.log`. Khi chỉnh phép đo, ba lượt dùng cửa sổ thử không qua WM đều exit 1 (một lượt sai stacking, hai lượt không có cửa sổ active); ba lượt với cửa sổ qua WM nhưng quá nhỏ đều exit 1 vì nền thử không phủ vùng capture. Sau khi cho WM bố trí nền thử phủ vùng crop, chạy đủ ba lượt trên cùng bản script cuối, không chọn lượt xanh. Hai bản log chỉnh phép đo cục bộ: `r1-linux-runs.log`, `r1-linux-managed.log`. Trước R1, controller cũng ghi nhận một lượt mất click đầu.

- Tổng hợp (cả ba lượt): `idle → processing → reading → processing → coding → terminal → processing → waiting → processing → working → completed → idle`. Event tổng hợp `tool.started` với category `other` kiểm pose `working`.
- Codex headless thật (cả ba lượt, fixture không đổi): `idle → processing → terminal → processing → coding → processing → terminal → processing → completed → idle`.
- Claude headless thật (controller trước R1): `idle → processing → reading → processing → coding → terminal → error → completed → idle`.

## Capture CLI và giới hạn

`verified`: Trong project thử trên Linux, `codex exec --sandbox workspace-write` (Codex CLI 0.172.0) và `claude -p --permission-mode acceptEdits --allowedTools 'Bash(python3 -m pytest*)'` (Claude Code 2.1.333) sinh fixture headless (chỉ chứng minh vòng đời, không chứng minh chế độ quyền mặc định); phiên TUI `codex` và `claude` sinh fixture tương tác. `u2ac-listen` ghi metadata đã chuẩn hóa, người dùng trust hook Codex qua `/hooks`. Lần thu đầu dùng override socket; [kịch bản mới](INTERACTIVE_CAPTURE.md) và lần thu Codex TUI thành công dùng socket mặc định do daemon không nhận env từ terminal. `codex exec` kiểm riêng với override nhận 6 sự kiện. Nguồn kết quả thực tế là [ma trận](../integration/PROVIDER_CAPABILITIES.md) và [fixtures](../../fixtures/), không phải các thao tác dự kiến trong kịch bản.

`verified`: `PermissionRequest` thiếu `tool_use_id` ở cả hai; chỉ suy liên hệ nếu có một tool đang chạy phù hợp. Cho phép dẫn đến `PostToolUse` của tool trong lần thử, không phải sự kiện `approval.resolved`. Codex từ chối hoặc Esc sinh `Interrupt`, nhưng `/exit` qua daemon không thấy `SessionEnd`. Hộp thoại từ chối thủ công của Claude không phát sự kiện từ các hook đã đăng ký; lượt mới dọn approval/tool cũ. `PermissionDenied` trong auto mode chưa kiểm. Esc của Claude `untested` trong phiên vì hook có sẵn chặn tác vụ thử. `SubagentStop` sau `Stop` và `PreToolUse` không có kết thúc là nhiễu trong trace Claude; nguồn cụ thể `unknown`. Codex đọc qua Bash nên trace hiện `terminal` thay vì `reading`; `testing` không xuất hiện vì không phân loại nội dung lệnh.

## Độ trễ hook trên Linux

`verified` (R1): `cargo build --release -p u2ac-hook-bridge`; dùng Python `time.perf_counter()` đo wall time của 200 lần cho mỗi trường hợp, gồm tạo process, đọc payload thử hợp lệ `protocol/tests/data/claude/pre_tool_use.json`, normalize và gửi. Mọi lần exit 0, stdout 0 byte. Log số liệu: `/tmp/u2ac-p0/latency-r1.txt`.

| Socket | p50 (ms) | p95 (ms) | Max (ms) | Kết quả |
|---|---:|---:|---:|---|
| Vắng | 3,924 | 4,487 | 6,626 | Fail-open |
| Stale (bind, đóng socket) | 3,808 | 4,411 | 6,404 | Fail-open |
| Listener hoạt động | 3,883 | 4,499 | 5,392 | Nhận 200/200 |

Ngân sách **connect + write** vẫn 100 ms (giới hạn trong code, không phải percentile đo riêng). Deadline **toàn hook** 500 ms, gồm đọc stdin; khi giữ đầu ghi mở sau khi gửi payload, wall time 516,417 ms (gồm spawn/lập lịch), exit 0, stdout 0 byte. `cargo test --workspace` đạt 46 test (gồm test stdin chưa đóng và asset thật); `cargo fmt --check` PASS. `untested`: latency Mac, event-to-frame và CPU/RAM overlay.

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

`verified`: [Workflow](../../.github/workflows/spike-macos.yml) chuyển từ `macos-14` đã nghỉ sang `macos-latest` sau lượt đầu không chạy được; lượt thứ hai fail ở test tính năng ghi stdin cũ (tính năng đã bị xóa sau R1). Lượt thứ ba thành công trên runner macOS 26.7.2 arm64: test protocol + bridge đạt, build `.app` arm64 chưa ký (binary `u2ac-overlay`) và các binary bridge Mach-O arm64; artefact `u2ac-spike-macos-arm64` đã tải về và kiểm nội dung. Build trước R1 không chứng minh build CI của bản sửa R1 hoặc runtime overlay trên Mac. `unknown`: cấu hình spike dùng `macOSPrivateApi`, không có bằng chứng ký/notarize hay phân phối App Store.

## Phụ lục bằng chứng và công việc còn mở

- `verified`: [Upstream audit](UPSTREAM_AUDIT.md) ghi mã MIT, đối chiếu path/symbol; `npm test` 209 PASS là test upstream, không phải tích hợp. Giấy phép art Rose Chibi `unknown`. Task 3 kiểm 9 test pack, gồm asset thật; schema/loader spike không kiểm giới hạn decode/tổng pack.
- `verified`: Ledger controller tại `/home/workspace/universal-agent-companion/.superpowers/sdd/2026-12-02-u2ac-phase0/` (`progress.md`, `task-1-report.md` đến `task-6-report.md`, `fix-turn-report.md`, `notes.md`, `latency.txt`). Ledger ghi Task 2 kiểm lại 21 test, Task 5 kiểm lại 38 test kèm fmt. Fix lượt mới: `cargo test --workspace` RED trước fix (`Waiting` thay vì `Processing`), GREEN sau fix với 13 test reducer và 4 test schema. Lệnh kiểm fixture nhạy cảm của Phase 0: `grep -E -c 'SECRET|/home/|/tmp/|calc|prompt|tool_input'` trên các capture headless, 0 khớp mỗi file; không phải chứng minh không thể rò dữ liệu.
- `verified`: Log CI cục bộ tại `/tmp/u2ac-p0/ci-watch.log` và `ci-watch2.log`; bằng chứng thời gian hook dùng `latency.txt` từ ledger. Bản sửa R1 không ghi stdin thô; không đưa ảnh thử vào Git.
- `verified`: Overlay panic ở setup với thư mục socket không phải 0700. `proposed`: báo lỗi rõ ràng thay vì panic, bổ sung stale timeout cho Codex daemon và sửa phép thử khôi phục phụ thuộc timing/tọa độ; xem [backlog và rủi ro](../../TASKS.md).

- Còn mở: duyệt G0, chạy CI Mac với bản sửa R1 và kiểm runtime/Retina/menu bar trên Mac thật, thử hook Desktop, Wayland, quan sát pose ngắt trên màn hình và các hạng mục P1 (stale, tương quan đầy đủ, tray/stacking, lỗi socket dễ hiểu).
