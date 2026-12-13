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

## Nhập ảnh đi bộ, đứng dậy, gõ phím và múa lân

Dùng các bản gốc WebP lossless trong [source/chatgpt](source/chatgpt/PROVENANCE.md),
không cần thư mục `art-request/`. Môi trường đã kiểm tra: Pillow 13.0.0
(libwebp 1.6.0), NumPy 2.5.5, SciPy 1.18.1 và OpenCV 5.1.0. Dùng cùng phiên
bản khi so từng byte WebP. Chạy từ thư mục gốc:

```sh
python3 tools/rose-rig/import_sheets.py
python3 tools/rose-rig/check.py
python3 -m unittest discover -s tools/rose-rig -p 'test_*.py'
```

`import_sheets.py` ghi đè bốn WebP trong `characters/rose-chibi/assets/clips/`.
Bảng khung, GIF nền sáng/tối, năm phương án đi bộ và ảnh mép 3× ghi vào
`captures/` như trên (đối số thư mục chỉ đổi đích ảnh xem trước).

- Tách theo trọng tâm các vùng alpha liên thông; giữ cả chi tiết rời. Riêng
  `walk-1` có cầu alpha rất mờ giữa ô 4 và 8 nên ngắt tại hàng 311 trước khi tách.
  Giảm nhiễu, lấy màu mép từ bên trong, ghi chênh lệch RGB da/váy/tóc mỗi khung
  và bù màu chung tối đa 6/255 mỗi kênh. Đi bộ dùng một tỉ lệ cố định.
- Đi bộ: `DEFAULT_WALK` chọn bản `walk`, căn theo tâm đầu. Lưới 4 × 4 ô 256 px,
  16 khung × 60 ms. Chủ dự án đã duyệt G-R2 ngày 13/12/2026; manifest bật
  chuỗi này bằng `motion.walk: "walk"`.
- Đứng dậy: `stand.webp` dùng ảnh nghỉ, khung 2–14 của tấm đứng dậy, giữ
  tư thế 14 thêm một nhịp với vị trí và tỉ lệ mới rồi nối đúng khung đầu đi bộ.
  Khung nguồn 15 và 16 đổi chân trụ quá đột ngột nên không dùng.
  Phát một lượt 16 × 65 ms, đọc ngược để ngồi xuống.
  Đáy chân ở hàng 253, tỉ lệ thay đổi dưới 2% mỗi bước. Xem các ảnh
  `task-20-stand-*` và `task-20-faces-3x.png` (nửa trên).
- Gõ phím: `typing.webp` lặp 16 × 100 ms khi viết mã hoặc làm việc. Canh theo
  hình tim trên laptop để tránh rung. Giữ nét tóc mảnh và dấu vàng ở khung 7, 11;
  chỉ bỏ các đốm mờ tách rời. Xem `task-20-typing-*` và nửa dưới bảng khuôn mặt.
- Múa lân: nối bốn tấm theo thứ tự hàng, căn theo dép; lưới 8 × 8 ô 256 px,
  64 khung × 83 ms. Từ khung 2–10, thu nhỏ dần quanh chân theo đường cong
  `smoothstep` để chừa khoảng cho sừng và cú nhảy khung 31. Giữ nguyên tỉ lệ
  đến khung 54, rồi tăng dần về cỡ nghỉ ở khung 62. Khung 1, 63 và
  64 có nền trắng dính vào tóc nên thay bằng đúng ảnh nghỉ dựng từ rig.
  Khung 21, 26, 27 và 28 dùng lại tư thế có mắt rõ. Với miệng bị chồng nét,
  lấy nụ cười ở khung 17, 41 hoặc 42 theo hướng nghiêng đầu, chỉ dịch chuyển
  và làm mềm mép. Xem `task-18b-faces-3x.png` (A: trước, B: sau).
- `fidget.py` vẫn dựng cử động chân khi ngồi từ rig, độc lập với bốn chuỗi trên.
  Chạy `python3 tools/rose-rig/fidget.py` khi cần tạo lại chuỗi này.

`check.py` kiểm lỗ, độ đục, quầng sáng, hàng chân trụ 253 (243 khi nhảy),
khoảng trống mép, khớp ảnh nghỉ và bước đầu, thời lượng, đốm nhiễu, điểm lặp
của chuỗi gõ phím và tái tạo bốn WebP giống từng byte.
Rig + đi bộ + đứng dậy + gõ phím + cử động chân chiếm 21 MiB giải nén (giới hạn 24 MiB).
Sheet lân chiếm riêng 16 MiB khi phát.
