# Báo cáo G3 — Gói nhân vật (P3)

Ngày: 05/12/2026. Nhánh: `u2ac/p3`. Tiêu chí G3 (TASKS.md): gói hợp lệ; thử chuyển gói, đầu vào hỏng, neo/tỉ lệ và giảm chuyển động trên WebView đích.

**Duyệt:** chủ dự án duyệt G3 ngày 05/12/2026. Các mục chưa kiểm (`untested`) và lỗi bóng ma trên Linux chuyển sang P4.

Nhãn bằng chứng: **verified** = controller tự chạy và đọc kết quả (số đo, tệp, cấu hình, ảnh chụp màn hình); **observed** = chủ dự án hoặc controller nhìn thấy trên màn hình, không đo; **untested** = chưa kiểm.

Máy Linux: Ubuntu 22.04 x86_64, GNOME trên Xorg, GPU NVIDIA RTX A5000, WebKitGTK 2.50.4; chạy bản build release tự build, với thư mục cấu hình và dữ liệu XDG tạm. Máy Mac: M1, macOS 15.7.7; chạy artefact CI với HOME tạm. Cấu hình thật chỉ được đụng ở mục 5, khi chủ dự án có mặt.

## 1. Kết quả theo tiêu chí

| Tiêu chí | Kết quả | Nhãn |
|---|---|---|
| Test Rust toàn workspace, clippy `--all-targets -D warnings`, fmt | 254 test đạt, 0 lỗi | verified (Linux) |
| Test TS (Vitest), typecheck gói engine và app desktop | 31 test đạt | verified (Linux) |
| CI Linux + macOS (fmt, clippy, test, build Tauri; artefact chỉ xuất cho macOS) | cả hai job xanh trên bản dùng để kiểm Mac và trên bản có thay đổi mã cuối cùng (lần đầu job macOS bị GitHub huỷ giữa chừng, chạy lại thì xanh). Các commit sau đó chỉ sửa tài liệu; xem mục 7 | verified (GitHub Actions) |
| Kiểm gói có test: đường dẫn thoát thư mục, symlink, định dạng/đuôi tệp, kích thước, ảnh không giải mã được, ảnh động, kho gói là symlink | có test trong `crates/character-pack/tests/` | verified (Linux, CI macOS) |
| Giới hạn bộ nhớ khi giải mã ảnh | giới hạn cạnh ảnh (≤ 2048 px) và kích thước tệp (≤ 4 MiB) có test. Ngưỡng 64 MiB cho bộ đệm đầu ra đọc từ mã, chưa có test trực tiếp. Bộ nhớ làm việc bên trong bộ giải mã WebP **không** bị các giới hạn này khống chế; đây là đánh đổi đã được chấp nhận | verified (test cạnh và tệp; mã cho ngưỡng 64 MiB) |
| Nhập nguyên tử, khôi phục sau gián đoạn, pose dự phòng, cache có giới hạn, không chớp khi đổi pose | test trong `crates/character-pack/tests/install.rs`, `apps/desktop/src-tauri/src/packs.rs` và `apps/desktop/test/` | verified (Linux, CI macOS) |
| Nhập gói qua hộp thoại chọn thư mục trên khay: cài và được chọn | Linux: gói thử nghiệm đổi id và Rose (đọc kho gói và lựa chọn đã lưu). Mac: Rose, và nhập đè gói thử nghiệm cùng id (đọc kho gói, giờ sửa file và lựa chọn) | verified (Linux, Mac) |
| Nhân vật đổi ngay sau khi nhập | Linux: controller thấy nhân vật đổi ngay ở một lần nhập thủ công gói thử nghiệm; lượt chạy tự động không quay overlay ngay sau từng lần nhập. Mac: chủ dự án thấy nhân vật đổi ngay ở các lần nhập | observed (Linux, một lần; Mac) |
| Gói hỏng bị từ chối, gói đang chạy giữ nguyên | 6 gói: manifest sai cú pháp, thiếu ảnh, ảnh không giải mã được, ảnh quá lớn, ảnh động, trùng id gói đi kèm. Linux: danh sách gói và lựa chọn đã lưu không đổi; đọc được lý do tiếng Việt trên ảnh chụp menu cho cả 6 (gói thiếu ảnh báo "không chép được ảnh an toàn hoặc ảnh vượt quá 4 MiB"). Mac: chủ dự án đọc lý do khớp mong đợi, nhân vật giữ nguyên | verified (Linux), observed (Mac) |
| Đổi gói không chớp trống | Linux: 20 lần yêu cầu đổi qua khay trong ~175 s khi đang phát kịch bản mẫu, 18 lần chọn đúng gói đích (mục 4). Video có 3 462 khung: không khung nào chỉ có nền; tỉ lệ điểm mẫu khác màu nền thấp nhất 62,8%. Phép đo này không phân biệt ảnh của gói mới với bóng của gói cũ (mục 3). **Nhịp chụp không đạt yêu cầu ≤ 100 ms:** sau 2 giây đầu có 6 khoảng hở trên 100 ms (dài nhất 300 ms), lúc khởi động có một khoảng 650 ms. Mac: ~15–20 lần đổi khi đang phát kịch bản mẫu, không thấy trống | verified, nhịp chụp không đạt (Linux); observed (Mac) |
| Giảm chuyển động | Linux: video bật giảm chuyển động có 74 khung. So toàn khung thấy 2 ảnh khác nhau; thay đổi nằm ở nền desktop phía sau, vùng nhân vật không đổi điểm ảnh nào. Khi tắt, 71/75 khung khác nhau. Phép kiểm lớp hoạt ảnh qua log (Task 6) chưa làm. Mac: chủ dự án thấy nhân vật đứng yên khi bật, chuyển động lại khi tắt | verified vùng nhân vật, untested kiểm qua log (Linux); observed (Mac) |
| Nhập lại gói đang dùng thì hiện ảnh mới | Linux: overlay đổi sang ảnh mới (60% byte của khung khác). Mac: byte của bản chép đang hiển thị khớp ảnh mới; chủ dự án thấy ảnh mới trong cửa sổ xem trước | verified (Linux), verified + observed (Mac) |
| Pose và neo Rose | Mục tiêu ban đầu là 21 pose. Bảng đối chiếu được duyệt (ảnh lưu ngoài repo) và manifest thực dùng **18 pose riêng cho 18 trạng thái** (có test). Đo lại 18 ảnh đang dùng (05/12, ngưỡng alpha > 8, khung 512 px): đáy vùng ảnh lệch tối đa 1 px so với `idle` (0,2%, dưới ngưỡng 4%); đỉnh đều ở 24 px, chiều cao 479–480 px. Khi làm bảng đã đo cả 21 ảnh gồm pose đề xuất; số đo chi tiết lần đó không được lưu thành tệp. Chủ dự án chấp nhận khác biệt ngồi/đứng khi duyệt bảng; đây là quyết định duyệt, không phải phép đo tỉ lệ trên hai WebView | verified (đo lại 18 ảnh), duyệt bởi chủ dự án |
| Bóng ma ảnh cũ trên nền trong suốt | **Linux: có lỗi**, xem mục 3. Mac: không thấy | observed |

## 2. Sự cố tìm thấy khi kiểm và đã sửa

- **Linux, khay GNOME:** sau một lần nhập thất bại hoặc bấm Huỷ ở hộp thoại, mục "Nhập gói…" bị xám và không bấm được, cho tới khi đổi gói thành công. App không còn tắt riêng mục này nữa; cờ "đang bận" vẫn chặn hai thao tác chồng nhau. Đã kiểm lại trên GNOME sau khi sửa (verified) và qua review độc lập.
- **Tiêu đề hộp thoại** là tiếng Anh mặc định của GTK. Giờ là "Chọn thư mục gói nhân vật". Nút Huỷ/Mở theo ngôn ngữ của hệ điều hành.
- **Mac, chọn thư mục:** ở lượt đầu, không gói nào được nhập; nguyên nhân chưa xác định (có thể do chọn nhầm cấp thư mục trong hộp thoại). Ở lượt sau, một lần định nhập gói thử nghiệm thực ra đã **nhập lại Rose thành công** (giờ sửa file trong kho gói cho thấy vậy). Làm lại cẩn thận thì đạt. Hộp thoại macOS dễ chọn nhầm thư mục (observed).

## 3. Giới hạn: bóng ma trên Linux (WebKitGTK)

Trên máy Linux này, overlay trong suốt để lại ảnh đã ẩn ở những chỗ ảnh mới trong suốt (observed, ảnh chụp màn hình). Thấy rõ khi đổi gói: thẻ của gói thử nghiệm hiện sau lưng Rose. Ở lượt đầu, đổi pose giữa các ảnh Rose có dáng gần giống nhau thì không thấy bóng. Thử với gói gồm các hình vuông ở vị trí khác nhau thì các hình cộng dồn. Có lần bóng tự hết sau khoảng một phút, chưa rõ điều kiện.

- **DOM đúng (verified):** nhãn thăm dò tạm (không commit) cho thấy chỉ một lớp ảnh hiện. Lớp đã ẩn bị bỏ cả `src` mà bóng vẫn còn (observed).
- **Tái hiện không dùng Tauri:** [`tools/repro/webkitgtk-transparent-ghost.py`](../../tools/repro/webkitgtk-transparent-ghost.py) là cửa sổ GTK3 nền trong suốt chứa WebKitWebView, có ba chế độ: hai lớp ảnh, một ảnh đổi `src`, `canvas` với `clearRect`. Cả ba đều để lại bóng (observed).
- **Các thí nghiệm riêng, không có trong script:** `opacity`, `will-change`, nền body gần trong suốt, cửa sổ tự xoá nền, ẩn/hiện webview, đổi kích thước. Tất cả vẫn có bóng (observed).
- **Cờ môi trường không giúp:** `WEBKIT_DISABLE_COMPOSITING_MODE`, `WEBKIT_FORCE_COMPOSITING_MODE`, `WEBKIT_DISABLE_DMABUF_RENDERER`, `WEBKIT_SKIA_ENABLE_CPU_RENDERING`, `LIBGL_ALWAYS_SOFTWARE`. Đã kiểm cờ có trong cả tiến trình app và WebKitWebProcess (verified); bóng vẫn còn (observed).
- **Đối chứng:** một cửa sổ GTK thuần vẽ bằng cairo trên cùng phiên thì sạch. Điều này khoanh vùng lỗi về phía WebKitGTK, nhưng **không loại trừ** tương tác giữa WebKitGTK, driver NVIDIA và compositor.

Quyết định của chủ dự án (05/12): ghi thành giới hạn trên Linux, làm tiếp G3. Cách giảm thiểu hoặc sửa chuyển sang P4 (P4.3 trong `TASKS.md`; repo đang tắt Issues). **Báo lỗi upstream chưa gửi;** chủ dự án quyết định để sang P4. Chưa kiểm (untested): Wayland, GPU Intel/AMD, các bản WebKitGTK khác.

## 4. Giới hạn theo thiết kế và của phép đo

- **Đổi gói nhanh:** app giữ bản chép của gói vừa rời thêm 60 giây, tối đa 8 bản. Đổi nhiều hơn mức đó thì bị từ chối với thông báo "Đổi gói quá nhanh; hãy thử lại sau ít phút". Ở lượt 20 lần yêu cầu đổi cách nhau 8 giây trên Linux, 18 lần chọn đúng gói đích (verified). Giả thuyết: 2 lần còn lại bị chặn bởi giới hạn này, vì mô phỏng giới hạn cho đúng 2 lần từ chối ở lần thứ 8 và 16. Thông báo của từng lần không được chụp lại, nên đây chưa phải bằng chứng.
- **Nhịp chụp trên Linux:** khoảng hở có thể do ffmpeg chạy trên máy đang tải nặng, nhưng chưa có bằng chứng loại trừ phần do app.
- Chưa có nhập `.zip`, kéo thả hay xoá gói trong app (ngoài phạm vi P3).

## 5. Cấu hình thật

| Máy | Trước | Sau |
|---|---|---|
| Mac | Gói Rose cũ (cài từ P1, manifest cũ) | Cài lại bằng `tools/install-rose-chibi.sh` (công cụ cài gói của artefact CI) với manifest đã duyệt: gói Rose mới, pose "chờ duyệt" theo bảng đã duyệt, đọc lại thấy hợp lệ (18 trạng thái có pose riêng). Tệp cấu hình quyền 0600. Bản cũ được sao lưu trên máy Mac. App thật nạp Rose; chủ dự án xác nhận Rose hiện và được tick trong menu |
| Linux | Không có kho gói; cấu hình đã chọn Rose | Cài bằng cùng script: gói Rose mới, đọc lại thấy hợp lệ. Kho gói 0700, tệp cấu hình 0600, bản cấu hình cũ được sao lưu |

Trên cả hai máy, thư mục dữ liệu gốc vẫn là 0755 vì được tạo trước khi có bản sửa umask. Script cố ý không đổi quyền thư mục đã có (verified).

## 6. Chưa kiểm

- Kiểm lớp hoạt ảnh `anim-none` qua log khi bật giảm chuyển động.
- Wayland, màn hình HiDPI khác, đa màn hình khi đổi gói.
- Đổi gói khi WebView bị treo lâu hơn 60 giây (theo thiết kế, ảnh cũ có thể bị xoá; overlay sẽ báo lỗi ảnh).
- macOS: nhịp khung khi đổi gói (không quay được màn hình qua SSH, chỉ chủ dự án quan sát).

## 7. CI

Bản có thay đổi mã cuối cùng (sửa chú thích khay và thêm script tái hiện) xanh trên cả Linux và macOS. Các commit sau chỉ sửa báo cáo và `TASKS.md`; CI của chúng chạy trên GitHub Actions khi push và không ảnh hưởng tới kết quả kiểm ở trên.
