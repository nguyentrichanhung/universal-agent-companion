# Ma trận tương thích — U2AC 0.2.0

Ngày: 05/12/2026. Bản kiểm: `0.2.0-rc.2` (cài, nâng cấp, gỡ, rollback) và `0.2.0-rc.3` (nhiều phiên, đo). Nhãn: **verified** = controller chạy và đọc kết quả; **reported** = chủ dự án báo; **observed** = nhìn thấy trên màn hình, không đo; **untested** = chưa kiểm.

## Nền tảng

| Nền tảng | Gói | Trạng thái | Ghi chú |
|---|---|---|---|
| macOS 15.7.7, Apple M1 | `.dmg` aarch64, ký ad-hoc (không ký Developer ID, không công chứng) | hỗ trợ | Gatekeeper từ chối app (`spctl`: rejected); cách mở ở [INSTALL](../INSTALL.md) |
| Ubuntu 22.04.5, GNOME trên Xorg, x86_64 | `.deb` amd64 | hỗ trợ | Nền trong suốt để lại bóng ảnh cũ (WebKitGTK 2.50.4, NVIDIA): [báo lỗi](../upstream/webkitgtk-transparent-ghost.md). Cách tránh: trên Linux, overlay có tấm nền đặc bo góc; đã kiểm 07/12 qua bấm, menu và kéo, không còn bóng |
| Linux Wayland gốc | — | không hỗ trợ | App không tự đặt được vị trí cửa sổ; dùng X11 hoặc XWayland. Chưa kiểm |
| macOS Intel, Linux arm64, Windows | — | không có gói | |

## Kết quả theo mục

| Mục | macOS | Ubuntu | Nhãn |
|---|---|---|---|
| Tải gói từ Release nháp, kiểm `SHA256SUMS` | khớp | khớp | verified |
| Cài đè lên bản P3 0.1.0 | chép `U2AC.app` từ `.dmg` vào `/Applications` | `sudo apt install ./u2ac_0.2.0_amd64.deb` (không kéo thêm gói phụ thuộc trên máy này) | verified |
| Cài trên hồ sơ sạch (chưa từng cài) | — | — | untested |
| Cờ cách ly và chữ ký | bản chép qua `scp` không có cờ cách ly; `codesign --verify` đạt; `spctl` từ chối. Chưa thử bản tải bằng trình duyệt | — | verified |
| `u2ac-setup install` cho Claude Code và Codex | danh sách plugin của cả hai CLI báo 0.2.0 | như macOS | verified |
| Sự kiện thật sau nâng cấp | Codex: ngay sau nâng cấp, chạy `codex exec` thì `status` báo chưa nhận sự kiện. Chủ dự án báo đã duyệt lại hook qua `/hooks`; sau đó `codex exec` tạo sự kiện | Claude: có sự kiện; dòng "Claude · beta — xong" hiện cạnh Rose | verified (`status`); reported (duyệt `/hooks`); observed (dòng tin Linux) |
| Thoát app | app được dừng trước khi gỡ; thoát từ khay chưa kiểm | dừng bằng tín hiệu; thoát từ khay chưa kiểm | verified (dừng app); untested (thoát từ khay) |
| Gỡ (`u2ac-setup uninstall`, Linux thêm `apt remove`) | 2 tệp cấu hình Claude/Codex được so đều trùng bản sao lưu | 4 tệp được so đều trùng bản sao lưu | verified |
| Rollback về 0.1.0 (gói cũ + `u2ac-setup install` cũ) | app P3 đọc được prefs do 0.2.0 ghi; nhận sự kiện Codex | đọc được prefs; nhận sự kiện Claude | verified |
| Nhiều phiên thật | 4 phiên Codex song song, trong đó hai thư mục cùng tên; cả 4 chạy xong. Lấy mẫu cửa sổ dòng tin mỗi 0,5 s: lúc hiện, chiều cao ghi được là 44, 72, 100 và 128 px (khớp 1 đến 4 dòng). Bản ghi chỉ có số đếm, không có trình tự thời gian hay vị trí cửa sổ nhân vật | 1 phiên Claude | verified (chiều cao cửa sổ) |
| Nội dung dòng tin trên Mac, "+N", nhãn trùng tên, dòng "xong" tự tắt sau 10 s, dòng tin bám theo khi kéo nhân vật, xen Claude và Codex | — | — | untested (chụp màn hình qua SSH chỉ ra hình nền) |
| Retina, Spaces, fullscreen, đổi màn hình | chạy trên M1 có màn hình Retina; chưa đo hiển thị | — | untested |
| Prompt Claude thật trên Mac | Claude qua SSH chưa đăng nhập | — | untested |

## Cập nhật: kiểm tra Rose trên macOS — 08/12/2026

**Lượt ban đầu: FAIL** (`e85f4de`, macOS 15.7.7 arm64): Rose bám nhầm mép chung 1×/2× và mở lại ngoài cả hai màn sau khi lưu vị trí trên Retina. Build `.app` riêng, nhận fixture qua socket và vị trí bong bóng tại các điểm đo trên cả hai màn **PASS**; kích hoạt trình phát khi bật giọng và hiển thị thoại chữ khi tắt giọng **PASS** cho giao diện, không xác nhận tiếng ra loa hay độ im lặng. Xem [`MACOS.md`](/home/workspace/u2ac-evidence/release-checks/macos/MACOS.md) và [chi tiết từng mục](ROSE_BODY_EFFECTS.md#kiểm-tra-trực-tiếp-trên-macos--08122026). Lượt này không kiểm lại DMG, Spaces, fullscreen hay nội dung dòng tin nhiều phiên.

**Hình học khi kiểm tra lại: PASS tổng hợp** (`db89a8d`). Kết quả gộp lượt đầu sau khi sửa (`LIVE_EXIT=1`) và các lượt thử lại từng cạnh: Rose không bám mép chung 1×/2×, vẫn bám mép ngoài trên cả hai màn, mở lại đúng vị trí đã lưu trên Retina và tôn trọng vùng dành riêng của Dock. Cmd+Alt+R chỉ được xác nhận với phím tổng hợp khi Rose đang ở foreground; chưa thử từ ứng dụng khác hay bằng bàn phím thật. Xem [phạm vi kiểm tra lại và bằng chứng](ROSE_BODY_EFFECTS.md#kiểm-tra-lại-sau-khi-sửa-trên-macos).

## Phiên bản CLI đã dùng

Mac: Claude Code 2.1.326, Codex 0.173.0. Linux: Claude Code 2.1.334, Codex 0.172.0.
