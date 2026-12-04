# Năng lực provider — U2AC Phase 0

Trạng thái: bản nháp Phase 0, cập nhật theo bằng chứng thật. Ngày: 2026-12-02.

## Nguồn tài liệu (truy cập 2026-12-02)

| Provider | Tài liệu | Phiên bản đã kiểm trên máy Linux |
|---|---|---|
| Codex | https://developers.openai.com/codex/hooks | `codex-cli 0.172.0` |
| Claude Code | https://code.claude.com/docs/en/hooks | Claude Code `2.1.333` |

Nhãn: `verified` = có sự kiện thật trong fixture đã commit; `observed` = có sự kiện thật trong capture trên Mac của người dùng, đã kiểm sạch nhưng không commit (nằm ngoài Git); `documented` = có trong tài liệu chính thức, chưa thu được; `unsupported` = tài liệu không có hook tương ứng; `untested` = có thể có nhưng chưa có môi trường kiểm.

## Cài đặt và tin cậy hook

| Mục | Codex | Claude Code |
|---|---|---|
| Vị trí cấu hình phạm vi project | `.codex/hooks.json` (chỉ nạp ở project đã trust) | `.claude/settings.json` |
| Vị trí phạm vi user | `$CODEX_HOME/hooks.json` (mặc định `~/.codex/hooks.json`), hoặc `[hooks]` trong `config.toml` | `~/.claude/settings.json` |
| Cơ chế tin cậy | Hook không do quản trị phải được review và trust theo hash; CLI: `/hooks`; Desktop: **Review hooks** ở composer hoặc **Settings > Hooks**. Đổi lệnh hook → phải trust lại | Không có bước trust riêng cho hook project |
| Timeout mặc định | 600 s; `SessionEnd`/`Interrupt` 1 s (tối đa 3 s) | theo cấu hình từng hook |
| Desktop app | Cùng hệ thống hook (tài liệu nêu cách duyệt hook trong app) | Hook chạy ở terminal, IDE, Desktop app, cloud (tài liệu nêu rõ) |
| Cloud | Cloud orchestration chỉ hỗ trợ Global MCP hooks, **không** hỗ trợ command hook cục bộ → `unsupported` cho U2AC | Ngoài phạm vi Phase 0 |

Phase 0 dùng thư mục thử `/tmp/u2ac-p0/scratch` với hook phạm vi project. Người dùng đã trust project và 10 hook Codex qua `/hooks` (bước thủ công, đúng cơ chế chính thức). Không sửa `~/.claude`; không tự sửa `~/.codex/config.toml`.

**Nhiễu đã biết:** hook toàn cục sẵn có của người dùng (plugin ecc/ponytail cho Codex; plugin cho Claude) vẫn chạy trong phiên thử. Trong fixture Claude có một `tool.started` (Edit) không có sự kiện kết thúc; nguyên nhân khả dĩ là một hook `PreToolUse` toàn cục chặn tool (chưa xác minh). Reducer dọn tool treo khi turn kết thúc.

## Ma trận sự kiện

Cột: CLI-L = CLI trên Linux (máy này), CLI-M = CLI trên macOS, DT-M = Desktop app trên macOS.

| EventKind | Hook Codex | Codex CLI-L | Codex CLI-M | Codex DT-M | Hook Claude | Claude CLI-L | Claude CLI-M | Claude DT-M |
|---|---|---|---|---|---|---|---|---|
| session.started | SessionStart | verified | observed | observed | SessionStart | verified | observed | observed |
| session.ended | SessionEnd | verified | observed | untested | SessionEnd | verified | observed | untested |
| turn.started | UserPromptSubmit | verified | observed | observed | UserPromptSubmit | verified | observed | observed |
| turn.completed | Stop | verified | observed | observed | Stop | verified | observed | observed |
| turn.failed | — | unsupported | — | — | StopFailure | documented | untested | untested |
| turn.interrupted | Interrupt | verified | untested | untested | — | unsupported | — | — |
| tool.started | PreToolUse | verified | observed | observed | PreToolUse | verified | observed | observed |
| tool.completed | PostToolUse | verified | observed | observed | PostToolUse | verified | observed | observed |
| tool.failed | — (PostToolUse cũng chạy khi Bash exit ≠ 0) | unsupported | — | — | PostToolUseFailure | verified | untested | untested |
| approval.requested | PermissionRequest | verified | untested | untested | PermissionRequest | verified | untested | untested |
| approval.resolved | — | unsupported | — | — | — | unsupported | — | — |
| subagent.started | SubagentStart | documented | untested | untested | SubagentStart | documented | untested | untested |
| subagent.ended | SubagentStop | documented | untested | untested | SubagentStop | verified (fixture tương tác) | untested | observed |

`approval.requested` và `turn.interrupted` đã xác minh bằng phiên tương tác thật (`docs/validation/INTERACTIVE_CAPTURE.md`).

Cột macOS lấy từ lượt kiểm của người dùng ngày 2026-12-03 (macOS 15.7.7, Apple M1; Claude Code 2.1.326, Codex CLI 0.173.0). Mỗi CLI chạy một tác vụ đọc file, thu 6 sự kiện; các hàng còn `untested` không xuất hiện trong tác vụ đó. Claude Desktop (tab Code) thu 20 sự kiện; không thấy `session.ended` vì phiên chưa đóng khi dừng listener. Codex Desktop (môi trường Local, engine nhúng 0.171.0-alpha.13.2): lượt đầu 0 sự kiện dù hook đã bật; ở lượt thử lại sau khi duyệt lại hook, nhận 24 sự kiện. Một lượt thử lại thành công không chứng minh độ tin cậy ngay từ lần cài đầu. Nguyên nhân lượt đầu chưa xác định (xem [báo cáo kiểm chứng](../validation/TECHNICAL_VALIDATION.md), mục macOS).

## Hành vi quan sát được trong phiên tương tác

| Tình huống | Codex | Claude Code |
|---|---|---|
| Xin quyền | `PreToolUse` rồi `PermissionRequest` (không có `tool_use_id`) | Như Codex |
| Người dùng cho phép | `PostToolUse` của cùng tool | Như Codex |
| Người dùng từ chối trong hộp thoại thủ công | `Interrupt` → `turn.interrupted` | **Không thấy sự kiện từ các hook đã đăng ký** (không `PostToolUse`, không `Stop`); lượt kế tiếp bắt đầu bằng `UserPromptSubmit` |
| Esc khi tool đang chạy | `Interrupt` → `turn.interrupted` | Không kiểm được: hook toàn cục của người dùng chặn `sleep`; Claude không có hook ngắt |
| Thoát phiên bằng `/exit` | Không thấy `SessionEnd` khi phiên chạy qua daemon `codex app-server` | `SessionEnd` |

Claude có hook `PermissionDenied` được tài liệu mô tả cho auto mode, không phải người dùng bấm từ chối trong hộp thoại thủ công; chưa kiểm auto mode.

Hệ quả cho reducer: `turn.started` mới trong cùng phiên phải dọn tool và yêu cầu duyệt còn treo của lượt trước; nếu không, Claude sẽ kẹt ở `waiting` sau mỗi lần từ chối. Phiên Codex qua daemon có thể không bao giờ gửi `session.ended`, nên P1 cần timeout stale.

## Đường đi của hook và socket

Trên máy kiểm, Codex TUI gắn vào một daemon `codex app-server` chạy nền (từ 2026-11-26). Hook do daemon khởi chạy nên mang biến môi trường của daemon, không thấy `U2AC_SOCKET` đặt trong terminal. Phiên tương tác đầu tiên vì vậy không thu được sự kiện Codex nào (hook fail-open, Codex chạy bình thường). `codex exec` không qua daemon và thấy biến môi trường. Kết luận: companion phải nghe ở socket mặc định (`$XDG_RUNTIME_DIR/u2ac/ingress.sock` trên Linux); `U2AC_SOCKET` chỉ dùng cho test. Trên macOS, hook của Codex Desktop có thể cũng chạy với môi trường khác terminal; lượt kiểm sau cho thấy hook của Codex Desktop vẫn nhận `TMPDIR`. Spike vẫn lấy thư mục tạm bằng `confstr` để không phụ thuộc biến môi trường.

Claude: `~/.claude/settings.json` của người dùng cho phép sẵn `Bash`, `Write`, `Edit`, nên chỉ lệnh trong danh sách `ask` (ví dụ `mv`) mới sinh `PermissionRequest`. Sau mỗi `Stop` có một `SubagentStop`, nhiều khả năng từ hook `Stop` dạng agent của plugin toàn cục (nhiễu, chưa xác minh).

## Phân loại tool quan sát được

| Provider | `tool_name` thật trong phiên thử | Category |
|---|---|---|
| Claude | `Read` | read |
| Claude | `Edit` | code_edit |
| Claude | `Bash` | shell |
| Codex | `Bash` | shell |
| Codex | `apply_patch` | code_edit |

Codex đọc file bằng `Bash` (ví dụ `sed`, `cat`), nên với Codex nhân vật hiện `terminal` thay vì `reading`. Đây là giới hạn đúng thiết kế: U2AC không suy loại tool từ nội dung lệnh. `testing` chưa bao giờ xuất hiện vì lý do tương tự.

## Khoảng trống tương quan

- `PermissionRequest` của **cả hai** provider không có `tool_use_id`. U2AC gắn yêu cầu duyệt vào tool duy nhất đang chạy phù hợp category (nếu có) trong cùng phiên; nếu không thì giữ chưa quy kết; đây là tương quan **tự suy ra**, không phải dữ liệu của provider.
- Không provider nào báo kết quả duyệt (`approval.resolved`). Khi người dùng từ chối, có thể không có `PostToolUse`; trạng thái `waiting` có thể kéo dài đến hết turn (như đã quan sát với hộp thoại thủ công của Claude).
- Claude không có `turn_id`; Codex có `turn_id` trên các hook theo turn.
- `occurred_at` là thời điểm bridge quan sát, không phải timestamp của provider.

## Fixture

Cờ headless dưới đây ghi lại điều kiện thu cũ: fixture chứng minh vòng đời, không chứng minh chế độ quyền mặc định.

| File | Nguồn | Số sự kiện |
|---|---|---|
| `fixtures/claude/headless-linux.jsonl` | `claude -p --permission-mode acceptEdits --allowedTools 'Bash(python3 -m pytest*)'`, scratch project | 19 |
| `fixtures/codex/headless-linux.jsonl` | `codex exec --sandbox workspace-write`, scratch project | 12 |
| `fixtures/claude/interactive-linux.jsonl` | `claude` tương tác: từ chối, cho phép, cho phép (`mv`) | 16 |
| `fixtures/codex/interactive-linux.jsonl` | `codex` TUI qua daemon: từ chối, cho phép, Esc khi `sleep` | 13 |

Cả hai đã kiểm: không chứa prompt, `tool_input`, đường dẫn `/home` hay `/tmp`, tên file của dự án thử.

## Cài bằng plugin (P2)

Kiểm ngày 04/12/2026 trên Linux, Claude Code 2.1.334, Codex CLI 0.172.0, trong `HOME`/`CODEX_HOME` tạm (không chạm cấu hình thật). Mẫu plugin: [`integrations/plugin/`](../../integrations/plugin/).

### Bảng lệnh

Các lệnh đã kiểm chứng (`verified`, temp HOME) chạy được không cần đăng nhập và không cần mạng với marketplace cục bộ; lệnh cập nhật của Claude Code chưa được kiểm chứng. Mỗi lệnh đã kiểm chứng exit 0 khi thành công.

| Bước | Claude Code | Codex |
|---|---|---|
| Phiên bản | `claude --version` | `codex --version` |
| Thêm marketplace | `claude plugin marketplace add <dir>` | `codex plugin marketplace add <dir>` |
| Cài plugin | `claude plugin install u2ac@u2ac-local` | `codex plugin add u2ac@u2ac-local` |
| Liệt kê đã cài | `claude plugin list --json` (`id` = `u2ac@u2ac-local`, có `version`) | `codex plugin list --json` (`pluginId` = `u2ac@u2ac-local`) |
| Cập nhật | `claude plugin marketplace update u2ac-local` rồi `claude plugin update u2ac@u2ac-local` (`untested`) | `codex plugin add u2ac@u2ac-local` cài đè (`verified` cùng phiên bản) |
| Gỡ plugin | `claude plugin uninstall u2ac@u2ac-local` | `codex plugin remove u2ac@u2ac-local` |
| Gỡ marketplace | `claude plugin marketplace remove u2ac-local` | `codex plugin marketplace remove u2ac-local` |

Marketplace cần cả `.claude-plugin/marketplace.json` (Claude) và `.agents/plugins/marketplace.json` với `source: {"source":"local","path":"./plugins/u2ac"}` (Codex).

### Hành vi quan sát được

- Claude ghi `extraKnownMarketplaces` và `enabledPlugins` vào `~/.claude/settings.json`, cùng `~/.claude/plugins/{installed_plugins,known_marketplaces}.json`, và chép plugin vào `~/.claude/plugins/cache/u2ac-local/u2ac/<version>/`. Với marketplace cục bộ, Claude báo plugin "nạp tại chỗ" từ thư mục marketplace. Cài lại cùng phiên bản: Claude báo đã cài, không đổi gì.
- Codex ghi `[marketplaces.u2ac-local]` và `[plugins."u2ac@u2ac-local"]` vào `config.toml`, chép plugin vào `$CODEX_HOME/plugins/cache/u2ac-local/u2ac/<version>/`. Cài lại cùng phiên bản: Codex chép lại (không tự bỏ qua), nên `u2ac-setup` phải tự kiểm `list` trước.
- Gỡ: hai provider xoá mục U2AC khỏi cấu hình. Claude để lại thư mục cache có tệp `.orphaned_at` (Claude tự dọn sau) và ghi lại `settings.json` (định dạng có thể đổi, khoá rỗng còn lại). `~/.claude.json` là tệp trạng thái của Claude, đổi ở mọi lần chạy. Vì vậy so sánh trước/sau phải xét nội dung, không chỉ hash.
- Biến gốc plugin: Codex 0.172.0 đặt `CLAUDE_PLUGIN_ROOT` (và `CLAUDE_PLUGIN_DATA`) khi chạy hook plugin (thấy trong mã chạy hook của Codex), giống Claude. Hai file hooks dùng chung dạng lệnh `"${CLAUDE_PLUGIN_ROOT}/bin/u2ac-hook" --provider <tên>` (`verified` khi chạy thật ở G2 trên Linux và macOS).
- Codex trong `CODEX_HOME` dưới `/tmp` in cảnh báo không tạo được PATH alias; không ảnh hưởng cài plugin.

### Kết quả chạy thật (G2, 04/12/2026)

Chi tiết: [báo cáo G2](../validation/G2_REPORT.md).

- Hook plugin gửi đủ vòng đời phiên qua `claude -p` và `codex exec` trên cấu hình thật của Linux (Claude Code 2.1.334, Codex CLI 0.172.0) và macOS (Claude Code 2.1.326, Codex CLI 0.173.0) (`verified`).
- Claude chạy hook plugin ngay sau khi cài, không cần duyệt. Codex không chạy hook plugin cho tới khi người dùng duyệt qua `/hooks`; khi duyệt, Codex ghi 10 mục duyệt vào `config.toml`, và `u2ac-setup uninstall` không xoá các mục này (`verified`).
- Lần đầu `codex plugin list --json` trên máy thật mất 104,7 s (Linux) và 113,8 s (macOS); các lần sau dưới 4 s (`verified`).
- Gỡ: Claude để lại khoá rỗng `extraKnownMarketplaces` trong `settings.json` (macOS) và thư mục cache có `.orphaned_at`; Codex để lại thư mục cache rỗng (`verified`).
- Codex Desktop trên macOS gửi sự kiện ngay lần đầu sau khi duyệt trong CLI (`verified`). Claude Desktop trên macOS nạp plugin cài từ CLI và gọi mỗi hook plugin một lần (`verified`, hai plugin chẩn đoán). Hai lần gửi thấy ở G2 đến từ hook G0 cấp dự án còn trong thư mục làm việc, không phải từ Desktop.

Chưa kiểm: Codex có đòi duyệt lại khi cập nhật plugin không (Codex lưu trust kèm hash nội dung plugin); cài lại có dùng lại mục duyệt cũ không; cập nhật plugin Claude khi đổi phiên bản; phiên CLI tương tác có ngắt và lỗi tool; Linux Desktop.
