# Phương pháp đo hiệu năng P4

Viết trước khi đo; bảng dưới không phải kết quả. Đo bản release đã gộp trên Ubuntu 22.04 Xorg và macOS Apple Silicon, mỗi máy ghi model CPU/RAM, OS và phiên bản, phiên bản app và cách build; ghi tải nền, nguồn điện, DPI, kích thước ảnh từng pose và số nhân vật hiển thị (một). Dùng pack thử hợp lệ, không ghi art hay dữ liệu thật vào repo. Dùng HOME, XDG và socket riêng tạm thời; không dùng cấu hình thật.

## Cách đo

1. Khởi chạy app release, chờ ổn định 30 giây, ghi PID gốc và kiểm tra cây bằng `ps` có WebKitWebProcess. Mở cửa sổ dòng tin trong kịch bản có thông báo; ghi rõ cửa sổ đang ẩn hay hiện. Không đo qua Xvfb để kết luận hiệu năng máy thực.
2. Chạy `python3 tools/perf/perf.py tree PID --duration 60 --interval 1` ba lần cho mỗi trạng thái: idle không thông báo; animation bình thường và thông báo hiện. RSS là tổng RSS từng tiến trình con đệ quy đang sống, tính MiB (RSS chia 1024), gồm app và WebKitWebProcess của mọi cửa sổ; không phải bộ nhớ vật lý duy nhất vì trang chia sẻ bị đếm nhiều lần. Báo trung bình, min/max mỗi lượt và khoảng giữa ba lượt. So ngưỡng RAM bằng trung bình byte chưa làm tròn với 150.000.000 byte (150 MB thập phân); bằng ngưỡng là không đạt. Số hiển thị MiB không dùng trực tiếp để so ngưỡng.
3. CPU là tổng thời gian CPU user+system của cây chia thời gian thực, một lõi bận = 100%, không chia cho số lõi. Trên Linux script đọc bộ đếm `/proc` theo tick và thời điểm bắt đầu tiến trình; trên macOS dùng độ phân giải thực tế của trường CPU từ `ps` và thời điểm bắt đầu của `ps` (chỉ chính xác tới giây); tiến trình sinh và chết giữa hai mẫu hoặc mất trước mẫu tiếp theo có thể bị bỏ sót. Script cộng sai số một đơn vị bộ đếm cho mỗi vòng đời (hai tick trên Linux vì user và system là hai bộ đếm riêng) tiến trình được quan sát, không cộng lại ở mỗi mẫu; nếu PID gốc đổi vòng đời thì dừng. Trên macOS, PID tái sử dụng trong cùng một giây có thể không phân biệt được; nếu cây biến động nhanh thì không kết luận. báo khoảng CPU và chỉ báo đạt idle nếu cận trên < 1%, không đạt nếu cận dưới ≥ 1%, còn lại chưa kết luận. Khoảng này chỉ bao phủ làm tròn bộ đếm, không bao phủ tiến trình bị bỏ sót. Kiểm tra cây; nếu WebKit không còn là con của app hoặc biến động nhanh, phép đo không đủ tin cậy, cần công cụ OS bao quát đầy đủ, không báo đạt. RSS và CPU có thể cao hơn khi cửa sổ notice hiện.
4. Cache lạnh: khởi động app mới sau khi ghi rõ cách làm lạnh cache và giới hạn quyền OS, không khẳng định lạnh nếu không xác minh. Cache nóng: chạy cùng kịch bản một lần rồi đo. Đổi pack nóng: dùng hai pack đã tải, luân phiên ít nhất 30 lần, đo từ thao tác chọn tới khung hình mới thực sự hiển thị; báo p50, p95 (nearest-rank), min/max, số mẫu và sai lệch giữa các lượt. Không tính riêng thời gian menu nếu tiêu chí đo bắt đầu từ thao tác chọn.
5. Độ trễ sự kiện tới khung hình: gửi ít nhất 100 sự kiện hợp lệ luân phiên gây đổi pose, từng sự kiện sau khi trạng thái trước đã ổn định. Mốc đầu là nhận đủ dòng sự kiện hợp lệ tại ingress; mốc cuối là khung hình pose mới **thực sự hiện** trên màn hình. Hai mốc phải cùng đồng hồ monotonic, ghép từng sự kiện không dùng nội dung nhạy cảm, không tính các sự kiện bị gộp như thành công. Báo số gửi, số ghép được, bỏ sót, p50/p95 nearest-rank và min/max; nếu không quan sát được mốc hiển thị thì ghi chưa đo, không thay bằng thời điểm DOM cập nhật hay phát IPC. Kiểm chứng mốc hiển thị bằng phương tiện quan sát phù hợp, mô tả sai số.
6. Nhật ký chuyển trạng thái liên quan là `STATE <state> source=<source>` và `PACK source=... waiting=...` (còn có `DRAG` và `CLICK`); không chứa mốc ingress, định danh ghép hoặc mốc hiển thị. `python3 tools/perf/perf.py states` đọc stderr qua pipe và ghi mốc monotonic lúc **nhận dòng STATE**, chỉ dùng chẩn đoán; nó không đo event-to-frame. Cần thiết bị đo hoặc instrumentation bổ sung được duyệt sau khi gộp trước khi đo p95; không sửa mã desktop trong T8 này. Không lưu log có nội dung riêng tư.
7. Kiểm thêm ≥10 phiên tổng hợp; kiểm không gọi API/model và không cần mạng ngoài ở chế độ local. Ghi bằng chứng, cách đo, giá trị thật và trường hợp không đạt; không điều chỉnh số để đạt chỉ tiêu.

## Kết quả (controller điền sau khi gộp)

| Chỉ số | Mục tiêu | Linux | Mac |
|---|---:|---|---|
| RAM toàn cây, một nhân vật | < 150 MB | chưa đo | chưa đo |
| CPU idle | < 1% một lõi | chưa đo | chưa đo |
| CPU animation | < 5% một lõi | chưa đo | chưa đo |
| Sự kiện đến khung hình p95 | < 100 ms | chưa đo | chưa đo |
| Đổi pack cache nóng | < 1 s | chưa đo | chưa đo |
| Phiên đồng thời | ≥ 10 | chưa đo | chưa đo |
| Lời gọi model/API bổ sung; mạng ngoài bắt buộc | 0; 0 | chưa đo | chưa đo |
