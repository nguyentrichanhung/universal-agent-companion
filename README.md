# Universal Agent Companion

U2AC là ứng dụng desktop cục bộ hiển thị nhân vật 2D phản ứng với sự kiện hook của Codex và Claude Code. Có thể mở **Xem trước nhân vật** từ khay để thử trạng thái và kịch bản mẫu mà không chạy agent. Dữ liệu thô không được lưu; không có telemetry hay kết nối mạng.

## Build và chạy

Cần Rust stable (gồm rustfmt, clippy), Node.js 22, npm và các công cụ build Tauri 2. Trên Ubuntu cài `libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev` cùng compiler và pkg-config. Trên macOS cần Xcode Command Line Tools.

```sh
npm ci
npm run build -w apps/desktop
cargo test --workspace
npm test
npm run typecheck
cd apps/desktop
npx tauri build --no-bundle   # Linux
# macOS: npx tauri build --bundles app
```

Trên Linux chạy `target/release/u2ac-companion` từ gốc repo; trên macOS mở `target/release/bundle/macos/U2AC.app`. Ứng dụng dùng pack thử đi kèm. Khay có các mục ẩn/hiện, xuyên nhấp, xem trước, giảm chuyển động và thoát. Socket mặc định ở `$XDG_RUNTIME_DIR/u2ac/ingress.sock` trên Linux, hoặc thư mục tạm theo user của macOS; `U2AC_SOCKET` chỉ dùng khi kiểm thử.

## Tích hợp hook

Cài plugin cấp user bằng `u2ac-setup install`, kiểm tra bằng `u2ac-setup status` và gỡ bằng `u2ac-setup uninstall`. Cần duyệt hook Codex theo luồng chính thức. Xem [hướng dẫn cài đặt và xử lý sự cố](docs/integration/HOOK_INSTALLATION.md); G2 và việc nhận sự kiện thật qua plugin vẫn đang chờ kiểm chứng.

## Rose Chibi

Ảnh Rose Chibi không nằm trong Git. Đặt thư mục ảnh riêng tại `character-pack/`, hoặc truyền đường dẫn tới thư mục ảnh:

```sh
cargo build -p u2ac-character-pack --bin u2ac-pack
./tools/install-rose-chibi.sh /duong/dan/toi/anh
```

Script kiểm tra pack, cài vào thư mục dữ liệu user và chọn pack trong preferences. Khởi động lại app để dùng pack. Không commit ảnh riêng hoặc ảnh chụp màn hình.

## Giới hạn hiện tại

Nhập và đổi gói nhân vật qua menu "Nhân vật" trên khay (chọn thư mục gói); chưa nhập được tệp `.zip`, kéo thả hay xoá gói trong app. Chưa có phục hồi phiên sau khởi động lại hay bản phân phối ký/notarize. Hook fail-open. Wayland và một số tổ hợp màn hình chưa được kiểm; kiểm chứng macOS cho đường plugin đang chờ báo cáo. Phần upstream nằm trong [`legacy/`](legacy/); kiến trúc hiện tại ở [`docs/architecture/ARCHITECTURE.md`](docs/architecture/ARCHITECTURE.md).
