# Rose 3D · Kế hoạch nâng cấp tương tác

**31/12/2026 · Đã chốt hướng C và ba quyết định triển khai · U2AC 0.5.0**

**Đã chọn** — Rose dùng 3D thời gian thực cho mọi tương tác, có mô hình tối ưu riêng cho desktop và dừng vẽ khi đứng yên. Tính cách theo hướng C. Khi người dùng làm việc, Rose phản hồi ngắn và nhường sự chú ý cho công việc. Khi người dùng chủ động chơi, Rose có thể chờ và đáp lại bằng cả nét mặt lẫn cử chỉ.

Dùng v19, đồng bộ cả 1.272 bản thu, khép động tác khi bắt đầu bận và ngắt ngay khi có cảnh báo. Triển khai các phần độc lập song song theo [kế hoạch](../plans/2026-12-31-rose-3d-companion.md). Các mốc đo là mục tiêu thử.

## 1. Một lượt tương tác sẽ diễn ra thế nào?

**Khi làm việc.** Người dùng gửi yêu cầu cho Codex. Lúc Rose chuyển từ nghỉ sang bận, cô ngẩng đầu, gật nhẹ rồi nhìn xuống sổ. Chuyển sang viết mã, Rose gõ vài nhịp rồi giữ tay trên bàn phím. Nhiều lệnh liên tiếp cùng loại không làm cô chào lại. Khi lượt kết thúc, Rose ngẩng lên mỉm cười. Dòng tin cho biết phiên nào vừa xong. Nụ cười chỉ báo kết thúc lượt, không hàm ý kiểm thử đã đạt.

**Khi được khen.** Người dùng chọn **Khen** lúc Rose đang rảnh. Rose hơi rụt vai, mắt cười. Nếu bộ chọn thoại chọn câu “Cảm ơn anh, em xin tự thưởng một cái vỗ tay bé xíu”, Rose vỗ tay đúng cuối câu. Cách xưng hô theo thiết lập hiện có. Tắt giọng vẫn có thể hiện chữ. Khi im lặng, Rose chỉ diễn bằng nét mặt và tay.

**Khi chơi cùng.** Người dùng chọn **Gõ nhịp cùng Rose**. Rose gõ mẫu hai nhịp rồi đưa tay chờ. Người dùng gõ lại trên trống, Rose bắt chước khoảng cách giữa hai nhịp và cúi chào. Nếu người dùng bỏ qua, Rose hạ tay và nghỉ. Nếu có yêu cầu duyệt, cô ngừng chơi ngay và giữ tín hiệu cần duyệt. Không thu microphone, không chấm điểm hay ghi thêm tiến độ.

## 2. Những hành vi đáng làm trước

[Whale Pet](https://github.com/luweiyabo/dsh-whale-pet#音乐舞蹈6) gợi ý cách gắn hành động với ý định, giới hạn lặp và cho phép ngắt. Trong [sáu tiết mục âm nhạc](https://github.com/luweiyabo/dsh-whale-pet/blob/main/README.md#音乐舞蹈6), ngân nga và lắc lư có thể thử sớm vì dùng được trực tiếp khuôn mặt, vai và thân của Rose.

| Tình huống | Rose diễn thế nào | Giới hạn để tránh làm phiền |
|---|---|---|
| Người dùng đưa chuột tới gần | Mắt hướng tới con trỏ trong cửa sổ, đầu theo sau một chút, tóc ổn định sau cùng | Dừng cập nhật khi đã nhìn đúng hướng. Không mở rộng theo dõi chuột toàn màn hình |
| Agent đọc, tìm kiếm, viết mã, kiểm thử | Đọc sổ, dò dòng, gõ ngắn, chăm chú chờ | Giữ tư thế cuối khi trạng thái kéo dài. Không phát lặp cả lượt |
| Cần duyệt, lỗi, mất kết nối | Giữ ba dáng phân biệt, nhãn và huy hiệu hiện có | Ngắt phần diễn vui và thoại. Không tự duyệt hoặc phát lại màn diễn đã bỏ |
| Người dùng chạm đầu hoặc khen | Cúi đầu, chớp mắt, mỉm cười hoặc vỗ tay theo câu thoại | Khi bận chỉ đáp ngắn. Dùng tâm trạng và độ thân sẵn có để chọn biến thể |
| Người dùng muốn đập tay | Rose giơ tay, đợi chạm lòng bàn tay rồi khép ngón, cười và hạ tay | Đề xuất cho người dùng chủ động gọi lúc rảnh. Bỏ qua thì kết thúc nhẹ nhàng |
| Rảnh theo mức chủ động đã đặt | Chỉnh kính, vươn vai, đọc sách hoặc ngáp theo buổi | Giữ lịch hiện có, không tăng tần suất nói. Không tự bật nhạc |
| Người dùng mời biểu diễn | Ngân nga, nhún vai theo nhịp, múa lân 3D. Violin và sáo là ứng viên sau | Chỉ nạp đạo cụ cần dùng, cho phép dừng và trả quyền điều khiển ngay |

**Giữ thao tác quen thuộc.** [Cửa sổ Rose](../../../apps/desktop/src/overlay.ts) bắt đầu di chuyển khi giữ nút và kéo từ 4 px. Giai đoạn đầu dùng chạm đầu cho phản ứng được xoa, giữ kéo, ném, bấm ba lần, nép cạnh và menu cũ. Thử động tác vuốt liên tục sau khi chọn cách phân biệt với kéo. Chỉ nhận nhịp gõ trên mặt trống trong lượt chơi đã mở. Giữ Enter/Space để vỗ ở chế độ thường, hỗ trợ chuột và bàn phím cho hành động mới khi được chọn. Không chiếm focus khi người dùng đang làm việc.

**Khi một phiên bắt đầu làm việc giữa tiết mục.** Rose khép lại động tác đang làm rồi chuyển ngay sang tư thế bận, ví dụ đặt tay xuống sau một nhịp trống. Nếu đang đợi người dùng thì kết thúc lượt chờ. Cần duyệt, lỗi và mất kết nối luôn ngắt ngay.

## 3. Cách thực hiện 3D với tải máy thấp

### Các phương án đã cân nhắc

| Phương án | Đánh đổi | Lựa chọn |
|---|---|---|
| Xuất sẵn ảnh từ mô hình 3D | Dùng lại trình phát 2D, ít linh hoạt khi đổi hướng nhìn và khẩu hình | Đã loại |
| 2D thường ngày, bật 3D cho tiết mục riêng | Giảm thời gian có cảnh 3D, phải đồng bộ hai cách thể hiện Rose | Đã loại |
| Một Rose 3D thời gian thực, chỉ vẽ khi có thay đổi | Có thể kết hợp ánh mắt, lời nói và bàn tay theo từng lượt. Mô hình còn chiếm bộ nhớ khi đứng yên | **Người dùng đã chọn** |

### Mô hình cho desktop

Đường dẫn `/home/workspace/rose-3d` chưa có trên máy. Hai nguồn tìm thấy dùng tên xương và biểu cảm khác nhau. Đã chọn v19 tại thư mục có dấu gạch dưới.

| Bản nhẹ đã đọc trực tiếp | Khớp | Điều khiển nét mặt | Tam giác | Dung lượng ảnh ở RGBA8 |
|---|---:|---:|---:|---:|
| `/home/workspace/rose_3d/outputs/ROSE_DELIVERY/ROSE_nhe.glb` · v19 | 98 | 22 | 520.466 | 180 MiB |
| `rose_3d/outputs/Rose-lite.glb` trong repo · rose219 | 40 | 22 | 485.428 | 13 MiB |

Ước tính ảnh bằng tổng chiều rộng × chiều cao × 4 byte, chưa tính mipmap hoặc bản sao. RAM và VRAM thực phải đo riêng. Cả hai GLB đều chưa chứa clip hoạt ảnh. Dùng các tư thế trong trình xem làm mốc tạo chuyển động mới. Giữ tệp gốc nguyên vẹn.

Thử giảm lọn tóc nhỏ, phần váy khuất và độ phân giải ảnh trước. Riêng v19 có 309.522 tam giác tóc, khoảng 59,5% tổng số. Giữ đường viền tóc, kính, mi, môi và bàn tay. Thử bản 60–100 nghìn tam giác rồi so cùng góc với bản gốc khi cười, chớp, quay đầu, đưa tay lên má và bước đi ở 160, 240, 320, 480 px logic. Con số tam giác chỉ định hướng thử.

### Tích hợp vào U2AC

1. Giữ [Rust quyết định trạng thái](../../adr/ADR-003-authoritative-reducer.md) và [một Rose cho mọi phiên](../../adr/ADR-007-single-character-notices.md). Tận dụng các bộ chọn [tư thế](../../../packages/character-engine/src/director.ts), [lời thoại](../../../packages/character-engine/src/speech.ts) và [hành vi chủ động](../../../packages/character-engine/src/proactive.ts). Không suy đoán người dùng đang làm gì từ nội dung màn hình.
2. Thử một canvas WebGL trong cửa sổ Tauri hiện có. Tách phần điều khiển xương, nét mặt và ánh nhìn có thể dùng lại từ trình xem. Giữ [đường hiển thị 2D](../../adr/ADR-009-dom-motion-renderer.md) cho gói cũ. Khi chạy Rose 3D, chỉ một bộ vẽ nhân vật hoạt động. Bản thử dùng tài sản đi kèm, giữ nguyên hợp đồng nhập gói bên ngoài.
3. Khi có sự kiện, chọn tư thế thân, hướng nhìn và biểu cảm tương thích. Vẽ trong lúc chuyển động còn thay đổi. Khi tay, tóc và váy đã ổn định, ngừng cả vòng cập nhật xương lẫn vòng vẽ. Giữ khung cuối. Nhịp kiểm tra thoại mỗi giây của ứng dụng chỉ yêu cầu vẽ nếu hình thực sự thay đổi. Chớp mắt hoặc cử chỉ ngắn chỉ đánh thức bộ vẽ đến khi xong. Khi ẩn thì dừng hoạt ảnh. Khi hiện lại hoặc đổi cỡ, vẽ trạng thái mới nhất. Giữ tùy chọn giảm chuyển động bằng tư thế 3D tĩnh, không chạy múa hay đi dạo.
4. Dùng [giọng cục bộ](../../adr/ADR-008-optional-extended-features.md). Trong [646 câu thoại](../../../characters/rose-chibi/dialogue.vi.json), 636 câu khai báo âm thanh. Cả 1.272 tệp cho hai cách xưng hô đều có trên đĩa. Kết quả phát mẫu trong bản 3D được ghi ở [kế hoạch triển khai](../plans/2026-12-31-rose-3d-companion.md#kết-quả-và-giới-hạn-của-bản-thử). Chuẩn bị trước mốc mở miệng và năm khẩu hình cho từng bản thu. Chỉ nạp nhóm dữ liệu chứa mốc của câu đang phát, đồng bộ theo thời gian phát thực của MP3. Nếu âm thanh bị tắt, lỗi hoặc bị ngắt, trả miệng về nét nghỉ. Chỉ phản ứng theo từ khóa khi tùy chọn tương ứng đã bật.

## 4. Lộ trình và cách kiểm tra

| Đợt | Kết quả người dùng có thể thử | Cách kiểm |
|---|---|---|
| 0 · Mẫu kỹ thuật | Rose đứng yên → chạm → quay đầu, nói một câu → đứng yên | Kiểm trong WebView thật. So chất lượng mô hình gốc và bản giảm tải, kiểm không còn vòng vẽ khi yên |
| 1 · Biểu cảm | Nhìn, chớp, cười, dỗi, ngạc nhiên, gật, nghiêng đầu, nói khớp giọng | Thử ba câu ngắn với cả hai cách xưng hô, tắt tiếng và ngắt ngang. Xem lại từng đoạn có môi, tay hoặc tóc che nhau |
| 2 · Đồng hành làm việc | Diễn đủ 18 trạng thái hiện có, giữ thông báo và hoạt động nhiều phiên. Mở rộng khẩu hình theo phạm vi được duyệt | Phát lại bắt đầu → đọc → viết → cần duyệt → tiếp tục → xong. Thử lỗi và mất kết nối giữa lúc nói |
| 3 · Tương tác và di chuyển | Chạm, kéo, thả, đi, đứng lên, ngồi, nép cạnh, cho ăn, khen và đập tay | Kiểm chuột, bàn phím, xuyên nhấp, giảm chuyển động, không giật vị trí hoặc cộng thưởng hai lần |
| 4 · Sinh hoạt và biểu diễn | Hành vi theo buổi, múa lân 3D, gõ nhịp, ngân nga và lắc lư | Thử bỏ qua, ngắt, chuyển sang bận, yêu cầu duyệt từ phiên khác và ẩn giữa lượt. So bộ nhớ trước và sau nhiều lượt |

**Phạm vi khẩu hình.** Sáu bản thu ở đợt 1 dùng để thử cách đồng bộ. Đợt 2 xử lý trước khi đóng gói cho toàn bộ 1.272 tệp. Câu chưa có mốc vẫn giữ lời và giọng cũ, Rose đáp bằng ánh mắt và cử chỉ. Báo riêng số tệp có mốc, phát được, đã xem độ khớp và đạt. Không suy rộng kết quả sáu mẫu cho toàn bộ kho.

Đối chiếu 92 tư thế và các chuỗi chuyển động 2D đã có với hành vi 3D tương ứng trước khi đề xuất thay Rose mặc định. Một cử chỉ 3D có thể dùng cho nhiều tư thế. Ghi rõ các hành vi còn thiếu. Giữ Sổ tay, ba trò chơi, tiến độ, quyền riêng tư và thiết lập người dùng. Chưa đề xuất phát hành hay thay mặc định trong bản thử.

### Đo trên cùng máy với bản 0.5.0

Theo [phương pháp của dự án](../../validation/PERFORMANCE.md), dùng bản release trên Linux X11 và macOS Apple Silicon. Giữ cùng cỡ cửa sổ, DPI, trạng thái giọng, mức chủ động và tải nền cho từng cặp so sánh. Ghi rõ GPU và bộ vẽ phần cứng hay phần mềm. Kết quả Chrome trên RTX A5000 chưa đại diện cho WebKit trên máy người dùng.

| Quan sát | Mẫu và điểm đo đề xuất |
|---|---|
| Khởi động | 3 lần mở tiến trình mới. Từ lúc mở đến khung Rose đầu tiên nhìn thấy. Tách thời gian đọc GLB, giải mã ảnh và dựng cảnh. Ghi rõ trạng thái cache hệ điều hành |
| Tải khi nghỉ và hoạt động | Làm nóng 30 giây. Mỗi trạng thái 3 lượt × 60 giây, lấy mẫu mỗi giây. Tách đứng yên, nghỉ tự nhiên có chớp mắt, ẩn, đang làm việc và đang biểu diễn. Báo CPU toàn cây theo một nhân, PSS Linux hoặc footprint macOS, tải GPU và bộ nhớ đồ họa nếu đo được |
| Phản hồi | Sau một lượt làm nóng, 100 lần chạm hợp lệ khi Rose đã ổn định. Từ thao tác đến khung phản ứng nhìn thấy đầu tiên. Báo p50, p95, số mẫu bỏ lỡ và giới hạn của cách quay |
| Bộ nhớ sau tương tác | 3 lượt, mỗi lượt 10 lần mở rồi đóng cùng tiết mục. So trước, đỉnh, sau 30 giây và 60 giây. Tách bộ nhớ mô hình giữ sẵn khỏi phần tăng theo số lần chơi |

**Mốc thử** — không có lệnh vẽ 3D giữa hai thay đổi khi đứng yên. Thử 12–15 FPS cho cử chỉ nhỏ, 24 FPS khi nói, tối đa 30 FPS khi kéo hoặc múa. Hướng tới CPU nghỉ dưới 1% một nhân. Báo riêng mức tăng RAM và GPU so với bản cũ trước khi chốt ngân sách. Không dùng mục tiêu thử làm kết quả đo hay thay tiêu chí đã duyệt.

Thực hiện song song các đợt, kiểm chứng đợt 0 trước khi kết luận về phần tích hợp. Nếu tải cao, xác định chi phí nằm ở vòng cập nhật, tóc, ảnh bề mặt hay độ phân giải khung vẽ. Đối chiếu lại [số liệu Rose hiện có](../../validation/ROSE_LIVING_MOTION.md). Nếu WebView thiếu 3D tăng tốc, báo kết quả để chọn phương án tiếp theo cùng người dùng.
