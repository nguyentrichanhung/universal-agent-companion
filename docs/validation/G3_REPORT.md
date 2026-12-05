# Báo cáo G3 — Gói nhân vật (P3)

Ngày: 05/12/2026. Nhánh: `u2ac/p3`. Tiêu chí G3 (TASKS.md): gói hợp lệ; thử chuyển gói, đầu vào hỏng, neo/tỉ lệ và giảm chuyển động trên WebView đích.

**Trạng thái:** đề xuất, chờ chủ dự án duyệt.

Nhãn bằng chứng: **verified** = controller tự chạy và đọc kết quả (máy đo hoặc tệp); **observed** = chủ dự án hoặc controller nhìn thấy trên màn hình, không đo; **untested** = chưa kiểm.

Máy Linux: Ubuntu 22.04 x86_64, GNOME trên Xorg, GPU NVIDIA RTX A5000, WebKitGTK 2.50.4. Máy Mac: M1, macOS 15.7.7. Cả hai máy chạy bản build release của nhánh (Linux tự build, Mac dùng artefact CI) với HOME tạm; cấu hình thật chỉ được đụng ở mục 5, khi chủ dự án có mặt.

## 1. Kết quả theo tiêu chí

| Tiêu chí | Kết quả | Nhãn |
|---|---|---|
| Test Rust toàn workspace, clippy `--all-targets -D warnings`, fmt | 254 test đạt, 0 lỗi | verified (Linux) |
| Test TS (Vitest), typecheck gói engine và app desktop | 31 test đạt | verified (Linux) |
| CI Linux + macOS (fmt, clippy, test, build Tauri, artefact) | cả hai job xanh trên bản dùng để kiểm Mac và trên bản sau đó (thêm chú thích và script tái hiện lỗi; job macOS lần đầu bị huỷ giữa chừng trên GitHub, chạy lại thì xanh) | verified (GitHub Actions) |
| Kiểm gói: đường dẫn thoát thư mục, symlink, định dạng, kích thước, ảnh không giải mã được, ảnh động, giới hạn bộ nhớ giải mã | có test cho từng trường hợp trong `crates/character-pack` | verified (Linux, CI macOS) |
| Nhập gói qua hộp thoại chọn thư mục trên khay | Linux: gói thử nghiệm đổi id và Rose đều cài, được chọn và hiển thị ngay. Mac: Rose và gói thử nghiệm (nhập đè cùng id) như vậy | verified (Linux, Mac) |
| Gói hỏng bị từ chối, gói đang chạy giữ nguyên | 6 gói: manifest sai cú pháp, thiếu ảnh, ảnh không giải mã được, ảnh quá lớn, ảnh động, trùng id gói đi kèm. Linux: lựa chọn và kho gói không đổi. Mac: lý do tiếng Việt khớp mong đợi, nhân vật giữ nguyên | verified (Linux), observed (Mac) |
| Đổi gói không chớp trống | Linux: 20 lần đổi qua khay trong ~175 s khi đang phát kịch bản mẫu, quay 20 khung/s trên nền xanh: cả 3500 khung đều có nhân vật (ít nhất 63% vùng), không khung trống. Mac: ~15–20 lần đổi khi đang phát kịch bản mẫu, không thấy trống | verified (Linux), observed (Mac) |
| Giảm chuyển động | Linux: 0 điểm ảnh của nhân vật đổi trong 80 khung khi bật; khi tắt, 71/75 khung khác nhau. Mac: đứng yên khi bật, chuyển động lại khi tắt | verified (Linux), observed (Mac) |
| Nhập lại gói đang dùng thì hiện ảnh mới | Linux: overlay đổi sang ảnh mới (60% byte khung khác). Mac: cửa sổ xem trước hiện ảnh mới; byte của bản chép đang dùng khớp ảnh mới | verified (Linux), verified + observed (Mac) |
| Neo/tỉ lệ Rose | 21 ảnh pose đo được: đáy alpha lệch 0% so với `idle`. Pose ngồi trông lớn hơn pose đứng; chủ dự án chấp nhận khi duyệt bảng pose | verified (đo), duyệt bởi chủ dự án |
| Bóng ma ảnh cũ trên nền trong suốt | **Linux: lỗi**, xem mục 3. Mac: không thấy | observed |

## 2. Sự cố tìm thấy khi kiểm và đã sửa

- **Linux, khay GNOME:** sau một lần nhập thất bại hoặc bấm Huỷ ở hộp thoại, mục "Nhập gói…" bị xám và không bấm được, cho tới khi đổi gói thành công. App không còn tắt riêng mục này nữa; cờ "đang bận" vẫn chặn hai thao tác chồng nhau. Đã kiểm lại trên GNOME sau khi sửa (verified) và qua review độc lập.
- **Tiêu đề hộp thoại** là tiếng Anh mặc định của GTK. Giờ là "Chọn thư mục gói nhân vật". Nút Huỷ/Mở theo ngôn ngữ của hệ điều hành.
- **Mac, chọn thư mục:** ở lượt đầu, chủ dự án chọn nhầm cấp thư mục trong hộp thoại, nên gói bị từ chối đúng quy tắc. Giờ sửa file trong kho gói cho thấy một lần định nhập gói thử nghiệm thực ra đã nhập lại Rose. Làm lại cẩn thận thì đạt. App không sai, nhưng hộp thoại macOS dễ chọn nhầm (observed).

## 3. Giới hạn: bóng ma trên Linux (WebKitGTK)

Trên máy Linux này, overlay trong suốt để lại ảnh đã ẩn ở những chỗ ảnh mới trong suốt. Thấy rõ khi đổi gói (thẻ của gói thử nghiệm hiện sau lưng Rose); đổi pose trong cùng gói cũng bị nếu hình dáng khác nhau. Có lần tự hết sau khoảng một phút, chưa rõ điều kiện.

- DOM đúng: chỉ một lớp ảnh hiện; lớp đã ẩn bị bỏ cả `src` vẫn để lại bóng (verified, qua nhãn thăm dò tạm, không commit).
- Tái hiện **không dùng Tauri** bằng [`tools/repro/webkitgtk-transparent-ghost.py`](../../tools/repro/webkitgtk-transparent-ghost.py): cửa sổ GTK3 nền trong suốt chứa WebKitWebView. Các cách dưới đây đều vẫn để lại bóng (verified): hai lớp ảnh, một ảnh đổi `src`, `canvas` với `clearRect`, `opacity`, `will-change`, nền body gần trong suốt, cửa sổ tự xoá nền, ẩn/hiện webview, đổi kích thước.
- Cờ môi trường không giúp (đã kiểm cờ có trong cả tiến trình app và WebKitWebProcess): `WEBKIT_DISABLE_COMPOSITING_MODE`, `WEBKIT_FORCE_COMPOSITING_MODE`, `WEBKIT_DISABLE_DMABUF_RENDERER`, `WEBKIT_SKIA_ENABLE_CPU_RENDERING`, `LIBGL_ALWAYS_SOFTWARE`.
- Một cửa sổ GTK thuần vẽ bằng cairo trên cùng phiên thì sạch, nên đây không phải lỗi của compositor.

Quyết định của chủ dự án (05/12): ghi thành giới hạn trên Linux, làm tiếp G3. Cách giảm thiểu hoặc sửa chuyển sang P4. Chưa kiểm (untested): Wayland, GPU Intel/AMD, các bản WebKitGTK khác. Repo đang tắt Issues, nên việc theo dõi ghi trong `TASKS.md`; báo lỗi upstream dùng script tái hiện ở trên.

## 4. Giới hạn theo thiết kế

- **Đổi gói nhanh:** app giữ bản chép của gói vừa rời thêm 60 giây, tối đa 8 bản. Đổi nhiều hơn mức đó thì bị từ chối với thông báo "Đổi gói quá nhanh; hãy thử lại sau ít phút". Ở lượt 20 lần đổi cách nhau 8 giây trên Linux, 18/20 lần được áp dụng. Số này khớp với mô phỏng giới hạn (bị từ chối ở lần thứ 8 và 16), nhưng thông báo của từng lần không được chụp lại (verified số lần, observed nguyên nhân).
- **Nhịp quay trên Linux:** 20 khung/s, có 8 khoảng hở 0,10–0,30 s. Nguyên nhân là ffmpeg chạy trên máy đang tải nặng, không phải app.
- Chưa có nhập `.zip`, kéo thả hay xoá gói trong app (ngoài phạm vi P3).

## 5. Cấu hình thật

| Máy | Trước | Sau |
|---|---|---|
| Mac | Rose cài từ P1: thư mục `rose-chibi`, manifest id `u2ac-rose-chibi` | Cài lại bằng `tools/install-rose-chibi.sh` (`u2ac-pack` của artefact CI) với manifest đã duyệt: id `rose-chibi`, pose "chờ duyệt" là `meme-worship`. `prefs.json` quyền 0600. Bản cũ được sao lưu trên máy Mac. App thật nạp Rose; chủ dự án xác nhận Rose hiện và được tick trong menu |
| Linux | Không có kho gói; `prefs.json` đã chọn `rose-chibi` | Cài bằng cùng script: id `rose-chibi`, 18 trạng thái có pose riêng, kho gói 0700, `prefs.json` 0600 |

Trên cả hai máy, thư mục dữ liệu gốc vẫn là 0755 vì được tạo trước khi có bản sửa umask. Script cố ý không đổi quyền thư mục đã có (verified).

## 6. Chưa kiểm

- Wayland, màn hình HiDPI khác, đa màn hình khi đổi gói.
- Đổi gói khi WebView bị treo lâu hơn 60 giây (theo thiết kế, ảnh cũ có thể bị xoá; overlay sẽ báo lỗi ảnh).
- macOS: nhịp khung khi đổi gói (không quay được màn hình qua SSH, chỉ chủ dự án quan sát).
