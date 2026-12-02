# Kịch bản thu sự kiện tương tác (Linux, ~5 phút)

Mục đích: thu sự kiện thật cho hai trạng thái mà phiên không tương tác không tạo ra được: **xin quyền** (duyệt và từ chối) và **ngắt giữa chừng**. Hook đã cài ở phạm vi project `/tmp/u2ac-p0/scratch` (Codex đã được trust). Chỉ sự kiện đã làm sạch được ghi vào file kết quả.

## Chuẩn bị (một lần)

Mở terminal A, chạy listener và để nguyên:

```bash
export U2AC_SOCKET=/tmp/u2ac-p0/interactive.sock
/tmp/u2ac-p0/bin/u2ac-listen /tmp/u2ac-p0/interactive.jsonl
```

Mở terminal B, đặt cùng biến và vào thư mục thử:

```bash
export U2AC_SOCKET=/tmp/u2ac-p0/interactive.sock
cd /tmp/u2ac-p0/scratch && git checkout -q -- calc.py
```

## Phần 1 — Claude Code (terminal B)

Chạy `claude` (chế độ quyền mặc định, không thêm cờ). Lần lượt:

1. Gõ: `Run the shell command: ls -la` → khi Claude xin quyền chạy lệnh, chọn **No / từ chối**. Chờ Claude trả lời xong.
2. Gõ: `Run the shell command: date` → chọn **Yes / cho phép một lần**. Chờ xong.
3. Gõ: `Run the shell command: sleep 30` → cho phép, rồi trong lúc lệnh đang chạy bấm **Esc** để ngắt.
4. Gõ `/exit`.

## Phần 2 — Codex (terminal B)

```bash
git checkout -q -- calc.py
codex --sandbox read-only --ask-for-approval on-request
```

1. Gõ: `Create a file named hello.txt containing hi` → khi Codex xin quyền, chọn **từ chối**. Chờ xong.
2. Gõ lại cùng câu → chọn **cho phép**. Chờ xong.
3. Gõ: `Run the shell command: sleep 30` → cho phép nếu được hỏi, rồi trong lúc đang chạy bấm **Esc** (hoặc Ctrl-C một lần) để ngắt.
4. Gõ `/exit`.

Nếu cờ `--ask-for-approval` không được chấp nhận ở phiên bản Codex của bạn, chạy `codex` không cờ và làm tương tự; ghi lại điều đó.

## Kết thúc

Ở terminal A bấm Ctrl-C. Báo lại cho agent; file kết quả nằm ở `/tmp/u2ac-p0/interactive.jsonl`. Không cần gửi nội dung gì khác.

## Agent xử lý sau đó

- Kiểm file không chứa prompt, đường dẫn, nội dung lệnh (`grep` như Task 7 Step 5).
- Tách theo provider vào `fixtures/{claude,codex}/interactive-linux.jsonl`.
- Cập nhật `docs/integration/PROVIDER_CAPABILITIES.md`: `approval.requested` và `turn.interrupted` là `verified` hoặc `unsupported` theo dữ liệu thật; ghi hành vi khi từ chối quyền (có `tool.completed`/`tool.failed` hay không).
