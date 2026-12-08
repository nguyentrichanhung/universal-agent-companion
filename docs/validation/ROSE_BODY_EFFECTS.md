# Kiểm chứng thân thể và hiệu ứng Rose (Nhóm 1)

**Chưa nghiệm thu Nhóm 1.** Vòng sửa 3 kiểm lại bám mép khi vẫn giữ chuột và sửa lỗi không bắt đầu được lượt kéo kế tiếp. Vòng sửa 4 tách lỗi căn mép vật lý khỏi việc đo hiệu năng và cài gói. Theo quyết định của chủ dự án, đo khe hở ở mép vùng làm việc, không đo qua phần dành riêng cho thanh hệ thống. Kết quả kiểm tra bản phát hành và các mục còn chờ được ghi bên dưới.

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
| Ảnh peek trái, phải, dưới; khe hở ≤ 2 px | **Đạt cả ba mép vùng làm việc** | Quét ảnh 320×320: cả ba khe hở đo được 1 px (`r3/held-{left,right,bottom}.png`, `evidence/r4/art-gap-recheck.log`). Mép phải/dưới trùng cạnh vật lý; mép trái vùng làm việc ở `x=70`, bên cạnh thanh GNOME, nên số đo lịch sử tới mép vật lý là 71 px. |
| Kéo, dừng tay khi vẫn giữ chuột, tiếp tục kéo hoặc thả | **Đạt trên GNOME X11** | `r3/retry-held.log`: từ `x=86`, cửa sổ dịch tới `x=70` và hiện peek khi nút chính vẫn giữ; kéo tiếp không nhả nút tới `x=524`, `docked=null`. Focus giữ nguyên. Hai lượt kéo liên tiếp phải rồi dưới cũng đạt (`r3/physical-final.log`). GTK xử lý vị trí mà không lấy grab riêng khỏi WebKit, để lần nhả nút và bấm tiếp được nhận. |
| Mở lại khi vẫn sát mép | **Đạt** | `r3/docks-final.log` ghi prefs trước khởi động và hình học/prefs khi mở tại ba vị trí sát mép. Vị trí không sát mép `(800,650)` xóa `docked=bottom`. `r1/r1e-release.log` lưu thêm bằng chứng kéo, thả và mở lại không sửa prefs. |
| Bố trí mới khiến mép đã lưu biến mất; hai màn hình | **Chưa kiểm trực tiếp; kiểm thử tự động đạt** | Không đổi XRandR phiên đang dùng. Một màn hình; `dock_ignores_edge_shared_with_other_monitor` đạt. |
| Quầng sáng, “Đang làm” và chờ duyệt ở cạnh | **Hiệu ứng tại mép đạt với dữ liệu mô phỏng; trạng thái Claude thật đã xác nhận riêng** | Rust nhận `terminal`, `waiting` trong phiên bám dưới (`r3/docks-final.log`); ảnh `r3/r3-terminal-overlay.png`, `r3/r3-waiting-overlay.png` ghi quầng/nhãn và huy hiệu. Ngày 07/12/2026 (UTC), bản `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065` nhận 18 sự kiện Claude thật qua 3 phiên, gồm shell `tool_kind=review` và yêu cầu duyệt, có 53 ảnh Rose. Lượt này không kiểm riêng hiệu ứng khi bám mép. Xem [`CLAUDE.md`](/home/workspace/u2ac-evidence/release-checks/claude/CLAUDE.md). |
| Ctrl+Alt+R, Enter, mũi tên, Shift+mũi tên, Shift+F10, Esc | **Đạt** | `r3/keys-final.log`: đổi focus, Enter ghi `CLICK`, dịch 8 px rồi 40 px, mở menu; đóng menu rồi Esc trả `_NET_ACTIVE_WINDOW` cũ và `accept_focus=false`. |
| Bấm chuột không lấy focus | **Đạt trong lượt kiểm** | ID active giữ nguyên qua `r3/zones-final.log` khi tắt keyboard mode. Khi bật nhưng chưa chọn Rose, kiểm ở vòng 1. |
| Giảm chuyển động; ẩn/hiện; bóng ảnh | **Đạt các mẫu đã quan sát** | Bản cuối ghi giảm chuyển động bật, Enter phản ứng (`r3/keys-final.log`), `IsUnMapped`/`IsViewable` và hai ảnh đứng yên trước/sau ẩn giống từng điểm ảnh (`r3/passive-final.log`). Kiểm thử tự động và `r1/r1e-reduced.png` xác nhận phản ứng không hạt. Không thấy bóng trong các mẫu phản ứng, chưa kiểm toàn bộ chuỗi đổi ảnh. |

[Tóm tắt hiệu năng lịch sử vòng sửa 4](PERFORMANCE.md#vòng-sửa-4-đo-lại-trên-màn-hình-thật-với-đầu-vào-chuột-tách-khỏi-cửa-sổ-thử) ghi PSS tăng **1,50 MB** (dưới trần +15 MB về số học) và CPU tăng **0,04 điểm phần trăm**. Không có log và mẫu gốc để xác minh việc lấy mẫu và cô lập PSS trong lần rà soát này; CPU không tăng vẫn chưa kết luận. Không dùng các số này để nghiệm thu gói cuối.

Phép đo trước khi sửa ngày 08/12/2026 (UTC+09:00) trên bản `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065`: **không đạt (FAIL)** trên Xvfb riêng `:97`. Đủ 3 cặp hợp lệ, cả 6 lượt đo CPU ≥600 giây. Trung vị chênh lệch theo cặp: USS lúc rảnh **+27,96 MB** [+27,31 đến +30,20] — FAIL (trần +15 MB); CPU lúc rảnh **+1,3617 điểm phần trăm** [+0,9950 đến +1,8517] — FAIL (nhiễu baseline 0,2900 điểm); USS khi ứng viên hiện lời thoại so với 0.2.0 đã cài cùng tải **+28,48 MB** [+27,99 đến +32,01] — chỉ là đối chiếu lịch sử, không phải kết luận đặc tả thoại §6.

Theo [quyết định của chủ dự án](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md), dùng USS để chấm bộ nhớ khi phát hành; PSS vẫn dùng để chấm đặc tả thoại §6. Xvfb kết xuất phần mềm và không có compositor của phiên thật; không suy rộng kết quả CPU sang `:0`. Máy vẫn có tải chung. Xem [phương pháp đối chiếu](PERFORMANCE.md#kiểm-tra-phát-hành--08122026-utc0900) và [báo cáo lưu trữ trước quyết định cuối](/home/workspace/u2ac-evidence/release-checks/perf/PERF.md).

Đăng ký trước 1.272 đường dẫn MP3 tốn 10,7 MB heap riêng dù tắt giọng; `3e00c1a` chỉ cấp quyền khi cần phát clip. `ea73b99` bỏ các lần gửi phần lẻ độ no và đồng hồ chỉ dùng trong Sổ tay sang WebKit khoảng mỗi giây khi Sổ tay đóng; phép thử có kiểm soát giảm CPU 0,56 điểm phần trăm. Chưa cô lập được phần hồi quy CPU còn lại. Xem [nguyên nhân và bản sửa](PERFORMANCE.md#nguyên-nhân-và-bản-sửa).

**Lượt đo lịch sử sau khi sửa (`bbec487`): không đạt theo ngân sách cũ (FAIL).** Ba cặp xen kẽ cho mỗi phép so sánh, cả 9 lượt đo CPU lúc rảnh ≥600 giây trên Xvfb riêng. So với binary đã cài 0.2.0, USS lúc rảnh **+15,83 MB** (trần +15 MB) và CPU **+0,5100 điểm phần trăm** (nhiễu baseline 0,2433 điểm). Bong bóng so với bản sau Nhóm 1 (`5414954`) cùng tải: **+9,72 MB USS — PASS** (trần +40 MB); PSS quan sát **+10,68 MB**, dưới +40 MB nhưng **chưa xác minh nghiệm thu PSS theo §6** vì cây WebKitGTK 4.1 của chủ dự án vẫn chạy. Xvfb kết xuất phần mềm; không suy rộng CPU sang màn hình thật. Xem [SHA-256, phương pháp và dữ liệu đo lại](PERFORMANCE.md#đo-lại-sau-khi-sửa).

**Gói cuối vòng 2 (`33fcc8b`): đạt (PASS) ngân sách hiệu năng tổng hợp do chủ dự án chốt.** So với 0.2.0 đã cài trên Xvfb riêng, USS lúc rảnh **+15,05 MB** (trần **+20 MB**), CPU **+0,71 điểm phần trăm** (trần **+1,0 điểm**). So tổng hợp vẫn vượt mốc +15 MB và CPU vẫn tăng; [trạng thái theo đặc tả từng nhóm](PERFORMANCE.md#ngân-sách-theo-từng-đặc-tả-rose) không thay đổi.

Bong bóng so với bản sau Nhóm 1 `5414954` cùng tải: **+11,40 MB USS — PASS** (trần +40 MB); PSS quan sát **+12,18 MB**, dưới +40 MB nhưng **chưa xác minh nghiệm thu PSS theo §6** vì cây WebKitGTK 4.1 của chủ dự án vẫn chạy. Kết quả này không xác nhận yêu cầu CPU idle không tăng của §6. Gate gói cuối đạt ngay lượt đầu. Xem [nguồn baseline, quy kết và dữ liệu vòng 2](PERFORMANCE.md#vòng-2-gói-cuối-33fcc8b).

**Lịch sử (`bfe17bd`) — cài gói trong Ubuntu sạch: đạt** ngày 07/12/2026 (UTC). Cùng bản `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065` được cài bằng `apt-get install -y --no-install-recommends /tmp/u2ac_0.2.0_amd64.deb` vào Ubuntu 22.04.5 trong Docker, dùng cơ sở dữ liệu gói của container; không cài đè máy thật. Giọng Rose phát ở **25/25** lượt đủ điều kiện. Xem [`AUDIO.md`](/home/workspace/u2ac-evidence/release-checks/audio/AUDIO.md).

**Phát âm thanh gói cuối (`33fcc8b`): đạt trên Ubuntu 22.04 sạch.** Voice ON **24/24**; cả hai lượt voice OFF hiện thoại chữ, PCM bằng 0 và không mở clip. Xem [phương pháp, đối chứng và bằng chứng](ROSE_EXTENDED.md#phát-âm-thanh-gói-cuối--vòng-2).

## Kiểm tra trực tiếp trên macOS — 08/12/2026

**Lượt ban đầu: FAIL** trên `e85f4de` (macOS 15.7.7 arm64, màn ngoài 1× và Retina 2×). [`MACOS.md`](/home/workspace/u2ac-evidence/release-checks/macos/MACOS.md) ghi SHA, lệnh, số đo cửa sổ, cây trợ năng và cách lặp lại hai lỗi. Không có ảnh cửa sổ hợp lệ do giới hạn Screen Recording.

| Mục | Kết quả | Bằng chứng và phạm vi |
|---|---|---|
| Build, cài Rose riêng, nhận sự kiện | **PASS** | Build `.app` release arm64 và `codesign --verify --deep --strict` đạt; cài Rose Chibi 0.1.0 vào HOME riêng. Fixture Claude qua socket riêng đổi `processing` → `completed`. [`build.log`](/home/workspace/u2ac-evidence/release-checks/macos/build.log), [`prepare.log`](/home/workspace/u2ac-evidence/release-checks/macos/prepare.log), [`voice-tray-candidate.err`](/home/workspace/u2ac-evidence/release-checks/macos/voice-tray-candidate.err). Không thử DMG, công chứng hay CLI thật. |
| Bấm avatar và Cho ăn | **PASS** | Log ghi `CLICK` và `POSE_MENU pick=feed` sau khi mở menu chuột phải. Chưa kiểm đủ đầu/bụng/đuôi, Chọc hay Khen. [`click2.log`](/home/workspace/u2ac-evidence/release-checks/macos/click2.log), [`voice-off.log`](/home/workspace/u2ac-evidence/release-checks/macos/voice-off.log). |
| Kéo và bám trái/phải/dưới ở cạnh không chung (1×) | **PASS** | Cửa sổ 320×320 bám trái `x=0`, phải `x=3120`, dưới `y=1120` ngoài đoạn cạnh chung; kéo được sang Retina. [`dock-retry.log`](/home/workspace/u2ac-evidence/release-checks/macos/dock-retry.log), [`bottom-work.log`](/home/workspace/u2ac-evidence/release-checks/macos/bottom-work.log), [`shared-retina2.log`](/home/workspace/u2ac-evidence/release-checks/macos/shared-retina2.log). |
| Bám mép chung 1×/2× | **FAIL** | Thả Rose tại `x=1551` gần mép dưới của màn 1×, trong đoạn chung `x=942–2382`, vẫn lưu `docked=bottom`; đúng ra phải bỏ qua mép chung. [`shared-retry.log`](/home/workspace/u2ac-evidence/release-checks/macos/shared-retry.log), [`shared-retina2.log`](/home/workspace/u2ac-evidence/release-checks/macos/shared-retina2.log). |
| Mở lại sau khi kéo sang Retina | **FAIL** | Tại `(1551,1485)` điểm, prefs lưu `(3102,2970)` pixel vật lý. Mở lại dùng `(3102,2970)` làm tọa độ **điểm**, đặt avatar ngoài cả hai màn. [`retina-saved-reopen.log`](/home/workspace/u2ac-evidence/release-checks/macos/retina-saved-reopen.log), [`keyboard-alone.log`](/home/workspace/u2ac-evidence/release-checks/macos/keyboard-alone.log). |
| Bốn kích cỡ | **PASS** | Mini 160, Nhỏ 240, Vừa 320, Lớn 480 điểm; giữ `y + height = 1440` khi bám dưới ở 1×. Chưa kiểm khi không bám hoặc trên Retina. [`sizes.log`](/home/workspace/u2ac-evidence/release-checks/macos/sizes.log). |
| Điều khiển bàn phím qua khay và Escape | **PASS** | Enter tạo `CLICK` sau khi chọn Rose từ khay. Sau Escape, Enter không tạo thêm `CLICK`; app vẫn active (chỉ bỏ focus điều khiển Rose, không chuyển app). [`keyboard-tray.log`](/home/workspace/u2ac-evidence/release-checks/macos/keyboard-tray.log). |
| Phím tắt toàn cục | **NOT VERIFIED** | Lượt này gửi Ctrl+Alt+R bằng phím tổng hợp và Enter không tạo `CLICK`. Đây không phải tổ hợp macOS; xem lượt thử Cmd+Alt+R bên dưới. [`keyboard-tray.log`](/home/workspace/u2ac-evidence/release-checks/macos/keyboard-tray.log), [`keyboard-alone.log`](/home/workspace/u2ac-evidence/release-checks/macos/keyboard-alone.log). |
| Mép vùng làm việc khi menu bar/Dock dành chỗ | **NOT VERIFIED** | `visibleFrame` trùng `frame` trên cấu hình thử; chưa đo cấu hình có vùng dành riêng. [`keyboard-alone.log`](/home/workspace/u2ac-evidence/release-checks/macos/keyboard-alone.log), [`voice-setting.log`](/home/workspace/u2ac-evidence/release-checks/macos/voice-setting.log). |
| Tư thế, hạt, khe hở ảnh Rose; chờ duyệt/lỗi | **NOT VERIFIED** | Log tương tác không xác minh điểm ảnh, hạt hay khe hở ảnh ở mép; chưa thử trạng thái chờ duyệt/lỗi. |

App thử không ghi đè gói đang cài. Tuy nhiên, app của chủ máy dừng và prefs đổi trong lượt thử, chưa rõ thao tác nào gây ra. Prefs đã được khôi phục và đối chiếu SHA-256 ban đầu; `/Applications/U2AC.app` đã mở lại. [`owner-restore.log`](/home/workspace/u2ac-evidence/release-checks/macos/owner-restore.log), [`verify-after.log`](/home/workspace/u2ac-evidence/release-checks/macos/verify-after.log). [`cleanup.log`, dòng 10–29](/home/workspace/u2ac-evidence/release-checks/macos/cleanup.log#L10-L29) ghi việc xóa app thử, dữ liệu riêng và `target/` của lượt thử.

### Kiểm tra lại sau khi sửa trên macOS

Hai bản sửa (`dca977d`, `db89a8d`) dùng tọa độ điểm màn hình macOS để xét mép, lưu và khôi phục vị trí thay vì trộn với pixel vật lý; khi đổi kích cỡ, app kiểm tra lại mép chung trước khi giữ trạng thái bám.

**PASS tổng hợp cho các mục hình học** trên bản build Mac từ `db89a8d55805d4ab63ed61c0e1f80925c5f663ca`, không phải một lượt chạy đạt toàn bộ. [Lượt đầu sau khi sửa (`live.log`)](/home/workspace/u2ac-evidence/release-checks/macos/after-fix/live.log) kết thúc với `LIVE_EXIT=1`; các ca còn thiếu đạt khi thử lại riêng [mép dưới 1×](/home/workspace/u2ac-evidence/release-checks/macos/after-fix/outer-final.log) và [mép trái/phải Retina](/home/workspace/u2ac-evidence/release-checks/macos/after-fix/retina-sides.log). Xem [`MACOS.md` — Sau khi sửa](/home/workspace/u2ac-evidence/release-checks/macos/MACOS.md#sau-khi-sửa).

| Mục | Kết quả | Quan sát |
|---|---|---|
| Mép chung và mép ngoài | **PASS** | Không bám ở mép chung 1×/2×; bám trái, phải và mép dưới không chung trên cả hai màn. |
| Mở lại trên Retina | **PASS** | Avatar 320×320 điểm hiện trọn vẹn trên Retina đúng tại tọa độ đã lưu `(1580,1485)`. |
| Vùng làm việc | **PASS** với Dock | Bám đúng mép vùng làm việc khi Dock dành chỗ. Chưa kiểm vùng dành riêng của thanh menu. |
| Phím tắt trên macOS | **PASS** giới hạn | Với Rose đang ở foreground, gửi Cmd+Alt+R bằng phím tổng hợp rồi Enter tạo một `CLICK`; Ctrl+Alt+R không kích hoạt. Chưa xác minh kích hoạt khi ứng dụng khác ở foreground hoặc bằng bàn phím thật. |
| Khôi phục và dọn dẹp | **PASS** | App của chủ máy đã mở lại (PID 12839), prefs khớp từng byte và toàn bộ tệp của bản thử đã được xóa. |

Nghiệm thu của chủ dự án vẫn còn chờ; chưa kiểm đổi bố trí màn hình.

**Chưa kiểm khả năng phục hồi sau mất điện thật:** chủ dự án miễn phép thử này ([`DECISIONS.md`](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md)).

## Vòng sửa 4: gói Linux và mép trái dành riêng

- Đóng gói lại `.deb` release amd64 theo CI: `691892fcf3a3a233e3193f6fc06b106a48620341f72e2ca9d7b64970dd26b7d9`. Cài bằng `dpkg` với dependency checking và root riêng `/tmp/u2ac-live-g1/r4-dpkg`: `install ok installed`, layout và `ldd` đạt. Log `/tmp/u2ac-live-g1/r4-build.log`, `r4-ldd.log`. Trình cài của repo chép 92 ảnh WebP vào data riêng (`r4-perf.log`). Tóm tắt lịch sử ghi gate đầy đủ đạt: 361 kiểm thử Rust đạt, 2 bỏ qua có chủ đích; Vitest 131 + 2 đạt. Không có `r4-gate.status` hay `r4-gate.log` ở thư mục tạm để xác minh gate vòng sửa 4 trong lần rà soát này; ảnh còn lưu không xác minh gate. Vòng sửa 4 không cài đè gói thật; lượt cài bằng apt vào Ubuntu sạch được ghi riêng ở trên.
- `BadWindow` ở `r3/docks-final.log` xuất hiện lúc truy vấn ID cửa sổ cũ qua X11 giữa các lượt khởi động lại; các dòng đó không phải mẫu đo vị trí. GDK báo lỗi bộ đếm cập nhật trong lượt warm-up bị loại (`perf-r3-main.log`), cùng lượt có thao tác ngoài kịch bản; chưa xác định nguyên nhân của lỗi GDK.

Retest hồi quy yêu cầu đích `(0,410)` khi cửa sổ dừng tại `(86,410)`. Lượt đỏ `/tmp/u2ac-live-g1/r4-red.log` cho thấy hàm chọn `(70,410)` theo ngưỡng 24 px của vùng làm việc. Đây không phải lỗi tệp ảnh: ở vòng 3, khoảng từ đường cắt đến mép cửa sổ là 1 px. Trong phép thử độc lập trên `:0` với gói vòng 3, yêu cầu X11 đưa riêng cửa sổ Rose tới `(0,410)` cũng được Mutter đặt thành `(70,410)`, với `_NET_WORKAREA` và focus không đổi. Đổi tọa độ đích trong Rust là chưa đủ để đạt yêu cầu trên màn hình này. Lượt kéo vòng 4 dừng trước khi gửi chuột do phát hiện con trỏ đang di chuyển (`evidence/r4/edges.log`). Khi đo lại ảnh đã có (`evidence/r4/art-gap-recheck.log`), cả ba đường cắt đều cách mép cửa sổ 1 px: cộng tọa độ X11 thì trái 71 px, phải/dưới 1 px.

Quyết định của chủ dự án (07/12): Rose bám mép vùng làm việc, không phủ lên vùng dành riêng của trình quản lý cửa sổ. Tiêu chí ≤ 2 px được tính từ mép vùng làm việc; số đo 71 px tới mép vật lý trái chỉ là dữ liệu lịch sử, không phải lỗi nghiệm thu.
