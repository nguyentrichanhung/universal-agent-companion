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

## Tái tạo múa lân

Dùng thêm Shapely 2. `mesh_rig.py` lấy mẫu viền và điểm trong ảnh, tam giác hóa
Delaunay, trộn ma trận xương ở các khớp, rồi nội suy UV để dựng hình ở 512 px.
`lion_v2.py` dùng rig mắt/tóc đã duyệt, tay `daily-stretch` và áo `work-boss`,
chân trụ `work-meeting` và dép nhấc từ `game-win`. Hông dẫn nhịp; lò xo kéo trễ
đuôi tóc, bèo váy, tai, râu và khăn. Đầu lân và thanh nắm được vẽ riêng, không
dựa trên đầu lân cũ. Khung đầu và cuối trùng hình nghỉ.

```sh
python3 tools/rose-rig/lion_v2.py
python3 tools/rose-rig/check.py
python3 -m unittest discover -s tools/rose-rig
```

Dùng `--previous /đường/dẫn/sheet-cũ.webp` để ghi thêm bản đối chiếu. Có thể lấy
sheet cuối của Task 15c từ lịch sử Git. `--output` đổi thư mục ảnh xem trước;
`--sheet` đổi đường dẫn WebP.

Rig đánh giá ở 24 nhịp/giây, xuất 60 khung / 5 giây (~12 fps, `durations_ms` trong
manifest), ô 256 px trong lưới 8 × 8. `check.py` kiểm hàng chân trụ 253, bước nhảy,
viền sáng, lỗ và vết nối ở khớp; khoảng trống giữa các lọn/tay nắm được tách khỏi
lỗ do lỗi. Ngân sách thường trú 24 MiB cho rig + walk + fidget (thực tế 13 MiB).
Sheet lân giải nén riêng, tối đa 16 MiB; desktop chỉ giữ sheet khi phát clip.
