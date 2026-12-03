# Kịch bản thu sự kiện tương tác (Linux, ~5 phút)

Mục đích: quan sát **xin quyền** (duyệt và từ chối) và **ngắt giữa chừng**. Chuẩn bị project thử riêng có hook ở phạm vi project (mẫu trong `spikes/capture/`); trust project và hook Codex qua `/hooks`. Không sửa cấu hình toàn cục hoặc đổi chính sách quyền. Chỉ ghi sự kiện đã kiểm và chuẩn hóa lại.

## Chuẩn bị

Dừng overlay nếu đang chạy. Mở terminal A, bỏ override và chạy listener ở socket mặc định để cả hook do daemon Codex khởi chạy cũng tìm thấy:

```bash
unset U2AC_SOCKET
out=$(mktemp -d /tmp/u2ac-interactive.XXXXXXXX)
printf 'Kết quả: %s\n' "$out/interactive.jsonl"
/tmp/u2ac-p0/bin/u2ac-listen "$out/interactive.jsonl"
```

Mở terminal B, `unset U2AC_SOCKET` và vào project thử đã chuẩn bị.

## Chạy cho từng provider (terminal B)

Chạy `claude`, sau đó chạy `codex` trong phiên riêng, không thêm cờ đổi sandbox hoặc quyền:

1. Chọn một thao tác vô hại trong project thử mà chính sách **hiện tại thực sự hỏi quyền** (ví dụ đổi tên một file thử nếu `mv` thuộc danh sách hỏi). Từ chối ở hộp thoại thủ công, chờ agent trả lời xong.
2. Yêu cầu lại thao tác đó và cho phép một lần.
3. Thử `sleep 30` nếu chính sách cho phép; trong lúc chạy bấm Esc (hoặc Ctrl-C một lần trong Codex) để ngắt.
4. Gõ `/exit`. Nếu không có thao tác nào hiện hộp thoại hoặc chính sách chặn `sleep`, ghi `untested` cho tình huống tương ứng, không nới quyền.

## Kết thúc

Ở terminal A bấm Ctrl-C. Chỉ chia sẻ `interactive.jsonl` đã kiểm không chứa prompt, đường dẫn hay nội dung lệnh. Tách theo provider trước khi cập nhật fixture và [ma trận](../integration/PROVIDER_CAPABILITIES.md); không coi việc tool chạy hoặc dừng là `approval.resolved`.

Fixture **headless cũ** được thu bằng `claude -p --permission-mode acceptEdits --allowedTools 'Bash(python3 -m pytest*)'` và `codex exec --sandbox workspace-write`. Chúng là bằng chứng vòng đời, không chứng minh chế độ quyền mặc định; không dùng các cờ này cho các lần kiểm mới.
