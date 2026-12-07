# Kiểm chứng thân thể và hiệu ứng Rose (Nhóm 1)

## Môi trường và cách chạy

- Linux: Ubuntu 22.04.5, GNOME Xorg `DISPLAY=:0`, một màn hình 1920×1080, 96 DPI, vùng làm việc `(70, 27)–(1920, 1080)`, WebKitGTK 2.50.4; bản kiểm `ae73655` (0.2.0).
- Giữ nguyên U2AC 0.2.0 đang chạy của chủ dự án. Bản kiểm dùng HOME, XDG và socket riêng dưới `/tmp/u2ac-live-g1/`. Không cài đè gói hệ thống. Bằng chứng chỉ lưu ngoài Git, tại `/tmp/u2ac-live-g1/evidence/`.
- `tools/install-rose-chibi.sh legacy` cài đúng **92 ảnh WebP 512×512** vào XDG riêng, dùng `u2ac-pack` mới. Chạy trình cài trong PID namespace riêng để kiểm tra app đang chạy chỉ thấy phiên thử, không phải phiên của chủ dự án.
- Gate: build desktop, `cargo fmt --check`, Clippy toàn workspace (mọi target, `-D warnings`), `cargo test --workspace` (360 đạt, 2 bỏ qua có chủ đích), `npm test` (128 đạt), Vitest riêng cho notice (2 đạt), và `npm run typecheck` đều trả mã 0.
- Đóng gói `.deb` theo lệnh CI (release, `--locked`, ba sidecar `u2ac-setup`, `u2ac-hook`, `u2ac-pack`). `dpkg-deb` xác nhận amd64, `tools/package/check-layout.sh deb` đạt. Giải nén gói vào prefix riêng và chạy chính binary trong gói trên `:0`.

## Kết quả X11

**Không đạt kiểm chứng hiển thị.** Bản `.deb` mở cửa sổ nhưng báo **Không tải được nhân vật**, dù khay chọn **U2AC Rose Chibi** và Rust nhận tương tác. Lỗi lặp lại sau khi mở lại. `release-start.png` và `restart-flush.png` ghi lại màn hình lỗi. Kết quả về vị trí cửa sổ và kết quả về hình ảnh được đánh giá riêng.

| Mục | Kết quả | Bằng chứng và ghi chú |
|---|---|---|
| Bấm đầu, bụng, đuôi; bấm nhanh 3 lần | **Không đạt hiệu ứng** | Rust ghi 6 lần bấm; các video `head.mkv`, `belly.mkv`, `tail.mkv`, `burst.mkv` không có tư thế, hạt hay xoay (mỗi video chỉ có một hash khung hình khác biệt). |
| Chuột phải: Cho ăn, Chọc, Khen | **Đạt menu, không đạt hiệu ứng** | `pose-menu.png`; log ghi `pick=feed`, `pick=poke`, `pick=praise`. Không thấy ảnh phản ứng hoặc hạt. |
| Kéo, thả, nghiêng, nảy và nhún–đổi–bật | **Đạt kéo/thả cửa sổ, không đạt hiệu ứng** | `DRAG result=ok` và vị trí thay đổi. Không có ảnh để quan sát hiệu ứng. |
| Bám trái, phải, dưới; khe hở ≤ 2 px | **Đạt hình học cửa sổ, không đạt ảnh peek** | Ở 320×320, vị trí sau thả: trái `(70,370)`, phải `(1600,370)`, dưới `(950,760)`. Khe hở từ cửa sổ tới mép vùng làm việc là 0 px cả ba cạnh; cạnh trái vùng làm việc cách cạnh vật lý 70 px do thanh GNOME. Các ảnh `dock-{left,right,bottom}.png` không có ảnh peek nên **không đo được khe từ đường cắt ảnh**. |
| Dừng tay giữa lúc kéo sát mép | **Đạt** | Giữ chuột 0,9 s tại `x=86`, cách mép trái 16 px: chưa bám. Thả chuột: bám tại `x=70`; xem `dock.log`. |
| Kéo ra để bỏ bám | **Không ổn định** | Có lần kéo kế tiếp không di chuyển hoặc bỏ bám; xem `dock.log`, `dock-retry.log`. |
| Đổi Mini, Nhỏ, Vừa, Lớn khi bám và không bám | **Không đạt** | Cả hai lượt: prefs lưu 0,5 / 0,75 / 1,0 / 1,5, nhưng X11 đo 320 / 320 / 320 / 480 px, thay vì 160 / 240 / 320 / 480. Cửa sổ vẫn bám trái trong lượt bám. Xem `undocked-scales.log`, `dock.log` và ảnh `*-size-*.png`. |
| Mở lại khi vẫn sát mép | **Không đạt** | Lưu `docked=bottom` tại `(620,760)`, 320×320; mở lại giữ đúng vị trí nhưng xóa `docked`. Xem `dock-retry.log`, `restart-flush.png`. |
| Bố trí mới khiến vị trí đã lưu không còn sát mép | **Pending owner** | Không đổi bố trí XRandR của phiên đang dùng; có thể dịch chuyển cửa sổ của chủ dự án. Kiểm thay thế đạt: khởi động với prefs riêng `docked=bottom`, `(620,650)`; app giữ vị trí và xóa `docked` (`followup.log`). |
| Mép giáp màn hình khác | **Chỉ kiểm thử tự động** | `:0` chỉ có một màn hình; `dock_ignores_edge_shared_with_other_monitor` đạt. |
| Quầng sáng, “Đang làm”, ảnh chính và huy hiệu khi chờ duyệt tại mép | **Không đạt với sự kiện tổng hợp; pending owner với Claude thật** | Socket riêng nhận fixture Claude, Rust ghi `STATE terminal` rồi `STATE waiting`, dòng tin chờ duyệt hiện. Overlay vẫn báo lỗi tại mép dưới (`proxy-terminal-overlay.png`, `proxy-waiting-overlay.png`), không xác nhận được quầng/nhãn/ảnh/huy hiệu. Không chạy prompt bằng tài khoản của chủ dự án. |
| Giảm chuyển động | **Đạt lưu tùy chọn; chưa kiểm được hình ảnh** | Mục khay và prefs bật; không thể phân biệt việc tắt hiệu ứng với lỗi hiển thị ảnh. |
| Ctrl+Alt+R, Enter, mũi tên, Shift+mũi tên, Shift+F10, Esc | **Không đạt luồng bàn phím** | Chế độ mặc định tắt, bật được từ khay. Khi bật, Ctrl+Alt+R hiện lại cửa sổ ẩn nhưng `_NET_ACTIVE_WINDOW` vẫn là cửa sổ trước đó; mục **Chọn Rose** cũng không lấy focus. Không gửi các phím tiếp theo vào cửa sổ của chủ dự án, nên chưa kiểm được Enter, các bước 8/40 px, menu và Esc. |
| Bấm chuột không lấy focus | **Đạt** | ID cửa sổ đang có focus không đổi trước/sau bấm, cả khi chế độ bàn phím tắt và bật. Xem `focus-*.xprop`, `keyboard.log`. |
| Ẩn/hiện Rose, không bóng ảnh | **Đạt ẩn/hiện; chưa kiểm được bóng ảnh** | `xwininfo`: `IsUnMapped` rồi `IsViewable`; không có ảnh để xác nhận không bóng hoặc animation ngừng khi ẩn. |

Kiểm trực tiếp trên macOS và nghiệm thu của chủ dự án: **pending owner**. Hành vi dự kiến trên macOS: Esc chỉ bỏ focus trong Rose, không chuyển về cửa sổ trước đó.

## Chẩn đoán và bước tiếp theo

- WebKitGTK 2.50.4 tái hiện lỗi JavaScript ngoài app: cùng cách gọi trong `createSwapper`, `timers.clear(undefined)` ném `TypeError: Can only call Window.clearTimeout on instances of Window` còn `clearTimeout(undefined)` chạy được. `render()` gọi `swapper.cancel()` trước khi kiểm snapshot; lỗi này chặn `init()`. Xem `timers-webkit.log` (phép thử WebKit riêng, không thay thế kiểm `:0`). Overlay cũng chưa chuyển `prefs.docked` vào `PoseDirector.setDock()`; cần kiểm riêng ảnh peek sau khi sửa khởi tạo.
- [Hiệu năng](PERFORMANCE.md): đã lấy ba lượt trước và sau, nhưng chưa xác nhận được **+15 MB PSS, CPU idle không tăng**. Hai bản có tải hiển thị khác nhau và WebKit chia trang nhớ với bản chủ dự án. Đo lại sau khi sửa hiển thị, trong phiên không có cây WebKit dùng chung.
