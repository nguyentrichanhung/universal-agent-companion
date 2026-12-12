# Chuỗi chuyển động của Rose

Nguồn tham chiếu là các lớp đã duyệt trong `characters/rose-chibi/assets/rig/` và các tư thế `daily-stretch`, `work-boss`, `work-meeting`, `game-win` trong `assets/generated/`. Không dùng ảnh sinh mới; ảnh và chuỗi giữ [giấy phép Rose](../../../characters/rose-chibi/LICENSE).

Tại gốc kho mã, dùng cùng môi trường Python như [rig nghỉ](../README.md):

```sh
python3 tools/rose-rig/walk_standing.py
python3 tools/rose-rig/fidget.py
python3 tools/rose-rig/lion_dance.py
python3 tools/rose-rig/check.py
```

- `walk_standing.py` giữ đầu, tóc, mắt và miệng của rig. `walk_arms.py` nối lại má và cằm khuất sau hai tay, cắt nắm tay và cẳng tay từ `daily-stretch`, ghép với tay áo bèo từ `work-boss`. Tay đung đưa quanh vai, đối nhịp với chân. Váy đứng lấy các tầng bèo của `daily-stretch` và nâng gấu. Cặp chân trụ từ `work-meeting`; tư thế gập gối và dép nghiêng từ `game-win`. Script căn hông, gối, cổ chân và đế dép trước khi nội suy, giữ nét viền, nơ và khóa dép từ ảnh nguồn. Bản gốc hướng phải; overlay lật ngang khi đi trái.
- `fidget.py` giữ chuỗi nhúc nhích khi ngồi: cắt cẳng chân và dép, nối nếp váy bên dưới rồi nhấc chân xen kẽ. Đây là clip fidget khi rảnh.

- `lion_dance.py` vẽ đầu lân và khăn đỏ, lấy màu từ đèn lồng `festival-spring` và bánh `festival-mid-autumn`. Dùng tư thế `daily-stretch` để giữ đầu lân; đầu và cuối trùng rig nghỉ. Sheet 1536 × 1536, 32 khung dùng một lần trong lưới 6 × 6, 3,88 giây. Script cũng ghi bảng khung, GIF sáng/tối và ảnh phóng 3× cho G-R3.

Walk và fidget xuất WebP lossless RGBA 1024 × 1024, 4 × 4 khung 256 × 256 theo thứ tự hàng. Manifest đặt 60 ms/khung, 960 ms/vòng. `check.py` so hàng alpha thấp nhất của chân trụ với rig nghỉ, kiểm lỗ và viền sáng ở váy, chân/dép, tay/má của fidget và má/cằm, hai vai/tay của walk, và đo tổng kích thước giải nén. Chạy các ca âm bằng `python3 -m unittest discover -s tools/rose-rig -p test_check.py`. Script ghi bảng khung, crop 3× và GIF vào `captures/` (hoặc thư mục truyền vào); chuỗi đứng có thêm hình so với hai tư thế nguồn ở cùng tỉ lệ.

Trước khi chủ dự án duyệt G-R2, `motion.walk` vẫn là `null` và Rose đi bằng `rig-bob`. Sau khi duyệt, đặt `motion.walk` thành `"walk"` trong manifest.
