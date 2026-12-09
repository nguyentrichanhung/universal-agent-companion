## Quán tính khi thả

Kiểm trên Linux X11 với bản dựng từ mã nguồn, không dùng bản 0.3.0 đã cài để thử thao tác. Chờ người phụ trách kiểm tra trong phiên riêng.

| Thao tác | Kết quả mong đợi | Trạng thái |
| --- | --- | --- |
| Kéo rồi thả chậm | Rose nảy tại chỗ, không trượt. | chưa kiểm (chờ kiểm trên máy thật) |
| Ném sang phải, sang trái và xuống dưới | Rose trượt tối đa 70 px logic mỗi trục, dừng ở mép vùng làm việc. | chưa kiểm (chờ kiểm trên máy thật) |
| Ném về mép trái từ trong khoảng 24 px logic | Rose trượt, nảy rồi nấp ở mép trái; vẫn thấy Rose ló ra ở mép. | chưa kiểm (chờ kiểm trên máy thật) |
| Bắt đầu kéo lại khi Rose đang trượt | Rose ngừng trượt và đi theo lần kéo mới. | chưa kiểm (chờ kiểm trên máy thật) |
| Bật giảm chuyển động rồi ném | Rose không trượt. | chưa kiểm (chờ kiểm trên máy thật) |
| Lấy mẫu CPU bằng `ps` khi app rảnh | CPU không tăng so với 0.3.0 trong cùng điều kiện. | chưa kiểm (chờ kiểm trên máy thật) |
