# Báo cáo G2 — Tích hợp local (P2)

Ngày: 04/12/2026. Nhánh: `u2ac/p2`. Tiêu chí G2 (TASKS.md): nhận trace thật của hai CLI qua đường cài đặt của sản phẩm, và xác nhận không tác động tới luồng agent hay cấu hình không liên quan.

**Duyệt:** chủ dự án duyệt G2 ngày 04/12/2026. Các mục chưa kiểm (`untested`) chuyển sang các giai đoạn sau.

Nhãn bằng chứng: **verified** = controller tự chạy lại và đọc kết quả; **reported** = do subagent báo, controller chưa chạy lại; **observed** = thấy khi chạy nhưng chưa kiểm có hệ thống; **untested** = chưa kiểm.

Máy Linux: Ubuntu 22.04 x86_64, Claude Code 2.1.334, Codex CLI 0.172.0. Máy Mac: M1, macOS 15.7.7, Claude Code 2.1.326, Codex CLI 0.173.0.

## 1. Kết quả theo tiêu chí

| Tiêu chí | Kết quả | Nhãn |
|---|---|---|
| Test Rust toàn workspace, clippy `--all-targets -D warnings`, fmt (04/12, trước phiên cấu hình thật) | 196 test đạt, 0 lỗi | verified (Linux) |
| Test TS (Vitest) và typecheck | 26 test đạt | verified (Linux) |
| `u2ac-setup` cài, kiểm tra, gỡ với `claude`/`codex` thật trong HOME tạm (`tests/real_cli.rs`) | đạt | verified (Linux) |
| CI Linux + macOS (fmt, clippy, test Rust/TS, build Tauri, artefact có `bin/u2ac-setup` và `share/u2ac/plugin/`) | cả hai job xanh trên bản artefact đã dùng ở Mac và trên bản cuối của nhánh (04/12, 12:00) | verified (GitHub Actions) |
| Cài qua bố cục artefact (`bin/` + `share/u2ac/plugin`) trong HOME tạm, thư mục app 0775 như P1 tạo | cài exit 0, báo đã bỏ quyền ghi nhóm; gỡ exit 0 | verified (Linux) |
| Độ trễ hook qua lệnh đã cài (mục 3) | p95 ≤ 10,5 ms ở cả 3 chế độ, 0 lần exit khác 0 | verified (Linux) |
| `u2ac-setup status` khi companion thật đang chạy (HOME tạm, gọi trực tiếp lệnh hook đã cài một lần mỗi provider) | trước: "Companion chưa nhận sự kiện nào"; sau: "đã nhận sự kiện 0 phút trước, kể từ khi app khởi động" cho cả hai | verified (Linux) |
| `status` sau một prompt agent thật, companion đang chạy, cấu hình thật | chưa kiểm (trace thật dùng listener thay cho companion); để chủ dự án quyết khi duyệt G2 | untested |
| Trace thật hai CLI qua plugin trên cấu hình thật | cả hai gửi đủ vòng đời (mục 4) | verified (Linux) |
| Không ảnh hưởng agent: companion tắt, socket sai quyền, companion treo | hook: exit 0, stdout 0 byte (mục 3); agent thật: exit 0 ở cả ba trường hợp, thời gian từng lượt ở mục 4 (một lượt mỗi trường hợp, không phải phép đo hiệu năng) | verified (Linux) |
| Gỡ trả lại cấu hình (so dấu vân tay trước/sau) | 3 tệp Claude trùng hash ban đầu (verified). `config.toml` Codex: không còn bảng marketplace hay plugin U2AC; còn 10 mục duyệt hook U2AC do người dùng tạo, khớp số mục và kích thước tăng — không chứng minh được phần còn lại không đổi vì không sao lưu nội dung (observed) | verified / observed (Linux) |
| macOS: cài bằng artefact CI, trace thật hai CLI, gỡ | đạt; Claude chạy trong Terminal của chủ dự án (mục 5) | verified (Mac M1) |
| macOS: không ảnh hưởng agent | chỉ kiểm Codex (Claude qua SSH không đăng nhập được) | verified (Codex), untested (Claude) |
| Phiên CLI tương tác (TUI) có prompt, ngắt (Esc), lỗi tool | chưa ghi; để chủ dự án quyết khi duyệt G2 | untested |
| Claude Desktop, Codex Desktop (macOS) | cả hai gửi sự kiện qua plugin, mỗi sự kiện một lần. Lần thử đầu Claude Desktop gửi hai lần do hook G0 cũ trong thư mục làm việc (mục 5) | verified |

## 2. Cài bằng plugin trong HOME tạm

Chi tiết lệnh: [PROVIDER_CAPABILITIES](../integration/PROVIDER_CAPABILITIES.md#cài-bằng-plugin-p2). Cả hai CLI thêm marketplace cục bộ, cài, liệt kê và gỡ plugin `u2ac` mà không cần đăng nhập hay mạng (verified). Điểm ảnh hưởng tới thiết kế:

- Codex cài lại cùng phiên bản thay vì bỏ qua, nên `u2ac-setup` kiểm danh sách trước khi cài.
- Khi gỡ, Claude ghi lại `settings.json` (còn khoá rỗng) và để lại thư mục cache có `.orphaned_at`; `~/.claude.json` đổi ở mọi lần chạy. So sánh trước/sau xét nội dung, không chỉ hash.
- Codex 0.172.0 đặt `CLAUDE_PLUGIN_ROOT` khi chạy hook plugin, nên một dạng lệnh hook dùng chung cho hai provider (thấy trong mã Codex; đã xác nhận khi chạy thật trên Linux và Mac, mục 4–5).

## 3. Độ trễ hook trên Linux

`verified`: cài bằng `u2ac-setup install --yes` từ bố cục artefact vào HOME tạm (socket trong `XDG_RUNTIME_DIR` tạm, không chạm companion thật), rồi chạy đúng câu lệnh hook đã cài qua `sh -c` với `CLAUDE_PLUGIN_ROOT` trỏ vào thư mục plugin đã cài, payload `pre_tool_use.json` của từng provider. Đo wall time bằng `time.perf_counter()` (gồm `sh`, tạo process, đọc payload, chuẩn hoá, gửi). Log: `/tmp/u2ac-g2/latency.txt`.

| Chế độ | Claude p50 / p95 / max (ms) | Codex p50 / p95 / max (ms) | Kết quả |
|---|---:|---:|---|
| Vắng socket (200 lần) | 8,3 / 10,1 / 18,3 | 8,1 / 10,0 / 13,2 | fail-open |
| Stale socket (200 lần) | 8,1 / 9,4 / 11,4 | 8,3 / 10,5 / 17,1 | fail-open |
| Listener hoạt động (200 lần) | 8,0 / 8,9 / 13,1 | 8,4 / 10,4 / 16,9 | nhận 200/200 mỗi provider |
| Thư mục socket 0755 (50 lần) | 7,8 / 9,7 / 10,3 | 8,3 / 10,2 / 13,6 | fail-open |
| Listener nhận kết nối nhưng không đọc (50 lần) | 8,3 / 9,4 / 9,7 | 9,6 / 16,6 / 24,7 | exit 0 |

Mọi lần chạy exit 0, stdout 0 byte. So với G0 (p50 ≈ 3,9 ms): G0 đo binary trực tiếp, không qua `sh`; lần này máy đang tải cao (load ≈ 28 trên 40 nhân). Ngân sách connect + write 100 ms và deadline toàn hook 500 ms không đổi.

## 4. Cấu hình thật trên Linux

Chủ dự án có mặt và cho phép (04/12/2026). Trước khi cài: ghi sha256, quyền, kích thước các tệp `~/.claude/settings.json`, `~/.claude/plugins/{installed_plugins,known_marketplaces}.json`, `~/.codex/config.toml` (không chép nội dung).

**Sai sót trong quy trình:** script lấy dấu vân tay trên Linux có tính cả sha256 của tệp đăng nhập Codex (`~/.codex/auth.json`), trái quy tắc không đọc tệp credential. Nội dung không bị in hay chép; chuỗi hash đã xoá khỏi các tệp kết quả tạm và tệp này đã bỏ khỏi script. Chuỗi hash vẫn nằm trong log phiên làm việc của controller. Script trên Mac không có tệp này. Bản build từ nhánh, bố cục giống artefact. Lệnh agent: `claude -p --permission-mode acceptEdits --allowedTools 'Bash(python3 -c *)' -- <prompt>` và `codex exec --sandbox workspace-write <prompt>`, prompt yêu cầu chạy một lệnh `python3 -c` trong project thử.

| Bước | Kết quả | Nhãn |
|---|---|---|
| Chưa cài plugin | Claude exit 0, 17,1 s; Codex exit 0, 17,9 s | verified |
| `u2ac-setup install --yes` | exit 0, 17 s; thư mục dữ liệu 0775 → 0755, `integrations/` 0700; đổi: 3 tệp Claude, `config.toml` Codex, thêm cache `u2ac-local` | verified |
| Claude, ngay sau khi cài | không cần duyệt; listener ở socket mặc định nhận `session.started → turn.started → tool.started (shell) → tool.completed → turn.completed → session.ended` | verified |
| Codex trước khi duyệt | không gửi sự kiện (đúng: hook plugin chờ duyệt) | verified |
| Chủ dự án duyệt qua `/hooks` | Codex tự ghi 10 mục duyệt hook U2AC vào `config.toml`; U2AC không ghi các mục này | verified |
| Codex sau khi duyệt | cùng chuỗi vòng đời như Claude; hai agent exit 0 (8,5 s / 9,7 s) | verified |
| Companion tắt | Claude 8,0 s, Codex 10,9 s, exit 0 | verified |
| Thư mục socket 0755 | Claude 8,6 s, Codex 10,8 s, exit 0 | verified |
| Listener nhận kết nối nhưng không đọc | Claude 8,1 s, Codex 10,4 s, exit 0 | verified |
| `u2ac-setup uninstall --yes` | exit 0, 3 s; danh sách plugin hai CLI không còn U2AC | verified |
| So dấu vân tay trước/sau | 3 tệp Claude trùng hash ban đầu (verified). `config.toml`: không còn bảng marketplace/plugin U2AC; số mục duyệt hook 15 → 25 và kích thước +2550 byte, khớp với 10 mục duyệt U2AC — phần còn lại của tệp không chứng minh được là không đổi (observed). Còn lại: thư mục cache Claude có `.orphaned_at` (Claude tự dọn), thư mục rỗng `cache/u2ac-local` của Codex, thư mục `integrations/` rỗng (0700) trong thư mục dữ liệu, thư mục dữ liệu giữ 0755 | verified / observed |

Ghi chú:
- Thời gian agent phụ thuộc mạng và model; số liệu để tham khảo, không phải phép đo độ trễ.
- Mục duyệt Codex giữ lại sau khi gỡ là quyết định của spec (U2AC không xoá trust). Cài lại có dùng lại các mục này không, và cập nhật phiên bản có phải duyệt lại không: untested.
- Lần đầu chạy `codex plugin list --json` trên cấu hình thật mất 104,7 s (các lần sau 3,1 s). Bản đã kiểm có timeout 60 s cho lệnh provider; may là lần cài trên Linux chạy sau khi cache đã nóng. Bản hiện tại dùng 300 s (mục 5).
- Phiên Codex TUI của chủ dự án chỉ dùng để duyệt hook, không gửi prompt nên không có sự kiện; trace tương tác và ngắt (Esc) chưa ghi trong P2 (untested).

## 5. macOS và app Desktop

Mac M1, macOS 15.7.7, Claude Code 2.1.326, Codex CLI 0.173.0. Chủ dự án có mặt và cho phép (04/12/2026). Cài bằng artefact CI `u2ac-companion-macos-arm64` (bản build có timeout 60 s), qua SSH. Socket mặc định trong thư mục tạm của người dùng (confstr). Dấu vân tay như trên Linux, thêm `~/.claude/settings.local.json` và `~/.codex/hooks.json` của người dùng (không có mục U2AC).

| Bước | Kết quả | Nhãn |
|---|---|---|
| Chưa cài plugin | Codex qua SSH exit 0, 14,5 s. Claude qua SSH: "Not logged in" vì phiên SSH không đọc được Keychain; phần Claude chạy trong Terminal của chủ dự án | verified |
| `u2ac-setup install --yes` lần 1 | exit 1 sau 64 s: lệnh `codex plugin list --json` lần đầu quá timeout 60 s (đo riêng: 113,8 s lần đầu, 0,9 s lần sau). Codex không bị thay đổi (`config.toml` giữ nguyên hash); Claude đã cài; báo lỗi đúng | verified |
| Lần 2 (cache Codex đã nóng) | exit 0, 5 s; Claude báo "không thay đổi" (cài lại idempotent), Codex cài xong | verified |
| Sửa sau đó | timeout lệnh CLI của bản hiện tại là 300 s; chưa chạy lại cài đặt trên Mac với bản này | verified (test), untested (Mac) |
| Chủ dự án duyệt hook Codex qua `/hooks` | Codex ghi 10 mục duyệt hook U2AC | verified |
| `claude -p` trong Terminal Mac | `session.started → turn.started → tool.started (shell) ×2 → tool.completed → turn.completed → session.ended` | verified |
| `codex exec` qua SSH | đủ vòng đời như Linux, exit 0, 14,2 s | verified |
| Claude Desktop, một prompt sau khi khởi động lại app | `session.started → turn.started → tool.started/completed (shell) → turn.completed`, **mỗi sự kiện tới hai lần** (event_id khác nhau, cách 5–50 ms). Nguyên nhân (điều tra sau G2): phiên chạy trong thư mục scratch của G0, nơi `.claude/settings.json` cấp dự án vẫn gọi bản hook spike `~/u2ac-spike/bin/u2ac-hook` vào cùng socket; plugin gọi lần thứ hai. Không phải lỗi của Desktop | verified |
| Claude Desktop, điều tra sau G2: hai plugin chẩn đoán (hook ở vị trí mặc định và hook khai báo trong manifest như U2AC), phiên trong thư mục sạch | mỗi hook chạy đúng một lần cho `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `Stop`, cùng một tiến trình `claude`. Đã gỡ plugin chẩn đoán; hook G0 trên Mac được chuyển vào `~/u2ac-p2/g0-hooks-backup/` như đã làm trên Linux | verified |
| Codex Desktop, một prompt | `session.started → turn.started → tool.started/completed (shell) → turn.completed`, chạy được ngay lần đầu (khác ghi chú G0) | verified |
| Phiên Codex TUI chỉ để duyệt hook | hai `session.ended` cách nhau 65 s, không có `session.started` | observed |
| Companion tắt / thư mục socket 0755 / listener không đọc — chỉ Codex | exit 0: 14,0 s / 12,2 s / 11,9 s; thư mục trả về 0700. Claude trên Mac: untested | verified |
| `u2ac-setup uninstall --yes` | exit 0, 3 s | verified |
| So dấu vân tay trước/sau | `installed_plugins.json` trùng hash. `settings.json` +32 byte: còn khoá rỗng `extraKnownMarketplaces` do Claude để lại, không có khoá U2AC. `known_marketplaces.json` cùng kích thước, không có U2AC, hash khác. Lần chẩn đoán sau G2 cho thấy Claude Desktop tự làm mới `lastUpdated` của các marketplace chính thức khi khởi động, cùng kích thước nên đây là nguyên nhân khả dĩ nhất (observed). `config.toml`: không còn bảng U2AC, số mục duyệt hook 33 → 43 khớp 10 mục duyệt U2AC (observed). Còn lại: cache Claude có `.orphaned_at`, thư mục rỗng cache Codex, thư mục `integrations/` (0700) | verified / observed |

App Desktop giữ phiên mở nên không có `session.ended` trong lần thử. Thư mục `~/u2ac-p2` (artefact, script, trace chỉ có metadata) còn trên Mac.

## 6. Review

- Mỗi task qua review riêng (Astra), tối đa 2 vòng sửa. T2, T3b, T4, T6 sạch. T3 còn 1 lỗi Important (đồng hồ hoạt động lùi khi sự kiện cũ áp dụng sau) → task T3b sửa, sạch. T5 còn 1 lỗi Important (ID plugin có hai `@`) → controller sửa, có test.
- Review toàn nhánh: REQUEST_CHANGES, 6 Important + 1 Minor: gỡ nhầm marketplace trùng tên, từ chối thư mục app của P1, tiến trình con chạy tiếp sau timeout, xoá nguồn hook khi gỡ thất bại, FIFO làm treo khi lấy dấu vân tay, giữ sự kiện quá 250 ms. Một đợt sửa hai lane, review lại phần sửa: sạch.
- Sau đó controller sửa hai lỗi phát hiện khi chuẩn bị G2: thư mục app 0775 do P1 tạo dưới umask 0002 làm cài đặt thất bại (nay bỏ quyền ghi nhóm trên thư mục của chính người dùng, vẫn từ chối thư mục người khác ghi được); một test chỉ đúng trên Linux làm CI macOS đỏ. Review riêng hai commit này: REQUEST_CHANGES, 1 Important (trên Linux, chmod bởi người không thuộc nhóm của thư mục xoá bit setgid). Đã sửa: chỉ bỏ quyền ghi nhóm khi nhóm của thư mục là nhóm chính của người dùng; nhóm khác vẫn bị từ chối, giữ nguyên quyền. Review lại: APPROVE.
- Ba test làm CI macOS đỏ (tên tệp không phải UTF-8, giới hạn thời gian theo đồng hồ thật, tên thư mục tạm trùng do đồng hồ macOS chỉ chính xác tới micro giây); đã sửa, CI Linux và macOS xanh. Timeout lệnh CLI nâng 60 → 300 s sau phiên Mac.
- Review cuối (phần thay đổi sau review toàn nhánh và độ chính xác của báo cáo): REQUEST_CHANGES, chỉ về tài liệu — đánh nhãn lại các khẳng định không đủ bằng chứng, nêu sai sót hash tệp đăng nhập, bổ sung kiểm `status` với companion đang chạy, cập nhật tài liệu cài đặt theo kết quả. Không có lỗi code. Đã sửa, gồm cập nhật hướng dẫn cài, ma trận năng lực và ADR-006 theo kết quả. Review lại: còn 2 điểm (nhãn kiểm `status`, câu tóm tắt macOS trong hướng dẫn cài) — đã sửa.

## 7. Chưa kiểm / giới hạn

- Đã sửa sau G2: app P1 tạo thư mục dữ liệu theo umask người dùng (webview tạo thư mục 0775, `prefs.json` 0664 dưới umask 0002). Nay app và script cài Rose đặt umask 077; chạy app dưới umask 0002 cho thư mục 0700, `prefs.json` 0600 (verified, Linux). `u2ac-setup` vẫn giữ bước bỏ quyền ghi nhóm cho thư mục đã tạo từ trước.
- Mục duyệt hook Codex còn lại sau khi gỡ (theo spec); trong `settings.json` của Claude có thể còn khoá rỗng.
- Hai test chỉ chạy trên Linux vì cách gây lỗi phụ thuộc hệ điều hành: phản hồi trạng thái thất bại (macOS vẫn nhận ghi khi bên kia chỉ `shutdown(Read)`), tên tệp không phải UTF-8 (APFS không cho tạo). Test thư mục app thuộc nhóm phụ tự bỏ qua khi máy không có nhóm phụ.
- Test giữ sự kiện vẫn đo thời gian, nhưng so với nhịp tick định kỳ thứ hai (điều code cũ phải chờ) thay vì giới hạn 250 ms + 80 ms, vì máy ảo CI macOS trễ tới 388 ms.
- Lần đầu `codex plugin list --json` mất 104,7 s (Linux) và 113,8 s (Mac); timeout đã nâng từ 60 s lên 300 s nhưng chưa chạy lại cài đặt trên Mac với bản có sửa.
- Hook cũ cấp dự án ở thư mục khác vẫn gửi trùng sự kiện khi agent chạy trong thư mục đó; `status` chỉ phát hiện nếu chạy trong chính thư mục ấy. Ngay sau mỗi cặp sự kiện trùng sát nhau, tư thế nhân vật giống khi nhận một lần; riêng tư thế `Completed` kéo dài thêm đúng khoảng cách giữa hai bản (vài chục ms) (test `duplicate_registrations_give_same_pose_after_each_pair`).
- Trace tương tác Claude/Codex TUI, sự kiện ngắt (Esc) và lỗi tool: chưa ghi trong P2; để chủ dự án quyết khi duyệt G2.
- Không ảnh hưởng agent trên Mac chỉ kiểm với Codex.
- Codex trên Mac: phiên TUI chỉ duyệt hook gửi hai `session.ended` (observed).
- Lệnh cập nhật plugin của Claude khi đổi phiên bản: untested.
- Wayland, macOS Spaces/fullscreen: untested (như G1).
