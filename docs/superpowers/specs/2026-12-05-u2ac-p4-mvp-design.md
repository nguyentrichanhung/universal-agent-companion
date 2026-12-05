# Thiết kế P4 — Một nhân vật quản lý nhiều phiên, đóng gói và nghiệm thu MVP

Ngày: 05/12/2026. Nhánh: `u2ac/p4` (từ `main` sau khi gộp P3). Cổng cuối: G4 (nghiệm thu MVP).

## 1. Mục đích

Chủ dự án chạy **nhiều phiên Claude Code và Codex cùng lúc**. Anh muốn **một nhân vật duy nhất quản lý toàn bộ các phiên**: nhân vật thể hiện trạng thái bằng animation, và **một dòng tin nhắn nhỏ bên cạnh nhân vật** nhắc anh khi **một phiên cụ thể cần duyệt hoặc vừa xong**. App dành cho anh dùng, và có thể chia sẻ cho nhóm nếu muốn.

Hiện nay Rose đã gộp mọi phiên và chỉ diễn trạng thái ưu tiên cao nhất (chờ duyệt > lỗi > đang chạy tool > …). Nhưng anh không biết phiên nào đang cần mình, vì sự kiện gửi lên app không có thông tin nào giúp người đọc nhận ra phiên.

P4 cũng hoàn tất phần còn lại của MVP theo Plan (đồng thời, phục hồi, đóng gói, hiệu năng, bảo mật, tài liệu) để trình nghiệm thu G4.

## 2. Mục tiêu, ngoài phạm vi, điều cấm

**Mục tiêu**
- Mỗi phiên có một **nhãn dễ đọc**: tên CLI và tên thư mục dự án, ví dụ "Claude · universal-agent-companion".
- **Dòng tin bên cạnh nhân vật** chỉ cho hai trường hợp: phiên **cần duyệt**, phiên **xong lượt**.
- Animation của nhân vật giữ nguyên quy tắc gộp hiện có.
- Chạy ổn với ≥ 10 phiên đồng thời từ hai CLI; khởi động lại không bịa trạng thái.
- Gói cài không ký cho macOS (Apple Silicon) và Linux (Ubuntu 22.04), có hướng dẫn cài, gỡ và rollback để chia sẻ trong nhóm.
- Đo hiệu năng theo Plan §10, kiểm bảo mật, viết tài liệu nghiệm thu G4.

**Ngoài phạm vi (quyết định của chủ dự án, 05/12)**
- **Chế độ nhiều nhân vật** (mỗi phiên một nhân vật) và **chọn một phiên để theo dõi**: bỏ khỏi MVP, dù Plan §2.1 và §5.3 có ghi. Dòng tin thay vai trò cho biết phiên nào cần anh. Ghi thành ADR-007.
- Dòng tin cho các trạng thái khác (lỗi, bị ngắt, đang chạy): không có. Những trạng thái này chỉ thể hiện bằng animation.
- Ký và notarize macOS: chưa làm. Chuẩn bị để bật sau, nếu chủ dự án có tài khoản Apple Developer.
- Cửa sổ Settings riêng: không làm (đề xuất của controller). Điều khiển vẫn nằm trên khay.
- Bấm vào dòng tin để nhảy sang terminal: không làm, vì phải điều khiển cửa sổ của app khác.

**Điều cấm** (làm vậy thì coi như hỏng, dù chạy được)
- Dòng tin lấy focus, chặn chuột hoặc bàn phím, hay che nội dung khi không có gì để báo.
- Lộ đường dẫn đầy đủ, prompt, tên tệp, nội dung lệnh hoặc mã phiên trong dòng tin, log hay bất kỳ dữ liệu nào được lưu.
- Dòng tin chồng chất không giới hạn, hoặc báo "xong" khi lượt thực ra bị lỗi hay bị ngắt.
- Báo "cần duyệt" sau khi app đã có bằng chứng yêu cầu được giải quyết (xem 5.2: hai CLI không báo kết quả duyệt, nên bằng chứng là tool đó chạy, lượt kết thúc hoặc lượt mới bắt đầu).

## 3. Ràng buộc

- Giữ stack Tauri 2 (ADR-001) và reducer phía Rust là nguồn sự thật (ADR-003). TS chỉ hiển thị snapshot, không tự suy vòng đời.
- Hook bridge giữ nguyên các đặc tính: fail-open, không retry, chỉ gửi trường có trong allowlist (ADR-002, P2).
- Lỗi bóng ma của WebKitGTK trên nền trong suốt (G3_REPORT mục 3): mọi thứ có nội dung đổi liên tục không được vẽ trên nền trong suốt ở Linux.
- Không telemetry, không mạng, không gọi model.
- Repo công khai: không đưa art Rose, ảnh chụp màn hình hay cấu hình thật vào repo. Issues đang tắt, nên theo dõi việc trong `TASKS.md` và báo cáo.
- Tiếng Việt cho giao diện và tài liệu; không hiện SHA hay ID kỹ thuật cho người dùng.

## 4. Các cách đã xét

**Vị trí của dòng tin**
- (a) Vẽ trong cửa sổ trong suốt của nhân vật, nới cửa sổ cho có chỗ. Ít mã nhất, nhưng trên Linux chữ cũ sẽ để lại bóng mỗi khi dòng tin đổi hoặc ẩn.
- (b) **Cửa sổ riêng, nền đặc, bám theo nhân vật; khi không có tin thì ẩn hẳn.** Không bị bóng ma trên cả hai OS. Tốn thêm mã cho vị trí, click-through, Spaces và fullscreen.
- **Chủ dự án chọn (b).**

**Đóng gói**
- (a) **Không ký:** `.dmg` cho macOS (người nhận gỡ cờ quarantine theo hướng dẫn), `.deb` cho Linux; hook cài bằng `u2ac-setup` như hiện nay. Không tốn chi phí.
- (b) Ký và notarize: cần tài khoản Apple Developer trả phí và đưa khoá ký vào CI.
- **Chủ dự án chọn (a).**

**Nguồn của nhãn phiên** (controller quyết): chỉ có một cách hợp lý. Hook của cả hai CLI có sẵn thư mục làm việc (`cwd`), còn app không có nguồn nào khác. Dùng tên thư mục cuối, không dùng đường dẫn.

## 5. Thiết kế

### 5.1 Nhãn phiên (P4.1)

- Hook bridge lấy `cwd` từ input của hook và chỉ giữ **tên thư mục cuối**. Đường dẫn đầy đủ không bao giờ rời khỏi tiến trình hook.
- Làm sạch tên: bỏ ký tự điều khiển và ký tự định dạng bidi, cắt còn ≤ 48 ký tự theo ranh giới ký tự (không cắt giữa ký tự). Rỗng, `/` hoặc không hợp lệ thì coi như không có.
- Thêm vào sự kiện một trường tuỳ chọn mang nhãn này, cùng giới hạn trong schema JSON và trong Rust/TS. Schema sự kiện hiện đang khoá `additionalProperties: false` và `schema_version: "1.0"`.
  - App mới phải nhận được cả sự kiện cũ không có nhãn, vì plugin đã cài có thể là bản cũ.
  - Hook mới gửi sang app cũ thì bị từ chối. Chấp nhận được vì hai thứ phát hành cùng một gói; ghi vào tài liệu.
  - Cách đánh version là việc của người làm, nhưng phải có test hợp đồng Rust/TS cho cả hai dạng sự kiện.
- Reducer giữ nhãn mới nhất của mỗi phiên.
  - Phiên không có nhãn hiện là "Claude (không rõ thư mục)" hoặc "Codex (không rõ thư mục)".
  - Hai phiên trùng CLI và trùng nhãn thì thêm " (2)", " (3)" theo thứ tự **nhận nhãn**. Tên đã hiện của một phiên không bao giờ đổi vì phiên khác (phiên nhận nhãn sau thì lấy số kế tiếp chưa dùng). Tên của một phiên chỉ đổi khi chính phiên đó đổi thư mục; lúc đó nó được đánh số lại theo nhãn mới.
- Không ghi nhãn vào log hay tệp nào. Nó chỉ nằm trong bộ nhớ và trong snapshot gửi tới cửa sổ dòng tin.

### 5.2 Danh sách cần báo (P4.1)

Reducer tạo danh sách thông báo trong snapshot gửi cho UI.

- **Cần duyệt:** phiên có ít nhất một yêu cầu duyệt đang chờ, đúng như cách reducer đang đếm. Mỗi phiên có một dòng, dù đang chờ bao nhiêu yêu cầu. Dòng biến mất khi hết yêu cầu chờ, hoặc khi phiên kết thúc hay quá hạn stale.
  - Hai CLI không có sự kiện "đã duyệt" (ADR-002); khi bị từ chối, CLI có thể không phát sự kiện nào. Vì vậy reducer chỉ xoá yêu cầu chờ khi có bằng chứng: tool tương ứng chạy xong hoặc lỗi, lượt kết thúc, lượt mới bắt đầu, phiên kết thúc, hoặc quá hạn stale. Đây là đánh đổi có chủ ý: thà dòng ở lại lâu hơn sau khi anh từ chối, còn hơn bỏ sót một yêu cầu thật. Ghi thành giới hạn trong tài liệu.
- **Xong:** lượt kết thúc bình thường (đúng sự kiện mà reducer đang dùng cho animation "completed"). Dòng tự ẩn sau **10 giây**. Thời hạn này tách biệt với animation "completed" 2 giây hiện có. Dòng cũng biến mất sớm khi phiên bắt đầu lượt mới hoặc cần duyệt.
- Lỗi và bị ngắt **không** tạo dòng "xong".
- Chỉ tạo dòng "xong" khi phiên đang có một lượt mở mà app đã thấy bắt đầu. Sự kiện kết thúc lượt đến muộn, trùng lặp (một lần gọi hook bị lặp sinh mã sự kiện mới) hoặc không khớp lượt đang mở thì không tạo dòng. Claude không gửi mã lượt khi kết thúc, nên với Claude "khớp" nghĩa là phiên đang có lượt mở. Có test cho từng trường hợp này. Animation "completed" giữ quy tắc hiện tại; nếu cần chặt hơn thì sửa trong P4.2 kèm test.
- **Thứ tự:**
  - Mọi dòng "cần duyệt" đứng trên mọi dòng "xong".
  - Trong nhóm "cần duyệt": phiên chờ lâu nhất đứng trên.
  - Trong nhóm "xong": phiên mới xong nhất đứng trên.
  - Hoà nhau thì xếp theo khoá ổn định của phiên.
- Hiện tối đa **3 dòng**. Nếu còn nữa thì thêm dòng "+N phiên khác".
- Câu chữ: "‹CLI› · ‹nhãn› — cần duyệt" và "‹CLI› · ‹nhãn› — xong".

### 5.3 Cửa sổ dòng tin (P4.1)

- Một cửa sổ webview riêng: nền đặc, không viền, luôn ở trên, không lên taskbar, **không bao giờ nhận focus** và **luôn cho chuột đi xuyên qua**, vì dòng tin chỉ để đọc.
- Hành vi trên Spaces và fullscreen của macOS giống cửa sổ nhân vật.
- **Vị trí:** cạnh phải cửa sổ nhân vật, căn đỉnh. Nếu tràn khỏi màn hình đang chứa nhân vật thì chuyển sang cạnh trái. Cửa sổ đi theo khi nhân vật được kéo, khi đổi tỉ lệ (`scale`) và khi đổi màn hình.
- **Kích thước:** rộng cố định khoảng 360 px logic. Cao vừa đủ số dòng. Chữ quá dài thì cắt và thêm "…".
- **Ẩn/hiện:**
  - Không có dòng nào thì ẩn cửa sổ (không chỉ để trống).
  - Người dùng chọn "Ẩn/hiện" trên khay để ẩn nhân vật thì dòng tin cũng ẩn theo.
  - Giảm chuyển động bật thì dòng tin xuất hiện không có hiệu ứng.
- Nội dung nhận từ snapshot qua IPC như overlay hiện nay. Chữ hiển thị bằng `textContent`, không chèn HTML.
- **Linux trên Wayland:** cửa sổ không tự đặt được vị trí. Ghi thành giới hạn nếu không kiểm được (máy hiện tại chỉ có Xorg).

### 5.4 Đồng thời và phục hồi (P4.2)

- Test tổng hợp với **≥ 10 phiên**, xen kẽ hai CLI, có tool song song, sự kiện sai thứ tự và trùng lặp. Kết quả phải không lẫn trạng thái giữa các phiên, không idle sớm, không báo "xong" sai, và dòng tin khớp từng phiên.
- **Giới hạn số phiên được theo dõi** để bộ nhớ có trần; hiện số phiên chưa có giới hạn. Đề xuất 64 phiên.
  - Khi vượt, bỏ phiên idle cũ nhất trước.
  - Nếu không còn phiên idle thì bỏ phiên **không chờ duyệt** có lần thấy cuối cũ nhất, kể cả phiên đang chạy. Phiên đó mất trạng thái lượt; nếu nó còn sống thì sự kiện kế tiếp tạo lại nó.
  - Không bao giờ bỏ phiên đang chờ duyệt, trừ khi mọi phiên đều đang chờ duyệt; khi đó bỏ phiên chờ lâu nhất.
  - Phiên mới luôn được nhận, không bị từ chối.
- **Khởi động lại webview** (overlay hoặc dòng tin) thì nhận lại snapshot hiện tại.
- **Cổng sự kiện mất kết nối rồi nối lại:** trong lúc mất kết nối, dòng tin ẩn hết và nhân vật hiện trạng thái mất kết nối, vì app không còn nhận sự kiện. Khi nối lại, dòng tin hiện lại theo trạng thái phiên đã biết, không xoá. Yêu cầu duyệt đã được giải quyết trong lúc mất kết nối thì dòng tin vẫn còn tới khi có bằng chứng mới hoặc quá hạn stale. Đây là giới hạn được ghi vào tài liệu.
- **Khởi động lại app** thì không còn phiên cũ. App chỉ hiện trạng thái từ sự kiện mới, không bịa trạng thái. Phân biệt "mất kết nối cổng sự kiện" với "phiên quá hạn" như reducer đang làm, kèm test.

### 5.5 Đóng gói và tương thích (P4.3)

**Gói cài**
- CI tạo `.dmg` cho macOS arm64 và `.deb` cho Ubuntu 22.04 x86_64.
- Gói chứa app, `u2ac-setup`, `u2ac-pack` và plugin. Bố cục bên trong do người làm chọn, nhưng `u2ac-setup` phải tìm được plugin và lệnh hook như với artefact hiện nay.

**Phát hành**
- Push tag `v*` thì CI tạo GitHub Release ở dạng **nháp**, kèm hai gói và tổng kiểm SHA-256.
- Chủ dự án tự bấm phát hành.
- Phiên bản đầu: 0.2.0 (xem phần nâng cấp).

**Hướng dẫn cài** (`docs/INSTALL.md`, tiếng Việt)
- Cài app.
- Trên macOS: gỡ cờ quarantine của app chưa ký (`xattr -dr com.apple.quarantine`), hoặc mở bằng chuột phải → Open.
- Chạy `u2ac-setup install`, rồi duyệt hook Codex.
- Cài Rose bằng script (với người có art).
- Gỡ: `u2ac-setup uninstall`, rồi xoá app.
- Rollback: cài lại bản trước.

**Nâng cấp và rollback:**
- Phiên bản plugin luôn bằng phiên bản app và tăng theo mỗi lần phát hành, để `u2ac-setup install` của bản mới thay được plugin cũ. P3 đã dùng 0.1.0 nên bản phát hành đầu của P4 là 0.2.0, không phải 0.1.0.
- Rollback gồm cả app lẫn plugin/hook: cài lại gói bản trước rồi chạy `u2ac-setup install` của chính gói đó.
- Mốc nâng cấp: Mac từ artefact CI của P3; Linux từ bản build release của P3, vì P3 chưa có gói Linux.

**Smoke test trên cả hai máy** (dùng HOME tạm cho bước tự động):
- Cài sạch, chạy, thoát, nâng cấp từ artefact P3, gỡ, rollback.
- Kiểm cả các mục G2 còn treo: `status` sau một prompt thật; Codex có đòi duyệt lại hook sau khi nâng cấp không; nâng cấp plugin Claude.

**Lỗi bóng ma trên Linux**
- Thử giảm nhẹ trong **tối đa nửa ngày**. Ứng viên: ẩn rồi hiện lại cả cửa sổ nhân vật quanh lúc đổi gói; nền đặc tuỳ chọn cho nhân vật trên Linux.
- Nếu không được thì giữ là giới hạn.
- Viết sẵn nội dung báo lỗi upstream (môi trường, script tái hiện, kết quả các thí nghiệm). Chủ dự án tự gửi lên WebKit Bugzilla bằng tài khoản của mình.

**Hai test macOS hay chập chờn trên CI** (ghi ở sổ P3):
- Test đọc manifest trong lúc nâng cấp: test đòi hỏi nhiều hơn điều mã đảm bảo. Sửa test, hoặc hoãn xoá thư mục cũ, tuỳ người làm chọn, kèm lý do.
- Test fail-open có ngưỡng 150 ms đang tính cả thời gian khởi chạy tiến trình: tách phần đo thời gian của hook khỏi thời gian khởi chạy.

**Tương thích:** kiểm Retina, Spaces và fullscreen trên Mac; GNOME Xorg; đổi màn hình (nếu có). Wayland ghi `untested` nếu không có máy.

### 5.6 Hiệu năng, bảo mật, tài liệu (P4.4)

- **Đo theo Plan §10:**
  - Viết phương pháp đo trước khi đo.
  - Đo: RAM và CPU của cả cây tiến trình (gồm WebView và cửa sổ dòng tin), idle và lúc đang chạy animation; p95 từ lúc sự kiện vào tới lúc khung hình hiện; thời gian đổi gói đã có trong cache.
  - Ghi số thật, kể cả chỉ tiêu không đạt.
- **Bảo mật:**
  - Test IPC trái phép: sai quyền socket, sai chủ sở hữu, sự kiện quá lớn hoặc sai dạng.
  - Test nhãn chứa ký tự độc (HTML, bidi, rất dài).
  - Test gói và cấu hình xấu.
  - Kiểm không có đường dẫn đầy đủ hay prompt trong log, snapshot và tệp đã lưu.
  - Lỗi bảo mật mức nghiêm trọng hoặc cao phải được sửa, hoặc tắt tính năng liên quan.
- **Tài liệu:**
  - README cập nhật.
  - Hướng dẫn tái lập build từ checkout sạch.
  - Ma trận tương thích và giới hạn đã biết.
  - ADR-007.
  - `docs/validation/G4_REPORT.md` theo định dạng G1–G3.

## 6. Thứ tự và cổng

P4.1 → P4.2 → P4.3 → P4.4 → G4, làm theo SDD với các lane song song như P2/P3.

- P4.1 và P4.2 chung reducer, nên làm nối tiếp hoặc chia rõ phần.
- Hai phần của P4.3 có thể chạy song song với P4.1: sửa test chập chờn và gói cài/CI.
- Mỗi việc có review độc lập. Toàn nhánh có review cuối trước G4.
- G4 cần chủ dự án kiểm trên Mac (cài từ `.dmg`, dòng tin với phiên thật) và duyệt.

## 7. Phần để người làm quyết

- Tên trường nhãn và cách đánh version schema, trong giới hạn ở 5.1.
- Bố cục bên trong gói cài.
- Kiểu chữ và màu của dòng tin, hợp với nhân vật; nền đặc.
- Giới hạn chính xác số phiên được theo dõi, nếu có lý do khác 64.
- Cách sửa từng test chập chờn.

## 8. Quyết định của controller (chủ dự án có thể sửa)

- Dòng "xong" tồn tại 10 giây. Tối đa 3 dòng cộng dòng "+N phiên khác".
- Dòng tin luôn cho chuột đi xuyên qua; không có cửa sổ Settings.
- Nhãn phiên là tên thư mục cuối, tối đa 48 ký tự. Trùng nhãn thì đánh số " (2)", " (3)".
- Giới hạn 64 phiên được theo dõi.
- Gói Linux chỉ làm `.deb` cho Ubuntu 22.04, không làm AppImage.
- Release ở dạng nháp; chủ dự án tự phát hành.
- Báo lỗi WebKitGTK: controller viết nội dung, chủ dự án tự gửi.
- Dòng "cần duyệt" chỉ mất khi có bằng chứng đã giải quyết; có thể đọng lại sau khi anh từ chối, cho tới khi phiên làm tiếp, kết thúc lượt hoặc quá hạn.
- Dòng "xong" chỉ tạo khi có lượt mở; sự kiện kết thúc muộn hoặc trùng thì không tạo dòng.
- Lúc mất kết nối thì ẩn dòng tin; khi nối lại thì hiện lại theo trạng thái đã biết.
- Khi đầy 64 phiên: bỏ phiên không chờ duyệt cũ nhất, kể cả phiên đang chạy; phiên mới luôn được nhận.
- Tên phiên đã hiện không đổi vì phiên khác; số trùng nhãn đánh theo thứ tự nhận nhãn.
- Phiên bản phát hành đầu là 0.2.0; rollback gồm cả plugin/hook.
