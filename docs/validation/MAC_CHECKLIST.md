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

**Socket:** mọi bước trong checklist dùng socket mặc định `$(getconf DARWIN_USER_TEMP_DIR)u2ac/ingress.sock` (thư mục tạm theo user do hệ điều hành cấp, bình thường trùng `$TMPDIR`), không đặt `U2AC_SOCKET`. Thứ tự chọn trong code: `U2AC_SOCKET` → thư mục tạm của hệ điều hành → `$TMPDIR` → `/tmp/u2ac-$UID`. Lý do: trên Linux đã thấy hook của Codex TUI chạy từ daemon nền nên không thấy biến môi trường của terminal; Desktop có thể chạy hook từ môi trường khác Terminal; đây là giả thuyết cần kiểm ở mục 7. Overlay và `u2ac-listen` không chạy cùng lúc vì cùng dùng một socket.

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

Thoát overlay qua menu bar và dừng listener nếu có. Dùng socket riêng chắc chắn chưa có listener; payload là dữ liệu thử hợp lệ, không phải capture.

```bash
cd ~/u2ac-spike
check=$(mktemp -d "${TMPDIR%/}/u2ac-fail-open.XXXXXXXX")
export U2AC_SOCKET="$check/missing.sock"
time bin/u2ac-hook --provider claude < capture/pre_tool_use.json > "$check/stdout"
hook_rc=$?
printf 'exit=%s, stdout bytes=' "$hook_rc"; wc -c < "$check/stdout"
unset U2AC_SOCKET
```

Biến tên `hook_rc`, không dùng `status` (biến chỉ đọc trong zsh). Không thêm chú thích `#` trên cùng dòng: zsh tương tác mặc định không coi `#` là chú thích.

- Kỳ vọng `exit=0`, stdout 0 byte, `real` < 0,2 s: ______

## 6. Codex CLI và Claude Code CLI trên Mac (nếu đã cài)

Hook được cài trong project thử mới; không đụng cấu hình toàn cục, không đổi chính sách quyền. Ghi exit status hoặc việc bị từ chối nếu có.

```bash
scratch=$(mktemp -d "${TMPDIR%/}/u2ac-scratch.XXXXXXXX")
cd "$scratch" && git init -q
results=$(mktemp -d "${TMPDIR%/}/u2ac-results.XXXXXXXX")
printf 'Project: %s\nResults: %s\n' "$scratch" "$results"
printf 'def add(a, b):\n    return a - b\n' > calc.py
mkdir -p .claude .codex
H=~/u2ac-spike/bin/u2ac-hook
cp ~/u2ac-spike/capture/claude-settings.json .claude/settings.json
cp ~/u2ac-spike/capture/codex-hooks.json .codex/hooks.json
sed -i '' "s#@U2AC_HOOK@#$H#" .claude/settings.json .codex/hooks.json
```

**Trust trước khi chạy:** Codex chỉ nạp hook của project đã trust. Trong cùng Terminal, chạy `codex` (tương tác) trong thư mục này, chọn trust project, gõ `/hooks` để xem và duyệt hook U2AC, rồi thoát. Không dùng cờ bỏ qua trust. Nếu bạn không muốn trust, ghi `Codex: untested` và bỏ dòng `codex exec` bên dưới.

```bash
unset U2AC_SOCKET   # overlay đã tắt ở mục 5; listener dùng socket mặc định
~/u2ac-spike/bin/u2ac-listen "$results/mac-cli.jsonl" &
listener=$!
sleep 1
claude -p "Read calc.py and explain add; do not modify it"
printf 'Claude exit=%s\n' "$?"
codex exec "Read calc.py and explain add; do not modify it"
printf 'Codex exit=%s\n' "$?"
kill "$listener"
wait "$listener" 2>/dev/null || true
wc -l "$results/mac-cli.jsonl"
```

Nếu Codex exit 0 mà không có sự kiện Codex nào trong file, ghi đúng là **không thu được sự kiện**, không coi là PASS. Chưa trust hook là một nguyên nhân có thể, không phải kết luận. Phiên bản: `claude --version` ______, `codex --version` ______.

- Số dòng sự kiện thu được của mỗi provider: ______ (gửi file `mac-cli.jsonl`; file chỉ chứa sự kiện đã làm sạch)

## 7. Codex Desktop và Claude Desktop

Giả thuyết cần kiểm, dựa trên tài liệu chính thức (truy cập 2026-12-02); chưa quan sát runtime Desktop:
- Codex Desktop chạy cùng hệ thống hook với CLI; hook ở project `.codex/hooks.json` (project đã trust) hoặc user `~/.codex/hooks.json`; duyệt hook trong app qua **Review hooks** ở composer hoặc **Settings > Hooks**.
- Claude Desktop chạy Claude Code với cùng hook events như terminal; hook đọc từ `.claude/settings.json` của project được mở.

Làm với thư mục `$scratch` ở mục 6 (hook phạm vi project, không cần sửa cấu hình toàn cục):

| # | Kiểm tra | Kết quả |
|---|---|---|
| 7.1 | Trong Terminal: `unset U2AC_SOCKET; ~/u2ac-spike/bin/u2ac-listen "$results/mac-desktop.jsonl" &` (socket mặc định) | |
| 7.2 | Codex Desktop: mở project `$scratch`, duyệt hook trong Settings > Hooks, gửi prompt sửa `calc.py`. Có dòng sự kiện `codex` mới không? | |
| 7.3 | Claude Desktop (tab Code): mở `$scratch`, gửi cùng prompt. Có dòng sự kiện `claude` mới không? | |
| 7.4 | Trong một trong hai app, chọn tác vụ mà chính sách hiện tại thực sự hỏi quyền rồi từ chối; ghi lại pose/sự kiện | |

Nếu không thu được dòng nào, ghi `không kiểm được` kèm mô tả; agent sẽ điều tra (có thể do `$TMPDIR` của app khác với Terminal).

Tuỳ chọn, để xem nhân vật phản ứng trực tiếp: dừng listener (`kill %1`), chạy lại overlay như mục 1, rồi gửi prompt trong Codex Desktop / Claude Desktop và quan sát pose. Ghi nhận xét: ______

## 8. Gửi lại

- File này đã điền, `overlay.log`, `mac-cli.jsonl`, `mac-desktop.jsonl` (nếu có), và (nếu muốn) ảnh đã cắt sát vùng overlay ở mục 2.1, 2.3, 4. Xem lại ảnh, không gửi desktop, thông báo hoặc nội dung riêng tư.

## 9. Kiểm lại sau lượt Mac đầu tiên (2026-12-03)

Bản build này sửa hai điểm từ lượt đầu, nhưng **chưa được kiểm trên Mac**:
- Kéo thả chỉ chạy sau Reload. Giả thuyết: cửa sổ overlay không bao giờ nhận focus, nên macOS dùng cú bấm đầu để kích hoạt cửa sổ thay vì chuyển nó cho WebView. Bản build bật `acceptFirstMouse` và ghi dòng `DRAG ...` vào `overlay.log` mỗi lần bắt đầu kéo.
- Codex Desktop không gửi sự kiện. Giả thuyết: hook của app chạy với môi trường không có `TMPDIR`, nên hook tìm socket ở đường dẫn khác rồi im lặng bỏ qua. Bản build lấy thư mục tạm theo user từ hệ điều hành (`confstr`), không còn phụ thuộc `TMPDIR`.

### 9.1 Kéo thả ngay sau khi mở (không Reload)

Thoát mọi overlay/listener cũ, rồi chạy lại khối lệnh của mục 1 với bản build mới. **Không bấm Reload, không click chuột phải.** Kéo nhân vật ngay lập tức.

```bash
grep DRAG ~/u2ac-spike/overlay.log
```

- Kéo được ngay lần đầu, không Reload: ______
- Các dòng `DRAG` (dán vào đây): ______
- Click-through bật/tắt qua menu bar sau đó vẫn đúng (2.3, 2.4): ______

### 9.2 Codex Desktop, có ghi chẩn đoán

**Trước tiên thoát overlay của 9.1** (menu bar → `Thoát`, hoặc `pkill -f "U2AC Spike.app/Contents/MacOS/u2ac-overlay"`). Overlay và listener dùng cùng một socket; nếu overlay còn chạy, listener không bind được và file kết quả rỗng giống một lượt "0 sự kiện" giả.

Dùng lại project thử `$scratch` của mục 6 (đã trust). Bọc hook bằng một script chẩn đoán chỉ ghi giờ, `TMPDIR` và việc socket có tồn tại hay không; không ghi prompt hay payload.

```bash
cd "$scratch"
cp .codex/hooks.json .codex/hooks.json.bak
cat > u2ac-diag.sh <<'SH'
#!/bin/sh
d=$(getconf DARWIN_USER_TEMP_DIR)
printf '%s TMPDIR=%s sock=%s\n' "$(date +%T)" "${TMPDIR:-unset}" "$([ -S "${d}u2ac/ingress.sock" ] && echo yes || echo no)" >> "$HOME/u2ac-diag.txt"
exec ~/u2ac-spike/bin/u2ac-hook "$@"
SH
chmod +x u2ac-diag.sh
sed -i '' "s#[^\"]*/u2ac-hook --provider codex#$scratch/u2ac-diag.sh --provider codex#" .codex/hooks.json
grep -c u2ac-diag.sh .codex/hooks.json
unset U2AC_SOCKET
~/u2ac-spike/bin/u2ac-listen "$results/mac-desktop-2.jsonl" &
listener=$!
sleep 1
kill -0 "$listener" && echo "listener running" || echo "LISTENER FAILED - stop here"
```

Hook đã đổi, nên Codex Desktop sẽ yêu cầu duyệt lại: vào Settings > Hooks và duyệt **chỉ các hook của project này**. Gửi một prompt trong Codex Desktop ở project `$scratch` (môi trường **Local**), chờ xong, rồi:

```bash
kill "$listener"; wait "$listener" 2>/dev/null
cat "$HOME/u2ac-diag.txt"
grep -c '"provider":"codex"' "$results/mac-desktop-2.jsonl"
# Dọn: trả hook về như cũ, bỏ wrapper và log chẩn đoán
mv .codex/hooks.json.bak .codex/hooks.json
rm -f u2ac-diag.sh "$HOME/u2ac-diag.txt"
```

- `u2ac-diag.txt` có dòng nào không (có = hook đã chạy): ______ ; `TMPDIR=` ghi gì: ______
- Số sự kiện `codex` thu được: ______
- Gửi `mac-desktop-2.jsonl` và nội dung `u2ac-diag.txt` (in ra trước khi dọn).
