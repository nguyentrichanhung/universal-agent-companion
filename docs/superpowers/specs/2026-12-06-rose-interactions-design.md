# Thiết kế: tương tác với nhân vật và dùng hết bộ tư thế của pack (A + B)

Ngày: 06/12/2026 · Trạng thái: chờ chủ dự án duyệt · Hạn làm: khoảng 3 giờ

## 1. Mục đích

U2AC hiện chỉ dùng 18/92 tư thế của Rose. Mỗi trạng thái agent gắn đúng một ảnh. Khi người dùng bấm vào Rose thì chỉ có log `CLICK n`, không có phản ứng nào. Bản gốc dsh-whale-musume (`legacy/`) gắn được 86/92 tư thế vào sự kiện. Chủ dự án muốn đưa hai nhóm tương tác của bản gốc sang U2AC:

- **A. Phản ứng trực tiếp:** bấm theo vùng (đầu/bụng/đuôi), bấm nhanh 3 lần, ảnh "bị nhấc lên" khi kéo, menu chuột phải (cho ăn / chọc / khen).
- **B. Rose tự sống:** hoạt động lúc rảnh, ban đêm, lễ hội đúng ngày, nhiều tư thế xoay vòng cho từng trạng thái agent.

Mục tiêu đo được: Rose dùng được **tất cả tư thế không phải dạng "peek"**, tức 89/92. Ba ảnh `home-peek`, `settings-peek`, `workbench-peek` bị loại vì chỉ vẽ một phần cơ thể và có khung hình khác.

## 2. Mục tiêu, không làm, phản mục tiêu

**Mục tiêu**
- Pack tự khai báo tư thế phụ và luật tương tác. App không ghi cứng tên ảnh của Rose.
- Pack cũ như `test-pack`, hoặc manifest không có các mục mới, vẫn chạy y như hôm nay.
- Trạng thái agent luôn hiển thị đúng. Tương tác không được che trạng thái **chờ duyệt, lỗi, mất kết nối**, và không làm đổi trạng thái do Rust tính.

**Không làm trong đợt này (C và phần còn lại của bản gốc)**
- Độ thân, thành tựu, lên cấp, minigame, nhiệm vụ ngày.
- Thoại và bong bóng chữ, TTS.
- Thời tiết: bản gốc phải gọi mạng.
- Từ khóa meme: bản gốc phải đọc nội dung hội thoại.
- Tư thế theo tên lệnh: sự kiện của U2AC chỉ có `tool_category`. ADR-005 đã loại `tool_overrides` theo từ khóa.
- Quán tính khi thả: cửa sổ do hệ điều hành kéo.

**Phản mục tiêu (dù chạy được vẫn tính là hỏng)**
- Rose nhảy ảnh liên tục khi agent đang làm việc. Nguyên tắc "không làm phiền" của bản gốc: trong lúc làm việc chỉ đổi ảnh khi trạng thái đổi hoặc khi người dùng bấm.
- RAM tăng do nạp sẵn nhiều ảnh. Bộ nhớ đệm giữ nguyên 2 ảnh và chỉ nạp ảnh khi cần.
- Có thêm kết nối mạng, hoặc đọc nội dung prompt.
- Rose lấy focus, hoặc vẫn bắt chuột khi người dùng đã bật chế độ click-through.

## 3. Ràng buộc

- Kiến trúc: Rust là nơi duy nhất tính trạng thái agent (ADR-003). Pack độc lập với nhân vật (ADR-005). Schema giữ `1.0`. Các mục mới đều tùy chọn; serde không từ chối trường lạ nên app cũ vẫn đọc được manifest mới.
- An toàn pack: ảnh phụ đi qua đúng các kiểm tra đang áp cho ảnh trạng thái: đường dẫn an toàn, không symlink, tối đa 4 MiB/tệp, tổng gói tối đa 64 MiB, decode có giới hạn. Rose đủ 92 ảnh khoảng 21 MB, nằm trong giới hạn.
- Ảnh Rose không vào repo. Repo chỉ chứa manifest mẫu. `tools/install-rose-chibi.sh` chép từ máy chủ dự án.
- Cửa sổ nhân vật 320×320. Menu dùng menu hệ thống của Tauri nên không cần nới cửa sổ.

## 4. Các phương án đã cân nhắc

1. **Logic trong giao diện, ghi cứng tên ảnh của Rose.** Nhanh nhất nhưng chỉ chạy với Rose và phá nguyên tắc pack tự khai báo. Đã loại.
2. **Pack khai báo, Rust kiểm tra, giao diện chọn ảnh.** **Chủ dự án chọn phương án này.** Tương tác chỉ đổi ảnh, không đổi trạng thái agent, nên để giao diện chọn: phản hồi nhanh, logic chọn là hàm thuần và test được bằng vitest.
3. **Pack khai báo, Rust chọn ảnh và gửi kèm snapshot.** Mỗi lần bấm phải đi vòng qua IPC, Rust phải giữ đồng hồ cho bộ ảnh lúc rảnh. Phức tạp hơn và rủi ro trễ hạn 3 giờ. Không chọn.

## 5. Thiết kế

### 5.1 Manifest v1: hai mục tùy chọn mới

```jsonc
"poses": {                       // tư thế phụ: id → ảnh
  "react-head": { "asset": "assets/generated/dsh-whale-state-react-head.webp", "animation": "react-soft" }
},
"interactions": {
  "zones": [                     // toạ độ chuẩn hoá 0..1 trên canvas; vùng đầu tiên khớp sẽ thắng
    { "id": "head",  "x0": 0.2, "y0": 0,    "x1": 0.8, "y1": 0.45, "poses": ["react-head", "blush"] },
    { "id": "belly", "x0": 0.18,"y0": 0.45, "x1": 0.82,"y1": 0.78, "poses": ["react-belly"] },
    { "id": "tail",  "x0": 0,   "y0": 0.78, "x1": 1,   "y1": 1,    "poses": ["react-tail"] }
  ],
  "busy_click": ["work-pat", "work-ram"],   // bấm khi agent đang làm việc
  "burst": { "poses": ["star"] },            // bấm 3 lần trong 1,2 s
  "drag": "pick-up",
  "menu": [ { "id": "feed", "label": "Cho ăn", "poses": ["eat", "daily-eat"] } ],
  "idle": [ { "pose": "daily-coffee" }, { "pose": "weather-snow", "months": [12, 1, 2] } ],
  "night": ["night", "daily-pajama"],        // 23:00–05:59 khi agent rảnh
  "calendar": [ { "date": "12-25", "poses": ["festival-christmas"] },
                { "date": "2027-02-06", "poses": ["festival-spring"] } ],
  "variants": { "completed": ["work-celebrate", "celebrate", "meme-yes"] }
}
```

- Mọi tên tư thế trong `interactions` phải có trong `poses` hoặc là tên tư thế của một ảnh trạng thái. Luật đơn giản nhất: dùng id trong `poses`. Ảnh trạng thái nào cần dùng lại thì cũng khai trong `poses`.
- `variants` chỉ nhận tên trạng thái hợp lệ. Ảnh của chính trạng thái đó luôn nằm trong vòng xoay.
- `menu` tối đa 6 mục, nhãn tối đa 24 ký tự. Pack tự cung cấp nhãn; nhãn của Rose viết bằng tiếng Việt.
- Giới hạn chống pack xấu (có test): tối đa 128 `poses`, 16 vùng bấm, 64 mục trong mỗi danh sách, `date` có dạng `MM-DD` hoặc `YYYY-MM-DD` và là ngày hợp lệ.
- Lỗi validate báo bằng tiếng Việt và chỉ rõ đường dẫn tới trường lỗi, giống các lỗi hiện có.

### 5.2 Rust (`crates/character-pack`, `apps/desktop/src-tauri`)

- Đọc và kiểm hai mục trên. Ảnh của `poses` được kiểm tra như ảnh trạng thái (`check_assets`, `validate_dir`, cài nguyên tử) và có URL giống ảnh trạng thái.
- `PackView` thêm `poses: {id → {asset_url, animation}}` và `interactions` (rỗng nếu pack không khai báo). Cập nhật `schemas/pack-view.v1.schema.json` và `schemas/character-pack.v1.schema.json`.
- Thêm lệnh `show_pose_menu` (chỉ cửa sổ `main`): bung menu hệ thống theo `interactions.menu`. Khi người dùng chọn một mục, Rust gửi sự kiện `u2ac://pose-menu {id}` sang cửa sổ `main`. Thêm mục cố định "Về chỗ cũ"? Không làm đợt này.
- `report_click` giữ nguyên, vẫn ghi log để công cụ kiểm hiện có không vỡ.

### 5.3 Giao diện (`packages/character-engine`, `apps/desktop/src/overlay.ts`)

Hàm thuần `choosePose(input) → { asset, animation, reason }`. Thứ tự ưu tiên từ cao xuống thấp:

1. Trạng thái agent là `waiting`, `error` hoặc `disconnected`: luôn dùng ảnh trạng thái, kể cả đang kéo hay vừa bấm.
2. Đang kéo cửa sổ: dùng `drag`.
3. Phản ứng vừa xảy ra (bấm vùng, bấm 3 lần, chọn menu): hiện **2,6 s**.
4. Agent rảnh (`idle`, `sleeping`, `greet`):
   - nếu hôm nay là ngày lễ thì dùng `calendar`;
   - nếu là giờ đêm thì dùng `night`;
   - nếu đã rảnh **≥ 60 s** thì chọn một ảnh trong `idle` (lọc theo `months`), giữ **8 s**, rồi về ảnh trạng thái. Lần đổi kế tiếp sau ngẫu nhiên **45–90 s**.
5. Còn lại: dùng một biến thể của trạng thái hiện tại. Biến thể được chọn ngẫu nhiên **một lần mỗi khi vào trạng thái** và giữ nguyên tới khi trạng thái đổi, để không nhảy ảnh khi đang làm việc.

Hàm nhận `now` và `rng` từ ngoài vào, nên test được mà không cần đồng hồ thật. `overlay.ts` chỉ làm các việc sau:
- tính vùng bấm từ toạ độ chuột so với khung ảnh: ảnh vuông, canh giữa đáy theo `anchor`;
- đếm số lần bấm;
- bắt `contextmenu` rồi gọi `show_pose_menu`;
- theo dõi kéo: bắt đầu khi `start_drag`; kết thúc khi có `pointerup`, `blur` hoặc sau tối đa 10 s;
- chạy hẹn giờ cho ảnh lúc rảnh. Hẹn giờ dừng khi cửa sổ ẩn, giống cơ chế dừng animation hiện có.

Bấm khi agent đang làm việc dùng `busy_click`, không dùng ảnh vùng. Pack không có `interactions` thì `choosePose` trả đúng ảnh trạng thái như hôm nay.

Giảm chuyển động (`reduced_motion`): vẫn đổi ảnh, nhưng animation luôn là `none`.

### 5.4 Pack Rose

- `schemas/examples/rose-chibi.manifest.v1.json`: thêm `poses` cho 89 ảnh không phải dạng peek, và bảng `interactions` chia các ảnh theo nhóm A và B. Có test đếm số ảnh dùng được: **89**.
- `tools/install-rose-chibi.sh` chép tất cả ảnh mà manifest tham chiếu. Script đã đọc tập ảnh từ manifest, chỉ cần gộp thêm ảnh của `poses`.

Phân bổ dự kiến (người làm có thể chỉnh, miễn đủ 89 và hợp nghĩa):

| Nhóm | Tư thế |
|---|---|
| Vùng bấm | đầu: react-head, blush, wink · bụng: react-belly · đuôi: react-tail, tail-swing |
| Bấm lúc agent làm việc | work-pat, work-ram |
| Bấm 3 lần | star, meme-kyun, meme-heart |
| Kéo | pick-up |
| Menu | Cho ăn: eat, daily-eat · Chọc: angry, meme-no · Khen: meme-wakuwaku, bold |
| Lúc rảnh | daily-coffee/cooking/fishing/gaming/painting/picnic/shower/stretch, cool-shades, meme-smug, meme-music, meme-doge, meme-ojisan, meme-peace, sweep, teasing, game-cheat, weather-umbrella, weather-rain-happy, weather-thunder; theo mùa: weather-snow, weather-cold (tháng 12–2), daily-melt (tháng 6–8) |
| Đêm | night, daily-pajama, work-sleep |
| Lễ | 12-25 christmas, 10-31 halloween, 02-14 valentine, Tết và Trung thu 2026–2028 theo ngày dương lịch cụ thể |
| Biến thể trạng thái | completed: work-celebrate, celebrate, daily-done, meme-yes, levelup, achievement, game-win, game-happy · interrupted: meme-sike, meme-broke, meme-cry, meme-shock, meme-smile-pain, game-lose, meme-omg · processing: game-think · working: work-slack, work-slack-phone, work-meeting, work-deadline, tool · reading: curious · unknown: abstract · greet: idle-cute |
| Thêm vào menu "Chọc" và lúc rảnh | Chọc: waiting (mặt toát mồ hôi) · lúc rảnh: balance-low |

`waiting`, `error`, `disconnected` **không có biến thể** (xem 5.5), nên các ảnh vốn định cho chúng được chuyển sang `interrupted`, menu hoặc lúc rảnh để vẫn đủ 89.

### 5.5 Các quyết định sau vòng rà (quyết định của người viết, chủ dự án xem lại)

- **Trạng thái cần chú ý giữ một ảnh.** `waiting`, `error`, `disconnected` luôn hiện ảnh trạng thái chính; validate từ chối `variants` cho ba trạng thái này. Huy hiệu giữ logic hiện tại. Lý do: nhìn là biết ngay cần duyệt hay có lỗi.
- **Chỉ áp dụng cho snapshot `live`.** Với `preview` và `demo`, `choosePose` trả đúng ảnh trạng thái, không biến thể, không ảnh lúc rảnh, lễ hay đêm, để cửa sổ xem trước phản ánh đúng pack.
- **Menu chuột phải:** thử menu bật lên của Tauri trên cửa sổ `main`. Nếu trên Linux X11 menu không mở được hoặc lấy focus kéo dài sau khi đóng, chuyển các mục sang submenu "Tương tác" trong menu khay (tray) và bỏ chuột phải. Focus chỉ trong lúc menu đang mở thì chấp nhận được, vì người dùng chủ động mở.
- **Chi phí validate:** giữ nguyên quy tắc decode đầy đủ mọi ảnh khi nạp gói, vì đây là luật an toàn đã duyệt. Đo thời gian nạp Rose 92 ảnh và ghi vào báo cáo kiểm. Nếu vượt 2 s, báo lại chủ dự án chứ không tự đổi luật.
- **Thứ tự cắt nếu thiếu giờ** (cắt cái đầu tiên trước): (1) ảnh chụp kiểm trên Linux, thay bằng log kiểm; (2) lọc theo tháng; (3) lịch lễ; (4) menu chuột phải. Lõi là các phần luôn giữ: schema, validate, `choosePose`, vùng bấm, bấm 3 lần, kéo, ảnh lúc rảnh, đêm, biến thể, manifest 89 ảnh, script cài.

## 6. Kiểm chứng

- `cargo test` cho manifest: pack thiếu hai mục mới vẫn hợp lệ; tên tư thế không tồn tại bị báo lỗi; đường dẫn không an toàn bị báo lỗi; vượt giới hạn bị báo lỗi; ngày sai bị báo lỗi; manifest Rose mẫu dùng đủ 89 ảnh.
- vitest cho `choosePose`: thứ tự ưu tiên; biến thể đứng yên trong một trạng thái; hẹn giờ lúc rảnh; ngày lễ và ban đêm; lọc theo tháng; pack không khai báo thì giữ nguyên hành vi cũ.
- Chạy toàn bộ test hiện có: cargo, vitest, typecheck.
- Kiểm thật trên Linux (màn hình `:0`): cài Rose bằng script, bấm từng vùng, bấm 3 lần, kéo, mở menu, chạy agent Claude. Chụp ảnh vào `docs/validation/`. Kiểm trên Mac để chủ dự án làm, vì Mac có thể đang offline.

## 7. Để người làm tự quyết

- Tên hàm và tệp; cách chia commit.
- Hiệu ứng nhỏ khi bấm, nếu chỉ dùng animation sẵn có `react-soft` / `hop-soft`.
- Điều chỉnh bảng phân bổ ở mục 5.4 sau khi xem ảnh thật.
