# Thiết kế: tính năng mở rộng của Rose (Nhóm 4)

Ngày: 07/12/2026 · Trạng thái: chờ chủ dự án duyệt · Phụ thuộc: Nhóm 1, 2, 3

## 1. Mục đích

Bốn chức năng của bản gốc trái với luật hiện tại của U2AC: không mạng, không đọc nội dung, và ADR-005 không phân loại theo từ khóa. Chủ dự án đã quyết định **cho phép cả bốn, mỗi chức năng một công tắc, tắt mặc định**, chỉ bật khi người dùng tự bật:

1. **Thời tiết qua mạng:** gọi Open-Meteo theo thành phố người dùng nhập.
2. **Đọc chủ đề prompt:** đọc prompt ngay trên máy, chỉ rút ra mã chủ đề và từ khóa meme, rồi bỏ nội dung.
3. **Phân loại lệnh shell:** nhận ra lệnh review, deploy, debug để có tư thế riêng.
4. **Đọc thoại thành tiếng:** giọng thu sẵn bằng OmniVoice, đóng trong pack, phát cục bộ.

## 2. Mục tiêu, không làm, phản mục tiêu

**Mục tiêu**
- Bốn công tắc độc lập trong Sổ tay → Cài đặt và trong khay → "Tính năng mở rộng". Lần đầu bật mỗi công tắc, app hiện một hộp xác nhận nói rõ đọc gì, gửi gì, đi đâu.
- Khi công tắc tắt, hành vi giống hệt lúc chưa có chức năng đó. Với mục 2 và 3, bộ phân loại không chạy, và output của hook giống hệt từng byte so với bản 1.1.
- **Lời hứa chính xác về nội dung.** Hôm nay `u2ac-hook` đã đọc và parse toàn bộ JSON của hook, gồm cả `prompt` và `tool_input`, để lấy tên công cụ (`crates/hook-bridge/src/bin/u2ac-hook.rs`), rồi bỏ phần còn lại. Vì vậy lời hứa là: nội dung chỉ được xem trong bộ nhớ của tiến trình hook, không bao giờ được lưu, ghi log hay gửi đi. Khi tắt công tắc, nội dung không được phân loại. Hộp xác nhận và ADR-008 dùng đúng câu này, không hứa "không đọc". *(Quyết định của người viết; khớp với lựa chọn "chỉ rút ra chủ đề, không lưu nội dung" của chủ dự án.)*

**Không làm**
- Gửi nội dung prompt hay lệnh ra ngoài máy, dưới bất kỳ hình thức nào.
- Dùng LLM để phân loại.
- Hiệu ứng thời tiết phủ toàn màn hình: trên Linux sẽ dính lỗi bóng WebKitGTK. Hiệu ứng chỉ nằm trong khung Rose.
- Sinh giọng đọc lúc chạy (TTS trực tiếp).

**Phản mục tiêu**
- Nội dung prompt hoặc lệnh bị lưu, ghi log, nằm trong sự kiện, crash dump hay báo cáo.
- Có kết nối mạng khi công tắc thời tiết tắt, hoặc gửi dữ liệu nào khác ngoài tên thành phố hay tọa độ.
- Hook chậm đi thấy được: phân loại thêm quá 2 ms ở p95. Hoặc hook không còn fail-open.
- App cũ nhận sự kiện có trường mới và từ chối nó (`deny_unknown_fields`), làm mất trạng thái.
- Rose phát tiếng khi người dùng không bật, khi đang Im lặng, hoặc khi agent cần chú ý.

## 3. Ràng buộc

- ADR-002 (giao diện sự kiện, hiện cấm xem nội dung), ADR-003, ADR-005 phải được sửa bằng một ADR mới, **ADR-008 "Tính năng mở rộng tùy chọn"**. ADR-008 ghi lại quyết định của chủ dự án và các giới hạn ở tài liệu này.
- `Payload` đang dùng `deny_unknown_fields`, nên không được tự ý thêm trường. Phải nâng phiên bản schema (§5.1).
- Hook-bridge là tiến trình ngắn, fail-open. Mọi lỗi trong phần mới phải bỏ qua phần mới, không bao giờ làm hỏng sự kiện chính.
- Pack tối đa 64 MiB. Ảnh Rose khoảng 21 MB.

## 4. Các cách đã xét (chủ dự án đồng ý cách được chọn)

- **Phân loại trong tiến trình hook, chỉ gửi mã; công tắc kiểm tại hook.** **Đã chọn.** Nội dung không bao giờ rời tiến trình hook. Khi tắt thì không phân loại. Hàm phân loại nằm trong `crates/event-protocol`, cạnh `normalize()` và `tool_category()`. Chỉ binary `u2ac-hook` gọi nó với dữ liệu thô.
- Gửi nội dung sang app rồi app phân loại. Nội dung đi qua socket và bộ nhớ app, rủi ro lộ. Loại.
- **Thời tiết: Rust gọi Open-Meteo, hiệu ứng trong khung Rose.** **Đã chọn.** Hiệu ứng toàn màn hình bị loại vì lỗi bóng trên Linux.
- **Giọng: thu sẵn bằng OmniVoice, đóng vào pack.** **Đã chọn.** Không tốn CPU lúc chạy, giọng hay. Giọng hệ điều hành nghe máy; TTS trực tiếp thì nặng.

## 5. Thiết kế

### 5.1 Công tắc và giao thức sự kiện

- App ghi `features.json` (quyền 0600) vào **cùng thư mục với socket** (`socket_path()` trong `crates/event-protocol/src/socket.rs`). Đây là nơi duy nhất hook biết, và đã được kiểm là 0700, đúng chủ. Thư mục này mất khi khởi động lại máy, nhưng thiếu file thì coi như tắt, và app ghi lại file mỗi lần khởi động từ prefs:

  ```json
  { "schema_version": 1, "prompt_topics": false, "shell_kinds": false }
  ```

  Thời tiết và giọng đọc chỉ nằm trong prefs của app, vì hook-bridge không cần biết.
- Hook-bridge đọc file này mỗi lần chạy. Thiếu file, file sai hoặc lỗi đọc đều coi như tắt.
- Schema sự kiện **1.2**: `Payload` thêm hai trường tùy chọn:

  ```rust
  topic: Option<Topic>,       // code | bug | deploy | data | write | research | general
  keywords: Vec<Keyword>,     // tối đa 3
  tool_kind: Option<ToolKind> // review | deploy | debug
  ```

  App mới đọc được cả 1.0, 1.1 và 1.2. Những chỗ phải sửa cùng lúc:
  - `validate()` (chỉ nhận "1.0" | "1.1");
  - luật `session_label` chỉ được có khi phiên bản đúng "1.1": phải thành ≥ 1.1;
  - phiên bản ghi cứng "1.1" trong `normalize.rs`;
  - enum của `schemas/agent-event.v1.schema.json`;
  - test schema và normalize.

  Trường mới có `#[serde(default, skip_serializing_if = ...)]`, để khi công tắc tắt, output vẫn là 1.1 và giống hệt từng byte.
- **Tương thích:** chỉ app mới ghi `features.json`. Hook chỉ gắn các trường mới khi file nói "bật", và lúc đó gửi `schema_version: "1.2"`.
- Hook được `u2ac-setup install` chép riêng vào plugin của provider, nên nâng cấp `.deb` mà không chạy lại setup thì hook cũ vẫn chạy. Hook cũ không biết công tắc nên chỉ không có tính năng mới; không mất gì.
- Trường hợp ngược lại: hạ cấp app mà vẫn giữ hook mới, và công tắc đang bật, thì app cũ từ chối sự kiện 1.2. Xử lý theo tiền lệ ADR-007: hạ cấp thì phải chạy lại `u2ac-setup install` của bản cũ. Ghi vào ADR-008 và hướng dẫn gỡ/hạ cấp trong `docs/INSTALL.md`. *(Quyết định của người viết.)*

### 5.2 Đọc chủ đề prompt (hook-bridge)

- Chỉ phân loại trường `prompt` của `UserPromptSubmit`; Claude và Codex đều dùng sự kiện này, và nó thành `turn.started`. Chỉ xét 4 KiB đầu.
- Hàm thuần `classify_prompt(&str) -> (Option<Topic>, Vec<Keyword>)`:
  - danh sách từ tiếng Việt (có và không dấu) và tiếng Anh, so khớp theo từ, không phân biệt hoa thường;
  - chuyển ý các chủ đề của bản gốc (`TASK_TOPICS`) và 13 từ khóa meme (`KEYWORDS`): `thanks`, `tired`, `hungry`, `goodnight`, `cheer`, `help`, `praise`, `hug`, `cute`, `morning`, `worker`, `slack`, cộng các meme còn lại của bản gốc.
- Chuỗi prompt chỉ sống trong hàm. Không log, không đưa vào lỗi, không đưa vào panic message.
- Có test bảo đảm output (JSON gửi đi) không chứa bất kỳ đoạn nào của prompt.
- **App dùng kết quả để:**
  - chọn câu `work.thinking` và `work.tool.*` có `when.topic` khớp; không có thì dùng câu chung;
  - với từ khóa: Rose hiện mặt meme (pack khai trong `interactions.keyword_poses`) và nói câu `keyword.<id>`. Đây là một phản ứng 2,6 s, tối đa 1 lần mỗi 2 phút, không bao giờ trong trạng thái cần chú ý;
  - bật thành tựu `thanks` và `keyword-master` của Nhóm 3. `thanks` cũng cộng điểm như bản gốc: tâm trạng +6, độ thân +20.

### 5.3 Phân loại lệnh shell (hook-bridge)

- Chỉ phân loại `tool_input.command` khi công cụ shell bắt đầu: công cụ `Bash` của Claude và Codex, hoặc `shell` của Codex. Chỉ xét 1 KiB đầu. Chỉ tách lệnh đầu tiên và tham số con đầu tiên. Ví dụ, `cd x && git diff` lấy `git diff`.
- Bảng phân loại (có test):

  | Loại | Lệnh |
  |---|---|
  | `review` | `git diff`, `git log`, `git show`, `gh pr view`, `gh pr diff` |
  | `deploy` | `docker`, `docker compose`, `kubectl`, `helm`, `terraform apply`, `fly deploy`, `vercel`, `systemctl restart` |
  | `debug` | `gdb`, `lldb`, `strace`, `ltrace`, `valgrind`, `perf`; hoặc lệnh có biến môi trường `RUST_BACKTRACE=` hay `DEBUG=` |

  Không khớp thì để trống.
- App: pack khai `interactions.tool_kind_poses { review, deploy, debug }`; với Rose là `work-review`, `work-deploy`, `work-debug`. Ảnh này thay ảnh trạng thái bận trong lúc công cụ đó chạy. Có thêm câu `work.kind.<loại>`.
- `tool_category` giữ nguyên. `tool_kind` chỉ bổ sung, không thay thế.

### 5.4 Thời tiết (Rust)

**Cài đặt**
- Ô "Thành phố" trong Sổ tay → Cài đặt.
- Khi lưu, gọi geocoding một lần (`geocoding-api.open-meteo.com`, tham số `name`, `count=5`, `language=vi`) và cho người dùng chọn một trong các kết quả.
- Chỉ lưu tên, vĩ độ và kinh độ, làm tròn 2 chữ số thập phân.

**Cập nhật**
- Gọi `api.open-meteo.com/v1/forecast` với `current=weather_code,temperature_2m,wind_speed_10m`. Gọi 30 phút một lần, chỉ khi công tắc bật và Rose đang hiện.
- Chỉ dùng HTTPS, timeout 10 s, không cookie. User-agent là `u2ac/<phiên bản>`.
- Lỗi thì giữ kết quả cũ tối đa 3 giờ rồi bỏ; không hiện lỗi cho người dùng, chỉ ghi một dòng log không chứa tọa độ.
- HTTPS: app hiện không có HTTP client nào có TLS. `reqwest` trong `Cargo.lock` chỉ là phụ thuộc gián tiếp và không có backend TLS. Thêm `reqwest` với `rustls-tls` và chứng chỉ `webpki-roots`. Đây là Rust thuần, không cần thư viện hệ thống và không thêm phụ thuộc `.deb`; binary lớn thêm khoảng 1–2 MB. Dùng chung phiên bản `reqwest` đã có trong cây nếu được, để không biên dịch hai bản. Không dùng `fetch` của webview, vì sẽ phải mở CSP `connect-src`. *(Quyết định của người viết.)*

**Phân loại:** theo `WEATHER_MAP` và ngưỡng của bản gốc: nóng ≥ 30 °C, lạnh ≤ 0 °C, gió ≥ 39 km/h. Ra một trong `sunny`, `cloudy`, `rain`, `snow`, `thunder`, `fog`, `hot`, `cold`, `wind`.

**Rose phản ứng**
- **Tư thế:** pack khai `interactions.weather_poses { kind → [pose] }`. Khi thời tiết bật, các tư thế này lấy chỗ của nhóm tư thế thời tiết hiện lọc theo tháng trong `idle`.
- **Thoại:** khóa `weather.<kind>`, nói khi thời tiết đổi, tối đa 1 lần mỗi 2 giờ.
- **Hiệu ứng trong khung Rose:** mưa, tuyết, chớp, gió, sương, nắng nóng. Vẽ bằng canvas hoặc CSS, tối đa 40 hạt.
  - Khi agent bận, mật độ giảm còn một nửa.
  - Khi agent cần chú ý, giảm chuyển động hoặc cửa sổ ẩn: không có hiệu ứng.
  - Hiệu ứng không đè lên huy hiệu.

### 5.5 Đọc thoại thành tiếng

**Pack**
- `dialogue.vi.json` thêm trường tùy chọn `audio` cho từng câu: `{ "anh": "voice/anh/<id>.mp3", "chị": "voice/chi/<id>.mp3" }`.
- **Định dạng MP3** mono 48 kb/s. MP3 phát được trên WKWebView ở mọi bản macOS, và trên WebKitGTK qua `gstreamer1.0-plugins-good` (mpg123). Ogg Opus chỉ chạy trên macOS khá mới. *(Quyết định của người viết.)*
- Câu có `{ten}` thì không có audio.
- Giới hạn: mỗi file tối đa 256 KiB, tổng âm thanh tối đa 28 MiB. Ước tính với Rose: khoảng 1040 file × 18 KB ≈ 19 MB, cộng 21 MB ảnh, vẫn dưới giới hạn pack 64 MiB.
- Rust kiểm header MP3 (frame sync hoặc ID3), đường dẫn an toàn, không symlink.

**Phát**
- Phát trong cửa sổ `main` bằng `HTMLAudioElement`, cùng lúc với bong bóng.
- Bong bóng ẩn thì dừng tiếng. Mỗi lúc chỉ một câu.
- Âm lượng chỉnh trong Sổ tay, mặc định 60%.
- Không phát khi: công tắc tắt, chế độ Im lặng, agent cần chú ý, Rose ẩn hoặc đang click-through.

**Phụ thuộc trên Linux:** WebKitGTK phát MP3 qua GStreamer. Người làm phải kiểm trên Ubuntu 22.04 sạch xem `.deb` cần những plugin GStreamer nào, rồi thêm vào `bundle.linux.deb.depends` (hiện chưa có trong `tauri.conf.json`). Nếu không phát được, app ghi log một lần và tự bỏ âm thanh, không báo lỗi liên tục.

**Sinh giọng**
- Script `tools/voice/render-dialogue.py` dùng OmniVoice: đọc `dialogue.vi.json`, sinh từng câu cho hai cách gọi "anh" và "chị", mã hóa MP3 mono 48 kb/s, rồi ghi đường dẫn vào file thoại.
- Chạy lại được và bỏ qua câu không đổi, dựa trên hash nội dung câu.
- Ghi chú: OmniVoice đã bị gỡ khỏi nhánh phát hành của Tube2Pod. Người làm phải tìm lại cài đặt OmniVoice đang chạy được trên máy chủ dự án, hoặc báo chủ dự án nếu không còn.
- **Cổng duyệt giọng:** trước khi sinh toàn bộ, gửi chủ dự án 10 câu mẫu, với 2–3 giọng nếu OmniVoice có. Chủ dự án chọn giọng rồi mới sinh hết.
- File âm thanh nằm trong Git cạnh file thoại, tại `characters/rose-chibi/voice/` (chủ dự án quyết định, cùng quy tắc với Nhóm 2 §5.8). Tổng khoảng 19 MB. Theo dõi bằng Git thường, vì mỗi file chỉ vài chục KB và hiếm khi đổi. Chỉ sinh lại file nào có câu đã đổi, để lịch sử Git không phình ra.

## 6. Kiểm chứng

- **cargo:**
  - `classify_prompt` và bảng lệnh shell, mỗi từ khóa và mỗi lệnh có ca dương và ca âm, có cả tiếng Việt không dấu;
  - output JSON của bridge không chứa chuỗi prompt hay lệnh (test bằng chuỗi đánh dấu ngẫu nhiên);
  - công tắc tắt hoặc thiếu file thì không gọi hàm phân loại (đếm số lần gọi), và output giống hệt từng byte so với 1.1;
  - đọc được schema 1.0, 1.1, 1.2;
  - trường hợp tương thích ở §5.1;
  - phân loại thời tiết theo mã WMO và ngưỡng;
  - lưu tọa độ đã làm tròn;
  - validate file audio.
- **Đo:** thời gian chạy hook-bridge p95 trước và sau khi bật hai công tắc, 1000 lần, ghi vào `PERFORMANCE.md`. Trần: tăng ≤ 2 ms.
- **Mạng:** khi công tắc thời tiết tắt, không có kết nối ra ngoài. Kiểm bằng `ss`/`strace` trên Linux trong 10 phút.
- **Kiểm thật trên Linux:** bật từng công tắc, rồi:
  - gõ prompt có từ "cảm ơn", "lỗi", "deploy";
  - chạy `git diff` và `docker ps` qua agent;
  - nhập thành phố "Hà Nội";
  - nghe 5 câu.

  Tắt lại và kiểm Rose về như cũ. Ghi vào `docs/validation/ROSE_EXTENDED.md`.

## 7. Để người làm tự quyết

- Danh sách từ cụ thể cho từng chủ đề và từ khóa, miễn có test và không có từ quá chung, gây khớp nhầm.
- Cách vẽ hiệu ứng thời tiết; tên tệp; cách chia commit.
- Nội dung hộp xác nhận, miễn nói đúng: đọc gì, giữ gì, gửi gì.
