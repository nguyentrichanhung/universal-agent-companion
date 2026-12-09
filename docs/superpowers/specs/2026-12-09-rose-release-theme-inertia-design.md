# Rose trong bản phát hành, icon Rose, theo chủ đề sáng/tối, quán tính khi thả

Ngày: 09/12/2026 · Trạng thái: chờ chủ dự án duyệt · Nền: `main` 0c4074a (0.3.0)

## 1. Mục đích

Chủ dự án muốn bản cài U2AC là bản Rose: cài xong thấy Rose ngay, không còn
"Nhân vật thử nghiệm", app mang icon của Rose. Sau khi so với bản gốc
dsh-whale-musume (`legacy/`), chủ dự án chọn làm thêm hai phần còn thiếu:
giao diện theo chủ đề sáng/tối của hệ điều hành, và quán tính khi thả Rose.

## 2. Mục tiêu, không làm, phản mục tiêu

**Mục tiêu**
- Gói `.deb` và `.dmg` mang sẵn Rose (92 tư thế, thoại, giọng đọc) làm gói đi
  kèm. Khay không còn mục "Nhân vật thử nghiệm".
- Icon app, khay, Dock/launcher là Rose.
- Bong bóng, dòng tin, Sổ tay, minigame, nhãn "Đang làm" và tấm nền Linux đổi
  sáng/tối theo hệ điều hành, đổi ngay khi người dùng đổi chủ đề.
- Kéo rồi ném Rose: Rose trượt tiếp theo đà, chậm dần, dừng ở mép vùng làm
  việc. Nhận biết "thả" ngay khi nhả chuột, bỏ độ trễ 600 ms.

**Không làm**
- Đổi màu ảnh Rose theo chủ đề (bản gốc cũng không lọc ảnh).
- Công tắc chọn chủ đề thủ công trong khay. Chỉ theo hệ điều hành.
- Gộp dữ liệu khi nhập mã lưu, bản Windows, Wayland native, ký Developer ID.
- Đổi tên app: vẫn là "U2AC".

**Phản mục tiêu (chạy được vẫn tính là hỏng)**
- Bản cài hoặc khay còn "Nhân vật thử nghiệm".
- Trạng thái chờ duyệt, lỗi, mất kết nối bị che hay bị trễ vì trượt.
- Có chuyển động khi bật "giảm chuyển động" hoặc khi cửa sổ ẩn; CPU tăng khi
  không ai kéo.
- Rose trượt ra ngoài vùng làm việc, mất trên màn hình khác, hoặc nấp cạnh
  sai sau khi trượt.
- Chữ không đọc được ở chủ đề tối (tương phản dưới WCAG AA 4,5:1).
- Người đã cài Rose bằng script thấy hai mục Rose trong khay.

## 3. Ràng buộc

- **ADR-005 đổi.** Quyết định 04/12 ("Rose chỉ dùng trên máy chủ dự án, không
  phát hành, ảnh không vào repo") được chủ dự án thay ngày 09/12: ảnh Rose vào
  repo công khai và phát hành kèm app. MIT của mã vẫn không bao phủ art và
  giọng Rose; art/giọng có giấy phép riêng do chủ dự án giữ quyền. Tuyên bố sở
  hữu art là của chủ dự án, không phải thẩm định pháp lý.
- **Xuất xứ art (chủ dự án xác nhận 09/12):** Rose do chủ dự án tạo bằng
  ChatGPT, không dùng ảnh tham chiếu hay nguồn nào khác, không phải ảnh người
  thật.
- **Giấy phép art/giọng (chủ dự án duyệt 09/12):** `characters/rose-chibi/LICENSE`:
  "© 2026 Nguyen Tri Chan Hung. Giữ mọi quyền. Ảnh và giọng Rose chỉ được
  phân phối nguyên vẹn kèm U2AC; không tách ra, sửa hoặc dùng cho dự án khác
  khi chưa được phép." Tên chủ sở hữu lấy theo tên tác giả commit
  *(quyết định của người viết, chủ dự án sửa nếu cần)*. Cập nhật
  `UPSTREAM_AUDIT.md` (mục quyền art không còn "Unknown").
- Giới hạn gói (ADR-005/008) giữ nguyên: ≤ 64 MiB/gói, âm thanh ≤ 28 MiB,
  ≤ 256 KiB/clip. Rose: ảnh 92 WebP khoảng 20 MiB, clip được dùng ≤ 28 MiB.
- ADR-003: Rust vẫn tính trạng thái agent; kéo/trượt không đổi trạng thái.
- Linux chỉ X11/XWayland; macOS Apple Silicon. Không thêm kết nối mạng.
- Hành vi nấp cạnh (24 px), nghiêng/nảy, bàn phím, xuyên nhấp giữ như 0.3.0.

## 4. Các cách đã xét (chủ dự án đã chọn R1, T2, Q1)

**Đưa Rose vào release**
- **R1 (chọn):** commit ảnh vào `characters/rose-chibi/` cạnh thoại và giọng
  đã có; CI build như cũ. Đơn giản nhất; ảnh nằm vĩnh viễn trong lịch sử Git
  công khai — chấp nhận được vì bản release vốn đã chứa ảnh.
- R2: repo riêng + token cho CI. Giữ Git sạch nhưng thêm secret và điểm hỏng.
- R3: tự build release trên máy. Cần Mac, quy trình làm tay.

**Chủ đề sáng/tối**
- **T2 (chọn):** Rust đọc chủ đề qua Tauri (`Window::theme`,
  `WindowEvent::ThemeChanged`) và gửi cho mọi cửa sổ; WebView đặt
  `data-theme` trên `<html>`. Tin cậy trên cả hai nền tảng.
- T1: chỉ CSS `prefers-color-scheme`. Ít mã nhưng WebKitGTK có thể không theo
  chế độ tối của GNOME.

**Quán tính khi thả**
- **Q1 (chọn):** app tự kéo cửa sổ thay cho kéo của hệ điều hành; biết chính
  xác lúc nhả chuột và vận tốc, rồi cho trượt.
- Q2: giữ kéo của hệ điều hành, trượt bù sau 600 ms đứng yên. Trông giả.

## 5. Thiết kế

### 5.1 Rose là gói đi kèm

- `characters/rose-chibi/` thành một thư mục gói hoàn chỉnh mà `validate_dir`
  nhận: `manifest.json`, `assets/generated/*.webp` (đúng 92 tệp manifest tham
  chiếu), `dialogue.vi.json`, `voice/anh|chi/*.mp3`, và `LICENSE` cho art/giọng.
  Chỉ một nguồn manifest Rose trong repo (hiện là
  `schemas/examples/rose-chibi.manifest.v1.json`).
- `tauri.conf.json` đóng `characters/rose-chibi/` vào `resources/rose-chibi/`
  thay cho `test-pack`. `BUNDLED_ID` = `"rose-chibi"`.
- `characters/test-pack/` ở lại repo làm fixture kiểm thử, không vào gói cài.
- **Trùng id:** nếu thư mục dữ liệu user có gói `rose-chibi` (cài bằng script
  trước đây), khay chỉ hiện một mục Rose và **bản đi kèm thắng**, để người dùng
  luôn nhận Rose của bản cài đang chạy. `active_pack = "rose-chibi"` trong
  prefs cũ trỏ về bản đi kèm. Bản cài cũ trong thư mục dữ liệu không bị xóa.
- `install-rose-chibi.sh` không còn là bước cài cho người dùng; INSTALL/README
  bỏ hướng dẫn đó. `U2AC_PACK_DIR` vẫn dùng cho thử nghiệm.
- `tools/package/check-layout.sh` kiểm `resources/rose-chibi/manifest.json`
  và không còn `resources/test-pack`.
- Cập nhật ADR-005 (mục quyền art), README, `docs/INSTALL.md`,
  `THIRD_PARTY_NOTICES.md`, `.gitignore` chỉ vẫn bỏ qua `/character-pack/`.

### 5.2 Icon Rose

- Nguồn: tư thế `idle-cute` (chủ dự án chọn 09/12), cắt phần đầu–vai (cả
  người ở 32 px không nhận ra), đặt trên nền vuông bo góc màu tấm nền Rose
  `#f7f2ee`, xuất
  PNG 1024×1024 lưu tại `apps/desktop/src-tauri/icons/source.png`.
- `npx tauri icon` sinh lại các tệp `icons/` đã khai trong `tauri.conf.json`.
  Khay dùng `default_window_icon()` nên tự đổi theo.

### 5.3 Theo chủ đề sáng/tối

- Nguồn chủ đề trên Linux: Tauri/tao đọc tên theme GTK. Trên Ubuntu 22.04
  (Yaru, máy chủ dự án), bật "Dark style" đổi `gtk-theme` sang `Yaru-dark`
  nên đủ. GNOME thuần Adwaita (chỉ đổi `color-scheme`) không được hỗ trợ
  trong đợt này; không thêm phụ thuộc D-Bus. *(Quyết định của người viết.)*
- Rust: lúc tạo mỗi cửa sổ (nhân vật, bong bóng, dòng tin, Sổ tay, xem trước
  nhân vật) gửi chủ đề
  hiện tại; khi nhận `ThemeChanged` ở bất kỳ cửa sổ nào thì phát lại cho tất
  cả. Không đọc được thì coi là sáng.
- WebView: `document.documentElement.dataset.theme = 'light' | 'dark'`. Mỗi
  CSS (`style.css`, `bubble.css`, `notice.css`, `notebook.css`,
  `games/panel.css`) đưa màu ra biến CSS; khối `[data-theme=dark]` ghi đè.
  Bảng tối giữ tông ấm của Rose; tương phản chữ ≥ 4,5:1.
- Ảnh Rose, hạt và hiệu ứng thời tiết không đổi màu.

### 5.4 Quán tính khi thả

- **Kéo:** bấm trái và di ≥ 4 px (như nay) thì app bắt con trỏ
  (`setPointerCapture`), mỗi khung hình đặt vị trí cửa sổ = vị trí con trỏ
  trên màn hình − độ lệch lúc bấm. Nghiêng theo vận tốc như nay. Bỏ
  `start_dragging`, việc dò 600 ms, `drag_button_held`, `resume_drag` và luồng
  "tạm dừng khi còn giữ chuột".
- **Thả:** `pointerup` là thả. Vận tốc = trung bình các mẫu trong ~80 ms cuối.
  Dưới ngưỡng (tham khảo bản gốc) thì thả thường: nảy rồi xét nấp cạnh như nay.
- **Trượt:** trên ngưỡng thì trượt với ma sát giảm dần, tối đa ~600 ms, kẹp
  trong vùng làm việc của màn hình lúc thả; chạm mép thì dừng ở mép ("bám
  mép"). Ảnh nghiêng về thẳng trong lúc trượt; hết trượt thì nảy, rồi xét nấp
  cạnh từ vị trí cuối (dùng logic `dock_on_drop` hiện có).
- Bấm lại trong lúc trượt thì dừng trượt và bắt đầu kéo mới. Giảm chuyển động
  hoặc cửa sổ ẩn: không trượt, thả tại chỗ. Agent chuyển sang cần chú ý không
  bị trễ vì trượt (trượt chỉ dời cửa sổ, không chặn đổi ảnh).
- Tăng trưởng (`drag`, `dock`) và thoại `drag.start`/`drag.drop`/`dock.enter`
  giữ nguyên ý nghĩa.

## 6. Kiểm chứng

- Unit test: chọn gói đi kèm Rose; trùng id chỉ một mục và bản đi kèm thắng;
  prefs cũ `test-pack`/`rose-chibi` vẫn mở được Rose; tính vận tốc, ma sát,
  kẹp mép, ngưỡng thả thường; giảm chuyển động không trượt; áp `data-theme`.
- CI: `check-layout.sh` cho `.deb` và `.dmg` thấy `resources/rose-chibi`, không
  thấy `test-pack`; kích thước gói ghi vào báo cáo.
- Máy thật Linux X11 (máy chủ dự án) và Mac: cài sạch thấy Rose; nâng cấp từ
  0.3.0 có Rose cài bằng script thấy một mục Rose; icon ở launcher/Dock/khay;
  đổi chủ đề hệ điều hành lúc app chạy; ném Rose về bốn hướng, hai màn hình
  nếu có, ném vào mép rồi nấp cạnh; bấm trong lúc trượt; giảm chuyển động.
- Đo CPU khi rảnh không tăng so với 0.3.0.

## 7. Để người làm tự quyết

- Ngưỡng vận tốc, hệ số ma sát, chu kỳ khung hình trượt (tham khảo
  `legacy/assets/dsh-whale-moe.js`).
- Trượt chạy ở Rust hay ở WebView, miễn hình học (vùng làm việc, kẹp mép,
  Retina) dùng chung code Rust hiện có.
- Cách giữ một nguồn manifest Rose (chuyển file, sinh file, hay test so khớp).
- Có xóa `install-rose-chibi.sh` và test liên quan hay không, nếu chỉ còn
  docs/test dùng.
- Bảng màu tối cụ thể.
