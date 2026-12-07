# Kiểm chứng thân thể và hiệu ứng Rose (Nhóm 1)

**Chưa nghiệm thu Nhóm 1.** Vòng sửa 2 đã kiểm được bám mép vùng làm việc khi vẫn giữ chuột. Mép vật lý có vùng dành riêng và các bước pending owner bên dưới vẫn chưa nghiệm thu.

## Môi trường và cách chạy

- Ubuntu 22.04.5, GNOME Xorg `DISPLAY=:0`, 1920×1080, 96 DPI, một màn hình, vùng làm việc `(70,27)–(1920,1080)`, WebKitGTK 2.50.4. Bản 0.2.0 được đóng gói từ worktree kiểm chứng.
- Dùng HOME, XDG và socket riêng dưới `/tmp/u2ac-live-g1/`; không cài đè hay dừng gói hệ thống của chủ dự án. Ảnh và video ngoài Git: `/tmp/u2ac-live-g1/evidence/` (`r1/` và `r2/`).
- Bản `.deb` amd64, release với `--locked` và ba sidecar theo CI; `tools/package/check-layout.sh deb` đạt. Lệnh và log: `/tmp/u2ac-live-g1/r2-build.sh`, `r2-build.log`, `r1-dpkg.log`. SHA-256 của `.deb`: `6386c443ea606dbdac4cf05fa4ec84d5193a16705eb682858ce6b4af1d350907`.
- `fakeroot dpkg --root=/tmp/u2ac-live-g1/r1-dpkg --log=/tmp/u2ac-live-g1/r1-dpkg.log --force-depends --install target/release/bundle/deb/U2AC_0.2.0_amd64.deb` ghi `install ok installed` trong cơ sở dữ liệu riêng. Chạy binary đã cài bằng thư viện GTK/WebKit của host, không phải cài hệ thống thật. Trình cài `tools/install-rose-chibi.sh legacy` với `u2ac-pack` trong gói và PID namespace riêng cài **92 ảnh WebP 512×512** vào XDG riêng. Kết quả đếm từ `find "$XDG_DATA_HOME/io.u2ac.companion/characters/rose-chibi" -name '*.webp' -type f | wc -l`: `/tmp/u2ac-live-g1/evidence/r2/pack-install.log`.
- Gate: `export CARGO_TARGET_DIR=/home/workspace/u2ac-wt/target-g1 && npm run build -w apps/desktop && cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm test && npx --no-install vitest run apps/desktop/src/notice.test.ts && npm run typecheck`. `/tmp/u2ac-live-g1/r2-gate.log`, `r2-gate.status`: mã 0 (Rust 361 đạt, 2 bỏ qua có chủ đích; Vitest 131 + 2 đạt).

## Kết quả X11

| Mục | Kết quả | Bằng chứng và ghi chú |
|---|---|---|
| Mở app và vẽ Rose | **Đạt** | Đã sửa lỗi khởi tạo `createSwapper` do gọi timer WebKit với sai receiver. Bộ hẹn giờ mặc định được bind đúng; kiểm thử hồi quy và ảnh Rose trong gói thật. |
| Bấm đầu, bụng, đuôi và bấm nhanh 3 lần | **Đạt** | Log Rust `/tmp/u2ac-live-g1/r1d-effects.log` ghi sáu lần bấm. `r1d-{head,belly,tail,burst}.{png,mkv}` cho thấy các tư thế phản ứng, hạt và xoay. |
| Cho ăn, Chọc, Khen | **Đạt** | Menu mở từ chuột phải và Shift+F10. Log Rust `/tmp/u2ac-live-g1/r1e-menu.log` và `/tmp/u2ac-live-g1/r1e-praise.log` (không phải log X11 trong `evidence/r1/`) ghi `pick=feed/poke/praise` và ảnh `r1e-picked-{0,1}.png`, `r1e-praise.png` cho thấy ảnh phản ứng và hiệu ứng riêng. |
| Đổi Mini, Nhỏ, Vừa, Lớn khi bám và không bám | **Đạt** | Đo 160 / 240 / 320 / 480 / 320 px. Cửa sổ bám phải giữ `x+width=1920` (`r1c-docks.log`), không bám giữ tâm cạnh dưới (`r1d-passive.log`). |
| Ảnh peek trái, phải, dưới; khe hở ≤ 2 px | **Đạt mép phải/dưới; không đạt mép vật lý trái có thanh GNOME** | Quét ảnh 320×320: mép trái vùng làm việc cách đường cắt 1 px (`r2/held-left.png`), tức khoảng 71 px tới mép vật lý `x=0`. Mép phải/dưới trùng cạnh vật lý và đo 1 px ở vòng trước (`r1/r1c-docks.log`, `r1/r1b-dock-{right,bottom}.png`). Không thay đổi thanh GNOME của chủ dự án. **Pending owner:** xác nhận chấp nhận mép vùng làm việc ở cạnh có vùng dành riêng, hoặc duyệt môi trường kiểm riêng không có thanh chiếm cạnh. |
| Kéo, dừng tay khi vẫn giữ chuột, tiếp tục kéo hoặc thả | **Đạt trên GNOME X11** | `r2/held-drag.log`: từ `x=86`, cửa sổ thật dịch tới `x=70` và hiện peek khi nút chính vẫn giữ. Kéo tiếp không nhả nút: `x=524`, `docked=null`. Focus không đổi. Trên X11, GTK giữ con trỏ thay cho grab tương tác của WM chỉ trong phiên kéo, để yêu cầu dịch cửa sổ lúc dừng không bị WM bỏ qua. |
| Mở lại khi vẫn sát mép | **Đạt** | Khi thả cho bám trái, log có timestamp trước/sau mở lại: `(70,410)`, 320×320, `docked=left` (`r1e-release.log`). Thử thêm prefs sát ba cạnh đều giữ `docked`; vị trí không sát mép `(800,650)` xóa `docked=bottom` (`r1c-docks.log`). |
| Bố trí mới khiến mép đã lưu biến mất; hai màn hình | **Pending owner / kiểm thử tự động** | Không đổi XRandR của phiên người dùng. Chỉ một màn hình; `dock_ignores_edge_shared_with_other_monitor` đạt. |
| Quầng sáng, “Đang làm” và chờ duyệt ở cạnh | **Đạt với fixture; pending owner với Claude thật** | Rust nhận `terminal`, `waiting` qua socket riêng. Ảnh kiểm là `r1b-terminal-overlay.png`, `r1b-waiting-overlay.png` sau khi khởi động bám dưới trong lượt `r1c-docks.log`. |
| Ctrl+Alt+R, Enter, mũi tên, Shift+mũi tên, Shift+F10, Esc | **Đạt** | Lấy focus, Enter ghi `CLICK`, dịch 8 px và 40 px, mở menu, đóng menu rồi Esc trả `_NET_ACTIVE_WINDOW` cũ và đặt `accept_focus=false` (`r1d-keys.log`). |
| Bấm chuột không lấy focus | **Đạt trong các lượt đã đo** | ID đang active giữ nguyên qua lượt `r1c-matrix.log`; lượt đầu cũng giữ nguyên khi bật chế độ nhưng chưa chọn Rose. |
| Giảm chuyển động; ẩn/hiện; bóng ảnh | **Đạt các mẫu đã quan sát** | Giảm chuyển động: Enter đổi ảnh, không thấy hạt ở `r1e-reduced.png`. `r1d-passive.log`: `IsUnMapped` rồi `IsViewable`; hai ảnh Rose đứng yên trước/sau giống nhau từng điểm ảnh. Không thấy bóng trong các mẫu phản ứng, chưa kiểm toàn bộ chuỗi chuyển ảnh. |

[Hiệu năng](PERFORMANCE.md): chưa xác nhận **+15 MB PSS, CPU idle không tăng** với baseline hợp lệ. Chủ dự án chạy Claude thật, xác minh cài bằng cơ sở dữ liệu gói hệ thống bình thường, nghiệm thu owner, kiểm macOS và thay đổi topology: **pending owner**. Trên macOS, hành vi dự kiến là Esc chỉ bỏ focus trong Rose, không chuyển về cửa sổ trước đó.
