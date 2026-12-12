# Chuỗi chuyển động của Rose

Nguồn tham chiếu là các lớp đã duyệt trong `characters/rose-chibi/assets/rig/` và tư thế `daily-stretch` trong `assets/generated/`. Không dùng ảnh sinh mới; ảnh và chuỗi giữ [giấy phép Rose](../../../characters/rose-chibi/LICENSE).

Tại gốc kho mã, dùng cùng môi trường Python như [rig nghỉ](../README.md):

```sh
python3 tools/rose-rig/walk_standing.py
python3 tools/rose-rig/fidget.py
python3 tools/rose-rig/check.py
```

- `walk_standing.py` giữ đầu, tóc, mắt và tay chống má của rig. Váy đứng ghép từ các tầng bèo của `daily-stretch`, thu hẹp và hơi xoay theo nhịp. Chân và dép từ cùng tư thế nguồn, thêm nét nâu mảnh ở viền chân. Hai chân không bắt chéo: chân trụ giữ thẳng trong khi chân kia co, nhích tới và hạ xuống. Lớp chân xa hẹp và tối hơn. Bản gốc hướng phải; overlay lật ngang khi đi trái.
- `fidget.py` giữ chuỗi nhúc nhích khi ngồi: cắt cẳng chân và dép, nối nếp váy bên dưới rồi nhấc chân xen kẽ. Clip này chưa có trigger.

Mỗi script xuất WebP lossless RGBA 1024 × 1024, 4 × 4 khung 256 × 256 theo thứ tự hàng. Manifest đặt 60 ms/khung, 960 ms/vòng. `check.py` so hàng alpha thấp nhất của chân trụ với rig nghỉ, kiểm lỗ trong suốt và viền sáng ở tay/má, váy, chân/dép của cả hai chuỗi, và đo tổng kích thước giải nén. Chạy các ca âm bằng `python3 -m unittest discover -s tools/rose-rig -p test_check.py`. Script ghi bảng khung, crop 3× và GIF vào `captures/` (hoặc thư mục truyền vào); chuỗi đứng có thêm hình so với rig nghỉ ở cùng tỉ lệ.

Trước khi chủ dự án duyệt G-R2, `motion.walk` vẫn là `null` và Rose đi bằng `rig-bob`. Sau khi duyệt, đặt `motion.walk` thành `"walk"` trong manifest.
