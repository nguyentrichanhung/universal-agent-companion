# Ma trận tương thích — U2AC 0.2.0

Ngày: 05/12/2026. Bản kiểm: `0.2.0-rc.2` (cài, nâng cấp, gỡ, rollback) và `0.2.0-rc.3` (đo, nhiều phiên). Nhãn: **verified** = controller chạy và đọc kết quả; **observed** = nhìn thấy trên màn hình, không đo; **untested** = chưa kiểm.

## Nền tảng

| Nền tảng | Gói | Trạng thái | Ghi chú |
|---|---|---|---|
| macOS 15.7.7, Apple M1 (Retina 2560×1600) | `.dmg` aarch64, ký ad-hoc | hỗ trợ | Gatekeeper từ chối app chưa ký (`spctl`: rejected); hướng dẫn mở ở [INSTALL](../INSTALL.md) |
| Ubuntu 22.04.5, GNOME trên Xorg, x86_64 | `.deb` amd64 | hỗ trợ | Bóng ma ảnh cũ trên cửa sổ trong suốt (WebKitGTK 2.50.4, NVIDIA): [báo lỗi](../upstream/webkitgtk-transparent-ghost.md) |
| Linux Wayland gốc | — | không hỗ trợ | App không tự đặt được vị trí cửa sổ; dùng X11 hoặc XWayland. Chưa kiểm |
| macOS Intel, Linux arm64, Windows | — | không có gói | |

## Kết quả theo mục

| Mục | macOS | Ubuntu | Nhãn |
|---|---|---|---|
| Cài gói từ Release nháp, kiểm `SHA256SUMS` | chép `U2AC.app` từ `.dmg` vào `/Applications` | `sudo apt install ./u2ac_0.2.0_amd64.deb` (không kéo thêm gói phụ thuộc trên máy này) | verified |
| Cờ cách ly và chữ ký | bản chép qua `scp` không có cờ cách ly; `codesign --verify` đạt (ad-hoc); `spctl` từ chối. Chưa thử bản tải bằng trình duyệt | — | verified |
| `u2ac-setup install` cho Claude Code và Codex | plugin 0.2.0 | plugin 0.2.0 | verified |
| Nâng cấp từ P3 (0.1.0) | đạt | đạt (P3 tự build từ `main`) | verified |
| Sự kiện thật sau nâng cấp | Codex: **không có sự kiện cho tới khi duyệt lại `/hooks`** (chạy `codex exec` sau nâng cấp, `status` báo chưa nhận); sau khi chủ dự án duyệt thì có | Claude: có sự kiện, dòng "Claude · beta — xong" hiện cạnh Rose | verified (status); observed (dòng tin Linux) |
| Gỡ (`u2ac-setup uninstall`, `apt remove`) | cấu hình Claude/Codex trùng bản sao lưu trước khi kiểm | trùng bản sao lưu (4 tệp) | verified |
| Rollback về 0.1.0 (gói cũ + `u2ac-setup install` cũ) | app P3 đọc được prefs do 0.2.0 ghi; nhận sự kiện Codex | đọc được prefs; nhận sự kiện Claude | verified |
| Nhiều phiên thật | 4 phiên Codex song song (hai thư mục cùng tên `alpha`): cửa sổ dòng tin hiện bên trái nhân vật, cao 44 → 72 → 100 → 128 px (1 → 4 dòng: 3 dòng + "+1"), tự ẩn sau ~10 s. Chữ trên dòng chưa nhìn thấy (chụp màn hình qua SSH không có quyền) | 1 phiên Claude | verified (hình học cửa sổ); untested (nội dung chữ Mac) |
| Retina / HiDPI | chạy trên màn hình Retina, cửa sổ 320×320 điểm | — | verified (hình học) |
| Spaces, fullscreen, đổi màn hình | — | — | untested |
| Claude Code trên Mac | plugin cài đúng phiên bản; chưa chạy prompt Claude thật (Claude qua SSH chưa đăng nhập) | — | untested |

## Phiên bản CLI đã dùng

Mac: Claude Code 2.1.326, Codex 0.173.0. Linux: Claude Code và Codex hiện cài trên máy chủ dự án.
