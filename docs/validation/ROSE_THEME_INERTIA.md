# Kiểm chứng: Rose phát hành, chủ đề, quán tính

## Rose trong bản cài và icon

- Bằng chứng đóng gói: bản `.deb` dựng cục bộ ngày 09/12 có kích thước 54.404.566 byte (51,88 MiB). Lệnh `dpkg-deb -c` cho thấy `usr/lib/U2AC/resources/rose-chibi/manifest.json`, giấy phép Rose, hội thoại, 92 tệp WebP và 1.272 tệp MP3; không có `resources/test-pack` hoặc tệp quyền sở hữu giọng nói. Lệnh `tools/package/check-layout.sh deb` kết thúc với mã 0.
- Bằng chứng CI: các tác vụ Linux và macOS đạt cho thay đổi gói Rose và thay đổi kéo/quán tính; xem [lượt kiểm gói Rose](https://github.com/nguyentrichanhung/universal-agent-companion/actions/runs/48228228106) và [lượt kiểm kéo/quán tính](https://github.com/nguyentrichanhung/universal-agent-companion/actions/runs/48236499819) (macOS dựng, kiểm thử và kiểm bố cục `.dmg` sau khi gộp gói Rose). Lượt kiểm đầy đủ tương đương CI Linux cho thay đổi tài liệu này chưa kiểm.
- Chưa kiểm trên máy thật: cài sạch và nâng cấp từ 0.3.0 đã cài Rose bằng script; icon trong launcher, Dock và khay.

## Chủ đề sáng/tối

- Linux (Settings → Appearance → Dark/Light khi U2AC chạy): bong bóng, dòng tin, Sổ tay, trò chơi nhỏ, xem trước, nhãn «Đang làm», nền và đuôi bong bóng ở cả ba hướng — chưa kiểm (chờ kiểm trên máy thật).
- macOS (System Settings → Appearance): các cửa sổ trên và chuyển sáng/tối — chưa kiểm (chờ kiểm trên máy thật).
- Bằng chứng tự động: test chủ đề trong `apps/desktop/src/theme.test.ts`.
- Trên Linux, Tauri/tao đọc `org.freedesktop.appearance` → `color-scheme` từ XDG desktop portal. Dark style trên Ubuntu 22.04 đặt `prefer-dark`; chế độ tối GNOME/Adwaita cũng đổi cài đặt này. Chọn theme GTK tối thủ công mà không đổi `color-scheme`, hoặc desktop không có cài đặt portal này, không được theo.
- Khác §5.3 của thiết kế theo quyết định controller: mỗi cửa sổ đọc `theme()` và nghe `onThemeChanged` qua Tauri thay cho Rust phát lại; cửa sổ mở sau tự đọc chủ đề native. Không thêm mã Rust.

## Quán tính khi thả

Bằng chứng tự động: test quán tính trong `apps/desktop/src-tauri/src/drag.rs`; thao tác và CPU trên máy thật chưa kiểm.

Kiểm trên Linux X11 với bản dựng từ mã nguồn, không dùng bản 0.3.0 đã cài để thử thao tác. Chờ kiểm tra trong phiên riêng.

| Thao tác | Kết quả mong đợi | Trạng thái |
| --- | --- | --- |
| Kéo rồi thả chậm | Rose nảy tại chỗ, không trượt. | chưa kiểm (chờ kiểm trên máy thật) |
| Ném sang phải, sang trái, lên trên và xuống dưới | Rose trượt tối đa 70 px logic mỗi trục, luôn trong vùng làm việc; chỉ dừng ở mép nếu quỹ đạo chạm tới mép. | chưa kiểm (chờ kiểm trên máy thật) |
| Ném về mép trái từ trong khoảng 24 px logic | Rose trượt, nảy rồi nấp ở mép trái; vẫn thấy Rose ló ra ở mép. | chưa kiểm (chờ kiểm trên máy thật) |
| Bắt đầu kéo lại khi Rose đang trượt | Rose ngừng trượt và đi theo lần kéo mới. | chưa kiểm (chờ kiểm trên máy thật) |
| Bật giảm chuyển động rồi ném | Rose không trượt. | chưa kiểm (chờ kiểm trên máy thật) |
| Lấy mẫu CPU bằng `ps` khi app rảnh | CPU không tăng so với 0.3.0 trong cùng điều kiện. | chưa kiểm (chờ kiểm trên máy thật) |

### macOS

Dùng bản `.dmg` từ CI. Chờ kiểm tra trong phiên riêng.

| Thao tác | Kết quả mong đợi | Trạng thái |
| --- | --- | --- |
| Kéo rồi thả chậm | Rose nảy tại chỗ, không trượt. | chưa kiểm trên Mac (chờ chủ dự án) |
| Ném sang phải, sang trái, lên trên và xuống dưới | Rose trượt tối đa 70 px logic mỗi trục, luôn trong vùng làm việc; chỉ dừng ở mép nếu quỹ đạo chạm tới mép. | chưa kiểm trên Mac (chờ chủ dự án) |
| Ném về mép trái từ trong khoảng 24 px logic | Rose trượt, nảy rồi nấp ở mép trái; vẫn thấy Rose ló ra ở mép. | chưa kiểm trên Mac (chờ chủ dự án) |
| Bắt đầu kéo lại khi Rose đang trượt | Rose ngừng trượt và đi theo lần kéo mới. | chưa kiểm trên Mac (chờ chủ dự án) |
| Bật giảm chuyển động rồi ném | Rose không trượt. | chưa kiểm trên Mac (chờ chủ dự án) |
| Lấy mẫu CPU bằng `ps` khi app rảnh | CPU không tăng so với 0.3.0 trong cùng điều kiện. | chưa kiểm trên Mac (chờ chủ dự án) |
| Kéo rồi ném trên màn hình Retina | Rose theo con trỏ và trượt đúng khoảng cách tính theo điểm, không theo pixel vật lý. | chưa kiểm trên Mac (chờ chủ dự án) |
| Kéo và ném qua màn hình thứ hai (nếu có) | Rose theo con trỏ khi qua ranh giới màn hình và trượt trong vùng làm việc của màn hình lúc thả. | chưa kiểm trên Mac (chờ chủ dự án) |
