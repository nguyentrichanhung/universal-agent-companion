# Universal Agent Companion

U2AC là ứng dụng desktop cục bộ hiển thị **một** nhân vật 2D phản ứng với sự kiện hook của mọi phiên Codex và Claude Code đang chạy. Nhân vật diễn trạng thái gộp của các phiên; một cửa sổ dòng tin nhỏ bên cạnh báo phiên nào **cần duyệt** hoặc vừa **xong**, kèm tên thư mục (tối đa 3 dòng, dòng "xong" tự tắt sau 10 giây; xem [ADR-007](docs/adr/ADR-007-single-character-notices.md)). Có thể mở **Xem trước nhân vật** từ khay để thử trạng thái và kịch bản mẫu mà không chạy agent. Dữ liệu thô không được lưu; không có telemetry; app chạy cục bộ, không cần dịch vụ mạng.

## Cài đặt

Khi bản phát hành được công bố, tải `.dmg` (macOS Apple Silicon) hoặc `.deb` (Ubuntu 22.04 x86_64) từ trang Release và làm theo [hướng dẫn cài đặt](docs/INSTALL.md): cài app, chạy `u2ac-setup install`, duyệt hook Codex qua `/hooks`. Hướng dẫn có cả nâng cấp, gỡ và quay về bản trước.

## Build từ mã nguồn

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

Trên Linux chạy `target/release/u2ac-companion` từ gốc repo; trên macOS mở `target/release/bundle/macos/U2AC.app`. Khay có các mục ẩn/hiện, xuyên nhấp, xem trước, giảm chuyển động và thoát. Socket mặc định ở `$XDG_RUNTIME_DIR/u2ac/ingress.sock` trên Linux, hoặc thư mục tạm theo user của macOS; `U2AC_SOCKET` chỉ dùng khi kiểm thử.

## Tích hợp hook

Cài plugin cấp user bằng `u2ac-setup install`, kiểm tra bằng `u2ac-setup status` và gỡ bằng `u2ac-setup uninstall`. Cần duyệt hook Codex theo luồng chính thức. Xem [hướng dẫn cài đặt và xử lý sự cố](docs/integration/HOOK_INSTALLATION.md). Sau khi nâng cấp plugin, mở `codex` và kiểm `/hooks`: trong lần kiểm trên Mac, companion không nhận sự kiện Codex nào sau nâng cấp, và nhận lại sau khi hook được duyệt lại.

## Rose Chibi

Rose Chibi là nhân vật mặc định, đi kèm U2AC; không cần cài gói riêng.
Nếu đã cài Rose từ bản cũ, U2AC dùng bản đi kèm và giữ nguyên bản cũ trên đĩa.
Ảnh và giọng Rose có [giấy phép riêng](characters/rose-chibi/LICENSE), không thuộc MIT.

### Chuyển động và mức chủ động

Rose thở và cử động nhẹ khi đứng nghỉ. Trong khay, **Mức chủ động** có Tắt, Nhẹ (mặc định), Vừa và Mạnh. Khi rảnh, Rose có thể đi dạo; mức Vừa và Mạnh còn có thể theo con trỏ hoặc rủ chơi. Khi cần duyệt hoặc vừa xong, Rose có thể đến gần để báo tin. Agent đang làm việc thì Rose không đi dạo, theo con trỏ hay rủ chơi. Chạm hoặc kéo Rose sẽ dừng lượt đi; bật giảm chuyển động cũng tắt đi dạo và theo con trỏ. Mức chủ động không đổi tần suất nói: dùng menu **Lời thoại** để điều chỉnh.

Rose đi bộ bằng chuỗi 16 khung hình đã được chủ dự án duyệt. Rose đứng dậy trước khi đi, ngồi lại khi dừng, gõ phím khi viết mã hoặc làm việc, và múa lân khi chọn trong menu tương tác. Kiểm tra trên máy thật còn thiếu; xem [kết quả và giới hạn](docs/validation/ROSE_LIVING_MOTION.md).

### Tương tác với nhân vật

**Trạng thái kiểm chứng Nhóm 1:** Bản thử X11 đã vẽ được Rose và bám mép vùng làm việc khi đang giữ chuột. Trên GNOME X11 có thanh bên dành riêng, Rose bám mép vùng làm việc chứ không chạm mép màn hình vật lý. Xem [kết quả kiểm chứng và các bước chưa nghiệm thu](docs/validation/ROSE_BODY_EFFECTS.md).

Pack có thể khai báo thêm `poses` và `interactions` trong manifest (tùy chọn). Manifest Rose dùng đủ **92/92 tư thế**. Bấm đầu, bụng hoặc đuôi để Rose phản ứng và tung hạt; bấm nhanh 3 lần để tung chùm hạt và xoay nhẹ. Kéo thì Rose nghiêng; thao tác thả được nhận biết khi nhả nút chuột. Thả chậm thì Rose nảy, ném nhanh thì Rose trượt theo quán tính rồi nảy và xét nấp cạnh. Kiểm tra thao tác trên máy thật còn chờ; xem [kết quả kiểm chứng](docs/validation/ROSE_THEME_INERTIA.md). Chuột phải mở menu **Cho ăn**, **Chọc**, **Khen**.

- **Kích cỡ** trong khay: Mini (0,5×), Nhỏ (0,75×), Vừa (1×, mặc định), Lớn (1,5×). Đổi ngay, không cần mở lại app.
- **Nấp cạnh:** Rose dừng trong vòng 24 px logic tính từ mép ngoài vùng làm việc bên trái, phải hoặc dưới để Rose bám mép và ló ra khi agent rảnh. Kéo ra để bỏ bám. Khi agent bận, Rose hiện tư thế bình thường với quầng sáng tĩnh và nhãn **Đang làm** (ẩn nhãn ở cỡ Mini). Chờ duyệt, lỗi và mất kết nối luôn giữ ảnh chính và huy hiệu.
- **Giảm chuyển động:** tắt hạt, xoay, nghiêng, nảy, trượt theo quán tính và đổi ảnh ngay.
- **Chế độ bàn phím** trong khay mặc định tắt: bật lên rồi bấm **Cmd+Alt+R** trên macOS hoặc **Ctrl+Alt+R** trên hệ điều hành khác (hoặc chọn **Chọn Rose**) để hiện và đưa focus đến Rose. **Enter/Space** để vỗ, **mũi tên** để dời 8 px, **Shift+mũi tên** để dời 40 px, **Shift+F10** để mở menu, **Esc** để rời Rose. Bấm chuột vào Rose không lấy focus.

Khi agent rảnh trên 60 giây, Rose tự làm việc vặt; ban đêm (23:00–05:59) và ngày lễ có tư thế riêng. Xem [thiết kế tương tác](docs/superpowers/specs/2026-12-06-rose-interactions-design.md).

## Giới hạn hiện tại

- Chuyển động thở liên tục làm CPU rảnh trên Linux X11 tăng từ khoảng 1,4% lên 11–12% của một nhân; chủ dự án đã chấp nhận mức này. PSS quan sát tăng trong mức cho phép nhưng chưa xác nhận đạt ngân sách; xem [đo hiệu năng](docs/validation/PERFORMANCE.md).

- Giao diện theo chủ đề sáng/tối của hệ điều hành; trên Linux theo cài đặt `org.freedesktop.appearance` → `color-scheme` của XDG desktop portal. Dark style trên Ubuntu 22.04 và chế độ tối GNOME/Adwaita đặt giá trị này; chọn theme GTK tối thủ công mà không đổi `color-scheme`, hoặc dùng desktop không có cài đặt portal này, sẽ không được theo. Chuyển chủ đề khi app đang chạy chưa kiểm trên máy thật; xem [kết quả kiểm chứng](docs/validation/ROSE_THEME_INERTIA.md).
- Trên macOS, kiểm tra hình học đạt khi tổng hợp lượt đầu sau khi sửa và các lượt thử lại từng cạnh. Cmd+Alt+R chỉ được xác nhận bằng phím tổng hợp khi Rose đang ở foreground; chưa thử từ ứng dụng khác hay bằng bàn phím thật. Esc chỉ bỏ focus trong nội dung Rose, không chuyển về cửa sổ trước đó. Xem [chi tiết và bằng chứng](docs/validation/ROSE_BODY_EFFECTS.md#kiểm-tra-lại-sau-khi-sửa-trên-macos).
- Gói macOS chỉ ký ad-hoc, không ký Developer ID và chưa công chứng; Linux chỉ có `.deb`, chỉ hỗ trợ X11/XWayland.
- Trên Linux (WebKitGTK), nền trong suốt giữ lại điểm ảnh cũ nên đổi tư thế để lại bóng ([báo lỗi upstream](docs/upstream/webkitgtk-transparent-ghost.md)). Vì vậy trên Linux Rose đứng trên một tấm nền đặc bo góc. Ngoài tấm nền thì không có gì để vẽ nên không thấy bóng. macOS vẫn dùng nền trong suốt.
- RAM: chỉ tiêu ban đầu (cộng RSS từng tiến trình, < 150 MB) không đạt trên Linux, khoảng 310–330 MiB, phần lớn do WebKitGTK. Chủ dự án đổi sang PSS sau khi đo: Linux khoảng 138 MB khi rảnh; khi Rose đang chờ duyệt, vượt 150 MB ở 2/3 lượt đo ([đo hiệu năng](docs/validation/PERFORMANCE.md)).
- Dòng "cần duyệt" có thể còn sau khi bạn từ chối, tới khi phiên làm tiếp hoặc quá hạn 10 phút; không có chế độ nhiều nhân vật hay chọn phiên.
- Nhập gói qua menu "Nhân vật" trên khay (chọn thư mục); chưa nhập `.zip`, kéo thả hay xoá gói trong app. Hook fail-open.
- Spaces, fullscreen và đổi màn hình chưa kiểm. Xem [ma trận tương thích](docs/validation/COMPATIBILITY.md).

Phần upstream nằm trong [`legacy/`](legacy/); kiến trúc hiện tại ở [`docs/architecture/ARCHITECTURE.md`](docs/architecture/ARCHITECTURE.md).
