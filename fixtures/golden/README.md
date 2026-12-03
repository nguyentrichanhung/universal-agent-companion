# Fixture snapshot vàng

Mỗi dòng JSON gồm thời điểm `at_ms`, sự kiện `event` (hoặc `null` khi chỉ chạy đồng hồ) và snapshot `expect` sau thời điểm đó. Các file `real-*` phát lại fixture đã ẩn thông tin với khoảng cách 1.000 ms, rồi chạy đồng hồ thêm 5.000 ms. Các file còn lại kiểm tra kịch bản tổng hợp. Snapshot không chứa thông tin định danh.

Riêng `disconnect`, sự thay đổi kết nối nằm ngoài hợp đồng sự kiện: bộ kiểm thử chuyển sang mất kết nối tại 1.000 ms và phục hồi tại 2.000 ms. Vì vậy không thể tái hiện hai thay đổi này chỉ từ các dòng event; snapshot vẫn dùng được để kiểm tra renderer.

Tạo lại sau khi thay đổi reducer hoặc schema và xem lại diff:

```sh
UPDATE_GOLDEN=1 cargo test -p u2ac-companion-core --test golden
```
