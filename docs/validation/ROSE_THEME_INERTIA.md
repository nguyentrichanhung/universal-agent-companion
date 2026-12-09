# Kiểm chứng: Rose phát hành, chủ đề, quán tính

## Rose trong bản cài và icon

- Bằng chứng hiện có: kiểm bố cục gói `.deb` bằng `tools/package/check-layout.sh`; bản `.deb` build cục bộ khoảng 51,9 MiB; CI macOS đạt cho thay đổi quán tính.
- Chưa kiểm trên máy thật: cài sạch và nâng cấp từ 0.3.0 đã cài Rose bằng script; icon trong launcher, Dock và khay. pending controller isolated check.

## Chủ đề sáng/tối

- Linux (Settings → Appearance → Dark/Light khi U2AC chạy): bong bóng, dòng tin, Sổ tay, trò chơi nhỏ, xem trước, nhãn «Đang làm», nền và đuôi bong bóng ở cả ba hướng — chưa kiểm (chờ kiểm trên máy thật).
- macOS (System Settings → Appearance): các cửa sổ trên và chuyển sáng/tối — chưa kiểm (chờ kiểm trên máy thật).
- Bằng chứng tự động: test chủ đề trong `apps/desktop/src/theme.test.ts`.
- Nguồn Linux là tên theme GTK (Yaru/Yaru-dark); Adwaita chỉ đổi `color-scheme` không được hỗ trợ.
- Khác §5.3 của thiết kế theo quyết định controller: mỗi cửa sổ đọc `theme()` và nghe `onThemeChanged` qua Tauri thay cho Rust phát lại; cửa sổ mở sau tự đọc chủ đề native. Không thêm mã Rust.

## Quán tính khi thả

Bằng chứng tự động: test quán tính trong `apps/desktop/src-tauri/src/drag.rs`; thao tác và CPU trên máy thật chưa kiểm.

Kiểm trên Linux X11 với bản dựng từ mã nguồn, không dùng bản 0.3.0 đã cài để thử thao tác. Chờ kiểm tra trong phiên riêng.

| Thao tác | Kết quả mong đợi | Trạng thái |
| --- | --- | --- |
| Kéo rồi thả chậm | Rose nảy tại chỗ, không trượt. | chưa kiểm (chờ kiểm trên máy thật) |
| Ném sang phải, sang trái, lên trên và xuống dưới | Rose trượt tối đa 70 px logic mỗi trục, dừng ở mép vùng làm việc. | chưa kiểm (chờ kiểm trên máy thật) |
| Ném về mép trái từ trong khoảng 24 px logic | Rose trượt, nảy rồi nấp ở mép trái; vẫn thấy Rose ló ra ở mép. | chưa kiểm (chờ kiểm trên máy thật) |
| Bắt đầu kéo lại khi Rose đang trượt | Rose ngừng trượt và đi theo lần kéo mới. | chưa kiểm (chờ kiểm trên máy thật) |
| Bật giảm chuyển động rồi ném | Rose không trượt. | chưa kiểm (chờ kiểm trên máy thật) |
| Lấy mẫu CPU bằng `ps` khi app rảnh | CPU không tăng so với 0.3.0 trong cùng điều kiện. | chưa kiểm (chờ kiểm trên máy thật) |

### macOS

Dùng bản `.dmg` từ CI. Chờ kiểm tra trong phiên riêng.

| Thao tác | Kết quả mong đợi | Trạng thái |
| --- | --- | --- |
| Kéo rồi thả chậm | Rose nảy tại chỗ, không trượt. | chưa kiểm trên Mac (chờ chủ dự án) |
| Ném sang phải, sang trái, lên trên và xuống dưới | Rose trượt tối đa 70 px logic mỗi trục, dừng ở mép vùng làm việc. | chưa kiểm trên Mac (chờ chủ dự án) |
| Ném về mép trái từ trong khoảng 24 px logic | Rose trượt, nảy rồi nấp ở mép trái; vẫn thấy Rose ló ra ở mép. | chưa kiểm trên Mac (chờ chủ dự án) |
| Bắt đầu kéo lại khi Rose đang trượt | Rose ngừng trượt và đi theo lần kéo mới. | chưa kiểm trên Mac (chờ chủ dự án) |
| Bật giảm chuyển động rồi ném | Rose không trượt. | chưa kiểm trên Mac (chờ chủ dự án) |
| Lấy mẫu CPU bằng `ps` khi app rảnh | CPU không tăng so với 0.3.0 trong cùng điều kiện. | chưa kiểm trên Mac (chờ chủ dự án) |
| Kéo rồi ném trên màn hình Retina | Rose theo con trỏ và trượt đúng khoảng cách tính theo điểm, không theo pixel vật lý. | chưa kiểm trên Mac (chờ chủ dự án) |
| Kéo và ném qua màn hình thứ hai (nếu có) | Rose theo con trỏ khi qua ranh giới màn hình và trượt trong vùng làm việc của màn hình lúc thả. | chưa kiểm trên Mac (chờ chủ dự án) |
