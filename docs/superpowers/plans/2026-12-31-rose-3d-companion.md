# Rose 3D · Kế hoạch triển khai theo giai đoạn

> **31/12/2026 · Bản thử v19 tối ưu trên Linux** — Cả năm giai đoạn đã khởi động. Các mục đã tích thể hiện phần có mã và bằng chứng kiểm tương ứng. Các kiểm tra trên thiết bị thật vẫn được theo dõi riêng.

**Mục tiêu** — Rose 3D phản hồi tinh tế khi bận, tương tác hai chiều khi rảnh và ngừng vẽ khi đứng yên.

**Kiến trúc** — Giữ Rust quản lý các phiên. Tận dụng lựa chọn thoại, trạng thái và thao tác của U2AC. Một bộ điều phối trong WebView cấp tư thế cho một canvas chỉ khi hình thay đổi.

**Công nghệ** — Tauri 2, TypeScript, WebGL, Three.js tương thích trình xem v19, GLB, MP3 cục bộ và Vitest.

**Cơ sở** — [Thiết kế đã duyệt](../specs/2026-12-31-rose-3d-companion-design.md)

## Triển khai song song

Tám worker dùng GPT-6.3 Astra. Bảy worker phụ trách A–G, mỗi người sở hữu một phần mã và kiểm thử tương ứng. Worker thứ tám kiểm bản Tauri trong hồ sơ tạm. Agent chính phụ trách H, quản lý cấu hình dùng chung, ghép mã và giải quyết lỗi tích hợp. Một reviewer riêng kiểm các đường ngắt, chuyển gói và cạnh tranh giữa các sự kiện. Advisor tư vấn trước khi lập kế hoạch và khi đối chiếu kết quả.

| Giai đoạn | Công việc đã ghép vào bản thử | Phụ thuộc để kiểm tích hợp | Việc còn phải xác minh |
|---|---|---|---|
| 0 · Mô hình và vòng vẽ | A giảm lưới và ảnh, B dựng cảnh, H nạp riêng cho Rose đi kèm. Đã mở được cửa sổ Tauri 320 px, chạm và trở về nghỉ | B dùng GLB của A. H dùng duy nhất bộ vẽ B | Đo lại trên màn hình đích và macOS. Kiểm ở nhiều mức DPI |
| 1 · Giao tiếp | B trộn mắt, mí, biểu cảm và xương. C tạo khẩu hình, H theo đồng hồ phát giọng. Đã xem 6 mẫu với hai cách xưng hô và đo thêm 96 mẫu | C ghép B qua bộ điều phối H. Không đọc file âm thanh trong mỗi khung | Nghe và xem trên thiết bị thật, chú ý câu có nhiều nguyên âm, đổi xưng hô, tắt giọng giữa câu và dữ liệu tới muộn |
| 2 · Làm việc | D diễn 18 trạng thái, G cấp sổ và laptop, C chuẩn bị toàn bộ bản thu. H ưu tiên tín hiệu cần duyệt, lỗi và mất kết nối | Core vẫn xác định trạng thái nhiều phiên. D và G dùng cùng hệ tọa độ với B | Phát lại các chuỗi lỗi, mất kết nối lúc đang nói và tiếp tục sau duyệt trong WebView. Đối chiếu các biến thể còn thiếu trong [bảng 92 tư thế](../../../tools/rose-3d/poses.md) |
| 3 · Tương tác | E điều khiển cử chỉ, G cấp bánh, B kiểm điểm chạm, H phân biệt kéo và đáp lại. Đã thử đập tay bằng chuột và phím, kéo và xuyên nhấp ở 320 px | Dùng menu, phím tắt và luồng báo điểm cũ. Chỉ đọc điểm chạm tay hoặc trống khi đang chơi | Thử đường đi, chân trụ, nép, kéo thả, bàn phím, xuyên nhấp và giảm chuyển động trong WebView ở 160, 240, 320, 480 px |
| 4 · Sinh hoạt và biểu diễn | F dựng các tiết mục, G cấp trống và đầu lân. H chờ người dùng và hủy đúng lúc. Đã thấy Rose đáp nhịp và ngừng khi phiên khác cần duyệt | Chỉ chạy một động tác thân. H có thể nhận ánh mắt và lời thoại cùng lúc | Đo độ trễ giữa nhịp gõ và hình hồi đáp. Xem lại tiếp xúc tay, thử ẩn rồi hiện giữa lượt và đo bộ nhớ sau nhiều lần diễn |

**Thứ tự ghép** — Chốt `Pose3D` và đơn vị trước. A, B, C, D, E, F, G có thể làm đồng thời với dữ liệu kiểm. Ghép A + B + H trước để có nhân vật thật, sau đó ghép C, D + G, E + G, F + G. Kiểm chung ở H sau mỗi thay đổi đường vào hoặc ưu tiên. Nếu không có WebGL 2, bản thử báo lỗi hiển thị. Chưa chuyển mặc định hay phát hành.

## Dùng bản thử

Từ gốc repo, dùng `npm run build:rose3d -w apps/desktop` để dựng bản Tauri release không tạo bộ cài. Trên Linux, tệp thực thi là `target/release/u2ac-companion`, dùng cùng thư mục `resources/rose-chibi` bên cạnh. Đây là cùng đường dẫn đầu ra với build release thường. Lệnh dựng không cài ứng dụng hoặc thay thiết lập. Khi chạy, ứng dụng vẫn dùng hồ sơ U2AC hiện có nếu không tách môi trường. Các lần kiểm đã dùng hồ sơ, socket và X11 ảo riêng.

Trên máy Linux này, chạy lệnh sau từ gốc repo sau khi dựng. Nếu đang mở U2AC, thoát bản đang chạy trước khi thử để tránh cùng dùng một socket. Bản release không đóng gói cần đường dẫn plugin đọc MP3 của Tauri. Biến chỉ áp dụng cho tiến trình này.

```bash
GST_PLUGIN_PATH="/usr/lib/U2AC/gstreamer-1.0${GST_PLUGIN_PATH:+:$GST_PLUGIN_PATH}" ./target/release/u2ac-companion
```

Khi chưa cài U2AC, có thể dùng `$HOME/.cache/tauri/gstreamer-1.0/$(uname -m)` nếu có `libgsttauriasset.so` tại đó. Trên máy kiểm tra, hai bản plugin trùng từng byte. Không cần đặt biến cho cả hệ thống.

1. Khi Rose rảnh, chạm đầu để xem nét mặt. Giọng nói tuân theo lựa chọn trong Sổ tay.
2. Bấm chuột phải, chọn **Đập tay**, rồi chạm lòng bàn tay đang giơ. Nếu không đáp trong 5 giây, Rose hạ tay.
3. Chọn **Gõ nhịp cùng Rose**, chờ hết hai nhịp mẫu rồi gõ hai lần lên mặt trống. Có thể dùng Enter hoặc Space trong chế độ bàn phím. Chạm hụt không được tính là vỗ hay cộng điểm.
4. Thử **Múa lân**, **Ngân nga** hoặc **Nhún theo nhịp**. Bản thử diễn bằng 3D, chưa có bản nhạc hay bản thu ngân nga mới. Khi công việc bắt đầu, Rose hạ tay trong khoảng 220 ms. Nếu đang chờ người chơi, Rose kết thúc lượt chờ. Cảnh báo luôn được ưu tiên ngay.

## Giới hạn chung

- Nguồn duy nhất là v19 trong `/home/workspace/rose_3d/outputs/ROSE_DELIVERY`, chỉ đọc. Không đụng rose219.
- Bản thử riêng `VITE_ROSE_3D=1` cho Rose đi kèm. Không thay mặc định, nhập gói, dữ liệu, hook, quyền, Sổ tay hoặc điểm thưởng.
- Đợt 0–4 khởi chạy song song theo quyền sở hữu file dưới đây. Worker dùng GPT-6.3 Astra. Các đợt 1–4 dùng chung hợp đồng, kiểm tích hợp sau khi có mô hình.
- Cảnh báo ngắt tức thì. Công việc bình thường khép cử chỉ hiện tại rồi chuyển sang bận. Khi ẩn, hủy chuyển động. Không phát lại việc đã bị ngắt.
- Đường dẫn mã dưới đây tính từ `apps/desktop/src/rose3d/`. Kiểm thử tại `apps/desktop/test/rose3d-*.test.ts`. Dùng `npm test -- rose3d` cho từng nhóm. Mỗi nhóm bắt đầu với ca kiểm thể hiện yêu cầu trước khi nối mã, chạy lại sau khi hoàn thành.

## Trọng tâm rà soát

1. Cảnh báo từ phiên khác chen ngang nhịp chơi hoặc lúc MP3 tải chậm. Kiểm ở B, D và H.
2. Timer kiểm thoại mỗi giây, cử chỉ đã khép hoặc con trỏ bất động không được giữ vòng vẽ. Kiểm ở H.
3. Đổi cỡ, giảm chuyển động, ẩn rồi hiện, thay gói khi mô hình còn tải. Kiểm ở B và H.
4. Nhịp gõ, đập tay tranh chấp với kéo 4 px, vỗ và bấm ba lần. Kiểm ở E, F và H.
5. Lỗi audio hoặc tắt giọng giữa câu phải trả môi về nghỉ, giữ chữ theo thiết lập. Kiểm ở C và H.

---

## Giao diện dùng chung

Bộ điều phối sở hữu `types.ts`. Các hàm tạo tư thế thuần nhận thời gian **ms** tính từ đầu động tác. Góc xương **độ**, thứ tự YXZ, độ lệch từ dáng nghỉ GLB. Trục +Y hướng lên, +Z hướng ra trước. Trọng số nét mặt 0–1 theo `asset.extras.rose.expressions` hoặc tên morph v19. Trình vẽ nhận tư thế tuyệt đối mỗi khung. Bộ điều phối chọn một hành động thân, sau đó trộn ánh mắt và khẩu hình.

```ts
type Vec3 = [number, number, number]
type Prop = 'book' | 'laptop' | 'cake' | 'drum' | 'lion' | 'cup'
interface Pose3D {
  bones?: Record<string, Vec3>
  face?: Record<string, number>
  gaze?: [number, number]
  offset?: Vec3
  prop?: Prop
  lion?: { jaw: number; blink: number; gaze?: number; sway?: number }
  sip?: number
  holdUntil?: number
}
```

### A · Đợt 0 · Mô hình

- [x] Kiểm số xương, tên 22 kênh, tệp ảnh, liên kết da và trọng số của GLB đầu vào. Lưu phép kiểm trong công cụ ở `tools/rose-3d/` tính từ gốc repo.
- [x] Tạo `rose-desktop.glb` từ v19, giảm tóc và texture, thử 60–100 nghìn tam giác. Không ghi lại nguồn. Giữ từng kênh biểu cảm, mắt và đường viền.
- [x] Đọc lại đầu ra, xác nhận 98 khớp, 22 kênh, chỉ số hợp lệ và kích thước thực. So các dáng ở bốn cỡ với nguồn trong H.
- [ ] So độ mảnh của viền váy, độ ổn định tóc và mắt khi chuyển động liên tục ở 480 px và các mức DPI của máy đích.

### B · Đợt 0–1 · Cảnh và khuôn mặt

- [x] Kiểm ánh nhìn trong [-1,1], biểu cảm chồng nhau, đổi tư thế trả xương cũ về nghỉ. Dùng `rose3d-stage.test.ts`.
- [x] Tạo `stage.ts`, xuất `createStage(canvas: HTMLCanvasElement): Promise<RoseStage>`. Nhận GLB từ A, đạo cụ từ G. `draw(pose: Pose3D): void`, `hit(x: number, y: number): 'hand'|'drum'|null` dùng tọa độ chuẩn hóa từ trên trái, `dispose(): void`.
- [x] Áp dụng xương, biểu cảm, tóc và camera. Kiểm canvas alpha, đổi cỡ, tháo cảnh, không có RAF riêng. Kiểm hiển thị thật sau A và G.
- [ ] Kiểm việc giữ hình và vẽ lại đúng trạng thái sau khi cửa sổ mất rồi nhận lại vùng hiển thị trên Linux X11 và macOS.

### C · Đợt 1–2 · Khẩu hình

- [x] Dùng `tools/voice/` kiểm sáu bản thu mẫu, gồm đầu và cuối im lặng và khoảng nghỉ. Phân tích nguyên âm trong văn bản tiếng Việt và mức năng lượng âm thanh để ước lượng mốc ngoại tuyến.
- [x] Tạo mốc cho 1.272 MP3, kiểm mã câu, thứ tự mốc, giới hạn thời gian và câu không audio. Báo riêng số giải mã, tạo được mốc và khớp hình đã xem.
- [x] Trong `lips.ts`, xuất `loadLips(url: string): Promise<(seconds: number) => Record<string, number>>`. Chỉ tải nhóm dữ liệu chứa câu đang phát. Kiểm `rose3d-lips.test.ts` ở thời điểm trước, trong, sau câu và khi URL sai.
- [ ] Nghe trực tiếp và xem khẩu hình trên loa thật ở cả hai cách xưng hô. Thử đổi câu, tắt giọng, ngắt do cảnh báo và kiểm miệng trở về nghỉ trên WebView.

### D · Đợt 2 · Đồng hành khi làm việc

- [x] Lập ca kiểm cho đủ 18 giá trị PresentationState, duyệt, lỗi, ngắt, mất kết nối, nhiều phiên và hai lệnh giống nhau.
- [x] Tạo `work.ts`, `workPose(state: PresentationState, ms: number): Pose3D` và `workDuration(state: PresentationState): number`. Gật, ghi sổ và gõ có điểm dừng. Huy hiệu và dòng tin vẫn thuộc ứng dụng.
- [x] Đối chiếu cách thể hiện 92 tư thế hiện tại, ghi những chỗ còn thiếu. Kiểm tư thế cuối ổn định bằng `rose3d-work.test.ts`.
- [ ] Chạy các trạng thái còn lại trong WebView, đặc biệt lỗi và mất kết nối khi đang nói. Đối chiếu sự kiện đến từ các phiên khác nhau với huy hiệu và dòng tin.

### E · Đợt 3 · Cử chỉ và di chuyển

- [x] Kiểm điểm đầu/cuối, chân trụ, hướng bước, phản ứng theo vùng, tư thế đợi đập tay và kết thúc đập tay.
- [x] Viết `gestures.ts` xuất `gesturePose(id: Gesture, ms: number): Pose3D` và `gestureDuration(id: Gesture): number`. Hỗ trợ chạm đầu, bụng, đuôi, ba lần, kéo, thả, ăn, chọc, khen, vỗ tay, giơ tay, đập tay, đi, đứng lên, ngồi, nép, nhấp cà phê, giơ chữ V và xoa tay.
- [x] Kiểm `rose3d-gestures.test.ts`. Đầu vào và báo điểm chỉ qua đường cũ ở H.
- [ ] Thử kéo, thả, đi, ngồi, nép cạnh, bấm ba lần, xuyên nhấp và đập tay bằng bàn phím trên cửa sổ thật. So điểm trước và sau một lượt để loại trừ cộng trùng.

### F · Đợt 4 · Biểu diễn và gõ nhịp

- [x] Viết ca kiểm bằng thời gian giả cho hai nhịp người dùng, bỏ qua, ngắt khi chờ và lúc diễn, không tự chạy lại.
- [x] Tạo `performance.ts` xuất `performancePose(id: Show, ms: number, gapMs?: number): Pose3D` và `performanceDuration(id: Show, gapMs?: number): number`. Gồm múa lân, ngân nga, nhún vai, trống mẫu và đáp, chỉnh kính, vươn vai, ngáp. H điều khiển hai lần gõ và đồng hồ.
- [x] Kiểm `rose3d-performance.test.ts` cho nhịp mẫu, khoảng người dùng, kết thúc ổn định và sinh hoạt. Không tự phát nhạc, không mic.
- [ ] Kiểm ngắt giữa lúc múa hoặc đang đợi nhịp khi ẩn, chuyển bận và bật giảm chuyển động. Đo riêng khoảng cách giữa hai thao tác và giữa hai khung tay chạm trống.

### G · Đợt 2–4 · Đạo cụ

- [x] Tạo `props.ts` xuất `createProp(id: Prop): THREE.Group` cùng hệ tọa độ v19. Tạo sổ, laptop, bánh, cốc, trống và đầu lân theo nhu cầu. Đặt tên mặt trống `drum-head`.
- [x] Kiểm `rose3d-props.test.ts` cho hình học hữu hạn, có mặt trống và vùng nhìn. B giải phóng khi bỏ đạo cụ. Kiểm bằng ảnh mẫu trong Chrome.
- [x] Xem các khung đầu, giữa và cuối khi đưa bánh lên miệng, đánh trống và múa lân ở các cỡ cửa sổ. Ghi vị trí nếu tay xuyên đạo cụ hoặc bị cắt khỏi khung.

### H · Đợt 0–4 · Ghép và kiểm chứng

- [x] Chủ trì quản lý phụ thuộc, hợp đồng, `controller.ts`, `../overlay.ts`, `../voice.ts`, CSS và đường vào thử nghiệm. Thử trước chuỗi yên → chạm → quay đầu → một câu → yên. Kiểm tự động với dữ liệu giả, kiểm WebView với thao tác chuột mô phỏng trong X11 ảo và sự kiện mô phỏng đi qua hook.
- [x] Một lịch vẽ với mức yêu cầu 15/20/24/30 FPS tùy chuyển động, chưa đo FPS thực. Kiểm thời điểm dừng, chớp mắt ngắn, thay trạng thái khi đang bận, ngắt tức thời và khép động tác khi bận bình thường. Dùng `rose3d-controller.test.ts`.
- [x] Nối menu, phím, vùng chạm, kéo, tín hiệu di chuyển và phát thực. Kiểm giữ hành vi cũ khi bản thử tắt và khi dùng gói khác. Đã kiểm nhánh bấm hụt không gọi báo điểm.
- [x] Chạy `npm test`, `npm run typecheck`, `npm run build -w apps/desktop` ở cả hai chế độ và kiểm Rust khi có thay đổi liên quan. Kiểm release Tauri biệt lập nếu có môi trường, xác nhận hình và ghi thiếu sót. Không cài lên hồ sơ người dùng.
- [x] Đo trên Linux cùng bản release 0.5.0, 3 lần khởi chạy mỗi bản, từng trạng thái 3 × 60 giây sau làm nóng 30 giây, 100 lượt phản hồi và 3 × 10 tiết mục. Xem bảng và giới hạn bên dưới.
- [ ] Đo đối chứng trên macOS Apple Silicon, đo riêng giải mã trong WebKit, đối chiếu tải GPU theo thời gian nếu trình điều khiển cung cấp số liệu liên tục.
- [x] Review độc lập thay đổi kiến trúc, đối chiếu phần còn thiếu trước khi chuyển mặc định. Không phát hành trong đợt thử.

## Cập nhật qua năm giai đoạn

**0 · Dữ liệu và lịch vẽ.** Mô hình giữ nguyên số tam giác sau lần giảm thứ hai. Dữ liệu GPU cho biểu cảm giảm từ 5.803.936 xuống 2.901.968 byte. Thay bước lọc môi trường lúc mở bằng dữ liệu đã lọc trong `room.bin` (16.380 byte). Bản đồ ánh sáng chiếm xấp xỉ 64 KiB thay cho 4 MiB theo định dạng texture. Ảnh có chênh nhẹ ở phản chiếu kính và màu lân khi đổi ánh sáng. Bộ điều phối bỏ qua thời gian tay giữ cốc, giữ chữ V hoặc đứng đợi giữa hai nhịp trống. Đồng hồ giọng vẫn chạy khi đang nói.

**1 · Khẩu hình.** Ngoài sáu bản đã xem, lấy 48 cặp anh/chị, chia đều 24 tệp mỗi nhóm ngắn, dài, nhiều dấu ngắt và nhiều nguyên âm. Giải mã được 96/96 và đối chiếu đầy đủ 96 đường khẩu hình. So mốc mở trên 0,1 với RMS của cửa sổ 10 ms từ −40 dBFS kéo dài ít nhất 30 ms. Có 94/96 trong ±80 ms ở cả hai đầu. Sai số tuyệt đối p50/p95 ở đầu là 20/30 ms, ở cuối là 10/30 ms. Hai ngoại lệ đầu câu nhỏ là work.multi[0] giọng chị (+160 ms) và idle.chat[78] giọng anh (+130 ms). Trong 93 khoảng lặng dài ít nhất 160 ms, bỏ 40 ms mỗi đầu, không thấy mở miệng ở 3.017 mẫu. Chrome phát âm thanh với bộ ghi lệnh vẽ, 14/14 ca tạm ngừng, thay câu, hủy, lỗi hoặc ngắt đều trả môi về nghỉ. Đây là kiểm thời gian theo năng lượng. Vẫn cần nghe và đánh giá âm vị.

**2 · Trong lúc làm việc.** Dựng và xem 36 khung 320 px của 18 trạng thái. Hai khung đang gõ và đã nghỉ ban đầu giống hệt vì nắp laptop che tay. Sau khi thêm hai nhịp đầu nhẹ, hai khung khác 18.818 pixel. Khi ghi sổ, mắt và đầu theo tay. Ảnh cuối của cả hai động tác giữ nguyên. Không thêm trạng thái, giờ nhắc hay ý nghĩa cho tín hiệu hoàn thành.

**3 · Tương tác.** Thêm cúi đầu khi được vỗ, co gối lấy đà và tiếp đất khi bấm ba lần, chuyển trọng tâm khi bước, thu chân khi kéo. Thả sớm thì hạ từ đúng độ cao hiện tại. Khi bận, cốc về ngang ngực trước khi Rose buông tay. Kiểm release trên X11 ảo, WebKitGTK dùng llvmpipe riêng. Ba lần chạm cùng vị trí khi tắt, bật, tắt xuyên nhấp, cửa sổ dưới nhận lần lượt 0, 1, 0 lần. Lúc viết mã và bật giảm chuyển động, che kín 320 × 320 px làm thay đổi toàn bộ ảnh. Bỏ che trả lại đúng từng pixel. Đã kiểm chín tình huống trong các lượt WebKit riêng, gồm đập tay bằng Enter, gõ hai nhịp bằng Space, kéo thả, xuyên nhấp, che cửa sổ, giảm chuyển động, hai phiên, báo lỗi và cập nhật lúc ẩn. Một lượt bị SIGTERM sau khi ẩn trống. Lượt khác xác nhận cảnh báo tới khi đang ẩn và hiện đúng khi mở lại. Chưa xác minh trọn chuỗi trong cùng một lượt.

**4 · Sinh hoạt và biểu diễn.** Tham khảo [Whale Pet](https://github.com/luweiyabo/dsh-whale-pet#音乐舞蹈6), [Whale Musume](https://github.com/Sutera-Diffusus/dsh-whale-musume), [bản đối chiếu sẵn có](../../validation/UPSTREAM_AUDIT.md) và 64 khung múa lân 2D của Rose. Dựng chuyển động riêng bằng xương, nét mặt và hình học 3D. Không chép ảnh, âm thanh hoặc mã biểu diễn từ dự án mẫu. Bộ chọn sinh hoạt hiện tại cung cấp các lượt uống cà phê, giơ chữ V, xoa tay khi lạnh, vươn vai, ngân nga và chỉnh kính. Một lượt đã bỏ qua hoặc bị che sẽ không diễn lại. Không thêm lịch hoặc quyền đọc thời tiết.

![Sáu tư thế trong bài múa lân Phật Sơn của Rose 3D](../../images/rose-3d-lion-dance.jpg)

**Lân Phật Sơn.** Đối chiếu [ảnh nghệ nhân trên Dương Thành Vãn Báo](https://ep.ycwb.com/epaper/ywdf/resfile/2019-04-03/FA14/ywdfycwbdfb20190403FA14.pdf#page=1) và [ảnh vẽ hoa văn của Quảng Đông](https://www.qb.gd.gov.cn/img/0/428/428233/808721.jpg). Dựng lại bằng hình học của Rose với sừng, vòng mắt nhiều lớp, trán, mí, hàm và tua. Mắt xoay trước khi đầu chuyển hướng. Tua có độ trễ theo cú nghiêng. Đầu lân giảm từ 24.912 xuống 18.144 tam giác. Số lưới tăng từ 3 lên 7 để các bộ phận chuyển động độc lập, cùng dùng một vật liệu. Chỉ nạp đạo cụ khi biểu diễn và giải phóng khi kết thúc.

Bài diễn riêng của Rose có 28 mốc trong 6 giây. Tham khảo [hồ sơ tỉnh sư Quảng Đông của Bảo tàng Di sản văn hóa phi vật thể Trung Quốc](https://www.ihchina.cn/ccr_detail/12870), [trình tự hái lộc tại Trung Sơn](https://www.zs.gov.cn/wglj/wlzs/whyc/fwhyc/content/post_2590639.html) và [ảnh biểu diễn tại Tổ Miếu Phật Sơn](https://static.nfnews.com/content/202410/03/c10138993.html?enterColumnId=0). Rose chào ở 0,6 giây, liếc rồi dò trái/phải, chuyển trọng tâm, hạ gối lấy đà ở 2,82 giây. Cú bật tượng trưng cho hái lộc kéo dài từ 3 đến 3,32 giây, đỉnh ở 3,16 giây cao thêm 12,5 cm. Tiếp đến là khuỵu gối, nhai, rũ bờm, nhả lộc và chào kết. Đây là cách điệu cho một nhân vật.

Đã xem 24 mẫu đầu lân ở 160, 240, 320, 480 px. Video kiểm 768 × 768 px giải mã đủ 180 khung ở 30 FPS. Cả 181 ảnh gồm tư thế nghỉ sau cảnh đều nằm trong khung, khoảng hở nhỏ nhất 34 px. Ở góc máy sân khấu, hai vệt tóc sẫm trong miệng ở đỉnh bật đã hết. Tốc độ video dựng từng khung không biểu thị FPS thực của ứng dụng. Sau lượt thử, giới hạn vẽ ở 20 FPS trong phần chào, đảo đầu và cúi, tối đa 30 FPS trong đoạn 2,7–3,5 giây để giữ nhịp bật và tiếp đất. Giọng nói vẫn ưu tiên 24 FPS. Mốc thời gian tính theo đồng hồ nên không đổi chiều dài tiết mục.

Đã xem 48 ảnh SwiftShader ở 160, 240, 320 và 480 px, gồm bánh ở 34/850/1.666 ms, trống ở 240/400/880 ms, lân ở 300/3.160/5.450 ms và hạ cốc ở 0/110/220 ms sau khi ngắt lúc 1.300 ms. Ban đầu có 8 ảnh bánh lơ lửng. Đã sửa, chụp lại 12 ảnh bánh. Tổng 60 ảnh đã xem, bộ cuối 48/48 khung không cắt viền hay lơ lửng, khoảng hở nhỏ nhất 3 px. Chưa kiểm xuyên khối từ mọi góc nhìn.

## Số đo bản release trên Linux trước đợt tối ưu 4,74 MB

Đã chạy đủ 3 lượt 2D và 3 lượt 3D cuối, thu 2.196 khoảng đo mỗi giây. Nhật ký xác nhận 30/30 lệnh Múa lân ở mỗi bản. Có ảnh kiểm các tư thế và lúc trở về nghỉ. Một lượt 3D thăm dò trước điều chỉnh được tách khỏi kết quả chính. Các giá trị dưới đây là trung vị theo lượt, dung lượng tính theo MiB.

| Trạng thái | CPU 2D / 3D, % một nhân | RAM riêng 2D / 3D | PSS 2D / 3D | VRAM 2D / 3D |
|---|---:|---:|---:|---:|
| Nghỉ tự nhiên | 21,17 / 6,54 | 194,9 / 362,8 | 266,8 / 439,8 | 20,0 / 75,4 |
| Giữ tư thế viết mã | 23,08 / 4,26 | 208,7 / 367,2 | 280,1 / 445,8 | 20,0 / 74,6 |
| Giảm chuyển động | 3,41 / 3,63 | 209,8 / 369,5 | 281,7 / 452,7 | 20,0 / 74,6 |
| Ẩn | 1,60 / 2,95 | 206,6 / 370,3 | 278,3 / 453,6 | 20,0 / 74,6 |
| 10 lượt múa lân | 29,09 / 68,55 | 232,1 / 375,2 | 305,0 / 458,8 | 20,0 / 78,4 |
| Phút nghỉ sau khi múa | 28,89 / 6,29 | 232,2 / 373,3 | 303,9 / 454,4 | 20,0 / 78,5 |

- **Khi nghỉ** CPU giảm khoảng 69% so với 2D, nhưng vẫn cao hơn mục tiêu thử dưới 1% một nhân. Rose 3D giữ thêm 168 MiB RAM riêng và 55,4 MiB VRAM. Khi ẩn hoặc bật giảm chuyển động, CPU 3D không thấp hơn 2D. Vòng vẽ đã dừng giữa các thay đổi, tiến trình và bộ nhớ của cảnh vẫn tồn tại.
- **Đối chiếu tối ưu** Ba lượt với GLB 9,08 MB và ánh sáng cũ cho CPU nghỉ 6,74%, USS 396,7 MiB và VRAM 107,4 MiB. Bản 6,21 MB và ánh sáng mới giảm khoảng 33,9 MiB USS và 32,1 MiB VRAM. Số đo này bao gồm cả hai thay đổi.
- **Đối chiếu riêng lịch vẽ khi múa** Đo ngay sau 30 giây làm nóng, mỗi lịch 3 lượt, mỗi lượt 66 giây. Cả hai nhận 30/30 lệnh chọn từ menu. CPU với giới hạn 30 FPS là 75,18% (75,17–75,60%). Khi giữ tối đa 30 FPS cho đoạn bật và tiếp đất, 20 FPS ở phần còn lại, CPU là 67,58% (64,15–67,78%), giảm 10,1% theo trung vị. VRAM trung bình theo lượt gần như giữ nguyên ở 78,5 MiB. Có một lần SIGTERM khi đang làm nóng, chưa phát lệnh múa, đã tách riêng và chạy lại. Hai nhóm chạy ở thời điểm khác nhau trên máy dùng chung. Kết quả 68,55% ở bảng chính là sau khi đã qua các trạng thái khác (46,46–70,11%). Các lệnh trong nhật ký xác nhận ứng dụng nhận yêu cầu, chưa chứng minh đã trình bày đủ từng khung của từng lần múa.
- **Hoạt động GPU** Trong ba cửa sổ múa 3D tổng cộng 198 giây, NVML trả 26 mốc SM theo PID, từ 4 đến 27%, trung vị trong các mốc được trả là 7,5%. Khi nghỉ tự nhiên có 5 mốc từ 5 đến 9%. Với 2D, NVML thấy bộ nhớ đồ họa của ứng dụng nhưng không trả mốc SM theo PID. Không đủ dữ liệu tính tải GPU trung bình cả khoảng hoặc tỷ lệ tăng tải GPU. Phần trăm toàn thiết bị có cả công việc khác.
- **Sau 10 lần múa** Trung vị USS trước, đỉnh, sau 30 và 60 giây lần lượt là 205,4 / 232,8 / 232,7 / 217,7 MiB ở 2D và 371,2 / 381,3 / 373,3 / 373,1 MiB ở 3D. Chênh sau 60 giây từng lượt 3D là +2,89 / +1,93 / −1,78 MiB và VRAM từ 74,64 lên 78,45 MiB. Khoảng đo này chưa loại trừ tăng bộ nhớ lâu dài.
- **Khởi động** Từ tạo tiến trình đến ảnh đầu, 2D đạt 10,24 giây (4,75–10,30), 3D đạt 19,24 giây (18,97–19,62). Mốc socket lần lượt 9,35 và 9,33 giây. Trung vị riêng từ socket đến ảnh là 0,76 và 9,81 giây. Ứng dụng nhận sự kiện trước khi hiện Rose. Cần chú ý độ trễ khởi động và chi phí giữ cảnh trước khi cân nhắc đổi mặc định.
- **Chạm đầu** Mỗi bản gửi 101 lượt, gồm một lần làm nóng. Cả 202 lần đều có sự kiện CLICK. Trong 200 lần tính kết quả, hai bản đều hiện hiệu ứng 100/100 lần, không bỏ sót. Không có pixel nào vượt ngưỡng ở 200 lần kiểm trước khi chạm. Độ trễ p50/p95 là 62,5/77,8 ms ở 2D và 52,0/72,6 ms ở 3D. Khoảng lấy mẫu quanh khung phát hiện có trung vị 4,8/4,9 ms. Chênh lệch p95 xấp xỉ một lần lấy mẫu.

## Cách đo bản release trên Linux

Dùng hai bản Tauri 0.5.0 không đóng gói, cùng tài nguyên Rose. Bản 2D dùng cấu hình thường, bản 3D dùng `npm run build:rose3d -w apps/desktop`. Mỗi tiến trình có HOME, XDG, D-Bus, Xvfb, socket và cache ứng dụng mới. Không xóa cache hệ điều hành. Dùng Ubuntu 22.04.5, WebKitGTK 2.50.4, Xeon Gold 6230, 40 CPU logic, RAM hệ thống 125 GiB, RTX A5000. Giới hạn cả hai vào cùng 16 CPU logic. Màn hình ảo 1280 × 800, cửa sổ 320 × 320, 96 DPI, một Rose, tắt giọng và chủ động. X11 đi qua Mesa Zink và trình điều khiển NVIDIA. Đã xác minh tên thiết bị trong EGL và tiến trình WebKit 3D mở đúng thiết bị GPU. Tải nền của máy dùng chung không cố định.

Mốc khởi động từ trước lúc tạo tiến trình tới lần chụp đầu tiên có hơn 2.800 pixel màu của Rose trong cửa sổ. Dò sau khi có socket, cách hai lần dò có ít nhất 40 ms và thời gian chụp. Tách thời gian tới socket và tới ảnh. Chưa tách được thời gian giải mã riêng từng ảnh trong chính WebKit. Trong ba lần chạy Chrome SwiftShader có hồ sơ mới, Resource Timing ghi khoảng 67,3–74,0 ms cho yêu cầu GLB 6.211.640 byte từ web nội bộ. Đã quan sát đủ 9 ảnh mỗi lượt. Callback của decode có thể bị chậm do luồng chính đang bận vẽ, nên không dùng độ trễ callback làm chi phí giải mã. Không cộng những số Chrome này vào WebKit.

Sau ảnh đầu chờ 30 giây. Đo lần lượt 60 giây nghỉ có chớp mắt, 60 giây giữ tư thế viết mã sau tín hiệu Edit 2,4 giây, 60 giây bật giảm chuyển động và 60 giây ẩn hẳn. Mở lại, chọn Múa lân 10 lần cách nhau 6,6 giây, kiểm nhật ký menu cùng các ảnh giữa tiết mục, rồi đo thêm 60 giây. Cửa sổ múa 66 giây bao gồm mở menu, đóng cảnh và khoảng nghỉ, độ dài một bài là 5,312 giây ở 2D và 6 giây ở 3D. Không dùng chênh lệch này để suy ra chi phí một khung. Chạy lần lượt từng bản, đảo thứ tự so sánh. Lượt thử 3D trước khi điều chỉnh tốc độ được ghi riêng.

Lấy một mẫu mỗi giây. CPU là chênh lệch user + system của toàn cây tiến trình Tauri và WebKit chia cho giây thực, 100% tương ứng một nhân logic. USS cộng Private_Clean và Private_Dirty, PSS lấy từ smaps_rollup. Loại Xvfb, D-Bus và chương trình đo. Ghi riêng bộ nhớ đồ họa của từng PID theo NVML. Chỉ báo hoạt động SM khi NVML trả mẫu cho PID đó. Không gán phần trăm GPU toàn máy cho Rose, không mặc định khoảng vắng mẫu là 0. Số đại diện là trung vị ba giá trị trung bình mỗi lượt.

Độ trễ đo trong phiên riêng. Sau làm nóng và một lượt chạm thử, gửi 100 lượt chạm đầu XTest cách nhau 4 giây. Dùng vùng cùng màu nền nằm trong vùng đầu của cả hai bản để nhận hiệu ứng chung. Chụp trước 120 ms để kiểm nhiễu. Tính từ gửi nút đến ảnh X11 đầu có hơn 20 pixel thay đổi trên 18 mức màu ở vùng 44 × 42 px quanh điểm chạm. Kiểm từng lần bằng số CLICK của ứng dụng. Mốc này là phản hồi nhìn thấy trên màn hình ảo, chưa đo riêng lúc xương bắt đầu chuyển động hay độ trễ màn hình vật lý.

## Kết quả và giới hạn của bản thử 6,21 MB

- **Mô hình** — [GLB desktop](../../../apps/desktop/src/rose3d/rose-desktop.glb) giảm từ 520.466 xuống 98.712 tam giác, từ 35.062.808 qua 9.081.340 xuống 6.211.640 byte. Bản mới giảm 31,6% so với bản thử đầu. Giữ 98 khớp, 22 kênh biểu cảm, 34 lưới và 9 ảnh. Ảnh quy đổi RGBA8 từ 180 xuống 11,25 MiB trước mipmap và bản sao. Đây là kích thước dữ liệu, chưa phải RAM hay VRAM thực. Dùng `python3 tools/rose-3d/desktop.py --check` để kiểm cấu trúc khi có thư mục nguồn. So 32 cặp ảnh trước và sau lần giảm thứ hai trong cùng điều kiện ánh sáng, toàn bộ trùng từng điểm ảnh. Trình kiểm glTF Khronos báo 0 lỗi và 0 cảnh báo.
- **Chất lượng hình** — Đã xem 24 cặp ảnh trong Chrome SwiftShader ở 160, 240, 320, 480 px, DPR 1. Mỗi cỡ có cười, chớp, quay đầu, đưa tay lên má, bước và đập tay. Tỷ lệ giao trên hợp của vùng nhân vật với alpha ≥ 128 đạt 98,21–98,66%. Ở 480 px một số tóc con, đuôi tóc và viền váy mảnh hơn. Vòng tóc trên đỉnh khi cúi đầu cũng có ở bản gốc. Tóc theo tư thế cân bằng, chưa có chuyển động trễ độc lập.
- **Khẩu hình** — 636/646 câu có hai bản thu. Đã có sẵn, giải mã và tạo mốc cho 1.272/1.272 MP3. Mười câu còn lại không có giọng. [Công cụ](../../../tools/voice/build-lips.py) ước lượng năm nhóm nguyên âm từ lời Việt và năng lượng từng khoảng 40 ms. Dữ liệu chia 32 nhóm tải theo yêu cầu, tổng 209.746 byte. Đã phát và xem 6/6 mẫu trong Chrome. Cả sáu đều thay đổi khẩu hình và khép môi lúc ngắt, cuối câu. Đã thử tạm dừng, dừng và hủy khi chờ trên mẫu đầu tiên. Chưa xác nhận độ khớp âm vị hoặc nghe toàn bộ kho.
- **WebView** — Trên WebKitGTK với Xvfb và bộ vẽ phần mềm, đã kiểm menu, chạm đầu, đập tay, gõ hai lần, đáp nhịp và ngắt do phiên khác cần duyệt. Gửi 7 sự kiện hook mô phỏng, nhật ký ghi đủ 7 lần chuyển trạng thái. Có sổ khi đọc, laptop khi viết mã và huy hiệu khi cần duyệt. Chưa suy rộng ra toàn bộ 18 trạng thái trên WebView.
- **Giọng trong Tauri** — Lượt đầu thiếu thiết bị âm thanh và lượt dùng riêng đầu ra PulseAudio ảo chưa phát được. Bản chạy trực tiếp cần plugin GStreamer cho giao thức `asset://`. Khi thêm đường dẫn plugin trong riêng tiến trình kiểm, nhật ký xác nhận hai MP3 khác nhau được mở từ hai lượt chạm và chọn Khen. Đầu ra ảo nhận hai đoạn PCM khác 0, ảnh cho thấy môi có chuyển động. Cả hai mẫu dùng cách xưng hô “anh” vào ban đêm. Chưa nghe qua loa thật, chưa kiểm từng âm và chưa khẳng định đã phát đủ câu trong cả hai lượt.
- **Dừng vẽ** — Kiểm bản frontend đóng gói trong Chrome SwiftShader ở 320 px với IPC mô phỏng, mức chủ động tắt, giọng tắt và không di chuột. Sau khi tải xong, lặp ba lượt trong cùng trang với tài nguyên đã nạp. Mỗi lượt đếm lệnh vẽ WebGL của canvas trong 1,5 giây khi nghỉ trước chớp mắt, 1,5 giây sau khi đã vào tư thế đọc và 1,5 giây khi ẩn. Cả 9 khoảng đều có 0 lệnh vẽ. Cả 3 lần chuyển sang đọc đều có lệnh vẽ. Thử nghiệm này không đo mức tiêu thụ của tiến trình, bộ ghép hình hệ điều hành hay tải GPU thực.
- **Rà soát** — Đã xử lý bấm hụt, chuyển tư thế ở mép, gói ngoài trùng ID, nhiều trạng thái bận nối tiếp, nhịp đáp, ánh mắt khi ngồi và vỗ tay theo lời Khen. Ba ca hồi quy xác nhận tín hiệu hiển thị lời Khen đến trễ không được hủy màn gõ trống hay làm sống lại giọng đã dừng. Reviewer đã đối chiếu lại phần sửa, gồm cả lượt sinh hoạt bị che, thời gian giữ yên, hạ cốc, bánh, nhịp làm việc và giới hạn khi múa.
- **Kiểm tự động** — `npm test` đạt 569/569 ca thuộc 37 tệp. `npm run typecheck`, kiểm kiểu desktop, hai bản dựng và `cargo fmt --all --check` đều đạt. Bản dựng thường không chứa GLB, mã vẽ 3D hoặc 32 nhóm khẩu hình. Bản 3D nạp riêng mô-đun hiển thị khoảng 681 kB sau rút gọn, Vite cảnh báo vượt mức 500 kB.
- **Rust và X11** — `cargo test --locked -p u2ac-desktop` đạt 235 ca, mặc định bỏ qua ba ca cần Xvfb. Đã chạy riêng cả ba. Hai ca phân phối sự kiện cửa sổ đạt trên debug. Ca `companion_notice_dispatch_does_not_log_private_data` hai lần hết hạn 60 giây khi chờ socket debug, trước bước kiểm nhật ký. Ca này đạt trên release với `--features custom-protocol` và cùng giới hạn 60 giây, bao gồm đối chiếu dữ liệu riêng tư trong stdout và stderr. Chưa xác định nguyên nhân bản debug khởi động chậm.

## Đợt tối ưu 4,74 MB

**Mô hình.** [Quy trình tạo GLB](../../../tools/rose-3d/desktop.py) tách các tam giác da mặt bất động khỏi phần có 22 kênh biểu cảm. Chỉ số khớp và các trọng số chỉ có 0 hoặc 1 dùng số nguyên 8 bit. Giữ 98.712 tam giác, 98 khớp và nguyên vẹn 9 tệp JPEG. Kích thước GLB giảm từ 6.211.640 xuống 4.742.408 byte, tương đương 23,7%. Khronos ghi nhận 0 lỗi, 0 cảnh báo. Trên Chrome SwiftShader, 40/40 cặp ảnh RGBA trùng từng pixel ở 160, 240, 320, 480, 640 px cho hai khẩu hình, cười, nhắm mắt, quay đầu, tay chạm má, bước và đập tay. Đây là so sánh giữa hai bản desktop có cùng tư thế, ánh sáng và máy quay.

Ở lần vẽ đầu 320 px, số lệnh vẽ tăng từ 37 lên 38 và giữ 18 chương trình shader. Bộ đệm WebGL giảm từ 3.489.440 xuống 3.016.376 byte, texture biểu cảm từ 2.901.968 xuống 1.571.760 byte. Tổng giảm 1,72 MiB riêng hai phần này. VRAM do trình điều khiển cấp cho toàn bộ tiến trình được đo riêng.

**Khởi động.** Kiểm tra ảnh nhỏ theo lô tối đa 32 tệp, tối đa hai luồng. Ảnh lớn vẫn giải mã tuần tự. Kiểm đủ nguồn lẫn bản sao và trả bộ nhớ trống sau khi nạp trên GNU/Linux. Với 1.375 tệp mỗi lượt, bỏ một cặp làm nóng rồi chạy xen kẽ ba cặp. Từ đầu kiểm thư mục đến hết sao chép và kiểm bản sao, trung vị giảm từ 3,580 xuống 2,685 giây. USS sau bước này giảm từ 18,77 xuống 4,14 MiB. Đỉnh lấy mẫu mỗi 5 ms tăng từ 18,77 lên 20,00 MiB. Phép đo thành phần này chưa bao gồm WebKit.

**Khi nghỉ.** Giữ lịch ngẫu nhiên 3–6 giây giữa các lần chớp mắt. Ở 15 FPS, thay hai khung gần như khép mắt liên tiếp bằng một khung nhắm hẳn, một khung mở nửa và trở về nghỉ. Giữ nguyên chế độ giảm chuyển động. Tránh ghi lại nhãn, quầng sáng và huy hiệu không đổi. Trên Linux, plugin phím tắt chỉ khởi tạo khi bật chế độ bàn phím lần đầu. Sau khi tắt, phím được gỡ đăng ký và plugin còn trong phiên. Đã thử trên Xvfb riêng với năm trạng thái, gồm tắt → bật → tắt → bật và một lần khởi động với chế độ bật sẵn. Ctrl+Alt+R gọi lại Rose đúng khi được bật.

**Đọc giọng trên HDD.** Ca X11 kiểm tra nhật ký thông báo nhiều lần hết 60 giây khi chờ socket. Khi quan sát tiến trình release trên ổ chứa dự án, ở giây 59,6 mới có 1.141/1.272 MP3 tại đích. Luồng thường chờ trang dữ liệu từ ổ. Trên Linux, [hàm đọc trước](../../../crates/character-pack/src/voice.rs) gợi ý cho hệ điều hành đọc theo nhóm 64 tệp. Lúc kiểm chỉ yêu cầu 4 byte tiêu đề. Lúc tạo bản sao riêng, yêu cầu tối đa 256 KiB mỗi tệp. Vẫn mở qua thư mục đã kiểm, chặn liên kết, kiểm định dạng, hạn mức từng tệp và tổng gói. Nếu hệ điều hành bỏ qua gợi ý, các bước đọc thật vẫn chạy. Ca X11 với cùng giới hạn 60 giây sau thay đổi đã đạt trong 9,35 giây, gồm tạo socket, chuyển sang chờ duyệt, trở lại nghỉ và kiểm cả hai luồng nhật ký.

Đo riêng từ kiểm thư mục nguồn đến khi kiểm xong bản sao và trả bộ đệm. Dùng một bản sao trên ổ cứng cơ, đích trên NVMe. Chỉ thay đổi trạng thái cache dữ liệu MP3 của bản sao thử. Kiểm số trang bằng `mincore` trước mỗi lượt. Cả 6/6 lượt với mã cuối xử lý đủ 1.375 tệp, gồm 1.272 MP3 mỗi lượt. Các lượt đối chứng dùng bộ kiểm ảnh hai luồng và chưa đọc trước MP3.

| Dữ liệu MP3 có sẵn | Trước khi đọc trước | Sau thay đổi, ba lượt (giây) | Trung vị (giây) |
|---|---|---|---:|
| 0/7.437 trang | Dừng ở khoảng 96 giây, mới có 214 MP3 ở đích | 16,323 · 19,234 · 14,316 | 16,323 |
| 16 KiB đầu mỗi tệp, 5.088/7.437 trang | 96,927 giây trong một lượt | 11,263 · 10,129 · 11,787 | 11,263 |

Chỉ có một lượt đối chứng ở mỗi điều kiện. Không suy ra tỷ lệ tăng tốc chung hay thời gian tới ảnh đầu từ bảng này. Các lượt kiểm gói với cache ấm và các lượt HDD dùng điều kiện khác nhau.

**Kiểm tra hình và chuyển động.** Ở 320 px trên NVIDIA, ảnh đầu của từng lượt 3D trong đợt so sánh trùng từng pixel với ảnh trước cập nhật. Trong hai cửa sổ làm nóng, mỗi cửa sổ quan sát vùng mắt trong 21 giây, thấy tổng cộng 8 lần chớp. Cả 8 đều có ba lần đổi ảnh, từ nhắm sang mở một phần và khớp lại ảnh mở ban đầu. Khoảng cách chụp p95 lần lượt 12,5 và 12,7 ms. Không đưa các lần quan sát vùng mắt này vào cửa sổ đo CPU.

**Kiểm thử.** 572/572 ca Vitest và 353/353 ca Rust chạy mặc định của hai gói desktop và character-pack đã đạt. Bốn ca cần Xvfb chạy riêng đều đạt, gồm hai ca phân phối sự kiện, bật tắt phím tắt và kiểm nhật ký thông báo. Ba ca đầu chạy trước điều chỉnh đọc trước MP3. Đã kiểm kiểu, định dạng Rust, bản dựng mặc định 2D và bản release thử 3D. Bản thường không đóng gói GLB. Chưa đo trên macOS hay màn hình vật lý.

### Đo toàn ứng dụng sau tối ưu

Cùng cấu hình Linux X11 ảo, WebKitGTK, Zink và RTX A5000 như trên, tài nguyên đặt trên NVMe. Đo lại ba lần mở mới cho mỗi bản 3D, mỗi lần dùng hồ sơ và cache ứng dụng riêng, giữ cache hệ điều hành. Sau ảnh đầu chờ 30 giây rồi đo 60 giây nghỉ tự nhiên. CPU tính bằng tổng thời gian CPU của cây ứng dụng chia thời gian thực, 100% là một lõi logic. Các số dưới đây là trung vị theo lượt.

| Chỉ số | 3D 6,21 MB | 3D 4,74 MB cuối |
|---|---:|---:|
| Tới socket (giây) | 9,32 | 7,31 |
| Tới ảnh đầu (giây) | 18,36 | 15,30 |
| Khoảng từ socket tới ảnh (giây) | 8,43 | 8,42 |
| CPU nghỉ (% một lõi) | 6,14 | 6,03 |
| RAM riêng USS (MiB) | 367,42 | 356,18 |
| RAM phân bổ PSS (MiB) | 444,91 | 441,47 |
| VRAM theo PID (MiB) | 75,37 | 64,68 |

Ảnh đầu từng lượt là 19,43 / 6,62 / 18,36 giây trước và 15,30 / 17,41 / 15,28 giây sau. Tải máy dùng chung biến động. Các trung vị thời gian tính độc lập nên không cộng các cột mốc để suy ra tổng.

**Chưa đạt CPU dưới 1%.** Ba lượt cũ 6,14 / 4,74 / 6,24%, ba lượt cuối 6,14 / 5,88 / 6,03%. Chênh lệch trung vị nhỏ hơn dao động giữa các lượt. Ở bản cuối, trung vị riêng mỗi tiến trình là 4,58% WebKit hiển thị, 1,33% Tauri và 0,13% WebKit mạng. Trong phiên chẩn đoán, hai luồng ở tiến trình Tauri thức khoảng 99 lần/giây mỗi luồng có ngăn xếp trong `libnvidia-glcore`. Không thay trình điều khiển hoặc vô hiệu hóa WebGL.

Ba lượt đầy đủ chạy với cùng mô hình, giao diện và bài múa, ngay trước khi thêm gợi ý đọc MP3 lúc nạp gói. CPU nghỉ tự nhiên khi đó có trung vị 5,63%. Năm trạng thái còn lại dưới đây lấy từ ba lượt đầy đủ này. Đối chiếu với bảng 6,21 MB ở trên.

| Trạng thái | CPU (% một lõi) | USS (MiB) | PSS (MiB) | VRAM (MiB) |
|---|---:|---:|---:|---:|
| Giữ tư thế viết mã | 3,31 | 355,29 | 434,85 | 64,64 |
| Giảm chuyển động | 3,40 | 354,97 | 432,65 | 64,64 |
| Ẩn | 2,75 | 354,66 | 431,89 | 64,64 |
| 10 lần múa lân | 66,08 | 359,38 | 436,25 | 68,08 |
| Phút nghỉ sau khi múa | 5,96 | 357,38 | 434,92 | 68,45 |

Cả ba phiên đã gửi và ghi nhận 30/30 lệnh múa. Trước múa, tại đỉnh lấy mẫu, sau 30 và sau 60 giây, USS lần lượt là 357,87 / 365,25 / 357,41 / 357,18 MiB. VRAM tương ứng là 64,64 / 68,64 / 68,45 / 68,45 MiB. Sau một phút còn thêm khoảng 3,81 MiB VRAM so với trước múa. Chỉ có 36 mốc SM theo PID trong 198 giây biểu diễn, không đủ ước lượng tải GPU trung bình. Phiên sao chép tệp thực thi chưa hoàn tất đã dừng trước khi mở ứng dụng và được loại khỏi số đo.
