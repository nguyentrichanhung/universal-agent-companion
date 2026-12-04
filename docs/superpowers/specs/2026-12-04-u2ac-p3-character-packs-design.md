# U2AC P3 — Gói nhân vật: nhập, đổi, kiểm (thiết kế)

Ngày: 04/12/2026. Trạng thái: chủ dự án đã duyệt (04/12/2026).
Phạm vi: P3.1–P3.3 và gate G3 trong `TASKS.md`; Plan §5.4, §5.5, §9 (P3), §10.

## 1. Mục đích

Sau P2, nhân vật phản ứng với agent thật, nhưng muốn đổi nhân vật thì phải chạy script và khởi động lại app. P3 cho người dùng nhập một gói nhân vật từ thư mục và đổi qua lại giữa các gói ngay trong app, không khởi động lại, và gói hỏng hoặc độc hại không bao giờ thay được gói đang chạy.

Rose Chibi là gói riêng của chủ dự án (chủ dự án chọn hướng A): dùng trên máy của chủ dự án, không phát hành kèm app, không vào repo. Repo chỉ phát hành gói thử nghiệm CC0.

G3 đạt khi: gói hợp lệ nhập và đổi được trên Linux và macOS; bộ gói hỏng đều bị từ chối mà gói đang chạy không đổi; đổi gói không nháy ảnh trống; neo và tỉ lệ đúng giữa các pose; chế độ giảm chuyển động tắt mọi hiệu ứng; chủ dự án duyệt bảng pose của Rose.

## 2. Mục tiêu, không làm, phản mục tiêu

Mục tiêu:
- **P3.1 Quyền art:** ghi nhận trong ADR-005: Rose Chibi do chủ dự án sở hữu và chỉ dùng riêng; không phân phối; art không vào repo. Gói thử nghiệm giữ giấy phép CC0.
- **P3.2 Pose:** không vẽ thêm. Chọn lại ảnh hợp hơn trong khoảng 90 pose sẵn có của Rose cho 18 trạng thái (ví dụ "viết code" đang dùng ảnh họp). Cập nhật manifest mẫu `schemas/examples/rose-chibi.manifest.v1.json` (chỉ tên file, không có ảnh) và gửi chủ dự án bảng ảnh đối chiếu để duyệt.
- **P3.3 Nhập/đổi gói (chủ dự án chọn cách 1):**
  - Menu khay có mục "Nhân vật" liệt kê các gói đã cài (gói đang dùng có dấu chọn), gói thử nghiệm đi kèm, và "Nhập gói…".
  - "Nhập gói…" mở hộp thoại chọn thư mục của hệ điều hành; app chép, kiểm đầy đủ, cài nguyên tử, rồi chuyển sang gói mới.
  - Đổi gói có hiệu lực ngay: overlay giải mã trước các pose chính của gói mới rồi mới thay ảnh.
  - Cửa sổ "Xem trước nhân vật" hiện tên gói đang dùng và cập nhật khi đổi gói.
  - Kiểm giải mã ảnh thật lúc nhập.

Không làm:
- Phát hành Rose; vẽ hoặc xuất lại art (768/1024 px); hiệu ứng CSS mới; sprite/ảnh động nhiều khung.
- Nhập từ file `.zip`; kéo thả thư mục vào cửa sổ; xoá gói trong app (người dùng xoá thư mục); đổi pose từng trạng thái trong app.
- Cửa sổ cài đặt đầy đủ, chọn phiên, nhiều nhân vật (P4).

Phản mục tiêu (dù chạy được vẫn coi là hỏng):
- Gói hỏng, gói đang nhập dở, hoặc lần nhập bị ngắt làm mất hoặc thay gói đang chạy.
- App đọc file ngoài thư mục gói đã cài (symlink, đường dẫn trèo ra ngoài, file bị đổi sau khi kiểm từ thư mục nguồn).
- Ảnh lớn hoặc bom giải mã làm app treo hoặc tràn bộ nhớ.
- Đổi gói làm nhân vật biến mất hay nháy, hoặc mất trạng thái hiện tại.
- Ảnh Rose hay đường dẫn riêng lọt vào Git, log hoặc giao diện.

## 3. Ràng buộc

- Giữ nguyên: schema `character-pack.v1`, `pack-view.v1`, `ui-snapshot.v1`; reducer; luật chọn gói khi khởi động (biến môi trường thử nghiệm → `active_pack` → gói đi kèm).
- Giới hạn hiện có: 4 MiB/file, 64 MiB/gói, ảnh vuông tối đa 2048 px, chỉ PNG/WebP, 5 hiệu ứng có sẵn. P3 thêm: giải mã thật với giới hạn kích thước và bộ nhớ.
- Thư mục dữ liệu của app 0700 (đã sửa sau G2); gói cài vào `<data dir>/characters/<id>/`.
- WebView không có quyền đọc file hay mạng; ảnh đi qua asset protocol với phạm vi cho phép từng file.
- Văn bản cho người dùng bằng tiếng Việt, không hiện đường dẫn hay ID kỹ thuật.
- Kiểm tự động dùng thư mục tạm; dữ liệu thật của chủ dự án (Rose) chỉ dùng khi chủ dự án có mặt.

## 4. Phương án đã cân nhắc

1. **Chọn thư mục gói trong app, đổi gói không khởi động lại** — *đã chọn*. Dùng lại bộ kiểm và cách cài nguyên tử đã có ở script Rose. Hộp thoại thư mục là của hệ điều hành.
2. Nhập từ `.zip` — loại: phải tự chống bom nén và đường dẫn độc trong zip; chỉ có một người dùng nên chưa cần chia sẻ bằng một file.
3. Chỉ có lệnh `u2ac-pack install`, menu khay chỉ để đổi gói — loại: spec P1 đã hẹn nhập gói qua giao diện ở P3.

## 5. Kiến trúc

- `crates/character-pack`:
  - `validate_dir` thêm bước giải mã từng ảnh (PNG/WebP) với giới hạn cạnh 2048 px và giới hạn bộ nhớ giải mã; ảnh không giải mã được là lỗi của gói.
  - Hàm mới `install(source, characters_dir) -> Result<InstalledPack, Vec<PackError>>`: kiểm nguồn, chép chỉ các file manifest tham chiếu vào thư mục tạm `.import-*` trong `characters/`, kiểm lại bản chép (không tin nguồn), rồi đổi tên nguyên tử vào `characters/<id>/`. Gói cũ cùng `id` chỉ bị thay sau khi bản mới đã kiểm xong; thất bại ở bất kỳ bước nào thì xoá thư mục tạm, gói cũ giữ nguyên. Dùng khoá như script Rose để hai lần nhập không chồng nhau.
  - Hàm `list(characters_dir)`: các gói hợp lệ (tên hiển thị, phiên bản, `id`), bỏ thư mục tạm và thư mục hỏng.
  - `u2ac-pack install <thư mục>` dùng cùng hàm (cho script và kiểm thử).
- `apps/desktop` (Rust):
  - Gói đang dùng chuyển từ giá trị cố định lúc khởi động sang trạng thái đổi được; lệnh `get_pack_view` trả gói hiện tại; khi đổi gói app phát sự kiện `u2ac://pack` tới mọi cửa sổ.
  - Khi đổi gói: cấp quyền asset protocol cho file của gói mới rồi phát sự kiện. Không thu quyền của gói cũ: lệnh cấm của Tauri không gỡ được, đổi lại gói cũ sẽ hỏng; ảnh nằm trong thư mục riêng 0700 của app (sửa khi lập plan).
  - `active_pack` do app ghi khi người dùng chọn (trước đây chỉ script ghi); script Rose vẫn dùng được.
  - Hộp thoại chọn thư mục gọi từ Rust; WebView không có quyền mở hộp thoại hay đọc file.
  - Menu khay "Nhân vật" dựng lại sau mỗi lần nhập.
- `apps/desktop` (TS): overlay nghe `u2ac://pack`, giải mã trước các pose chính của gói mới, giữ ảnh cũ tới khi ảnh mới sẵn sàng rồi đổi, xoá cache ảnh của gói cũ. Cửa sổ xem trước dựng lại danh sách pose theo gói mới.
- `tools/install-rose-chibi.sh` gọi `u2ac-pack install` thay cho phần chép tay.

## 6. Hành vi

### 6.1 Nhập gói
1. Người dùng chọn "Nhập gói…", chọn một thư mục.
2. App kiểm và cài (§5). Trong lúc này menu "Nhập gói…" bị khoá.
3. Thành công: chuyển sang gói mới, lưu `active_pack`, dòng trạng thái khay báo "Đã nhập và chuyển sang <tên gói>".
4. Thất bại: gói đang chạy không đổi; dòng trạng thái khay báo lý do ngắn bằng tiếng Việt (tối đa ba lý do đầu, không có đường dẫn). Hộp thoại bị huỷ thì không làm gì.
5. Gói cùng `id` với gói đã cài: thay bằng bản mới (người dùng vừa chọn nhập). Gói cùng `id` với gói đi kèm: từ chối.
6. Thay gói cùng `id`: đổi tên gói cũ thành `.old-*`, đổi tên bản mới vào chỗ, rồi xoá `.old-*`. Nếu app bị tắt giữa chừng, lần khởi động sau: thiếu `<id>` mà còn `.old-*` thì trả `.old-*` về; đủ cả hai thì xoá `.old-*`; xoá mọi `.import-*` còn sót. Một trong hai phiên bản hoàn chỉnh đều chấp nhận được, miễn không bao giờ còn lại gói rỗng hoặc dở dang.

### 6.2 Đổi gói
- Chọn một gói trong menu: app kiểm lại gói đó (file có thể đã bị sửa từ ngoài), chuyển sang, lưu `active_pack`. Gói không còn hợp lệ: giữ gói hiện tại, báo lỗi, bỏ gói đó khỏi menu.
- Trạng thái nhân vật, vị trí, tỉ lệ, chế độ giảm chuyển động giữ nguyên khi đổi.
- Overlay không hiện khung trống: ảnh cũ ở lại tới khi ảnh mới đã giải mã. Ảnh mới hỏng thì xử lý như hiện nay (P1): ẩn ảnh, hiện huy hiệu lỗi và dòng báo.
- Điểm chốt của lần đổi là phía Rust: gói đã qua kiểm (gồm giải mã) thì menu, cửa sổ xem trước và `active_pack` chuyển sang gói mới ngay. Nếu WebView vẫn không giải mã được một ảnh, overlay xử lý như mọi ảnh hỏng ở P1; không có bước xác nhận ngược từ overlay về Rust.

### 6.3 Rose Chibi
- Chủ dự án duyệt bảng đối chiếu 18 trạng thái → ảnh đề xuất (tạo ở máy dev từ `character-pack/`, không commit ảnh).
- Sau khi duyệt: cập nhật manifest mẫu, cài lại bằng script trên Linux và Mac.

## 7. Kiểm thử và bằng chứng

- Rust: bộ gói hỏng sinh trong test (manifest sai, thiếu idle, symlink file và thư mục, đường dẫn `..`, file quá cỡ, tổng quá cỡ, ảnh không vuông, ảnh cạnh > 2048, header hợp lệ nhưng dữ liệu hỏng, bom giải mã, định dạng lạ đổi đuôi); mỗi loại bị từ chối và gói đang cài không đổi. Nhập bị ngắt giữa chừng (lỗi chép giả lập) để lại gói cũ, không còn thư mục tạm. Nhập lại cùng `id` thay đúng gói.
- TS (Vitest): overlay đổi gói giữ ảnh cũ tới khi ảnh mới giải mã xong; cache gói cũ bị xoá; giảm chuyển động áp dụng cho gói mới.
- Kiểm trên app thật (Linux Xorg và Mac): nhập gói thử nghiệm và Rose, đổi qua lại 20 lần trong khi phát kịch bản mẫu, không thấy khung trống (chụp màn hình theo nhịp), nhập gói hỏng giữ gói cũ, giảm chuyển động tắt hiệu ứng.
- Neo và tỉ lệ: đo hàng điểm ảnh đáy (alpha > 8) và chiều cao bounding box của từng pose được dùng. Báo cáo pose nào có đáy lệch quá 4% chiều cao canvas so với pose `idle`; pose nằm/ngồi (ngủ) được ghi chú, không tính lỗi. Số đo là thông tin cho buổi duyệt; điều kiện đạt là chủ dự án duyệt bảng pose. Pose lệch thì chọn ảnh khác trong bộ có sẵn, không sửa art.
- Báo cáo `docs/validation/G3_REPORT.md` theo mẫu G1/G2, có nhãn `verified`/`observed`/`untested`.

## 8. Đã quyết

- Hướng A cho Rose; cách 1 cho nhập/đổi (chủ dự án).
- Không vẽ thêm, chỉ chọn lại pose có sẵn (đề xuất của controller, chủ dự án chưa phản đối).
- Kiểm giải mã ở Rust lúc nhập và lúc đổi gói, không chỉ ở WebView (call của controller: lỗi bắt được trước khi gói thành gói đang dùng).
- Hộp thoại thư mục qua plugin dialog chính thức của Tauri, gọi từ Rust (call của controller).
- Nhập trùng `id` thì thay, không hỏi lại (call của controller: người dùng vừa tự chọn nhập).
- Điểm chốt đổi gói ở Rust, không chờ overlay xác nhận (call của controller: Rust đã giải mã thử, giữ thiết kế một chiều).
- Khôi phục khi nhập bị ngắt theo §6.1 bước 6 (call của controller).
- File gói bị thay bằng symlink sau khi kiểm và trước khi WebView đọc (asset-protocol TOCTOU): không xử lý ở P3, giữ theo quyết định khi duyệt G1 là chuyển sang P4. P3 giảm rủi ro bằng cách chỉ phục vụ bản chép trong thư mục dữ liệu 0700 của app, không phục vụ từ thư mục nguồn.
- Tiêu chí neo/tỉ lệ theo §7 (call của controller).

## 9. Để lại cho người làm

- Thư viện giải mã ảnh và cách đặt giới hạn bộ nhớ.
- Cách khoá chống hai lần nhập chồng nhau trong app và với script.
- Cách đo neo/tỉ lệ trong kiểm trên app thật.
