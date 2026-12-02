# Checklist kiểm chứng trên Mac — U2AC Phase 0

Mục đích: thu bằng chứng thật cho cổng G0 trên MacBook Apple Silicon. Bản build là spike bỏ đi, chưa ký, chưa notarize. Mỗi mục ghi `PASS`, `FAIL` hoặc `không kiểm được`, kèm ghi chú hoặc ảnh chụp. Gửi lại file này (hoặc chụp màn hình các mục) cho agent.

## 0. Thông tin máy

- macOS version (`sw_vers -productVersion`): ______
- Chip (`sysctl -n machdep.cpu.brand_string`): ______
- Số màn hình đang dùng: ______  Có màn hình ngoài không: ______

## 1. Chuẩn bị

1. Tải artefact `u2ac-spike-macos-arm64` từ trang GitHub Actions (agent gửi link) và giải nén, ví dụ vào `~/u2ac-spike`.
2. Copy thư mục `character-pack/` từ máy Linux sang Mac, ví dụ `~/u2ac-spike/character-pack` (ảnh không nằm trên GitHub).
3. Mở Terminal:

```bash
cd ~/u2ac-spike
ditto -x -k U2AC-Spike.app.zip .
xattr -dr com.apple.quarantine "U2AC Spike.app" bin
chmod +x bin/*
unset U2AC_SOCKET
export U2AC_PACK_DIR=~/u2ac-spike/character-pack
"U2AC Spike.app/Contents/MacOS/u2ac-overlay" 2> overlay.log &
```

Nếu tên binary bên trong `Contents/MacOS/` khác, dùng tên có trong thư mục đó.

**Socket:** mọi bước trong checklist dùng socket mặc định `$TMPDIR/u2ac/ingress.sock`, không đặt `U2AC_SOCKET`. Lý do: trên Linux đã thấy hook của Codex TUI chạy từ daemon nền nên không thấy biến môi trường của terminal; Desktop app cũng vậy. Overlay và `u2ac-listen` không chạy cùng lúc vì cùng dùng một socket.

## 2. Yêu cầu cứng (một mục FAIL là dừng G0)

| # | Kiểm tra | Cách làm | Kết quả |
|---|---|---|---|
| 2.1 | Nền trong suốt | Nhân vật hiện trên desktop/app khác, không có khung đen, trắng hay xám quanh ảnh; mép tóc không có viền lạ | |
| 2.2 | Kéo thả | Kéo nhân vật bằng chuột tới vị trí khác; thả ra đứng yên | |
| 2.3 | Click-through bật | Menu bar icon U2AC → `Bật/tắt click-through`; click vào thân nhân vật → click rơi xuống app/desktop phía dưới | |
| 2.4 | Khôi phục | Menu bar icon → `Bật/tắt click-through` lần nữa; kéo được nhân vật lại | |
| 2.5 | Retina | Nhân vật sắc nét, không mờ/răng cưa so với ảnh gốc mở bằng Preview | |

## 3. Giới hạn (không đạt thì ghi lại, không chặn G0)

| # | Kiểm tra | Kết quả |
|---|---|---|
| 3.1 | Đang gõ trong app khác, nhân vật đổi pose (bước 4) không cướp focus bàn phím | |
| 3.2 | Kéo nhân vật sang màn hình thứ hai (nếu có) vẫn hiển thị đúng tỉ lệ | |
| 3.3 | Chuyển Space (Ctrl+←/→): nhân vật có đi theo không? Ghi hành vi thấy được | |
| 3.4 | Mở một app ở chế độ fullscreen: nhân vật có hiện trên app đó không? | |
| 3.5 | Menu bar: `Ẩn/hiện` và `Thoát` hoạt động | |

## 4. Replay sự kiện mẫu

Khi overlay đang chạy (mục 1):

```bash
cd ~/u2ac-spike
bin/u2ac-replay fixtures/synthetic/lifecycle.jsonl --delay-ms 1500
grep STATE overlay.log
```

- Chuỗi `STATE` in ra (dán vào đây): ______
- Pose trên màn hình đổi theo, không nháy trắng giữa hai pose: ______

## 5. Fail-open của hook

```bash
pkill -f u2ac-overlay
time (echo '{}' | bin/u2ac-hook --provider claude; echo "exit=$?")
time (bin/u2ac-hook --provider codex < /dev/null; echo "exit=$?")
```

- Cả hai in `exit=0`, không in gì khác, thời gian `real` < 0.2 s: ______

## 6. Codex CLI và Claude Code CLI trên Mac (nếu đã cài)

Hook được cài ở phạm vi một thư mục thử, không đụng cấu hình toàn cục.

```bash
mkdir -p ~/u2ac-scratch && cd ~/u2ac-scratch && git init -q
printf 'def add(a, b):\n    return a - b\n' > calc.py
mkdir -p .claude .codex
H=~/u2ac-spike/bin/u2ac-hook
cp ~/u2ac-spike/capture/claude-settings.json .claude/settings.json
cp ~/u2ac-spike/capture/codex-hooks.json .codex/hooks.json
sed -i '' "s#@U2AC_HOOK@#$H#" .claude/settings.json .codex/hooks.json
export U2AC_SOCKET=/tmp/u2ac-mac-capture.sock
~/u2ac-spike/bin/u2ac-listen ~/u2ac-spike/mac-cli.jsonl &
claude -p "Read calc.py and fix add so add(2,3)==5" --permission-mode acceptEdits
codex exec --sandbox workspace-write "Read calc.py and fix add so add(2,3)==5"
kill %1
wc -l ~/u2ac-spike/mac-cli.jsonl
```

Codex sẽ yêu cầu trust project và trust hook lần đầu (chạy `codex` tương tác một lần trong thư mục này, chọn trust, gõ `/hooks` để duyệt). Phiên bản: `claude --version` ______, `codex --version` ______.

- Số dòng sự kiện thu được của mỗi provider: ______ (gửi file `mac-cli.jsonl`; file chỉ chứa sự kiện đã làm sạch)

## 7. Codex Desktop và Claude Desktop

Theo tài liệu chính thức (truy cập 2026-12-02):
- Codex Desktop chạy cùng hệ thống hook với CLI; hook ở project `.codex/hooks.json` (project đã trust) hoặc user `~/.codex/hooks.json`; duyệt hook trong app qua **Review hooks** ở composer hoặc **Settings > Hooks**.
- Claude Desktop chạy Claude Code với cùng hook events như terminal; hook đọc từ `.claude/settings.json` của project được mở.

Làm với thư mục `~/u2ac-scratch` ở mục 6 (hook phạm vi project, không cần sửa cấu hình toàn cục):

| # | Kiểm tra | Kết quả |
|---|---|---|
| 7.1 | Chạy lại `u2ac-listen ~/u2ac-spike/mac-desktop.jsonl &` với cùng `U2AC_SOCKET`. Lưu ý: app Desktop không thừa hưởng biến môi trường của Terminal, nên mục này cần socket mặc định — xem ghi chú bên dưới | |
| 7.2 | Codex Desktop: mở project `~/u2ac-scratch`, duyệt hook trong Settings > Hooks, gửi prompt sửa `calc.py`. Có dòng sự kiện `codex` mới không? | |
| 7.3 | Claude Desktop (tab Code): mở `~/u2ac-scratch`, gửi cùng prompt. Có dòng sự kiện `claude` mới không? | |
| 7.4 | Trong một trong hai app, để agent xin quyền (ví dụ chạy lệnh shell) rồi từ chối; ghi lại pose/sự kiện | |

Ghi chú socket cho mục 7: app Desktop không thấy `U2AC_SOCKET` đặt trong Terminal. Vì vậy chạy listener **không** đặt `U2AC_SOCKET` (`env -u U2AC_SOCKET ~/u2ac-spike/bin/u2ac-listen ~/u2ac-spike/mac-desktop.jsonl &`) để nó dùng đường dẫn mặc định dưới `$TMPDIR/u2ac/`. Nếu không thu được dòng nào, ghi `không kiểm được` kèm mô tả; agent sẽ điều tra (có thể do `$TMPDIR` của app khác với Terminal).

Nếu một app yêu cầu sửa cấu hình toàn cục (`~/.codex/hooks.json` hoặc `~/.claude/settings.json`) mới chạy hook: **sao lưu trước** (`cp <file> <file>.bak-u2ac`), thêm hook, kiểm, rồi **khôi phục** (`mv <file>.bak-u2ac <file>`). Không bắt buộc; có thể ghi `không kiểm được`.

## 8. Gửi lại

- File này đã điền, `overlay.log`, `mac-cli.jsonl`, `mac-desktop.jsonl` (nếu có), và ảnh chụp mục 2.1, 2.3, 4.
