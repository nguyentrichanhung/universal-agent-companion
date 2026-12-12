# Kiểm chứng: Rose sống động và chủ động (12/12/2026)

Rose hiện thở bằng hình lớp; khi đi dùng tư thế có sẵn và nhún nhẹ. Chuỗi hình đi bộ và gõ phím **chưa có**. Hình lớp và chuỗi đi bộ còn chờ chủ dự án duyệt trên máy thật; chưa thể đóng giai đoạn chỉ dựa vào test tự động.

Đợt này chạy bản release trên Linux X11 ảo, dùng hồ sơ và socket riêng, không dùng phiên ứng dụng của người dùng. Ở mức Mạnh, trong trạng thái rảnh đã thấy vị trí cửa sổ tự thay đổi nhiều lần; phép đo vị trí không xác nhận được hình vẽ hay loại ý định. Đây không phải kiểm bằng mắt trên màn hình vật lý.

## Kết quả kiểm

| Kiểm | Kết quả |
|---|---|
| Đi dạo ở Nhẹ, Vừa, Mạnh | Nhẹ và Vừa: chưa kiểm trong đợt này. Mạnh: cửa sổ tự đổi vị trí trên X11 ảo, chưa xác nhận loại ý định hay hình vẽ. Lần kiểm trước trên X11 ảo đã gọi lệnh đi ở cả ba mức và thấy cửa sổ đến đích; riêng mức Mạnh đã quan sát lượt tự đi bằng hình lớp và nhún. Cả ba mức chưa kiểm bằng tay trên màn hình thật. |
| Kéo giữa lúc đang đi | Chưa kiểm trong đợt này: lượt chờ để kéo không gặp chuyển động tiếp theo. Lần kiểm X11 ảo trước đã bấm, kéo trong lúc đi và thấy lượt đi bị huỷ, không tiếp tục sau khi thả; chưa kiểm bằng tay trên màn hình thật. |
| Cần duyệt khi đang đi | Chưa kiểm trên máy thật. Test tự động kiểm việc huỷ lượt đi cũ trước khi đến gần, kể cả khi không có đường đi, và giữ huy hiệu cần duyệt. |
| Ngủ và thức máy | Chưa kiểm trên máy thật. |
| Nhiều màn hình | Chưa kiểm. |
| macOS | Chưa kiểm các trường hợp trên máy thật. |
| Hình ảnh từng khung khi chớp mắt, đi và chuyển tư thế | Chưa kiểm bằng chuỗi ảnh 60 Hz; chưa có chuỗi đi bộ để duyệt. |

## Hiệu năng và giới hạn

Đo Linux X11 trước đó cho thấy CPU khi nghỉ tăng từ khoảng 1,4% lên 11–12% của một nhân khi dùng hình lớp thở liên tục. Chủ dự án đã chấp nhận mức CPU này sau ba lượt đo; không thêm nhịp vẽ nền liên tục ngoài nhịp thở hiện có. PSS quan sát tăng trong mức cho phép, nhưng chưa xác nhận đạt ngân sách vì có thể chia sẻ bộ nhớ với tiến trình khác. Chi tiết phương pháp và số đo ở [PERFORMANCE.md](PERFORMANCE.md); chưa đo lại trong đợt kiểm này.

Giảm chuyển động tắt đi dạo, theo con trỏ và đến gần. Mức chủ động không đổi tần suất nói; menu **Lời thoại** điều khiển lời nói riêng. Agent đang làm việc thì không đi dạo, theo con trỏ hay rủ chơi; lời mời trước đó cũng hết hiệu lực. Chờ duyệt, lỗi và mất kết nối giữ ảnh chính cùng huy hiệu. Nếu Rose đến gần để báo hoàn tất, tư thế báo xong được giữ đến lúc tới nơi, trừ khi một trạng thái ưu tiên cao hơn chen vào. Đi dạo không đổi vị trí nhà mà người dùng đã đặt, kể cả sau khi khởi động lại.
