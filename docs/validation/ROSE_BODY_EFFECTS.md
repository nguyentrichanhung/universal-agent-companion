# Kiểm chứng thân thể và hiệu ứng Rose (Nhóm 1)

**Chưa nghiệm thu Nhóm 1.** Vòng sửa 3 kiểm lại bám mép khi vẫn giữ chuột và sửa lỗi không bắt đầu được lượt kéo kế tiếp. Mép vật lý có vùng dành riêng và các bước pending owner bên dưới vẫn chưa nghiệm thu.

## Môi trường và cách chạy

- Ubuntu 22.04.5, GNOME Xorg `DISPLAY=:0`, 1920×1080, 96 DPI, một màn hình, vùng làm việc `(70,27)–(1920,1080)`, WebKitGTK 2.50.4. Bản 0.2.0 được đóng gói từ worktree kiểm chứng.
- Dùng HOME, XDG và socket riêng dưới `/tmp/u2ac-live-g1/`; không cài đè hay dừng gói hệ thống của chủ dự án. Ảnh và video ngoài Git: `/tmp/u2ac-live-g1/evidence/` (`r1/`, `r2/` và `r3/`).
- Bản `.deb` amd64, release với `--locked` và ba sidecar theo CI; `tools/package/check-layout.sh deb` đạt. Lệnh và log: `/tmp/u2ac-live-g1/r3b-build.sh`, `r3b-build.log`. SHA-256 của `.deb`: `ee2fd4acd036e8229e5b87a17166bbcf914246bbcbf8b90a1bc7d424f91bd173`.
- `/tmp/u2ac-live-g1/r3-install.sh` sao chép metadata của ba phụ thuộc đã cài trên host vào DB riêng rồi dùng `fakeroot dpkg --root=/tmp/u2ac-live-g1/r3-deps-dpkg --install …` **không** dùng `--force-depends`. `install ok installed`, kiểm layout và `ldd` đạt; chạy binary đã cài với thư viện host. Đây không phải cài vào DB hệ thống thật. Log: `/tmp/u2ac-live-g1/evidence/r3/install-dependencies.log`. Trình cài `tools/install-rose-chibi.sh legacy`, với `u2ac-pack` vừa cài và PID namespace riêng, cài **92 ảnh WebP 512×512**. Kết quả `find "$XDG_DATA_HOME/io.u2ac.companion/characters/rose-chibi" -name '*.webp' -type f | wc -l`: `evidence/r3/pack-install.log`.
- Gate: `export CARGO_TARGET_DIR=/home/workspace/u2ac-wt/target-g1 && npm run build -w apps/desktop && cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm test && npx --no-install vitest run apps/desktop/src/notice.test.ts && npm run typecheck`. `/tmp/u2ac-live-g1/r3b-gate.log`, `r3b-gate.status`: mã 0 (Rust 361 đạt, 2 bỏ qua có chủ đích; Vitest 131 + 2 đạt).

## Kết quả X11

| Mục | Kết quả | Bằng chứng và ghi chú |
|---|---|---|
| Mở app và vẽ Rose | **Đạt** | Đã sửa lỗi khởi tạo `createSwapper` do gọi timer WebKit với sai receiver. Bộ hẹn giờ mặc định được bind đúng; kiểm thử hồi quy và ảnh Rose trong gói thật. |
| Bấm đầu, bụng, đuôi và bấm nhanh 3 lần | **Đạt** | `r3/zones-final.log` ghi sáu lần bấm; `r3/r3-{head,belly,tail,burst}.{png,mkv}` cho thấy tư thế, hạt và xoay. |
| Cho ăn, Chọc, Khen | **Đạt** | Đã mở menu bằng Shift+F10 rồi chọn cả ba mục trên bản cuối. Log Rust `/tmp/u2ac-live-g1/r3-menu.log` (`feed`), `r3-single-{poke,praise}.log` và ảnh `r3/r3-picked-{0,poke,praise}.png`. Chuột phải kiểm ở vòng 1. |
| Đổi Mini, Nhỏ, Vừa, Lớn khi bám và không bám | **Đạt** | Đo 160 / 240 / 320 / 480 / 320 px; bám phải giữ `x+width=1920` (`r3/docks-final.log`), không bám giữ tâm cạnh dưới (`r3/passive-final.log`). |
| Ảnh peek trái, phải, dưới; khe hở ≤ 2 px | **Đạt mép phải/dưới; không đạt mép vật lý trái có thanh GNOME** | Quét ảnh 320×320: mép trái vùng làm việc cách đường cắt 1 px (`r3/held-left.png`), tức khoảng 71 px tới mép vật lý `x=0`. Mép phải/dưới trùng cạnh vật lý và đều đo 1 px (`r3/physical-final.log`, `r3/held-{right,bottom}.png`). **Pending owner:** quyết định có chấp nhận mép vùng làm việc ở cạnh dành riêng hay cần hành vi khác; không thay đổi hoặc phủ thanh hệ thống để nghiệm thu. |
| Kéo, dừng tay khi vẫn giữ chuột, tiếp tục kéo hoặc thả | **Đạt trên GNOME X11** | `r3/retry-held.log`: từ `x=86`, cửa sổ dịch tới `x=70` và hiện peek khi nút chính vẫn giữ; kéo tiếp không nhả nút tới `x=524`, `docked=null`. Focus giữ nguyên. Hai lượt kéo liên tiếp phải rồi dưới cũng đạt (`r3/physical-final.log`). GTK xử lý vị trí mà không lấy grab riêng khỏi WebKit, để lần nhả nút và bấm tiếp được nhận. |
| Mở lại khi vẫn sát mép | **Đạt** | `r3/docks-final.log` ghi prefs trước khởi động và hình học/prefs khi mở tại ba vị trí sát mép. Vị trí không sát mép `(800,650)` xóa `docked=bottom`. `r1/r1e-release.log` lưu thêm bằng chứng kéo, thả và mở lại không sửa prefs. |
| Bố trí mới khiến mép đã lưu biến mất; hai màn hình | **Pending owner / kiểm thử tự động** | Không đổi XRandR phiên đang dùng. Một màn hình; `dock_ignores_edge_shared_with_other_monitor` đạt. |
| Quầng sáng, “Đang làm” và chờ duyệt ở cạnh | **Đạt với fixture; pending owner với Claude thật** | Rust nhận `terminal`, `waiting` trong phiên bám dưới (`r3/docks-final.log`). Ảnh `r3/r3-terminal-overlay.png`, `r3/r3-waiting-overlay.png` ghi quầng/nhãn và ảnh chính/huy hiệu. |
| Ctrl+Alt+R, Enter, mũi tên, Shift+mũi tên, Shift+F10, Esc | **Đạt** | `r3/keys-final.log`: đổi focus, Enter ghi `CLICK`, dịch 8 px rồi 40 px, mở menu; đóng menu rồi Esc trả `_NET_ACTIVE_WINDOW` cũ và `accept_focus=false`. |
| Bấm chuột không lấy focus | **Đạt trong lượt kiểm** | ID active giữ nguyên qua `r3/zones-final.log` khi tắt keyboard mode. Khi bật nhưng chưa chọn Rose, kiểm ở vòng 1. |
| Giảm chuyển động; ẩn/hiện; bóng ảnh | **Đạt các mẫu đã quan sát** | Bản cuối ghi giảm chuyển động bật, Enter phản ứng (`r3/keys-final.log`), `IsUnMapped`/`IsViewable` và hai ảnh đứng yên trước/sau ẩn giống từng điểm ảnh (`r3/passive-final.log`). Kiểm thử tự động và `r1/r1e-reduced.png` xác nhận phản ứng không hạt. Không thấy bóng trong các mẫu phản ứng, chưa kiểm toàn bộ chuỗi đổi ảnh. |

[Hiệu năng](PERFORMANCE.md): chưa xác nhận **+15 MB PSS, CPU idle không tăng** với đủ mẫu trước/sau; vòng 3 dừng do thao tác ngoài kịch bản. Chủ dự án chạy Claude thật, xác minh cài bằng cơ sở dữ liệu gói hệ thống bình thường, nghiệm thu owner, kiểm macOS và thay đổi topology: **pending owner**. Trên macOS, hành vi dự kiến là Esc chỉ bỏ focus trong Rose, không chuyển về cửa sổ trước đó.
