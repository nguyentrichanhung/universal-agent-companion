# Kiến trúc U2AC

**Trạng thái: PROPOSED (`proposed`); chưa duyệt G0.** Phạm vi: macOS và Linux, companion cục bộ cho Codex và Claude Code; không sản xuất lại spike như ứng dụng phát hành.

## Luồng đã kiểm trên Linux

`verified`: Hai tuyến trong [báo cáo kỹ thuật](../validation/TECHNICAL_VALIDATION.md) là hai phép thử khác nhau, không phải live end-to-end cả hai provider:

```text
Codex / Claude Code → hook chính thức → u2ac-hook → Unix socket → u2ac-listen → fixture sạch
fixture thật hoặc tổng hợp → u2ac-replay → Unix socket → overlay/Rust reducer → Tauri IPC → WebView
```

`verified`: Codex TUI trên máy kiểm khởi chạy hook từ daemon `codex app-server`; `U2AC_SOCKET` của terminal không truyền tới hook. `codex exec` không có giới hạn này trong lần thử. Trên Linux dùng `$XDG_RUNTIME_DIR/u2ac/ingress.sock` mặc định; trên macOS là `<thư mục tạm của hệ điều hành>/u2ac/ingress.sock` (`confstr`, bình thường trùng `$TMPDIR`), đã chạy trên Mac thật. Listener và overlay không cùng bind một đường dẫn. Spike dùng thư mục 0700/socket 0600; setup overlay hiện panic nếu thư mục socket không phải 0700. Capture thô tùy chọn canonicalize `/tmp` nên chỉ dùng trên Linux. Xem [socket](../../spikes/protocol/src/socket.rs), [ingress](../../spikes/overlay/src-tauri/src/ingress.rs) và [ma trận](../integration/PROVIDER_CAPABILITIES.md).

## Luồng sản phẩm đề xuất

`proposed` (Plan §4–7):

```text
Provider → adapter hook → metadata chuẩn hóa → Unix socket của user
  → ingress Rust (kiểm schema/kích thước/quyền/peer, hạn mức, queue, dedup)
  → Session Manager + reducer Rust (lifecycle, stale, reconnect, chọn/tổng hợp phiên)
  → view model qua Tauri IPC có kiểu → TypeScript/Vite (ảnh, pose, animation, settings)
Pack trên máy → parser/validator Rust → asset scope giới hạn → WebView
Tray/menu bar → lệnh native hiện/ẩn, thoát, khôi phục click-through
Settings → lệnh có kiểu → Rust lưu preferences JSON cục bộ
```

- `proposed`: Rust giữ khóa `(provider, host_id, session_id)` và là nguồn trạng thái duy nhất. Adapter không đẩy payload riêng vào WebView; TS chỉ trình bày và giữ hiệu ứng thoáng qua. Không coi kết thúc lượt là thành công triển khai. Aggregation, nhiều nhân vật có giới hạn và trạng thái lệch phiên được kiểm ở P4; xem [ADR-003](../adr/ADR-003-authoritative-reducer.md).
- `proposed`: Giữ contract sự kiện, manifest và năng lực adapter có phiên bản riêng. Dùng fixture chung Rust/TS; chia `apps/desktop`, `crates/` (protocol/core/bridge/pack), `packages/` (kiểu TS/presentation) và `integrations/` theo Plan §7 sau G0. Giữ upstream trong lịch sử và chọn lại các phần CSS/pure logic theo [audit](../validation/UPSTREAM_AUDIT.md), không bê implementation Cordis/DOM vào core.
- `proposed`: Local-first, không telemetry, không lưu raw hook input; hạn chế CSP, Tauri capabilities và asset scope; không cấp shell/filesystem tùy ý cho frontend. Listener kiểm peer và quota kết nối trước khi xem là an toàn sản phẩm; chuyển lỗi socket dir thành thông báo, không tự nới quyền. Hook fail-open, không can thiệp approvals. Xem [ADR-002](../adr/ADR-002-event-interfaces.md) và [ADR-004](../adr/ADR-004-hook-installation.md).
- `proposed`: Validate pack trước kích hoạt, fallback `idle`, preload pose chính, lazy-load pose tùy chọn, giảm chuyển động, định cỡ/neo ảnh ổn định; xem [ADR-005](../adr/ADR-005-character-format.md). Hiển thị lại khi mất click-through bằng tray/menu bar; distribution Mac đi theo [ADR-001](../adr/ADR-001-framework.md).
- `proposed`: Remote relay và MCP nằm ngoài MVP. Nếu được duyệt riêng, relay cần xác thực, phân quyền, mã hóa, chống replay và thu hồi; MCP chỉ điều khiển trình bày, không quan sát vòng đời hay che duyệt/lỗi.

`unknown`: Mac runtime chờ người dùng chạy [MAC_CHECKLIST.md](../validation/MAC_CHECKLIST.md); `untested`: Wayland và hai app Desktop. Các mốc và rủi ro theo [backlog](../../TASKS.md).
