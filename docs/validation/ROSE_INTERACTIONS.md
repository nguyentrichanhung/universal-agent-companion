# Kiểm thật: tương tác Rose (06/12/2026, Linux)

Máy Linux của chủ dự án, màn hình `:0` (GNOME Xorg). App build release từ nhánh `u2ac/rose-interactions`. Rose được cài bằng `tools/install-rose-chibi.sh` với `u2ac-pack` mới. Trong lúc kiểm, bản v0.2.0 đang cài được tạm dừng, kiểm xong thì chạy lại. Ảnh chụp chỉ để trong `/tmp/u2ac-live/` và không commit, vì ảnh Rose không được đưa lên Git.

| Kiểm | Kết quả |
|---|---|
| Cài Rose bằng script | `observed`: chép 89 ảnh, mất khoảng 2,05 s (gồm cả kiểm decode). Ngưỡng ở mục 5.5 của thiết kế là 2 s. |
| Bấm đầu / bụng / đuôi | `observed`: mỗi vùng hiện một ảnh khác nhau, khoảng 2,6 s sau thì về ảnh trạng thái. Log ghi `CLICK n` như cũ. |
| Bấm nhanh 3 lần | `observed`: hiện ảnh trong nhóm `burst`. |
| Chuột phải | `observed`: menu hệ thống mở trên X11 (`POSE_MENU result=ok`) với 3 mục Cho ăn / Chọc / Khen. Chọn "Cho ăn" thì Rose ăn bánh (`POSE_MENU pick=feed`). Cửa sổ đang active giữ nguyên trước và sau khi mở menu, không bị lấy focus. Không cần chuyển sang menu khay. |
| Kéo | `observed`: trong lúc kéo hiện ảnh `pick-up`, thả ra thì về ảnh cũ. |
| Rảnh > 60 s | `observed`: chụp mỗi 1,6 s. Có một ảnh hoạt động lúc rảnh hiện khoảng 8 s rồi về ảnh chính. |
| Lượt Claude thật (`claude -p`, có gọi Bash) | `observed`: các trạng thái processing → terminal → processing → completed → idle. Lúc xong, Rose hiện ảnh biến thể (cười). |
| App v0.2.0 cũ đọc manifest mới | `observed`: sau khi chạy lại v0.2.0 với gói Rose mới, log ghi `STATE idle`, không có lỗi. |
| Ban đêm, ngày lễ, lọc theo tháng | `untested` khi chạy thật. Chỉ có unit test (`director.test.ts`). |
| macOS | `untested`. |
| RAM / CPU | `untested` đợt này. Bộ nhớ đệm vẫn 2 ảnh. Đồng hồ 1 s chỉ vẽ lại khi ảnh đổi và dừng khi cửa sổ ẩn. |

Giới hạn đã biết: ảnh cũ của WebKitGTK vẫn còn lóe lại khi đổi ảnh (lỗi đã ghi từ trước, xem README).
