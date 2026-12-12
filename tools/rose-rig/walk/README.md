# Chuỗi chuyển động của Rose

Nguồn tham chiếu là các lớp đã duyệt trong `characters/rose-chibi/assets/rig/` và các tư thế `daily-stretch`, `work-boss`, `work-meeting`, `game-win` trong `assets/generated/`. Không dùng ảnh sinh mới; ảnh và chuỗi giữ [giấy phép Rose](../../../characters/rose-chibi/LICENSE).

Tại gốc kho mã, dùng cùng môi trường Python như [rig nghỉ](../README.md):

```sh
python3 tools/rose-rig/walk_standing.py
python3 tools/rose-rig/fidget.py
python3 tools/rose-rig/check.py
```

- `walk_standing.py` và múa lân dùng chung `standing.py` (ghép đầu, tóc và mắt của rig với áo và váy `daily-stretch`, nối lại má, cằm và tóc dưới tay áo) và `limbs.py` (vẽ tay, chân, nắm tay, dép và ghép bèo vai từ `work-boss`). Giữ bề rộng khớp bằng nét tròn, không ép hai xương vào nhau khi gập. Cánh tay đánh ngược nhịp bước, bàn tay thả lỏng. Mỗi chân lăn từ gót tới mũi, nhấc qua chân trụ rồi vươn tới trước. Hông chuyển trọng lượng sang chân trụ, đế dép trụ giữ hàng 253. Bản gốc hướng phải; overlay lật ngang khi đi trái.
- `fidget.py` giữ chuỗi nhúc nhích khi ngồi: cắt cẳng chân và dép, nối nếp váy bên dưới rồi nhấc chân xen kẽ. Đây là clip fidget khi rảnh.

Bản múa lân dùng [cùng rig](../README.md#tái-tạo-múa-lân); không tạo lại walk/fidget khi tạo sheet lân.

Walk và fidget xuất WebP lossless RGBA 1024 × 1024, 4 × 4 khung 256 × 256 theo thứ tự hàng. Manifest đặt 60 ms/khung, 960 ms/vòng. `check.py` so hàng alpha thấp nhất của chân trụ với rig nghỉ, kiểm lỗ và viền sáng ở váy, chân/dép, tay/má của fidget và má/cằm, hai vai/tay của walk, và đo tổng kích thước giải nén. Chạy các ca âm bằng `python3 -m unittest discover -s tools/rose-rig -p "test_*.py"`. Script ghi bảng khung, crop 3× và GIF vào `captures/` (hoặc thư mục truyền vào); GIF đi bộ hiển thị cả hai hướng.

Trước khi chủ dự án duyệt G-R2, `motion.walk` vẫn là `null` và Rose đi bằng `rig-bob`. Sau khi duyệt, đặt `motion.walk` thành `"walk"` trong manifest.
