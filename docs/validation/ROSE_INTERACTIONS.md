# Kiểm thật: tương tác Rose (06/12/2026, Linux)

Máy Linux của chủ dự án, màn hình `:0` (GNOME Xorg). App build release từ nhánh `u2ac/rose-interactions`. Rose được cài bằng `tools/install-rose-chibi.sh` với `u2ac-pack` mới. Trong lúc kiểm, bản v0.2.0 đang cài được tạm dừng, kiểm xong thì chạy lại. Vị trí cửa sổ cũng được trả về (1573,57). **Tác dụng phụ:** gói Rose trong `~/.local/share/io.u2ac.companion/characters/rose-chibi` giờ là bản 89 ảnh. Bản v0.2.0 vẫn đọc được gói này. Muốn trả về bản 18 ảnh thì checkout `main` rồi chạy `tools/install-rose-chibi.sh`. Ảnh chụp chỉ để trong `/tmp/u2ac-live/` và không commit, vì ảnh Rose không được đưa lên Git.

| Kiểm | Kết quả |
|---|---|
| Cài Rose bằng script | `observed`: chép 89 ảnh. Lần chạy đầu mất 2,05 s. Sau khi thêm bước thử `u2ac-pack`, 3 lần đo được 2,8–3,2 s. Nếu `u2ac-pack` là bản cũ v0.2.0 (`/usr/bin`), script dừng sau khoảng 0,6 s, không đụng tới gói đang cài và không sửa preferences. |
| Nạp gói (`u2ac-pack view`, cùng `validate_dir` mà app dùng) | `observed` **không đạt**: 3 lần đo được 2,45–2,54 s, vượt ngưỡng 2 s ở mục 5.5 của thiết kế. Luật decode chưa được đổi, chờ chủ dự án quyết. |
| Bấm đầu / bụng / đuôi | `observed`: mỗi vùng hiện một ảnh khác nhau, khoảng 2,6 s sau thì về ảnh trạng thái. Log ghi `CLICK n` như cũ. |
| Bấm nhanh 3 lần | `observed`: hiện ảnh trong nhóm `burst`. |
| Chuột phải | `observed`: menu hệ thống mở trên X11 (`POSE_MENU result=ok`) với 3 mục Cho ăn / Chọc / Khen. Chọn "Cho ăn" thì Rose ăn bánh (`POSE_MENU pick=feed`). Cửa sổ đang active giữ nguyên trước và sau khi mở menu, không bị lấy focus. Không cần chuyển sang menu khay. |
| Kéo | `observed` (bản build sau review): trong lúc kéo hiện ảnh `pick-up`, thả ra khoảng 1,5 s sau đã về ảnh thường. Ở bản trước, khi kéo bằng cửa sổ native thì `pointerup` không tới WebView, nên ảnh kẹt tới 10 s. Đã sửa: kết thúc kéo khi cửa sổ ngừng di chuyển 600 ms (`tauri://move`), hoặc khi chuột di chuyển mà không giữ nút. |
| Rảnh > 60 s | `observed`: chụp mỗi 1,6 s. Có một ảnh hoạt động lúc rảnh hiện khoảng 8 s rồi về ảnh chính. |
| Lượt Claude thật (`claude -p`, có gọi Bash) | `observed`: các trạng thái processing → terminal → processing → completed → idle. Lúc xong, Rose hiện ảnh biến thể (cười). |
| App v0.2.0 cũ đọc manifest mới | `observed`: sau khi chạy lại v0.2.0 với gói Rose mới, log ghi `STATE idle`, không có lỗi. |
| Ban đêm | `observed` (07/12 00:2x, bản `.deb` cài từ `main`): ảnh nền là tư thế đêm. Khi bấm, bấm 3 lần, chọn menu "Chọc" hoặc kéo, Rose hiện ảnh phản ứng rồi trở lại tư thế đêm. |
| Ngày lễ, lọc theo tháng | `untested` khi chạy thật. Chỉ có unit test (`director.test.ts`). |
| Linux, bản `.deb` từ `main` | `observed` (07/12): đã cài bằng `dpkg -i`. Bấm đầu, bấm 3 lần, menu "Chọc" và kéo đều hoạt động. |
| macOS 15.7.7 (M1), app build từ `main` | Đã cài vào `/Applications`; bản cũ sao lưu tại `~/u2ac-rose/U2AC.app.pre-rose`. Gói Rose 89 ảnh cài trong 1,11 s. `u2ac-pack view` mất 0,34–0,37 s, **đạt ngưỡng 2 s**. `observed` qua ảnh chụp (chạy trong Terminal sau khi chủ dự án cấp quyền ghi màn hình, lúc 00:4x): ảnh nền là tư thế đêm. Bấm đầu, bấm bụng và bấm nhanh 3 lần cho ra ba ảnh khác nhau, rồi Rose về tư thế đêm. Trong lúc kéo hiện `pick-up`, khoảng 2,5 s sau khi thả thì về tư thế đêm. Kéo được cả khi Finder đang là ứng dụng phía trước, nhưng sau khi kéo U2AC thành ứng dụng phía trước. Menu chuột phải `observed` (sau khi cấp quyền Accessibility cho Terminal): menu Cho ăn / Chọc / Khen mở ra, ứng dụng phía trước vẫn là Finder lúc menu mở và sau khi chọn (không lấy focus). Chọn "Cho ăn" thì Rose ăn bánh (`POSE_MENU pick=feed`). Lượt Claude thật (`claude -p` gọi Bash) `observed`: processing → terminal → processing → completed → idle, ảnh đổi theo. Lúc rảnh ban đêm: trong 67 s Rose giữ tư thế đêm, đúng thứ tự ưu tiên (đêm đứng trước hoạt động lúc rảnh). Hoạt động lúc rảnh ban ngày trên Mac `untested`. |
| RAM / CPU | `untested` đợt này. Bộ nhớ đệm vẫn 2 ảnh. Đồng hồ 1 s chỉ vẽ lại khi ảnh đổi và dừng khi cửa sổ ẩn. |

Giới hạn đã biết: ảnh cũ của WebKitGTK vẫn còn lóe lại khi đổi ảnh (lỗi đã ghi từ trước, xem README).
