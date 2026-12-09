# Kiểm chứng: Rose phát hành, chủ đề, quán tính

## Chủ đề sáng/tối

- Linux (Settings → Appearance → Dark/Light khi U2AC chạy): bong bóng, dòng tin, Sổ tay, trò chơi nhỏ, xem trước, nhãn «Đang làm», nền và đuôi bong bóng ở cả ba hướng — chưa kiểm (chờ kiểm trên máy thật).
- macOS (System Settings → Appearance): các cửa sổ trên và chuyển sáng/tối — chưa kiểm (chờ kiểm trên máy thật).
- Nguồn Linux là tên theme GTK (Yaru/Yaru-dark); Adwaita chỉ đổi `color-scheme` không được hỗ trợ.
- Khác §5.3 của thiết kế theo quyết định controller: mỗi cửa sổ đọc `theme()` và nghe `onThemeChanged` qua Tauri thay cho Rust phát lại; cửa sổ mở sau tự đọc chủ đề native. Không thêm mã Rust.
