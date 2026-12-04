# ADR-006 — Cài hook cấp người dùng bằng plugin

**Trạng thái: ACCEPTED** — chủ dự án duyệt thiết kế ngày 04/12/2026.

## Bối cảnh

P1 nhận sự kiện nhưng hook G0 được cài trong project thử. P2 cần tích hợp Claude Code và Codex ở cấp user mà không ghi đè cấu hình hay tự duyệt hook. Cơ chế cài/gỡ plugin đã được kiểm trong HOME tạm trên Linux, sau đó trên cấu hình thật của Linux và macOS ở G2. Xem [ma trận năng lực](../integration/PROVIDER_CAPABILITIES.md).

## Quyết định

Dùng plugin cấp user cho cả hai provider, cài và gỡ qua lệnh plugin chính thức từ marketplace cục bộ. `u2ac-setup` hỏi xác nhận, dựng marketplace từ mẫu và hook binary đi kèm, kiểm trạng thái và hướng dẫn người dùng duyệt Codex. Lõi Rust được dùng lại cho menu khay ở P4. Không tự sửa approval, sandbox hay mạng; không lưu payload thô hoặc sao chép credential.

Rollback trên đường plugin dùng lệnh gỡ phần U2AC và báo các file cấu hình có fingerprint thay đổi, không sao lưu nội dung hoặc ghi đè cấu hình. Trust Codex do provider quản lý và không tự xoá. Trạng thái chỉ báo sự kiện companion đã nhận, không khẳng định plugin hoạt động. Quyết định này thay thế một phần [ADR-004](ADR-004-hook-installation.md) về phạm vi và cách cài/gỡ.

## Phương án khác

- Tự gộp hook vào cấu hình user theo ADR-004: chỉ dùng làm đường lùi riêng cho provider nếu spike chứng minh plugin không chạy trên CLI Linux hoặc Mac, hoặc cần vượt trust/sửa approval. Khi đó cần backup và rollback đầy đủ; báo chủ dự án trước khi chuyển.
- Luôn hỗ trợ cả plugin và gộp tay: loại vì tăng gấp đôi mã và kiểm thử cho cùng kết quả.
- Cài theo project: ngoài P2 trừ khi spike buộc phải có.

## Hệ quả

Phụ thuộc phiên bản và lệnh plugin của provider. G2 cho thấy: Claude chạy hook plugin không cần duyệt, Codex cần người dùng duyệt qua `/hooks` và giữ mục duyệt sau khi gỡ; trên macOS, Codex Desktop và Claude Desktop đều nạp plugin cài từ CLI, nhưng Claude Desktop gọi hook hai lần cho mỗi sự kiện (nguyên nhân chưa rõ). Việc Codex yêu cầu duyệt lại sau cập nhật còn chưa kiểm. Các giới hạn này không tự động là lý do chuyển sang gộp tay. Provider có thể để lại cache, trust hoặc thay đổi định dạng cấu hình sau khi gỡ. Kết quả G2: [báo cáo](../validation/G2_REPORT.md).
