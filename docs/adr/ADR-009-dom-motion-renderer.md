# ADR-009 — Vẽ chuyển động bằng DOM/CSS

**Trạng thái: ACCEPTED** — theo thiết kế Rose living-motion.

## Bối cảnh

`Hybrid_2D_Mascot_Architecture_v0.1.md` đề xuất Electron + PixiJS cho linh vật 2D. Ứng dụng hiện dùng Tauri 2 theo [ADR-001](ADR-001-framework.md), với ảnh tư thế và hiệu ứng CSS sẵn có. Chuyển nền tảng hoặc thêm bộ vẽ riêng làm tăng chi phí triển khai và gây rủi ro cho ngân sách RAM trên Linux.

## Quyết định

Vẽ các lớp rig và chuỗi khung bằng DOM/CSS trong WebView Tauri, không dùng Electron + PixiJS và không thêm thư viện. Giữ nguyên hiệu ứng sẵn có và đường hiển thị ảnh tĩnh cho pack 1.0. Đây là cách giữ ngân sách RAM Linux mà không phải duy trì thêm một bộ vẽ.

Dùng sprite sheet WebP thay cho video WebM: WebP cho phép thay khung theo thời lượng khai báo và dùng lại bộ kiểm tra ảnh của pack. Khả năng phát WebM trong suốt trên WebView macOS chưa được kiểm chứng.

## Điều kiện xem lại

Xem lại quyết định nếu không đạt cổng hiệu năng Task 5: so với bản 0.4.0, PSS lúc nghỉ tăng không quá 20 MB, CPU lúc nghỉ tăng không quá 1 điểm phần trăm và bộ ảnh rig + clip sau giải mã không quá 24 MiB.
