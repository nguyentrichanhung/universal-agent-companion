# Tái tạo rig nghỉ ngơi của Rose

Ảnh nguồn: `characters/rose-chibi/assets/generated/dsh-whale-state-idle-cute.webp`.
Các lớp mới thuộc cùng [giấy phép Rose](../../characters/rose-chibi/LICENSE).

Chạy ở gốc kho mã với Python 3.10+ và Pillow, NumPy, SciPy, OpenCV (đã dùng OpenCV 5.1):

```sh
python3 tools/rose-rig/build.py
python3 tools/rose-rig/check.py
```

`build.py` xuất năm WebP RGBA lossless 512 × 512 vào `characters/rose-chibi/assets/rig/`.
Chỉnh toạ độ trực tiếp trên ảnh nguồn, tính từ góc trên trái:

- `BODY` đi theo mép bàn tay, cổ, tay áo, váy và chân. `RUFFLE` nhặt lại
  phần bèo thấy giữa các lọn bên trái; `LOCK` trả lọn tóc trên thân về lớp đầu.
  Thân luôn ở trên cùng để hai bàn tay không quay theo đầu.
- `JAW` phân vùng cần nối tiếp da má dưới tay và tóc sau vai/váy. Màu lấy từ
  vùng da hoặc tóc lân cận, làm mượt và dùng OpenCV Telea ở sát mép cắt.
  Mép vai được xoá quầng sáng của váy trước khi quay. `LEFT_HEM` giới hạn
  phần vẽ bù ở gấu thành lọn tóc có vân lấy từ vùng tóc bên cạnh và nét mực cong.
  `ALPHA_REPAIRS` tô kín một số vết bán trong suốt nhỏ có sẵn trong kính và tóc.
- `EYES` giữ đồng tử, lòng trắng và hàng mi, không gồm lông mày. Mắt mở dùng
  điểm ảnh gốc. Hai bản còn lại dùng màu da theo sắc má và mi Bézier theo
  màu mực gốc; bản hé giữ phần dưới đồng tử. Lớp đầu có nền da sau miếng mắt
  để không lộ đường trong suốt khi nội suy lúc xoay.
- Điểm xoay đầu đo ở cằm/cổ, `(267, 305)` px; thân co dãn quanh
  `(256, 501.76)` px. Các giá trị chuẩn hoá nằm trong manifest.

`check.py` đọc chính các WebP và điểm xoay từ manifest. Nó so màu tư thế trung
tính, dựng hai góc ±6° với tỉ lệ thở `sy = 1.015`, hợp hai mặt nạ nhị phân sau khi biến đổi, co vào 6 px
rồi kiểm alpha ảnh ghép. Nó kiểm thêm vùng khớp và cả hai miếng mắt. Kết quả PNG được ghi
vào `captures/` của Task 4 (hoặc truyền thư mục đích làm đối số).
