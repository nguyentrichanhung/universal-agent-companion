# Kiến trúc U2AC P1

U2AC chạy cục bộ. Hook chuẩn hóa metadata và gửi qua Unix socket; không lưu payload thô, không telemetry, không mạng. Reducer Rust là nguồn trạng thái duy nhất; WebView chỉ nhận snapshot trình bày, không nhận ID hay dữ liệu provider.

```text
Codex / Claude Code → u2ac-hook → Unix socket → ingress → queue → reducer Rust
                                                   → UiSnapshot → IPC → overlay/preview
Pack trên máy → validator Rust → phạm vi asset từng file → WebView
```

## Bản đồ mã

- `crates/event-protocol/`: event v1, kiểm tra, chuẩn hóa và đường dẫn socket.
- `crates/hook-bridge/`: `u2ac-hook`, `u2ac-listen`, `u2ac-replay`; hook fail-open.
- `crates/companion-core/`: phiên, reducer, tổng hợp, queue, snapshot và demo.
- `crates/character-pack/`: manifest, validator, fallback và `u2ac-pack`.
- `apps/desktop/src-tauri/`: ingress, runtime, preferences, IPC, cửa sổ và khay.
- `apps/desktop/src/`: overlay và cửa sổ xem trước.
- `packages/character-engine/`: ánh xạ snapshot sang pose/animation, cache ảnh và timing.
- `characters/test-pack/`, `schemas/`, `fixtures/`: pack thử, contract và fixture chung; `tools/` chứa script cài Rose và kiểm G1. Upstream nằm ở `legacy/`.

Socket mặc định là `$XDG_RUNTIME_DIR/u2ac/ingress.sock` trên Linux, `<confstr user temp>/u2ac/ingress.sock` trên macOS; thư mục 0700, socket 0600. `U2AC_SOCKET` chỉ dùng kiểm thử. Lỗi ingress được báo, app vẫn cho xem trước và thử bind lại. WebView không có quyền fs/shell/http; chỉ các file ảnh của pack hợp lệ hiện hành được cấp quyền asset.

Phiên chỉ tồn tại trong bộ nhớ. Demo dùng reducer riêng; chờ duyệt hoặc lỗi thật ưu tiên hơn demo/xem trước. Pack không hợp lệ được báo và chuyển sang lựa chọn tiếp theo; không có pack hợp lệ thì app vẫn chạy không ảnh. Xem [thiết kế P1](../superpowers/specs/2026-12-03-u2ac-p1-core-renderer-design.md) và [ma trận provider](../integration/PROVIDER_CAPABILITIES.md).
