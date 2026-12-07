# ADR-002 — Giao diện sự kiện

**Trạng thái: ACCEPTED** — người dùng duyệt baseline tại G0, 2026-12-03. Các ý `proposed` trong thân ADR là phạm vi P1 trở đi.

Ngoại lệ cho hai công tắc phân loại cục bộ đã được duyệt: [ADR-008](ADR-008-optional-extended-features.md). Chỉ thêm mã định kiểu; không thay đổi kênh sự kiện hay cho phép chuyển nội dung nguồn.

## Bối cảnh và quyết định đề xuất

`proposed`: Hook chính thức là kênh duy nhất để quan sát các phiên provider hiện có. Bridge chuẩn hóa theo [agent-event v1](../../schemas/agent-event.v1.schema.json) và chỉ gửi metadata được phép: không prompt, tham số/kết quả tool, mã, token hay đường dẫn đầy đủ. Phân loại theo tên tool, không đọc nội dung lệnh. Trạng thái thiếu bằng chứng phải giảm cấp, không giả lập thành công hoặc kết quả duyệt.

| Hook | Sự kiện chuẩn | Codex CLI Linux | Claude Code CLI Linux |
|---|---|---|---|
| `SessionStart` / `SessionEnd` | `session.started` / `session.ended` | `verified`; không thấy `SessionEnd` khi thoát TUI qua daemon | `verified` |
| `UserPromptSubmit` / `Stop` | `turn.started` / `turn.completed` | `verified` | `verified` |
| `PreToolUse` / `PostToolUse` | `tool.started` / `tool.completed` | `verified` | `verified` |
| `PermissionRequest` | `approval.requested` | `verified` | `verified` |
| `Interrupt` | `turn.interrupted` | `verified` | `verified`: không có hook tương ứng |
| `PostToolUseFailure` | `tool.failed` | `verified`: không có hook riêng; `PostToolUse` không chứng minh Bash thành công | `verified` |
| `StopFailure` | `turn.failed` | `verified`: không có hook tương ứng | `untested`: có trong tài liệu |
| `SubagentStart` / `SubagentStop` | `subagent.started` / `subagent.ended` | `untested` | `untested` cho vòng đời; `verified` có `SubagentStop` sau `Stop`, chưa rõ nguồn |
| Không có tín hiệu kết quả duyệt đã kiểm | `approval.resolved` | `untested` cho mọi chế độ; không quan sát trong phiên thử | `untested` cho mọi chế độ; từ chối không phát sự kiện trong phiên thử (`verified`) |

`verified`: Spike băm các ID tương quan có sẵn bằng SHA-256 rút còn 16 ký tự hex; `event_id` là UUID riêng cho sự kiện chuẩn hóa, không phải ID băm của provider. Claude không có `turn_id`; cả hai không có `tool_use_id` ở `PermissionRequest`. `occurred_at` là giờ bridge, không phải giờ nguồn; reducer nhận theo thứ tự đến, không sắp lại bằng giờ này.

`proposed` (P1): Khóa phiên `(provider, host_id, session_id)`; giữ nguyên `event_id` khi replay/gửi lại cùng bản ghi, không xem lần chuẩn hóa mới là cùng ID. Dedup trong cửa sổ 1 024 `event_id` gần nhất; queue bộ nhớ 256, đầy thì `drop-oldest`, không retry ở hook. Không lưu lịch sử sự kiện mặc định; mất sự kiện/reconnect không được suy thành kết thúc thành công.

## Phương án khác

`proposed`: Không đọc transcript/log riêng tư, không chặn phiên Desktop qua App Server. App Server hoặc Agent SDK chỉ là lựa chọn riêng cho phiên do U2AC sở hữu nếu sau này có phạm vi được duyệt.

## Bằng chứng và rủi ro

`verified`: [Ma trận provider](../integration/PROVIDER_CAPABILITIES.md), [fixture thật](../../fixtures/), [normalizer](../../spikes/protocol/src/normalize.rs). Codex TUI chạy hook với môi trường daemon; dùng socket mặc định, chỉ override để kiểm thử. `untested`: Codex Desktop và Claude Desktop, dù tài liệu mô tả hook. `proposed`: Theo dõi tương quan suy ra và stale, không suy luận duyệt từ tool hoàn tất.
