# ADR-005 — Định dạng Character Pack

**Trạng thái: ACCEPTED** — người dùng duyệt baseline tại G0, 2026-12-03. Các ý `proposed` trong thân ADR là phạm vi P1 trở đi.

Xem [ADR-008](ADR-008-optional-extended-features.md) cho map pose, điều kiện thoại và MP3 cục bộ tùy chọn. Các giới hạn an toàn và quyền ảnh vẫn áp dụng.

## Bối cảnh và quyết định đề xuất

`proposed`: Dùng manifest v1 độc lập nhân vật, PNG/WebP trong suốt, canvas vuông cùng tỉ lệ và neo giữa đáy; 768/1024 px khuyến nghị, chấp nhận 512 px. Bắt buộc fallback `idle`, pose thiếu dùng fallback; chỉ tên animation dựng sẵn, không script/HTML/URL ngoài. Chọn pose theo trạng thái chuẩn, không dùng `tool_overrides` theo từ khóa từ upstream. Import nguyên tử, giới hạn cả kích thước decode, tổng pack và cache; giảm chuyển động và dừng animation khi ẩn. Ngưỡng decode/tổng pack cần được xác định và kiểm thử ở sản phẩm (`proposed`), không phải ràng buộc đã có trong schema spike.

| State → pose Rose Chibi (chủ dự án duyệt bảng pose 04/12/2026, P3.2) | State → pose |
|---|---|
| `idle` → `idle-cute` | `greet` → `greet` |
| `processing` → `thinking` | `planning` → `work-idea` |
| `working` → `running` | `coding` → `work-pat` |
| `reading` → `curious` | `searching` → `work-debug` |
| `terminal` → `work-deploy` | `testing` → `work-review` |
| `waiting` → `meme-worship` | `completed` → `success` |
| `error` → `failure` | `interrupted` → `meme-doubt` |
| `sleeping` → `sleep` | `multi_agent` → `work-boss` |
| `unknown` → `abstract` | `disconnected` → `afk` |

Bổ sung 06/12/2026 (chủ dự án duyệt thiết kế [tương tác](../superpowers/specs/2026-12-06-rose-interactions-design.md)): manifest v1 có thể khai báo thêm `poses` và `interactions` (vùng bấm, bấm 3 lần, kéo, menu, lúc rảnh, đêm, lễ, biến thể theo trạng thái); cả hai tùy chọn, ảnh phụ qua cùng kiểm tra như ảnh trạng thái; chờ duyệt/lỗi/mất kết nối không có biến thể.

## Phương án khác

`proposed`: Không dùng nguyên manifest/CSS upstream làm hợp đồng runtime: phụ thuộc tên pose và selector riêng. Chỉ chuyển các hiệu ứng phù hợp như `breathe-soft` với DOM/CSS của U2AC; sprite/ảnh động phải qua renderer và kiểm WebView trước khi bật.

## Bằng chứng

`verified`: [Schema](../../schemas/character-pack.v1.schema.json), [manifest mẫu](../../characters/rose-chibi/manifest.json), [loader](../../spikes/protocol/src/pack.rs) và [test](../../spikes/protocol/tests/pack.rs): 18 state, 17 pose (số liệu lúc spike; manifest mẫu hiện tại sau khi đổi pose P3 có 18 pose riêng, xem test `rose_chibi_example_is_valid` trong `crates/character-pack/tests/pack.rs`); loader kiểm path tương đối, symlink trên các phần đường dẫn, file tồn tại và tối đa 4 MiB/file. Không kiểm pixel/decode/tổng pack ở spike.

## Rủi ro

Quyền art (P3.1, chủ dự án quyết 04/12/2026): Rose Chibi là gói riêng của chủ dự án, chỉ dùng trên máy của chủ dự án; không phát hành kèm app, không phân phối, ảnh không vào repo (chỉ manifest mẫu, không có ảnh). MIT của mã không bao phủ art này ([audit upstream](../validation/UPSTREAM_AUDIT.md)). App chỉ phát hành gói thử nghiệm CC0. Sao chép vào vùng import tin cậy và kiểm nội dung trước khi kích hoạt để giảm rủi ro file bị đổi sau kiểm tra.

**Bổ sung 09/12/2026:** Quyết định trên về phát hành art được thay thế: Rose
Chibi đi kèm U2AC, ảnh nằm trong repo tại `characters/rose-chibi/`. Chủ dự
án xác nhận đã tự tạo ảnh bằng ChatGPT, không dùng ảnh tham chiếu hay nguồn
khác và không dựa trên người thật. Ảnh và giọng Rose dùng [giấy phép riêng](../../characters/rose-chibi/LICENSE),
không thuộc MIT.
