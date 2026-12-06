# ADR-007 — Một nhân vật quản lý mọi phiên, kèm dòng tin theo phiên

**Trạng thái: ACCEPTED** — chủ dự án chọn hướng này ngày 05/12/2026 khi thiết kế P4 ([spec](../superpowers/specs/2026-12-05-u2ac-p4-mvp-design.md)).

## Bối cảnh

Plan §2.1 và §5.3 ghi MVP có "chế độ nhiều nhân vật cơ bản" (mỗi phiên một nhân vật) và cho chọn một phiên để theo dõi. Chủ dự án chạy nhiều phiên Claude Code và Codex cùng lúc. Anh muốn **một nhân vật quản lý toàn bộ các phiên**, và được nhắc khi **một phiên cụ thể cần duyệt hoặc vừa xong**.

Trước P4, nhân vật gộp mọi phiên theo thứ tự ưu tiên nhưng không cho biết phiên nào đang cần người dùng. Sự kiện cũng không có thông tin nào giúp người đọc nhận ra phiên.

## Quyết định

- **Một nhân vật** diễn trạng thái gộp của mọi phiên, giữ quy tắc ưu tiên hiện có.
- **Một cửa sổ dòng tin riêng**, nền đặc, đặt bên cạnh nhân vật.
  - Chỉ báo hai trường hợp: phiên **cần duyệt** và phiên **xong lượt**.
  - Tối đa 3 dòng, thêm dòng "+N phiên khác" khi còn nữa.
  - Dòng "xong" tự tắt sau 10 giây.
  - Cửa sổ không lấy focus và luôn cho chuột đi xuyên qua.
- **Nhãn phiên** là tên thư mục cuối của thư mục làm việc. Hook lấy nhãn từ `cwd` và không gửi đường dẫn đầy đủ. Schema sự kiện lên 1.1.
- **Bỏ khỏi MVP:** chế độ nhiều nhân vật và mục chọn một phiên để theo dõi.

## Phương án khác

- **Mỗi phiên một nhân vật (theo Plan):** bị loại. Chủ dự án không muốn nhiều nhân vật trên màn hình, và cách này tốn chỗ khi có nhiều phiên.
- **Vẽ dòng tin trong cửa sổ trong suốt của nhân vật:** bị loại. Trên Linux, lỗi bóng ma của WebKitGTK ([G3_REPORT](../validation/G3_REPORT.md) mục 3) sẽ để lại chữ cũ mỗi lần dòng tin đổi.
- **Thông báo của hệ điều hành:** không được chọn, vì chủ dự án muốn dòng tin nằm cạnh nhân vật.

## Hệ quả

- **Lệch so với Plan §2.1:** tiêu chí của P4.1 trong `TASKS.md` đổi theo ADR này.
- **Tên thư mục dự án là dữ liệu mới.** Nó chỉ nằm trong bộ nhớ, trong sự kiện và trong danh sách dòng tin; không ghi vào log hay tệp nào.
- **Dòng tin có thể sai lệch theo hai hướng:**
  - Hai CLI không báo khi một yêu cầu đã được duyệt, nên dòng "cần duyệt" có thể ở lại sau khi người dùng từ chối. Nó chỉ tắt khi phiên làm tiếp, kết thúc lượt hoặc quá hạn 10 phút.
  - Yêu cầu duyệt được giải quyết trong lúc app mất kết nối có thể hiện lại sau khi nối lại, cho tới khi có sự kiện mới của phiên đó hoặc phiên quá hạn 10 phút.
  - Dòng "xong" chỉ hiện khi app đã thấy lượt đó bắt đầu, nên một lượt bắt đầu trước khi app chạy sẽ không có dòng "xong".
- **Wayland gốc:** app không tự đặt được vị trí cửa sổ dòng tin; Linux chỉ hỗ trợ X11 hoặc XWayland.
- **Gói cài cũ và mới không dùng lẫn được:** app 0.1.0 không nhận sự kiện 1.1. Rollback phải chạy lại `u2ac-setup install` của bản cũ.
