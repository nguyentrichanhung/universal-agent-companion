# Năng lực provider — U2AC Phase 0

Trạng thái: bản nháp Phase 0, cập nhật theo bằng chứng thật. Ngày: 2026-12-02.

## Nguồn tài liệu (truy cập 2026-12-02)

| Provider | Tài liệu | Phiên bản đã kiểm trên máy Linux |
|---|---|---|
| Codex | https://developers.openai.com/codex/hooks | `codex-cli 0.172.0` |
| Claude Code | https://code.claude.com/docs/en/hooks | Claude Code `2.1.333` |

Nhãn: `verified` = có sự kiện thật trong fixture đã commit; `documented` = có trong tài liệu chính thức, chưa thu được; `unsupported` = tài liệu không có hook tương ứng; `untested` = có thể có nhưng chưa có môi trường kiểm.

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
| session.started | SessionStart | verified | untested | untested | SessionStart | verified | untested | untested |
| session.ended | SessionEnd | verified | untested | untested | SessionEnd | verified | untested | untested |
| turn.started | UserPromptSubmit | verified | untested | untested | UserPromptSubmit | verified | untested | untested |
| turn.completed | Stop | verified | untested | untested | Stop | verified | untested | untested |
| turn.failed | — | unsupported | — | — | StopFailure | documented | untested | untested |
| turn.interrupted | Interrupt | verified | untested | untested | — | unsupported | — | — |
| tool.started | PreToolUse | verified | untested | untested | PreToolUse | verified | untested | untested |
| tool.completed | PostToolUse | verified | untested | untested | PostToolUse | verified | untested | untested |
| tool.failed | — (PostToolUse cũng chạy khi Bash exit ≠ 0) | unsupported | — | — | PostToolUseFailure | verified | untested | untested |
| approval.requested | PermissionRequest | verified | untested | untested | PermissionRequest | verified | untested | untested |
| approval.resolved | — | unsupported | — | — | — | unsupported | — | — |
| subagent.started / ended | SubagentStart / SubagentStop | documented | untested | untested | SubagentStart / SubagentStop | documented | untested | untested |

`approval.requested` và `turn.interrupted` đã xác minh bằng phiên tương tác thật (`docs/validation/INTERACTIVE_CAPTURE.md`).

## Hành vi quan sát được trong phiên tương tác

| Tình huống | Codex | Claude Code |
|---|---|---|
| Xin quyền | `PreToolUse` rồi `PermissionRequest` (không có `tool_use_id`) | Như Codex |
| Người dùng cho phép | `PostToolUse` của cùng tool | Như Codex |
| Người dùng từ chối | `Interrupt` → `turn.interrupted` | **Không có sự kiện nào** (không `PostToolUse`, không `Stop`); lượt kế tiếp bắt đầu bằng `UserPromptSubmit` |
| Esc khi tool đang chạy | `Interrupt` → `turn.interrupted` | Không kiểm được: hook toàn cục của người dùng chặn `sleep`; Claude không có hook ngắt |
| Thoát phiên bằng `/exit` | Không thấy `SessionEnd` khi phiên chạy qua daemon `codex app-server` | `SessionEnd` |

Hệ quả cho reducer: `turn.started` mới trong cùng phiên phải dọn tool và yêu cầu duyệt còn treo của lượt trước; nếu không, Claude sẽ kẹt ở `waiting` sau mỗi lần từ chối. Phiên Codex qua daemon có thể không bao giờ gửi `session.ended`, nên P1 cần timeout stale.

## Đường đi của hook và socket

Trên máy kiểm, Codex TUI gắn vào một daemon `codex app-server` chạy nền (từ 2026-11-26). Hook do daemon khởi chạy nên mang biến môi trường của daemon, không thấy `U2AC_SOCKET` đặt trong terminal. Phiên tương tác đầu tiên vì vậy không thu được sự kiện Codex nào (hook fail-open, Codex chạy bình thường). `codex exec` không qua daemon và thấy biến môi trường. Kết luận: companion phải nghe ở socket mặc định (`$XDG_RUNTIME_DIR/u2ac/ingress.sock` trên Linux); `U2AC_SOCKET` chỉ dùng cho test. Desktop app nhiều khả năng cũng chạy hook theo cách này.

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

- `PermissionRequest` của **cả hai** provider không có `tool_use_id`. U2AC gắn yêu cầu duyệt vào tool vừa bắt đầu gần nhất trong cùng phiên; đây là tương quan **tự suy ra**, không phải dữ liệu của provider.
- Không provider nào báo kết quả duyệt (`approval.resolved`). Khi người dùng từ chối, có thể không có `PostToolUse`; trạng thái `waiting` có thể kéo dài đến hết turn (sẽ xác nhận bằng phiên tương tác).
- Claude không có `turn_id`; Codex có `turn_id` trên các hook theo turn.
- `occurred_at` là thời điểm bridge quan sát, không phải timestamp của provider.

## Fixture

| File | Nguồn | Số sự kiện |
|---|---|---|
| `fixtures/claude/headless-linux.jsonl` | `claude -p`, `--permission-mode acceptEdits`, scratch project | 19 |
| `fixtures/codex/headless-linux.jsonl` | `codex exec --sandbox workspace-write`, scratch project | 12 |
| `fixtures/claude/interactive-linux.jsonl` | `claude` tương tác: từ chối, cho phép, cho phép (`mv`) | 16 |
| `fixtures/codex/interactive-linux.jsonl` | `codex` TUI qua daemon: từ chối, cho phép, Esc khi `sleep` | 13 |

Cả hai đã kiểm: không chứa prompt, `tool_input`, đường dẫn `/home` hay `/tmp`, tên file của dự án thử.
