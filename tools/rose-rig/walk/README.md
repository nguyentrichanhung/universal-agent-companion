# Chuỗi đi lạch bạch khi ngồi của Rose

Nguồn tham chiếu là các lớp đã duyệt trong `characters/rose-chibi/assets/rig/`: thân, đầu và mắt mở. Không dùng ảnh sinh mới; ảnh và chuỗi giữ [giấy phép Rose](../../../characters/rose-chibi/LICENSE).

Tại gốc kho mã, dùng cùng môi trường Python như [rig nghỉ](../README.md):

```sh
python3 tools/rose-rig/walk.py
python3 tools/rose-rig/check.py
```

`walk.py` vạch hai phần cẳng chân và dép trực tiếp trên thân 512 × 512 (`FEET`). Nó dùng màu từ vải liền kề để nối nếp váy ở sau chân, giữ mép vải trong suốt phía dưới gấu. Chân di chuyển quanh điểm nối cẳng chân để không kéo theo đầu gối. Hai chân thay phiên nhấc 9 px và nhích phải 3 px; thân lắc ±3,5° và nhún tối đa 2,5 px, đầu nghiêng ngược ±2°. Mắt mở đi cùng đầu.

Script xuất WebP lossless RGBA 1024 × 1024, theo thứ tự hàng, mỗi khung 256 × 256 và giữ nguyên khung nhìn của rig. Manifest đặt 60 ms/khung, 960 ms/vòng. Bản mặc định hướng phải; overlay lật ngang khi đi trái. `check.py` kiểm hàng alpha thấp nhất của chân trụ và kích thước giải nén. `walk.py` cũng ghi bảng khung, crop chân 3× và GIF hai hướng vào `captures/` của Task 12 (hoặc thư mục truyền vào).

Trước khi chủ dự án duyệt G-R2, `motion.walk` vẫn là `null` và Rose đi bằng `rig-bob`. Để thử hoặc bật sau khi duyệt, đặt `motion.walk` thành `"walk"` trong manifest.
