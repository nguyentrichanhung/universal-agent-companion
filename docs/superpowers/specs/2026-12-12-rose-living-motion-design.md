# Rose sống động và chủ động — Thiết kế

**Trạng thái:** chờ chủ dự án duyệt · **Ngày:** 12/12/2026
**Nguồn:** `Hybrid_2D_Mascot_Architecture_v0.1.md` (gốc repo), repo tham khảo [luweiyabo/dsh-whale-pet](https://github.com/luweiyabo/dsh-whale-pet), Rose 0.4.0.

## 1. Mục đích

Rose 0.4.0 là 92 ảnh WebP nguyên khối (512×512, do AI tạo, không có lớp nguồn). Chuyển động chỉ gồm CSS (thở, lắc, nảy) và hiệu ứng kéo/thả/hạt. Rose phản ứng khi bị bấm hoặc khi agent đổi trạng thái, ngoài ra đứng yên.

Chủ dự án muốn bản tới:

1. **Rose chuyển động thật hơn trên màn hình**: mắt chớp, đầu nghiêng, đuôi vẫy, đi bộ có bước chân.
2. **Rose chủ động tương tác** thay vì bị động: tự đi dạo, tự tìm đến người dùng khi có việc, rủ chơi. (Rose đã tự bắt chuyện và nhắc nghỉ từ 0.4.0 qua menu Lời thoại; phần đó giữ nguyên.)

## 2. Mục tiêu, không làm, phản mục tiêu

**Mục tiêu**
- Rose có bộ lớp (rig) cắt từ ảnh hiện có, chạy thở/chớp mắt/nghiêng đầu/vẫy đuôi độc lập.
- Một chuỗi khung hình **đi bộ** thật; nếu đạt chất lượng thì thêm chuỗi **gõ phím**.
- Hành vi chủ động có 4 mức trong khay: **Tắt / Nhẹ / Vừa / Mạnh**.
- Pack cũ (schema 1.0, gồm `test-pack`) và 92 tư thế tĩnh của Rose vẫn chạy như cũ.

**Không làm trong bản này**
- Không đổi sang PixiJS/WebGL, Electron, Live2D, Spine hay 3D.
- Không làm lại 92 tư thế thành hoạt ảnh; chỉ trạng thái nghỉ (và trạng thái làm việc khi có chuỗi gõ phím) dùng rig/chuỗi khung.
- Không nhiều nhân vật, không chọn phiên.
- Không copy ảnh/hoạt ảnh của dsh-whale-pet (giấy phép cấm thương mại, nhân vật khác). Chỉ học ý tưởng và mã MIT.

**Phản mục tiêu** (làm được nhưng vẫn là thất bại)
- Rose che nút/IDE hoặc làm gián đoạn khi người dùng đang làm việc ở mức Nhẹ.
- Rose bị méo, nhấp nháy, mất khung, hai tay chồng nhau khi chuyển cảnh.
- RAM hoặc CPU lúc rảnh tăng rõ rệt so với 0.4.0 (xem §8).
- Rose đi ra ngoài vùng làm việc, sang màn hình khác hoặc không bấm/kéo lại được.
- Rose nói khi người dùng đã chọn lời thoại `silent`, hoặc mức chủ động làm thay đổi tần suất nói của menu Lời thoại.

## 3. Ràng buộc

- Tauri 2 + WebView (ADR-001). Rose vẽ bằng `<img>` + CSS trong `overlay.ts`; cửa sổ được Rust di chuyển (`set_position`, kéo/quán tính, nấp cạnh, giới hạn vùng làm việc).
- Linux: Rose đứng trên tấm nền đặc bo góc để tránh bóng mờ WebKitGTK; tấm nền đi theo cửa sổ khi Rose đi dạo. macOS nền trong suốt.
- RAM Linux đã sát 150 MB (PSS) khi chờ duyệt ([PERFORMANCE.md](../../validation/PERFORMANCE.md)). Ảnh 512×512 RGBA ≈ 1 MiB/khung sau giải nén.
- Theo hiểu biết hiện có (chưa kiểm), WebView macOS không phát WebM trong suốt → dùng ảnh ghép khung (sprite sheet WebP), không dùng video như dsh-whale-pet.
- Manifest schema 1.0 dùng `deny_unknown_fields`: trường mới phải đi kèm phiên bản schema mới (1.1), validator Rust và kiểu TS cùng cập nhật.
- Ảnh và giọng Rose có giấy phép riêng (chủ dự án giữ quyền); ảnh mới thuộc cùng giấy phép.
- Giảm chuyển động phải tắt đi dạo, đi theo con trỏ, chuỗi khung; trạng thái agent không bao giờ bị hành vi chủ động che (chờ duyệt, lỗi, mất kết nối giữ ảnh chính và huy hiệu như hiện tại).
- Không đọc vị trí con trỏ toàn cục khi mức chủ động là Tắt; không ghi log vị trí con trỏ.

## 4. Các phương án đã cân nhắc

**Nguồn ảnh chuyển động** — chủ dự án chọn **B**.
- A. Chỉ cắt lớp từ ảnh hiện có: rẻ, đúng nét, nhưng đi bộ chỉ là nhún.
- **B. A + vài chuỗi khung do AI tạo rồi chỉnh tay** (đi bộ trước, gõ phím nếu đạt): có hành động thật; tốn công chỉnh, cần thử chất lượng trước.
- C. Người vẽ toàn bộ: đẹp nhất, cần người vẽ, chậm và tốn.

**Cách vẽ** — chủ dự án chọn **1**.
- **1. Mở rộng bộ vẽ HTML/CSS hiện có**: không thêm thư viện, giữ mọi hiệu ứng cũ, ít RAM; rủi ro CPU khi nhiều lớp DOM trên WebKitGTK, phải đo sớm.
- 2. PixiJS/WebGL như tài liệu kiến trúc: hợp nhiều lớp/hạt nhưng phải viết lại phần vẽ và hiệu ứng, WebGL trong cửa sổ trong suốt WebKitGTK chưa kiểm, RAM sát ngưỡng.
- 3. Canvas 2D tự vẽ: một mặt vẽ, nhưng tự viết ghép lớp và vẫn phải làm lại hiệu ứng.

Phần vẽ được tách sau một giao diện để có thể đổi sang PixiJS sau nếu đo cho thấy cách 1 không đủ mượt. Lệch khỏi tài liệu kiến trúc (Electron + PixiJS) được ghi thành **ADR-009**.

**Mức chủ động** — chủ dự án chọn có công tắc 4 mức trong khay; mặc định **Nhẹ** (quyết định của người viết, có thể đổi).

## 5. Thiết kế

### 5.1 Rig lớp của Rose

- Cắt từ tư thế nghỉ `idle-cute` (và tư thế ngủ nếu cần): **thân, đầu, mắt (mở / khép hờ / nhắm), đuôi**; tay tách riêng chỉ khi cần cho chuỗi gõ phím. Vẽ bù phần bị che để khi xoay không lộ lỗ.
- Mỗi lớp có: `id`, ảnh, `parent`, `z`, điểm neo (pivot), biến đổi gốc. Toạ độ chung theo canvas 512×512 và `anchor` hiện có.
- Chuyển động theo công thức (biên độ nhỏ, có giới hạn):
  - thở: co giãn thân theo chu kỳ 3–5 s;
  - chớp mắt: đổi ảnh mắt, ngẫu nhiên 3–6 s, thỉnh thoảng chớp đôi;
  - nghiêng đầu: nghiêng nhẹ về phía con trỏ **chỉ khi con trỏ ở trong cửa sổ Rose** (không cần quyền), ngoài ra nghiêng ngẫu nhiên;
  - vẫy đuôi: lắc theo lò xo, mạnh hơn khi vui (vừa được khen, agent vừa xong).
- Rig thay ảnh tĩnh cho các trạng thái nghỉ (`idle`, `greet`, `sleeping`, và mọi lúc Rose rảnh không có tư thế đặc biệt). Các tư thế khác (phản ứng, việc vặt, lễ, thời tiết…) vẫn là ảnh tĩnh + CSS như 0.4.0. Đổi giữa rig và ảnh tĩnh dùng hiệu ứng nhún–bật (`swap.ts`) hiện có.

### 5.2 Chuỗi khung hình

- Định dạng: một sprite sheet WebP/clip + metadata (kích thước khung, số khung, thời lượng từng khung, lặp hay một lần, điểm neo chân, mốc vào/ra).
- **Đi bộ**: 8–16 khung, một hướng; hướng còn lại lật ngang. Chân phải chạm cùng một đường đáy ở mọi khung.
- Quy trình: AI tạo khung chính từ ảnh Rose → chỉnh tay cho đúng nét, màu, tỉ lệ, đường đáy → ghép sheet → validator → xem trong app. **Cổng chất lượng**: chủ dự án xem bản đi bộ trên máy thật và duyệt; chưa duyệt thì đi dạo dùng rig + nhún (§5.4) và không làm chuỗi gõ phím.
- **Gõ phím** (chỉ sau khi đi bộ đạt): 8–16 khung, dùng cho `coding`/`working`. Khi chuỗi đang chạy, khoá các lớp thân/tay của rig để không hiện hai bộ tay.

### 5.3 Bộ chạy hoạt ảnh

- Một đồng hồ chung (`requestAnimationFrame`), không tạo timer riêng cho từng lớp. Tính khung theo thời gian thực đã trôi, không theo số tick; sau khi máy ngủ dậy thì đặt lại đồng hồ, không phát bù.
- Mỗi thuộc tính của mỗi lớp chỉ có một nguồn ghi tại một thời điểm, theo thứ tự ưu tiên: chuỗi khung toàn thân > hành động tương tác > chuyển động công thức. Chuyển động cộng (thở) chỉ cộng vào thuộc tính tương thích.
- Mỗi yêu cầu hoạt ảnh mang số thế hệ; callback cũ không được khôi phục trạng thái cũ (cùng ý với cơ chế huỷ theo thao tác kéo đã có).
- Thiếu ảnh/clip: giữ tư thế đang hiện, dùng ảnh tĩnh của trạng thái, ghi cảnh báo vào `warnings` của pack.
- Tiết kiệm: rảnh thì giảm nhịp vẽ (khoảng 15–30 lần/s, chỉ vẽ khi có thay đổi); cửa sổ ẩn thì dừng vẽ nhưng vẫn xử lý sự kiện.
- Phần vẽ nằm sau một giao diện nhỏ (nhận danh sách lớp + biến đổi + khung) trong `@u2ac/character-engine`; logic hành vi (`PoseDirector` và bộ chủ động) không gọi DOM trực tiếp.

### 5.4 Hành vi chủ động

Bộ chủ động là một module thuần (đồng hồ và số ngẫu nhiên được truyền vào, như `PoseDirector`), đưa ra **ý định**: đi tới điểm X, rủ chơi, đứng nghỉ. Rust thực hiện di chuyển cửa sổ.

**Phân vai với Lời thoại.** Menu Lời thoại (Nhiều / Ít / Im lặng) và `SpeechDirector` hiện có vẫn là nơi duy nhất quyết định Rose nói gì, khi nào: chuyện phiếm lúc rảnh, bình luận công việc, nhắc nghỉ (`care.sit`, 60 phút người dùng có mặt), `work.long`, `care.stuck`. Mức chủ động **không** đổi tần suất nói. Câu nói gắn với hành động chủ động (rủ chơi, đến nơi) đi qua `SpeechDirector` nên tuân theo Lời thoại.

**Quy tắc chung mọi mức**
- Agent đang chạy (trạng thái làm việc): không đi dạo, không theo con trỏ, không rủ chơi. Lời thoại công việc vẫn như cũ.
- Chờ duyệt / lỗi / mất kết nối: không có hành vi chủ động nào che ảnh chính và huy hiệu.
- Người dùng rê chuột vào, bấm, kéo, hoặc đang nấp cạnh: dừng ngay hành vi chủ động; sau khi thả, chờ ít nhất 2 phút mới đi dạo lại.
- Đi dạo luôn trong vùng làm việc của màn hình hiện tại, dùng chung hàm giới hạn với kéo/quán tính.
- Giảm chuyển động → không đi dạo, không theo con trỏ; vẫn được bắt chuyện.
- Một hàng đợi ý định tối đa một mục; ý định mới thắng ý định cũ cùng loại.

**Bảng mức** (số liệu là điểm khởi đầu, chỉnh sau khi dùng thử)

| | Nhẹ (mặc định) | Vừa | Mạnh |
|---|---|---|---|
| Vùng đi dạo | Mép dưới, ±1/6 bề rộng màn hình quanh chỗ người dùng đặt Rose | Dọc mép dưới, trái, phải | Bất kỳ đâu trong vùng làm việc |
| Tần suất đi dạo khi rảnh | 1 lần / 5–10 phút | 1 lần / 2–4 phút | 1 lần / 1–2 phút |
| Theo con trỏ | Không | Thỉnh thoảng (đến gần, dừng cách ~120 px) | Thường xuyên |
| Đến gần khi cần duyệt / vừa xong | Có | Có | Có |
| Rủ chơi trò (trò có sẵn) | Không | Tối đa 1 lần / 60 phút | Tối đa 1 lần / 30 phút |

- **Đến gần khi có việc**: đọc vị trí con trỏ một lần (Tauri `cursor_position`) lúc có sự kiện, đi tới điểm gần đó trên đường đi cho phép của mức hiện tại (ở Nhẹ chỉ trong dải mép dưới), rồi diễn tư thế báo tin. Dòng tin hiện có (cần duyệt / xong) giữ nguyên.
- **Rủ chơi**: Rose nói một câu khóa `invite.game` (thêm vào lời thoại Rose); nếu người dùng bấm Rose trong 20 giây sau đó thì mở Sổ tay ở thẻ Trò chơi. Lời thoại `silent` hoặc câu không hiện được → bỏ lượt rủ, không mở gì.
- **Vị trí nhà**: chỗ người dùng thả Rose lần cuối là “nhà”; ở Nhẹ Rose luôn quay về nhà sau mỗi lượt dạo. Vị trí nhà lưu như vị trí hiện tại.
- **Cách đi**: có chuỗi đi bộ thì phát chuỗi và dời cửa sổ theo bước chân (tốc độ cố định, khoảng 60–120 px/s logic); chưa có thì dùng rig + nhún nhẹ. Hướng mặt theo hướng đi.
- **Chọn hành động kế tiếp** (học từ chuỗi hành vi của dsh-whale-pet): khi rảnh, sau mỗi lượt diễn chọn ngẫu nhiên có trọng số giữa đứng nghỉ (rig), đi dạo, theo con trỏ, rủ chơi, theo các giới hạn ở bảng trên. Việc vặt (tư thế có sẵn) vẫn do `PoseDirector` lên lịch như 0.4.0.

### 5.5 Khay và cài đặt

- Submenu **Mức chủ động**: Tắt / Nhẹ / Vừa / Mạnh (nút chọn một), giống cách làm submenu Lời thoại. Đổi có hiệu lực ngay, lưu cùng cài đặt hiện có. Mặc định Nhẹ khi nâng cấp từ 0.4.0.
- Không thêm cài đặt chi tiết khác trong bản này.

### 5.6 Manifest schema 1.1

- Thêm hai khối tuỳ chọn: `rig` (lớp, cha, z, pivot, ảnh, ảnh mắt theo trạng thái) và `clips` (sheet, khung, thời lượng, lặp, neo, mốc, khoá lớp). Thêm `motion` ánh xạ cách dùng: `idle_rig: true`, `walk: "<clip>"`, `states.<state>.clip`.
- Pack 1.0 vẫn hợp lệ, hành xử như 0.4.0. Pack 1.1 thiếu `rig`/`clips` cũng hợp lệ.
- Validator: ID duy nhất, đồ thị cha không vòng, ảnh/clip tồn tại, đường dẫn không thoát thư mục pack, thời lượng hữu hạn > 0, số khung ≤ giới hạn, kích thước file/sheet có giới hạn, không thực thi gì từ pack.

## 6. Kiểm thử và nghiệm thu

- Unit (đồng hồ giả, số ngẫu nhiên cố định): bộ chủ động theo từng mức và quy tắc chung (agent bận, chờ duyệt, silent, giảm chuyển động, người dùng chạm vào); bộ trộn lớp (một nguồn ghi/thuộc tính, khoá lớp khi chuỗi chạy); thế hệ hoạt ảnh; đặt lại đồng hồ sau khi ngủ.
- Rust: validator schema 1.1, pack 1.0 vẫn qua; giới hạn vùng đi dạo theo từng mức; nút khay.
- Hình ảnh: chụp khung ở 60 Hz cho chớp mắt, đi bộ, chuyển rig ↔ ảnh tĩnh: không khung trống, không nhảy vị trí ngoài ý muốn, không hai bộ tay.
- Máy thật (macOS và Linux X11): đi dạo ở cả 3 mức, kéo giữa lúc đang đi, đến gần khi cần duyệt, nhiều màn hình (chỉ ghi kết quả nếu có), ngủ/thức máy.
- Cổng chất lượng ảnh: chủ dự án duyệt rig và chuỗi đi bộ trên máy thật trước khi đóng giai đoạn.

## 7. Giai đoạn

1. **Rig + bộ chạy + đo**: cắt lớp Rose, schema 1.1, đồng hồ chung, thay ảnh nghỉ bằng rig. Đo CPU/RAM trước khi đi tiếp. ADR-009.
2. **Hành vi chủ động**: khay 4 mức, đi dạo (rig + nhún), đến gần khi có việc, bắt chuyện, nhắc nghỉ, rủ chơi.
3. **Chuỗi đi bộ**: tạo + chỉnh + duyệt; nối vào đi dạo.
4. **Chuỗi gõ phím** (chỉ khi giai đoạn 3 đạt cổng chất lượng).

## 8. Hiệu năng

Đo theo phương pháp trong [PERFORMANCE.md](../../validation/PERFORMANCE.md) (PSS trên Linux), so với 0.4.0 trên cùng máy:
- RAM tăng thêm khi rảnh ≤ 20 MB; ảnh rig + chuỗi đang nạp ≤ 24 MiB sau giải nén (người làm chọn độ phân giải khung phù hợp; khung đi bộ có thể nhỏ hơn 512×512).
- CPU khi rảnh không vượt quá 0.4.0 cộng 1 điểm % (100% = một nhân); khi đi dạo báo cáo riêng.
- Nếu không đạt sau giai đoạn 1: dừng, báo số đo và đề xuất (giảm nhịp, giảm lớp, hoặc ADR đổi sang PixiJS), không âm thầm nới tiêu chí.

## 9. Để lại cho người làm

- Cách cắt lớp chính xác, số lớp tay, kích thước khung chuỗi.
- Đường cong, biên độ, chu kỳ cụ thể của chuyển động công thức (trong giới hạn §5.1).
- Cấu trúc module trong `character-engine` và cách Rust nhận ý định đi dạo, miễn giữ ranh giới: logic hành vi không gọi DOM, Rust giữ giới hạn vùng làm việc.
- Tên trường chi tiết của schema 1.1.

## 10. Các quyết định của người viết (chưa được chủ dự án quyết riêng)

- Mặc định mức Nhẹ; bảng số liệu ở §5.4.
- Agent bận thì không có hành vi chủ động ở mọi mức (kể cả Mạnh); lời thoại công việc không bị ảnh hưởng.
- Mức chủ động không đổi tần suất nói; nhắc nghỉ dùng `care.sit` có sẵn (sửa sau khi đọc mã, chủ dự án đồng ý 12/12).
- Rủ chơi: bấm Rose trong 20 giây sau câu mời thì mở Sổ tay ở thẻ Trò chơi.
- Đọc vị trí con trỏ toàn cục chỉ khi mức ≠ Tắt; ở Nhẹ chỉ đọc một lần lúc có sự kiện cần duyệt/xong.
- Rig chỉ thay các trạng thái nghỉ; 92 tư thế khác giữ nguyên.
- Giới hạn RAM/CPU ở §8.
