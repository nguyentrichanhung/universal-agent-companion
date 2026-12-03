# Fixture snapshot vàng

Mỗi dòng JSON gồm thời điểm `at_ms`, sự kiện `event` (hoặc `null` khi chỉ chạy đồng hồ) và snapshot `expect` sau thời điểm đó. Các file `real-*` phát lại fixture đã ẩn thông tin với khoảng cách 1.000 ms, rồi chạy đồng hồ thêm 5.000 ms. Các file còn lại kiểm tra kịch bản tổng hợp. Snapshot không chứa thông tin định danh.

Riêng `disconnect`, dòng điều khiển có `control: {"connection": "disconnected" | "listening"}` thay cho `event`; đây là đầu vào thử nghiệm, không phải AgentEvent. Dòng `event: null` luôn chỉ chạy đồng hồ. Hai dạng dòng đều có `at_ms` và `expect`. Phần mở rộng này đang chờ controller duyệt trước khi coi là hợp đồng chung.

Tạo lại sau khi thay đổi reducer hoặc schema và xem lại diff:

```sh
UPDATE_GOLDEN=1 cargo test -p u2ac-companion-core --test golden
```
