# Thiết kế: thoại và bong bóng chữ của Rose (Nhóm 2)

Ngày: 07/12/2026 · Trạng thái: chờ chủ dự án duyệt · Phụ thuộc: Nhóm 1 (`2026-12-07-rose-body-effects-design.md`)

## 1. Mục đích

Chủ dự án muốn Rose vừa báo trạng thái agent, vừa là nhân vật để chơi hằng ngày. Bản gốc dsh-whale-musume có hơn 530 câu thoại, bong bóng chữ, chuyện phiếm lúc rảnh, chăm sóc chủ động và hai chế độ nói khi làm việc. U2AC hiện chưa có câu thoại nào. Nhóm 2 đưa phần này sang U2AC, viết mới hoàn toàn bằng tiếng Việt.

Giọng Rose do chủ dự án chọn: Rose xưng **"em"**, gọi người dùng là **"anh"** hoặc **"chị"** (người dùng chọn). Rose dễ thương, hơi nghịch, có meme công sở vừa phải.

## 2. Mục tiêu, không làm, phản mục tiêu

**Mục tiêu**
- Có bong bóng chữ. Bong bóng là cửa sổ riêng, nền đặc, đi theo Rose. Đây là phương án B chủ dự án đã chọn.
- Có kho thoại khoảng 500 câu tiếng Việt, nằm trong pack (`dialogue.vi.json`). App không ghi cứng câu nào của Rose.
- Thoại theo bối cảnh:
  - chào theo buổi;
  - chuyện phiếm khi rảnh;
  - phản ứng khi bấm, chọn menu, kéo;
  - lời khi bắt đầu làm, khi đang nghĩ, khi dùng công cụ, khi xong, khi lỗi;
  - chăm sóc chủ động;
  - ngày lễ, ban đêm.
- Hai chế độ nói khi làm việc (Nói nhiều / Ít nói), và chế độ Im lặng.

**Không làm trong đợt này**
- Chọn câu theo chủ đề prompt, mặt meme theo từ khóa, thời tiết, đọc thành tiếng: thuộc Nhóm 4. Nhóm 2 chừa sẵn chỗ (khóa thoại `topic.*`, `weather.*`) nhưng chưa dùng.
- Câu theo độ thân và tâm trạng: thuộc Nhóm 3. Nhóm 2 chừa sẵn cấu trúc `when` (§5.2).
- Gõ chữ để trò chuyện với Rose, hoặc gọi LLM để sinh câu.

**Phản mục tiêu**
- Rose nói khi agent đang chờ duyệt, lỗi hoặc mất kết nối. Lúc đó cửa sổ dòng tin đã báo, bong bóng chen vào thành nhiễu.
- Nói dồn dập: hai câu cách nhau dưới 6 s, hoặc lặp lại một trong 10 câu gần nhất của cùng một nhóm khóa.
- Bong bóng lấy focus, bắt chuột, che huy hiệu, hoặc che cửa sổ dòng tin.
- Chào hoặc nói chuyện phiếm trong khoảng 23:00–05:59. Ban đêm chỉ trả lời khi người dùng chủ động bấm, và nhắc đi nghỉ theo §5.5.
- Câu dịch máy, câu có nội dung xúc phạm, chính trị, tôn giáo, giới tính nhạy cảm, hoặc meme khó hiểu với người Việt.
- Có mạng mới, hoặc đọc nội dung prompt.

## 3. Ràng buộc

- ADR-003: Rust tính trạng thái agent. ADR-005: pack độc lập với nhân vật. Schema manifest giữ `1.0`; `dialogue` là mục tùy chọn.
- Pack không có thoại thì không có bong bóng. App chạy y như sau Nhóm 1.
- An toàn pack: file thoại tối đa 512 KiB, UTF-8 hợp lệ, mỗi câu tối đa 140 ký tự, tối đa 2000 câu. Không có ký tự điều khiển hay ký tự đảo chiều chữ; dùng lại `label_char_ok`. Câu được hiển thị bằng `textContent`, không bao giờ dưới dạng HTML.
- Linux: bong bóng phải có nền đặc, giống cửa sổ dòng tin, để tránh lỗi bóng của WebKitGTK.
- Cửa sổ mới `bubble` phải được thêm vào `apps/desktop/src-tauri/capabilities/default.json`, chỉ với quyền nhận sự kiện hiển thị, không gọi lệnh nào.

## 4. Các cách đã xét (chủ dự án đồng ý cách được chọn)

- **Thoại trong pack, bộ máy chọn câu trong `character-engine`, bong bóng là cửa sổ Tauri riêng.** **Đã chọn.** Đúng ADR-005, test được bằng đồng hồ giả, nền đặc nên không bị bóng.
- Ghi cứng thoại của Rose trong app. Nhanh hơn nhưng phá nguyên tắc pack độc lập. Loại.
- Vẽ bong bóng trong cửa sổ nhân vật. Trên Linux phải phóng to tấm nền kem (phương án A). Loại.

## 5. Thiết kế

### 5.1 Manifest và file thoại

Manifest thêm mục tùy chọn:

```jsonc
"dialogue": { "file": "dialogue.vi.json", "lang": "vi" }
```

`dialogue.vi.json`:

```jsonc
{
  "schema_version": "1.0",
  "address": { "default": "anh", "choices": ["anh", "chị"] },  // giá trị cho {goi}
  "lines": {
    "greet.morning": [ { "text": "{Goi} ơi, sáng rồi nè! Em pha cà phê chưa ta?", "pose": "daily-coffee" } ],
    "click.head":    [ { "text": "Hì, xoa đầu em hoài là em lớn không nổi đâu!" } ]
  }
}
```

- Mỗi câu có `text` và có thể có `pose` (tư thế phải có trong `poses`) và `when` (dành cho Nhóm 3/4; Nhóm 2 chỉ nhận `{"night": bool}`).
- Placeholder: `{goi}` cho "anh"/"chị", `{Goi}` cho bản viết hoa chữ đầu. Có cả `{ten}`, dành cho tên riêng ở Nhóm 3; khi chưa có tên thì `{ten}` thay bằng `{goi}`. Placeholder lạ là lỗi validate.
- Khóa thoại do pack đặt, nhưng app chỉ dùng các khóa trong bảng §5.3. Khóa lạ thì cảnh báo, không lỗi, để pack mới vẫn chạy được trên app cũ.
- Rust kiểm tra file thoại khi nạp pack, theo cùng luồng `validate_dir` và cài nguyên tử như ảnh. `PackView` thêm `dialogue` (đã parse). Cập nhật cả hai JSON schema.

### 5.2 Bộ máy chọn câu (`packages/character-engine/src/speech.ts`)

Hàm thuần, kiểu `SpeechDirector`, nhận `now` và `rng` từ ngoài. Đầu vào:
- snapshot trạng thái;
- sự kiện tương tác (bấm vùng, bấm 3 lần, menu, kéo, thả, bám mép);
- prefs (chế độ nói, cách gọi);
- thời gian rảnh của người dùng, lấy từ §5.6.

Đầu ra: `{ key, text, pose?, durationMs }` hoặc `null`.

**Luật chung**
- Khoảng cách tối thiểu giữa hai câu là **6 s**, trừ phản ứng do người dùng bấm. Bấm thì luôn nói ngay, thay câu đang hiện.
- Không lặp lại 10 câu gần nhất trong cùng khóa. Nếu khóa có ít câu hơn thì không lặp lại câu ngay trước đó.
- Thời gian hiện bong bóng là `clamp(2,5 s + 60 ms × số ký tự, 3 s, 8 s)`.
- Trạng thái `waiting`, `error`, `disconnected`: không nói. Nếu đang hiện bong bóng thì ẩn ngay.
- Chỉ áp dụng cho snapshot `live`. Cửa sổ xem trước có nút "Thử câu" riêng (§5.7).
- Nếu câu có `pose`, ảnh đó hiện như một phản ứng 2,6 s, theo thứ tự ưu tiên của `PoseDirector`. Đổi ảnh không bao giờ vượt qua ba trạng thái cần chú ý.

**Chế độ nói** (lưu vào prefs, chọn trong khay "Lời thoại"):

| Chế độ | Khi rảnh | Khi làm việc | Chăm sóc chủ động |
|---|---|---|---|
| Nói nhiều (mặc định) | chuyện phiếm mỗi 5–8 phút | câu nghĩ/công cụ/xong/lỗi dùng chung một cửa sổ ngẫu nhiên 15–40 s, mỗi cửa sổ tối đa 1 câu | có |
| Ít nói | mỗi 12–20 phút | cửa sổ 90–240 s | có |
| Im lặng | không | không | không. Chỉ trả lời khi người dùng bấm. |

### 5.3 Bảng khóa thoại

| Khóa | Lúc dùng | Số câu tối thiểu cho Rose |
|---|---|---|
| `greet.morning/forenoon/noon/afternoon/evening` | lần đầu thấy người dùng trong một buổi (06–09, 09–11, 11–13, 13–18, 18–23) | 8 mỗi buổi |
| `greet.comeback` | người dùng quay lại sau ≥ 3 phút rời máy (§5.6) | 10 |
| `idle.chat` | chuyện phiếm khi rảnh | 80 |
| `idle.night` | trả lời khi người dùng bấm vào ban đêm | 15 |
| `click.head/belly/tail`, `click.busy`, `click.burst` | phản ứng khi bấm, thay cho tên vùng nếu pack có vùng khác (`click.<zone id>`) | 12 mỗi khóa |
| `menu.<menu id>` | khi chọn mục menu | 12 mỗi mục |
| `drag.start`, `drag.drop`, `dock.enter` | kéo, thả, bám mép | 8 mỗi khóa |
| `work.start` | agent chuyển từ rảnh sang bận | 20 |
| `work.thinking` | `processing`, `planning` | 25 |
| `work.tool.<tool_category>` | `read`, `code_edit`, `search`, `shell`, `test`, `mcp`, `subagent`, `other` | 8 mỗi loại |
| `work.success` | `completed` | 25 |
| `work.failure` | `interrupted`. Trạng thái `error` thuộc nhóm cần chú ý nên Rose im lặng. | 20 |
| `work.long` | bận liên tục ≥ 25 phút (§5.5) | 10 |
| `work.multi` | `multi_agent` | 8 |
| `care.late-night`, `care.stuck`, `care.sit` | chăm sóc chủ động | 10 mỗi khóa |
| `festival.<pose id>` | ngày lễ theo `interactions.calendar` | 5 mỗi lễ |

Tổng tối thiểu khoảng 520 câu. Thêm câu được, nhưng không quá giới hạn 2000.

### 5.4 Bong bóng (Rust, `apps/desktop/src-tauri/src/bubble.rs`)

- Cửa sổ `bubble`:
  - không viền, luôn ở trên cùng, không focus, không có trong taskbar;
  - `set_ignore_cursor_events(true)`;
  - nền đặc bo góc, có đuôi chỉ về Rose;
  - chữ 14 px (Mini 12 px), rộng tối đa 260 px logic, tối đa 4 dòng.
- Tạo khi pack có thoại. Ẩn khi không nói. Không tạo lại cửa sổ cho mỗi câu.
- Vị trí: trên đầu Rose, căn giữa theo trục ngang của cửa sổ chính.
  - Không đủ chỗ phía trên thì đặt bên trái hoặc bên phải, phía nào có chỗ trước, và đuôi đổi hướng theo.
  - Không bao giờ đè lên cửa sổ dòng tin. Nếu hai cửa sổ cùng muốn một chỗ, bong bóng nhường.
  - Khi Rose bám mép thì đặt bong bóng về phía trong màn hình.
- Đi theo cửa sổ chính khi kéo, khi đổi cỡ và khi đổi màn hình. Dùng lại cơ chế đặt vị trí của `notice.rs`.
- Luồng hiển thị: giao diện chính gọi lệnh `show_bubble {text, duration_ms}` và `hide_bubble`. Rust kiểm độ dài và ký tự một lần nữa trước khi gửi sang cửa sổ bubble. Chỉ cửa sổ `main` được gọi hai lệnh này.
- Ẩn bong bóng khi:
  - Rose bị ẩn;
  - bật click-through. *(Quyết định của người viết: click-through nghĩa là người dùng muốn Rose "lùi lại".)*
- Giảm chuyển động: bong bóng hiện và ẩn tức thì. Bình thường thì mờ dần 120 ms.

### 5.5 Chăm sóc chủ động

Giữa hai lời chăm sóc phải cách tối thiểu **15 phút**. Không chăm sóc khi ở chế độ Im lặng.

| Khóa | Điều kiện |
|---|---|
| `work.long` | agent bận liên tục ≥ 25 phút. Nói một lần mỗi chuỗi bận. |
| `care.late-night` | 23:00–05:59, agent vừa xong việc hoặc người dùng vừa bấm. Tối đa 1 lần mỗi đêm. |
| `care.stuck` | agent ở cùng một trạng thái bận ≥ 8 phút mà không có sự kiện mới. |
| `care.sit` | người dùng không rời máy (§5.6) liên tục ≥ 60 phút. *(Quyết định của người viết: bản gốc không có mục này, nhưng nó hợp với một ứng dụng desktop.)* |
| `greet.comeback` | thời gian rảnh của người dùng vừa giảm từ ≥ 3 phút về gần 0. |

### 5.6 Thời gian người dùng rời máy (Rust)

- Lệnh `get_user_idle_ms`, chỉ cửa sổ `main` gọi được, mỗi 10 s một lần, và chỉ khi Rose đang hiện.
- Linux X11: dùng extension `XScreenSaver` (`XScreenSaverQueryInfo`). macOS: `CGEventSourceSecondsSinceLastEventType`.
- Không đọc được (Wayland thuần, thiếu extension) thì trả `null`. Khi đó bỏ `greet.comeback` và `care.sit`, không đoán.
- Không lưu dữ liệu này, không ghi log.

### 5.7 Cài đặt và xem trước

- Khay thêm submenu "Lời thoại": Nói nhiều / Ít nói / Im lặng, và "Gọi bạn là": anh / chị (lấy từ `address.choices` của pack).
- Lưu vào prefs. Prefs cũ không có các trường này vẫn đọc được, mặc định là Nói nhiều và giá trị `address.default`.
- Cửa sổ "Xem trước nhân vật" thêm ô chọn khóa thoại và nút "Thử câu". Nút này hiện ngẫu nhiên một câu của khóa đó vào bong bóng, để người làm pack kiểm câu.

### 5.8 Viết kho thoại cho Rose

- Người làm viết câu mới bằng tiếng Việt, theo giọng ở §1. Không dịch câu tiếng Trung của bản gốc; chỉ dùng bản gốc để tham khảo bối cảnh và nhịp.
- **Cổng duyệt giọng:** trước khi viết đủ bộ, gửi chủ dự án **40 câu mẫu**, rải đều các nhóm khóa. Chỉ viết tiếp khi chủ dự án duyệt giọng.
- Kiểm tự động:
  - mỗi khóa đủ số câu tối thiểu;
  - mọi câu qua validate;
  - không có hai câu trùng nhau;
  - mọi câu có "em" hoặc chủ ngữ ẩn hợp lý; danh sách từ cấm (tục, chính trị) không xuất hiện.
- File thoại nằm cạnh ảnh của pack: không vào Git, và được cài bằng `tools/install-rose-chibi.sh`. Repo chỉ chứa một file thoại mẫu nhỏ cho `test-pack`, khoảng 1 câu cho mỗi khóa, để test.

  > **Chủ dự án cần xác nhận:** kho thoại của Rose do agent viết, không phải ảnh riêng của người dùng. Bạn muốn đưa file thoại vào Git (thư mục `characters/rose-chibi/`), hay giữ ngoài Git như ảnh?

## 6. Kiểm chứng

- **cargo:**
  - pack không có `dialogue` vẫn hợp lệ;
  - các trường hợp file thoại bị từ chối: file quá lớn, UTF-8 sai, câu quá dài, ký tự điều khiển, placeholder lạ, `pose` không tồn tại, quá 2000 câu;
  - khóa lạ chỉ cảnh báo;
  - lệnh `show_bubble` từ chối cửa sổ khác `main`, và từ chối text sai.
- **vitest cho `SpeechDirector`:**
  - khoảng cách 6 s, bấm thì nói ngay;
  - không lặp lại câu;
  - ba chế độ nói và cửa sổ ngẫu nhiên khi làm việc;
  - im lặng trong trạng thái cần chú ý;
  - ban đêm không chào;
  - các mốc chăm sóc và khoảng cách 15 phút;
  - không đọc được thời gian rảnh thì không chào lại;
  - thay `{goi}`/`{Goi}`;
  - pack không có thoại thì trả `null`.
- **Kiểm nội dung:** script kiểm file thoại của Rose theo §5.8.
- **Kiểm thật trên Linux:**
  - bấm từng vùng, chạy một agent Claude thật, đổi ba chế độ nói, đổi anh/chị;
  - đặt Rose gần mép trên, mép trái, mép phải để xem bong bóng lật;
  - bong bóng không lấy focus, không chặn chuột, không bị bóng;
  - để rảnh ≥ 3 phút rồi quay lại.

  Ghi kết quả vào `docs/validation/ROSE_DIALOGUE.md`.
- **Hiệu năng:** đo PSS khi bong bóng đang hiện. Trần: tăng ≤ 40 MB so với sau Nhóm 1. CPU lúc rảnh không tăng.

## 7. Để người làm tự quyết

- Tên hàm, tệp, cách chia commit; kiểu chữ và màu bong bóng (hợp tấm nền của Rose).
- Cách gọi XScreenSaver (crate có sẵn hoặc FFI nhỏ), miễn không thêm phụ thuộc lớn.
- Phân bổ câu cụ thể trong từng khóa, miễn đạt số tối thiểu và qua cổng duyệt giọng.
