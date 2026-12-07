# Thiết kế: thân thể và hiệu ứng của Rose (Nhóm 1)

Ngày: 07/12/2026 · Trạng thái: chờ chủ dự án duyệt

## 1. Mục đích

Chủ dự án muốn Rose vừa là người bạn báo trạng thái agent, vừa là nhân vật để chơi hằng ngày. Việc đồng bộ với bản gốc dsh-whale-musume (`legacy/`) chia làm 4 nhóm. Nhóm 1 và Nhóm 2 được ưu tiên, và được phép tăng kích thước cửa sổ và RAM. Tài liệu này chỉ thiết kế **Nhóm 1: thân thể và hiệu ứng**. Nhóm 2 (bong bóng chữ, thoại, chăm sóc chủ động) sẽ có thiết kế riêng, viết sau khi Nhóm 1 xong.

Nhóm 1 lấp các chỗ U2AC còn thiếu so với bản gốc:

1. Hạt bay ra khi bấm (tim, sao, nốt nhạc). Bấm 3 lần thì có chùm hạt và xoay vòng.
2. Chuyển cảnh "nhún xuống, đổi ảnh, bật lên" mỗi lần đổi tư thế.
3. Khi kéo, Rose nghiêng theo hướng kéo. Khi thả, Rose nảy một lần.
4. Chọn kích cỡ (Mini, Nhỏ, Vừa, Lớn).
5. Nấp cạnh màn hình: thả Rose sát mép trái, phải hoặc dưới thì Rose bám mép và dùng ảnh peek. Ba ảnh peek này hiện chưa được dùng, nên sau Nhóm 1 Rose dùng đủ **92/92** ảnh.
6. Quầng sáng xanh và nhãn "Đang làm" khi agent đang chạy.
7. Chế độ bàn phím (trợ năng). Mặc định tắt.

## 2. Mục tiêu, không làm, phản mục tiêu

**Mục tiêu**
- Bảy chức năng trên chạy được trên Linux X11 và macOS.
- Pack tự khai báo ảnh peek. App không ghi cứng tên ảnh của Rose. Pack không khai báo thì không có chế độ nấp cạnh; các chức năng còn lại vẫn chạy.
- Pack cũ (`test-pack`) và manifest không có mục mới vẫn chọn ảnh y như hôm nay. Các hiệu ứng không đổi việc chọn ảnh (chuyển cảnh, nghiêng/nảy, quầng sáng, nhãn, kích cỡ, chế độ bàn phím) áp dụng cho mọi pack. Hạt chỉ xuất hiện khi lượt bấm tạo ra phản ứng; pack không có `interactions` thì bấm không có hạt, giống hôm nay không có phản ứng. *(Quyết định của người viết.)*

**Không làm trong đợt này**
- Bong bóng chữ, thoại, TTS (thuộc Nhóm 2).
- Chỉ số, thành tựu, minigame (Nhóm 3). Thời tiết, meme theo từ khóa (Nhóm 4).
- Quán tính thật của cửa sổ, tức trượt tiếp sau khi thả: cửa sổ do hệ điều hành kéo. Chỉ làm hiệu ứng nghiêng và nảy trên ảnh.
- Dạng "thanh" và "tự động" của bản gốc: hai dạng này gắn với giao diện DeepSeek Harness, không có tương đương trên desktop.
- Native renderer (phương án C), để sau.

**Phản mục tiêu (dù chạy được vẫn tính là hỏng)**
- Trạng thái chờ duyệt, lỗi, mất kết nối bị che: bị ảnh peek thay, hoặc bị hạt che huy hiệu.
- Rose lấy focus khi chế độ bàn phím đang tắt, hoặc vẫn bắt chuột khi đã bật click-through.
- Có chuyển động khi bật "giảm chuyển động", hoặc có animation chạy khi cửa sổ ẩn.
- CPU tăng khi không ai tương tác. Hạt và nghiêng chỉ chạy khi có sự kiện.
- Có kết nối mạng mới, hoặc đọc nội dung prompt.
- Trên Linux lại thấy bóng ảnh cũ.

## 3. Ràng buộc

- Rust là nơi duy nhất tính trạng thái agent (ADR-003). Pack độc lập với nhân vật (ADR-005). Schema manifest giữ `1.0`; mục mới đều tùy chọn.
- Mọi việc chọn ảnh đi qua `PoseDirector.pick` (`packages/character-engine/src/director.ts`) và giữ đúng thứ tự ưu tiên của thiết kế `2026-12-06-rose-interactions-design.md` §5.3. Nấp cạnh được chèn vào thứ tự đó (xem §5.5).
- Trên Linux có tấm nền đặc bo góc (`.opaque-backdrop`, PR #9). Mọi hiệu ứng phải nằm trong cửa sổ, vẽ trên tấm nền đó.
- `prefs.scale` đã có, giới hạn 0,5–2,0 (`prefs.rs`). Cửa sổ chính có kích thước 320×320 × scale.
- Cửa sổ chính: `focus: false`, luôn ở trên cùng, có click-through. Các thuộc tính này giữ nguyên khi chế độ bàn phím tắt.

## 4. Các cách đã xét (chủ dự án chọn B)

- **A. Phóng to cửa sổ nhân vật và vẽ mọi thứ bên trong.** Đơn giản, chỉ một cửa sổ, nhưng trên Linux tấm nền kem phình thành ô vuông lớn. Không chọn.
- **B. Cửa sổ nhân vật vừa người; bong bóng chữ (Nhóm 2) là cửa sổ riêng, nền đặc, giống cửa sổ dòng tin.** **Chủ dự án chọn.** Trong Nhóm 1, hạt và chuyển cảnh vẽ trong khung nhân vật; kích cỡ dùng `scale` sẵn có.
- **C. Bỏ webview, tự vẽ bằng native renderer.** Hết lỗi bóng, RAM thấp, nhưng phải viết lại phần hiển thị, mất nhiều tuần. Để sau.

## 5. Thiết kế

### 5.1 Hạt khi bấm

- Các lượt bấm sinh hạt như sau:

  | Lượt bấm | Hạt |
  |---|---|
  | Bấm vùng | 3–5 hạt (tim, sao, nốt nhạc) bay từ điểm bấm lên trên rồi mờ dần, khoảng 0,8 s |
  | Bấm khi agent đang làm | 3 hạt lấp lánh nhỏ |
  | Bấm 3 lần | 12 hạt tỏa ra, và ảnh xoay một vòng nhẹ (`spin-soft`, 600 ms) |
  | Chọn mục menu | theo trường tùy chọn `effect` của mục: `hearts`, `anger` hoặc `sparkle`; không khai thì dùng `sparkle` |

  Manifest Rose mẫu: Cho ăn → `hearts`, Chọc → `anger`, Khen → `sparkle`. Như vậy app không ghi cứng id menu của Rose. *(Quyết định của người viết.)* Cập nhật struct Rust, validate và hai JSON schema (`additionalProperties: false`).

- Hạt vẽ bằng SVG nội tuyến, màu cố định của app (hồng, vàng). Không dùng emoji, vì font emoji khác nhau giữa Linux và Mac. *(Quyết định của người viết.)*
- Tối đa 30 hạt cùng lúc. Hạt nằm trong cửa sổ, bị cắt ở mép cửa sổ, và không đè lên vùng huy hiệu `#badge`.
- Bật "giảm chuyển động": không có hạt, không xoay. Cửa sổ ẩn: xóa hết hạt.

### 5.2 Chuyển cảnh nhún–đổi–bật

- Mỗi lần đổi tư thế: ảnh cũ nhún xuống (khoảng 90 ms), đổi ảnh ở điểm thấp nhất, ảnh mới bật lên có quá đà (khoảng 180 ms). Tổng thời gian ≤ 300 ms. Không mờ dần đan xen giữa hai ảnh.
- Giữ cơ chế hai lớp `img` và bộ đệm 2 ảnh hiện có. Ảnh mới phải decode xong trước khi bắt đầu nhún.
- Lưới an toàn giống bản gốc: nếu sau 1,6 s animation vẫn chưa xong (WebView bị tạm dừng), đặt ảnh mới ngay.
- Có lệnh đổi tư thế mới trong lúc đang chuyển cảnh: dùng tư thế mới nhất, không xếp hàng.
- Bật "giảm chuyển động": đổi ảnh tức thì, như hôm nay.

### 5.3 Nghiêng khi kéo, nảy khi thả

- Trong lúc kéo (đã có cờ `dragging` và sự kiện `tauri://move`): tính vận tốc ngang từ vị trí cửa sổ, nghiêng ảnh tối đa ±8° ngược hướng kéo, rồi trả dần về 0 khi dừng tay.
- Khi thả (lúc kéo kết thúc theo cơ chế hiện có): Rose nảy một lần (`hop-soft`). Nếu được bám mép (§5.5) thì nảy trước, bám mép sau.
- Bật "giảm chuyển động": không nghiêng, không nảy.

### 5.4 Kích cỡ

- Thêm submenu "Kích cỡ" trong khay: Mini (0,5), Nhỏ (0,75), Vừa (1,0, mặc định), Lớn (1,5). Ghi vào `prefs.scale` và giữ giới hạn 0,5–2,0.
- Hôm nay `scale` chỉ được áp lúc khởi động (`main.rs`), và kiểu `Prefs` của giao diện chưa có trường này. Đợt này phải áp `scale` ngay khi đổi, không cần khởi động lại.
- Khi đổi cỡ, giữ nguyên điểm giữa cạnh dưới của cửa sổ. Nếu Rose đang bám mép thì giữ nguyên cạnh đang bám. Cửa sổ dòng tin đi theo như hiện tại.
- Vùng bấm và kích thước hạt tính theo tỷ lệ cửa sổ, nên đúng ở mọi cỡ.

### 5.5 Nấp cạnh màn hình

- Manifest thêm mục tùy chọn `interactions.dock: { "left"?: pose, "right"?: pose, "bottom"?: pose }`. Tư thế phải có trong `poses`. Validate giống các mục interactions khác, báo lỗi bằng tiếng Việt kèm đường dẫn tới trường lỗi.
- Với Rose, xem ảnh thật thì:

  | Ảnh | Bị cắt ở | Dùng cho mép |
  |---|---|---|
  | `settings-peek` | bên trái | trái |
  | `workbench-peek` | bên phải | phải |
  | `home-peek` | phía dưới | dưới |

  Thêm ba ảnh này vào `poses` của manifest mẫu, nâng số ảnh dùng được lên 92.
- **Bám mép:** khi thả, nếu cạnh trái, phải hoặc dưới của cửa sổ cách mép **ngoài** vùng làm việc của màn hình ≤ 24 px logic (mép giáp màn hình khác thì không bám), *(quyết định của người viết)* và pack có khai `dock` cho cạnh đó, thì cửa sổ dịch sát mép và ghi cạnh vào prefs (`docked: left|right|bottom|null`). Kéo ra xa mép thì bỏ bám. Lần mở app sau, nếu vị trí đã lưu vẫn sát mép thì giữ trạng thái bám.
- **Chọn ảnh khi bám:** chỉ dùng ảnh peek khi agent ở `idle`, `sleeping` hoặc `greet` và không có phản ứng nào đang hiện. Thứ tự ưu tiên mới:
  1. Ba trạng thái cần chú ý.
  2. Đang kéo.
  3. Phản ứng vừa xảy ra.
  4. **Đang bám mép và agent rảnh: ảnh peek**, thay cho ảnh lễ, đêm và việc vặt lúc rảnh.
  5. Các bước còn lại như cũ.

  Agent làm việc thì Rose hiện tư thế bình thường ngay tại chỗ bám.
- **Căn ảnh:** đường cắt của ảnh peek phải chạm mép màn hình, khe hở ≤ 2 px. Ảnh peek có lề trống lớn (trái/phải khoảng 132 px, dưới 40 px trên canvas 512), nên cửa sổ **luôn nằm trọn trên màn hình** và ảnh được dịch bên trong cửa sổ. Không đẩy cửa sổ ra ngoài màn hình: nhiều trình quản lý cửa sổ X11 từ chối, và huy hiệu ở góc dưới phải sẽ bị che. Cách tính độ dịch để người làm chọn, xem §7.
- **Thời điểm "thả":** hiện việc thả được nhận ra khi cửa sổ ngừng di chuyển 600 ms (`overlay.ts`), vì kéo bằng hệ điều hành nuốt mất `pointerup`. Nảy và bám mép dùng đúng mốc này. Nếu người dùng dừng tay gần mép rồi kéo tiếp, Rose bám rồi tự bỏ bám; chấp nhận được.
- Trên Linux: khi bám, hai góc của tấm nền nằm ở phía cạnh bám không bo tròn.
- Chỉ áp dụng cho snapshot `live`, giống các tương tác khác.

### 5.6 Quầng sáng và nhãn "Đang làm"

- Khi Rust báo một trạng thái bận (`processing`, `planning`, `working`, `coding`, `reading`, `searching`, `terminal`, `testing`, `multi_agent`): hiện một quầng sáng xanh nhạt tĩnh dưới chân Rose (không nhấp nháy), và một nhãn nhỏ "Đang làm" ở cùng vị trí với nhãn "Xem trước" hiện có.
- Nhãn ẩn ở cỡ Mini. Nhãn "Xem trước"/"Kịch bản mẫu" được ưu tiên hơn nhãn "Đang làm".
- Không thay đổi huy hiệu chờ duyệt, lỗi, mất kết nối.

### 5.7 Chế độ bàn phím (trợ năng)

- Thêm mục bật/tắt "Chế độ bàn phím" trong khay, lưu vào prefs. Mặc định tắt. Khi tắt, cửa sổ không nhận focus, đúng như hôm nay.
- Khi bật:
  - đăng ký phím tắt toàn cục **Ctrl+Alt+R** (thêm `tauri-plugin-global-shortcut`, chủ dự án chọn); bấm phím này thì Rose hiện (nếu đang ẩn) và nhận focus. Chỉ đăng ký khi chế độ bật; tắt chế độ thì hủy đăng ký. Nếu đăng ký thất bại (trùng app khác), mục khay ghi "Phím tắt bị trùng" và chế độ vẫn bật;
  - bấm chuột vào Rose **không** lấy focus, kể cả khi chế độ bật;
  - Esc trả focus về cửa sổ trước đó nếu hệ điều hành cho phép, nếu không thì chỉ bỏ focus;
  - cửa sổ có viền focus rõ khi đang có focus;
  - Enter hoặc Space = vỗ, tính như bấm vào điểm giữa cửa sổ (vùng chứa điểm đó, với Rose là vùng bụng), có hạt. App không ghi cứng id vùng;
  - phím mũi tên dời cửa sổ 8 px, giữ Shift thì 40 px; không ra khỏi vùng làm việc của màn hình; vị trí được lưu như khi kéo;
  - phím menu (hoặc Shift+F10) mở menu chuột phải;
  - mỗi khi trạng thái agent đổi, đọc tên trạng thái bằng tiếng Việt qua `aria-live="polite"`.
- Nếu trên X11 không đổi được thuộc tính focus của cửa sổ khi app đang chạy, thì việc bật/tắt chỉ có hiệu lực sau khi khởi động lại; ghi rõ điều này trong mục khay.

## 6. Kiểm chứng

- **cargo:**
  - manifest không có `dock` vẫn hợp lệ;
  - `dock` trỏ tới tư thế không tồn tại thì báo lỗi; cạnh lạ thì báo lỗi;
  - manifest Rose mẫu dùng đủ 92 ảnh. Sửa test hiện có `crates/character-pack/tests/pack.rs` đang khẳng định không dùng ảnh `-peek`;
  - prefs đọc và ghi `docked` và chế độ bàn phím; phím tắt chỉ được đăng ký khi chế độ bật; prefs cũ thiếu hai trường này vẫn đọc được.
- **vitest:**
  - thứ tự ưu tiên khi bám mép;
  - hàm phát hiện mép theo hình học (ngưỡng 24 px, nhiều màn hình, ở cả cỡ Mini và Lớn);
  - góc nghiêng theo vận tốc có giới hạn ±8°;
  - chọn loại hạt theo loại bấm;
  - giảm chuyển động tắt hạt, nghiêng, nảy và chuyển cảnh;
  - chuyển cảnh: gặp lệnh mới thì dùng tư thế mới nhất, có lưới an toàn 1,6 s;
  - pack không khai báo thì giữ nguyên hành vi cũ.
- Chạy toàn bộ test hiện có: cargo, clippy, vitest, typecheck.
- **Kiểm thật trên Linux** (`:0`, bản `.deb` đã cài):
  - bấm từng vùng, bấm 3 lần, kéo, thả;
  - bám mép trái, phải, dưới;
  - đổi bốn cỡ;
  - chế độ bàn phím;
  - chạy một agent Claude thật để xem quầng sáng và nhãn;
  - bật "giảm chuyển động";
  - không thấy bóng ảnh.

  Ghi kết quả vào `docs/validation/ROSE_BODY_EFFECTS.md`. Kiểm trên Mac do chủ dự án làm, hoặc làm khi Mac online.
- **Hiệu năng:** đo PSS và CPU lúc rảnh trước và sau, cùng cách đo với `PERFORMANCE.md`. Trần: PSS lúc rảnh tăng ≤ 15 MB, CPU lúc rảnh không tăng. Nếu vượt trần, báo chủ dự án chứ không tự hạ chức năng.

## 7. Để người làm tự quyết

- Tên hàm, tệp, cách chia commit; hình dạng SVG của hạt.
- Cách căn ảnh peek sát mép: đọc bbox alpha lúc nạp, khai offset trong manifest, hoặc cách khác. Điều kiện bắt buộc: khe hở ≤ 2 px và không làm chậm việc nạp pack quá 10%.
- Đường cong easing và thời lượng chính xác, miễn nằm trong các giới hạn đã nêu.
