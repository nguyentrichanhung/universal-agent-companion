# Gói trình duyệt G0 — U2AC Phase 0

Ngày 2026-12-03. Nhánh `u2ac/phase0`. **Đã duyệt** ngày 2026-12-03 (xem mục Quyết định của người dùng ở cuối). Chưa có mã kiến trúc sản phẩm nào được viết; `spikes/` là mã thử để bỏ.

## Điều kiện còn mở (đọc trước)

1. **Kéo thả trên Mac chưa có lượt kéo tay ở build đã sửa.** Build đầu FAIL khi bạn kéo tay. Build hiện tại đạt 3/3 bằng chuột giả lập qua SSH (build cũ 0/3 cùng quy trình). Đề xuất: G0 chỉ có hiệu lực sau khi bạn kéo tay một lần trên build mới. Nếu FAIL, dừng và viết so sánh Electron theo ADR-001.
2. **Trong suốt, Retina, bấm mục menu bar trên Mac:** chỉ có lời xác nhận của bạn, không có ảnh hay log.
3. **Codex Desktop:** chỉ đạt ở lượt thử lại (24 sự kiện). Lượt đầu 0 sự kiện dù hook đã bật; nguyên nhân chưa rõ.
4. **Linux không ổn định:** 3/6 lượt chiều 2026-12-03 FAIL focus + click-through trên cả bản cũ và bản mới; các lượt sau đều PASS. Nguyên nhân chưa rõ.
5. **Review:** R1 qua ba vòng; phần sửa cuối của controller (sau re-review 2) chưa được review lại.
6. **Giấy phép art Rose Chibi chưa rõ:** chặn mọi việc phân phối. Chưa có file nào của `character-pack/` trong lịch sử Git đã push.
7. Chưa kiểm: từ chối quyền trên Mac, Spaces/fullscreen/màn hình thứ hai trên Mac, Wayland, `session.ended` của Codex Desktop.

## 7 hạng mục theo Plan §13

| # | Hạng mục | Tài liệu | Tóm tắt |
|---|---|---|---|
| 1 | Kiến trúc upstream và ma trận tái sử dụng | [UPSTREAM_AUDIT.md](UPSTREAM_AUDIT.md) | Mã MIT, đối chiếu path/symbol; art license `unknown`. |
| 2 | Ma trận năng lực provider (CLI/Desktop, local) | [PROVIDER_CAPABILITIES.md](../integration/PROVIDER_CAPABILITIES.md) | Linux CLI: fixture đã commit. Mac CLI cả hai, Claude Desktop, Codex Desktop (thử lại): `observed`, capture ngoài Git. Remote/cloud: không kiểm. |
| 3 | Kết quả prototype và ADR framework | [TECHNICAL_VALIDATION.md](TECHNICAL_VALIDATION.md), [ADR-001](../adr/ADR-001-framework.md) | Đề xuất giữ Tauri 2, kèm điều kiện mục 1 ở trên. |
| 4 | Contract sự kiện, lifecycle, Character Pack | [ADR-002](../adr/ADR-002-event-interfaces.md), [ADR-003](../adr/ADR-003-authoritative-reducer.md), [ADR-005](../adr/ADR-005-character-format.md), [schemas](../../schemas/) | Event v1 (`host_id` = `local`, ID băm), reducer có thẩm quyền trong Rust, pack v1 bắt buộc `idle`. |
| 5 | WBS và phụ thuộc | [TASKS.md](../../TASKS.md) | P1–P4, ưu tiên các việc validation chặn. |
| 6 | Sổ rủi ro | [TASKS.md § Sổ rủi ro](../../TASKS.md), [ADR-004](../adr/ADR-004-hook-installation.md) | Gồm transparency Mac, độ phủ hook, khoảng trống tương quan, quyền art, riêng tư, an toàn cấu hình. |
| 7 | Review độc lập | [TECHNICAL_VALIDATION.md § đối chiếu G0, dòng 6](TECHNICAL_VALIDATION.md) | R1 = openai-codex/gpt-6.2-astra, độc lập với người viết. |

## Quyết định cần bạn

1. Duyệt baseline G0 **có điều kiện** (kéo tay trên Mac ở build mới), hay chờ lượt kéo tay rồi mới duyệt?
2. Chấp nhận Codex Desktop ở mức "đạt khi thử lại, lượt đầu chưa rõ", và đưa health check sau cài đặt vào P1?
3. Nguồn art cho P1: placeholder có giấy phép rõ, hay bạn xác nhận quyền dùng Rose Chibi?
4. Có cần review lại phần sửa cuối trước khi bắt đầu P1 không?

## Quyết định của người dùng (2026-12-03)

1. Người dùng đã tự kéo tay overlay trên Mac ở build có `acceptFirstMouse` và **duyệt G0**. Điều kiện 1 được khép bằng xác nhận của người dùng; không có artefact kèm.
2. Đồng ý mức "Codex Desktop đạt khi thử lại, lượt đầu chưa rõ nguyên nhân"; health check sau cài đặt đưa vào P1.
3. Rose Chibi là ảnh người dùng tạo bằng AI và người dùng khẳng định thuộc quyền sở hữu của mình. Đây là tuyên bố của chủ sở hữu, không phải thẩm định pháp lý. `character-pack/` vẫn nằm ngoài Git cho tới khi người dùng quyết định công bố ảnh.
4. Không review lại phần sửa cuối; chuyển sang P1.
