# ADR-004 — Cài và gỡ hook

**Trạng thái: ACCEPTED, một phần được thay thế bởi [ADR-006](ADR-006-plugin-user-scope.md)** — người dùng duyệt baseline tại G0, 2026-12-03. Các ý `proposed` trong thân ADR là phạm vi P1 trở đi.

## Bối cảnh

`verified`: Phase 0 chỉ cài hook trong project thử. Codex dùng `.codex/hooks.json`, người dùng duyệt qua `/hooks`; Claude Code dùng `.claude/settings.json`. Không chỉnh cấu hình hook user. Hook có sẵn vẫn chạy và tạo nhiễu, gồm `SubagentStop` sau `Stop` và một `PreToolUse` không có kết thúc trong trace Claude; chưa rõ nguyên nhân (`unknown`).

## Quyết định đề xuất

`proposed`: Cài theo project đã cho phép; phạm vi user chỉ khi chọn rõ ràng và được xác nhận. Đọc và kiểm tra cấu hình trước, giữ hook/thiết lập không liên quan, thêm đúng một đăng ký U2AC, không đổi approval/sandbox/mạng. Từ chối ghi nếu không đọc được hoặc file đổi giữa lúc kiểm và ghi. Sao lưu nội dung/quyền trước khi ghi thay thế nguyên tử; gỡ chỉ phần do U2AC quản lý, không ghi đè chỉnh sửa mới. Rollback từ bản sao khi phù hợp và được xác nhận. Với Codex chỉ dùng luồng trust chính thức; thay lệnh thì duyệt lại. Không sao chép credential.

`proposed`: Hook trung tính, exit 0 không output, không retry, dùng socket mặc định và giữ ngân sách connect + write 100 ms đã thử. Giới hạn/đo riêng thời gian đọc stdin và chi phí khác trước khi cam kết ngưỡng end-to-end.

## Phương án khác

`proposed`: Hỗ trợ cài thủ công khi không merge an toàn; không dùng bản cấu hình thay toàn bộ hoặc tự vượt trust để giảm thao tác.

## Bằng chứng

`verified`: [Bridge và phép thử](../../spikes/hook-bridge/), [ma trận cài đặt](../integration/PROVIDER_CAPABILITIES.md), [bảng đo Task 4 bước 5](../validation/TECHNICAL_VALIDATION.md#độ-trễ-hook-trên-linux). Controller đo release, 200 lần mỗi chế độ: p50/p95 (ms) socket vắng 3,56/4,32; stale 3,60/4,59; không accept 3,49/4,02; listener hoạt động 3,54/4,33 (nhận 200/200).

## Rủi ro

`verified`: Ngân sách socket không giới hạn stdin/raw I/O. Capture thô tùy chọn chỉ dùng ở Linux do canonicalization `/tmp` trên Mac; không đưa vào sản phẩm mặc định. `untested`: tính toàn vẹn installer/rollback sản phẩm và hook Desktop. `proposed`: Kiểm thử cấu hình hỏng, ghi đồng thời, cài lại/gỡ và dữ liệu nhạy cảm trước G2.
