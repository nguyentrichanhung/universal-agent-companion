# Thiết kế: gắn bó và minigame của Rose (Nhóm 3)

Ngày: 07/12/2026 · Trạng thái: chờ chủ dự án duyệt · Phụ thuộc: Nhóm 1, Nhóm 2

## 1. Mục đích

Rose là nhân vật để chơi hằng ngày. Bản gốc có:
- chỉ số tâm trạng, độ thân, độ no;
- cấp độ thân thiết, có mở khóa;
- nhiệm vụ ngày và bảng điểm danh tuần;
- 45 thành tựu, nhật ký trưởng thành;
- 3 minigame;
- xuất/nhập dữ liệu.

Nhóm 3 đưa toàn bộ phần này sang U2AC. Chủ dự án chọn để chỉ số **giảm giống bản gốc**: độ no giảm 0,15/phút, và khi tâm trạng thấp thì Rose nói giọng buồn.

## 2. Mục tiêu, không làm, phản mục tiêu

**Mục tiêu**
- Có chỉ số, cấp độ, nhiệm vụ, điểm danh, thành tựu, nhật ký, 3 minigame và mã lưu. Hành vi bám sát bản gốc, chỉ đổi những chỗ ghi trong §5.
- Mọi dữ liệu nằm cục bộ. Chỉ đếm số lần, không bao giờ lưu nội dung.
- Có cửa sổ "Sổ tay Rose" chứa toàn bộ giao diện của nhóm này.

**Không làm**
- Đồng bộ đám mây, bảng xếp hạng, mua bán.
- Thành tựu "số dư DeepSeek" của bản gốc, vì không có tương đương.
- Thành tựu cần đọc prompt ("Cảm ơn", "Bậc thầy từ khóa"). Thuộc Nhóm 4; Nhóm 3 chỉ chừa id, và hai thành tựu này ẩn khi tính năng Nhóm 4 tắt.

**Phản mục tiêu**
- Thông báo hay bong bóng về chỉ số, cấp độ, thành tựu chen vào khi agent đang chờ duyệt, lỗi hoặc mất kết nối.
- Có thông báo hệ thống hay cửa sổ bật lên để "đòi" người dùng chăm Rose. Rose chỉ buồn trong câu thoại và tư thế.
- Mất dữ liệu khi app crash hoặc mất điện, hoặc file hỏng làm app không mở được.
- Cửa sổ Sổ tay tốn RAM khi đang đóng.
- Spam bấm để cày điểm.

## 3. Ràng buộc

- ADR-003: Rust giữ dữ liệu và tính toán; giao diện chỉ hiển thị và gửi sự kiện tương tác. ADR-005: pack không ghi cứng trong app.
- Prefs và dữ liệu nằm trong thư mục dữ liệu user. File có quyền 0600, thư mục 0700, giống `prefs.rs`.
- Linux: cửa sổ Sổ tay là cửa sổ thường, có viền và nền đặc, nên không bị lỗi bóng.
- Cửa sổ mới `notebook` phải được thêm vào `apps/desktop/src-tauri/capabilities/default.json`, hiện chỉ có `main`, `preview`, `notice`. Chỉ cấp cho nó những lệnh nó cần.
- `name` của Rose trong manifest là "U2AC Rose Chibi", quá dài để chèn vào tên thành tựu. Manifest thêm trường tùy chọn `display_name` (tối đa 24 ký tự; không khai thì dùng `name`). Với Rose là "Rose". *(Quyết định của người viết.)*

## 4. Các cách đã xét (chủ dự án đồng ý cách được chọn)

- **Rust giữ dữ liệu trong `growth.json`; Sổ tay là cửa sổ tạo khi mở, hủy khi đóng; minigame nằm trong Sổ tay.** **Đã chọn.** Rust thấy mọi sự kiện agent kể cả khi Rose ẩn. Dữ liệu bền. Chỉ tốn RAM khi mở.
- Lưu bằng localStorage như bản gốc. Dễ mất dữ liệu, và đếm thiếu khi cửa sổ ẩn. Loại.
- Mỗi minigame một cửa sổ riêng. Tốn hơn, không được gì thêm. Loại.

## 5. Thiết kế

### 5.1 Dữ liệu (`apps/desktop/src-tauri/src/growth/`, logic thuần ở `crates/companion-core` hoặc crate mới `growth`)

`growth.json` có `schema_version: 1` và các trường:

| Nhóm | Trường |
|---|---|
| Chỉ số | `mood` (0–100, mặc định 70), `affinity` (0–10000), `satiety` (0–100, mặc định 80), `level` |
| Điểm danh | `last_signin`, `signin_streak`, `week { week, days[], rewarded1, rewarded3, rewarded7 }` |
| Nhiệm vụ | `quests { day, slots[3] { id, progress, claimed } }` |
| Thành tựu | `achievements[]` (id + thời điểm) |
| Bộ đếm | `pats`, `feeds`, `prompts`, `tools_by_category`, `code_edits`, `successes`, `failures`, `night_tools`, `games_*`, `best_scores` |
| Nhật ký | `journal[]`, tối đa 50 mục, Sổ tay hiện 12 mục mới nhất |
| Khác | `first_seen`, `companion_ms` (thời gian app chạy và Rose đang hiện), `rewarded_rounds { day, count }`, `nickname` (tên riêng, tối đa 24 ký tự) |

**Ghi file**
- Ghi nguyên tử (file tạm, fsync, rename). Gom ghi tối đa 1 lần mỗi 10 s, và ghi khi thoát.
- Không ghi được thì giữ dữ liệu trong RAM, báo một lần trên khay, rồi thử lại.

**File hỏng hoặc khác phiên bản**
- Đổi tên thành `growth.corrupt-<thời điểm>.json`, rồi bắt đầu dữ liệu mới.
- Nhật ký ghi lại sự cố này, và Sổ tay hiện một dòng báo.
- Không bao giờ crash vì file hỏng.

### 5.2 Công thức (giữ đúng bản gốc `legacy/assets/whale-moe-core.js` `computeGrowth`)

| Sự kiện | Tâm trạng | Độ thân | Độ no |
|---|---|---|---|
| vỗ đầu (`click.head`) | +4 | +2 | |
| bụng / đuôi | +3 / +2 | +2 / +3 | |
| chọc (menu có `growth: "poke"`) | −6 | | |
| cho ăn (`growth: "feed"`) | +3 | +5 | +30 |
| khen (`growth: "praise"`) | +5 | +8 | |
| bấm 3 lần | +10 | +10 | |
| agent xong việc / lỗi | +3 / −5 | | |
| điểm danh | +5 | | |
| nhiệm vụ / đủ 3 nhiệm vụ / mốc tuần | +2 / +5 / +5 | +8 / +20 / +30 | |
| minigame thắng / hòa / thua / kỷ lục | +8 / +2 / −3 / 0 | +12 / +3 / 0 / +5 | |
| mỗi phút app chạy | | | −0,15 |

- Cấp độ = `floor(affinity / 500) + 1`.
- Độ no chỉ giảm khi app đang chạy. Tắt máy không làm Rose đói. *(Quyết định của người viết: bản gốc cũng chỉ giảm khi trang đang mở.)*
- Mức tâm trạng: `< 40` là thấp, `40–69` là vừa, `≥ 70` là cao.
- Chặn cày điểm: mỗi loại bấm cộng điểm tối đa 1 lần mỗi 2 s. Bấm nhanh vẫn có phản ứng và hạt, chỉ không cộng điểm. Bản gốc cũng làm vậy.
- Menu dùng trường tùy chọn mới `growth: "feed" | "poke" | "praise"` trong `interactions.menu`, để app không ghi cứng id menu của Rose. Manifest Rose mẫu: `feed` → `feed`, `poke` → `poke`, `praise` → `praise`.
- Điểm bấm vùng dùng bảng trên theo id vùng `head`/`belly`/`tail`. Vùng có id khác tính như vỗ đầu. *(Quyết định của người viết.)*

### 5.3 Nguồn sự kiện

- **Sự kiện agent:** Rust đếm trực tiếp từ `AgentEvent` đã được chấp nhận, không qua giao diện:
  - `turn.started` là một lượt prompt;
  - `tool.started` được đếm theo `tool_category`;
  - "xong việc" là `turn.completed`, "lỗi" là `turn.failed`; `turn.interrupted` không tính;
  - sự kiện lặp lại (cùng `event_id`) chỉ đếm một lần;
  - công cụ chạy trong khoảng 22:00–05:59.
- **Sự kiện tương tác:** cửa sổ `main` gọi lệnh `growth_event { kind }`. `kind` chỉ được là `click.<zone>`, `burst`, `menu.<growth>`, `drag`, `dock`. Rust tự áp giới hạn 2 s.
- **Sự kiện từ Sổ tay:** cửa sổ `notebook` gọi `signin`, `claim_quest`, `game_result`, `export`, `import`, `reset`. Mỗi lệnh chỉ nhận đúng nhãn cửa sổ của mình.
- Rust gửi sự kiện `u2ac://growth` (chỉ số rút gọn, mức tâm trạng, cấp độ, các thứ vừa mở khóa) cho `main` và `notebook`.

### 5.4 Nhiệm vụ, điểm danh, mốc thân thiết

**Nhiệm vụ**
- Kho nhiệm vụ:
  - điểm danh (luôn có);
  - 5 lượt prompt;
  - 1 lần agent xong việc;
  - vỗ 3 lần;
  - 3 lần dùng công cụ;
  - cho ăn 1 lần.
- Mỗi ngày (theo giờ máy) có 3 ô: ô điểm danh cộng 2 nhiệm vụ ngẫu nhiên. Nhận thưởng bằng nút trong Sổ tay.

**Điểm danh**
- Bảng 7 ô theo tuần, tuần bắt đầu từ thứ Hai. Có thưởng ở mốc 1, 3 và 7 ngày.
- Điểm danh bằng nút trong Sổ tay. Mỗi ngày, lần đầu người dùng bấm vào Rose cũng tự điểm danh.

**Mốc thân thiết**
- Pack khai trong `interactions.bond`:

  ```jsonc
  "bond": { "3": { "idle": ["..."] }, "5": { "title": "Người giữ hoa hồng" }, "7": { "egg": "..." } }
  ```

  Giá trị trên chỉ là ví dụ. Tên danh hiệu và tư thế của Rose chọn khi viết manifest.
- Lv3 thêm tư thế vào danh sách lúc rảnh. Lv5 có danh hiệu hiện trong Sổ tay. Lv7 có "trứng phục sinh": một lần mỗi ngày, bấm 3 lần sẽ ra tư thế và câu đặc biệt.

### 5.5 Thành tựu

- Có 45 thành tựu, đánh số theo bản gốc. Các thành tựu đổi nghĩa như sau:
  - "tin nhắn" đổi thành "lượt prompt";
  - "khối code/terminal" đổi thành `code_edit` hoặc `shell`;
  - "số dư thấp" thay bằng "Nấp cạnh lần đầu" (dùng chức năng của Nhóm 1).
- Danh sách id, tên và mô tả tiếng Việt nằm trong app, vì đây là thành tựu về cách người dùng ở cùng companion. Chữ "Rose" trong tên lấy từ `display_name` của pack.
- `thanks` và `keyword-master` chỉ hiện khi Nhóm 4 bật đọc chủ đề prompt.
- Khi mở khóa: thêm một dòng nhật ký, Rose hiện tư thế `growth.achievement` của pack nếu có, và nói câu `growth.achievement`. Cả hai bị hoãn tới khi agent hết ở trạng thái cần chú ý.

### 5.6 Thoại và tư thế theo chỉ số (nối với Nhóm 2)

- Câu thoại dùng `when` có thể đặt `mood: "low" | "mid" | "high"`, `bond_min: n`, `satiety_below: n`. Khi chọn câu, `SpeechDirector` ưu tiên các câu khớp điều kiện.
- Thêm các khóa thoại:
  - `growth.levelup`, `growth.achievement`, `growth.signin`, `growth.quest`;
  - `growth.hungry` (độ no < 30, tối đa 1 lần mỗi giờ, chỉ khi rảnh);
  - `game.win/draw/lose/start`.
- Rose cần thêm khoảng 60 câu cho các khóa này.
- Pack có thể khai `interactions.growth_poses { levelup, achievement, hungry, game_win, game_lose }`. Với Rose: `levelup`, `achievement`, `daily-eat`, `game-win`, `game-lose`.

### 5.7 Cửa sổ "Sổ tay Rose"

**Mở và đóng**
- Mở từ khay, hoặc từ mục cố định "Sổ tay" mà app gắn vào cuối menu chuột phải. Đây là mục của app, không thuộc pack.
- Cửa sổ thường, có viền, kích thước 760×560 logic. Mở lần hai thì chỉ đưa cửa sổ lên trước.
- Đóng thì hủy cửa sổ. Trước khi thêm cửa sổ này, kiểm tra app vẫn chạy tiếp khi đóng một cửa sổ con.

**Các tab**
1. **Tổng quan:** ảnh Rose theo tâm trạng; ba thanh chỉ số; cấp độ, danh hiệu, thời gian ở cùng; bảng điểm danh tuần.
2. **Nhiệm vụ:** 3 ô, tiến độ và nút nhận thưởng.
3. **Thành tựu:** lưới 45 ô. Ô đã mở hiện rõ, ô chưa mở mờ đi, kèm mô tả.
4. **Nhật ký:** 12 mục mới nhất.
5. **Trò chơi:** 3 minigame (§5.8).
6. **Cài đặt:**
   - tên riêng (`nickname`, dùng cho `{ten}` ở Nhóm 2);
   - xuất/nhập mã lưu;
   - đặt lại dữ liệu, có xác nhận hai bước;
   - các công tắc tính năng Nhóm 4.

**Yêu cầu chung**
- Dùng được hoàn toàn bằng bàn phím: Tab, Enter, mũi tên trong lưới.
- Chữ tiếng Việt, tương phản đạt WCAG AA.

### 5.8 Minigame

Hằng số lấy đúng `GAME`, `CATCH`, `MEMORY` của bản gốc.

| Trò | Luật |
|---|---|
| **Bong bóng** | Lưới 4×4, 30 s. Có bong bóng thường, sao, bom. Chuỗi liên tiếp nhân tối đa ×10. Thắng ≥ 300, hòa ≥ 150. |
| **Hứng bánh** | 30 s. Rổ điều khiển bằng chuột hoặc phím trái/phải. Bánh +10, sao +30, bom −20. |
| **Lật hình** | Lưới 4×4, 8 cặp, 60 s. Mặt bài là 16 tư thế pack khai trong `interactions.games.memory_faces`; pack khai thiếu 8 tư thế thì trò này ẩn. |

- Ba trò dùng chung **3 lượt có thưởng mỗi ngày**. Hết lượt vẫn chơi được nhưng không nhận thưởng.
- Đồ vật trong game vẽ bằng SVG của app. Ảnh Rose trong game là ảnh của pack.
- Giảm chuyển động: Bong bóng và Hứng bánh chạy chậm lại 30%, không có hạt. Lật hình giữ nguyên.
- Cửa sổ mất focus thì game tạm dừng. Kết quả chỉ gửi về Rust khi ván kết thúc. Rust kiểm điểm nằm trong khoảng hợp lý của từng trò trước khi cộng.

### 5.9 Mã lưu (xuất/nhập)

- **Xuất:** chuỗi văn bản gồm tiền tố `U2AC1-`, base64url của JSON (chỉ dữ liệu §5.1, bỏ vị trí cửa sổ và prefs) và checksum SHA-256 rút gọn. Người dùng chép chuỗi này.
- **Nhập:**
  - kiểm tiền tố, checksum và kích thước (≤ 64 KiB);
  - kiểm từng trường theo giới hạn của §5.1;
  - hiện tóm tắt (cấp, số thành tựu, ngày bắt đầu) và hỏi xác nhận;
  - sao lưu `growth.json` cũ thành `growth.before-import-<thời điểm>.json` rồi mới ghi.

## 6. Kiểm chứng

- **cargo:**
  - công thức của mọi sự kiện, so với bảng bản gốc;
  - cấp độ, giới hạn chỉ số;
  - độ no giảm theo thời gian chạy;
  - giới hạn 2 s;
  - làm mới nhiệm vụ khi qua ngày, bảng tuần qua tuần mới, mốc 1/3/7;
  - đủ 45 thành tựu và điều kiện từng cái;
  - ghi nguyên tử; file hỏng bị đổi tên và app không crash;
  - mã lưu: xuất rồi nhập ra đúng dữ liệu; checksum sai, quá lớn hoặc trường vượt giới hạn đều bị từ chối;
  - lệnh từ sai cửa sổ bị từ chối;
  - kiểm điểm game.
- **vitest:** logic thuần của ba minigame (lượt chơi, điểm, chuỗi, kết thúc); chọn câu theo `when`; Sổ tay hiển thị đúng dữ liệu mẫu.
- **Kiểm thật trên Linux:**
  - chơi đủ 3 trò bằng chuột và bằng bàn phím;
  - nhận nhiệm vụ, điểm danh, mở khóa một thành tựu;
  - xuất mã lưu, đặt lại dữ liệu, nhập lại mã;
  - tắt app giữa chừng, mở lại thì dữ liệu còn;
  - làm hỏng `growth.json` bằng tay thì app vẫn mở được.

  Ghi vào `docs/validation/ROSE_GROWTH.md`.
- **Hiệu năng:** khi Sổ tay đóng, PSS lúc rảnh tăng ≤ 5 MB. Khi Sổ tay mở, tăng ≤ 80 MB. Đóng Sổ tay thì RAM trở về gần mức trước, chênh ≤ 10 MB sau 30 s.

## 7. Để người làm tự quyết

- Đặt logic ở crate mới hay ở `companion-core`; tên tệp; cách chia commit.
- Giao diện Sổ tay: bố cục, màu (hợp tông Rose, không tím, không gradient), biểu tượng thành tựu (SVG, không emoji).
- Tên tiếng Việt của từng thành tựu, miễn đúng nghĩa và đủ 45.
