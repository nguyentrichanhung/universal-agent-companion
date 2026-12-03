# ADR-001 — Framework desktop

**Trạng thái: ACCEPTED** — người dùng duyệt baseline tại G0, 2026-12-03. Các ý `proposed` trong thân ADR là phạm vi P1 trở đi.

## Bối cảnh

`verified`: Spike dùng Tauri 2.13.0 trên GNOME Xorg: trong suốt, kéo, click-through và khôi phục qua tray, HiDPI đều có lần đạt. Một trong ba lần cuối mất click đầu sau khi cửa sổ hiện, khiến phép kiểm click-through của lần đó không có đối chứng. Wayland `untested`.

## Quyết định đề xuất

`proposed`: Dùng Tauri 2, Rust và TypeScript/Vite cho Linux và macOS, với cửa sổ trong suốt không viền và lối khôi phục qua tray/menu bar. Giữ điều kiện G0: trong suốt, kéo, click-through và khôi phục, HiDPI trên cả hai nền tảng. Focus, nhiều màn hình, Spaces/fullscreen và Wayland là các giới hạn cần ghi riêng.

## Phương án khác

`proposed`: Nếu một yêu cầu cứng không đạt, dừng ở G0; so sánh Electron trên đúng OS và cùng checklist, đo tài nguyên, ghi ADR và xin duyệt trước khi đổi. Electron có chi phí bộ nhớ cần đo (`untested`). Swift/AppKit chỉ xét nếu được duyệt thu hẹp về Mac; hai ứng dụng native riêng không phù hợp mục tiêu song song.

## Bằng chứng

`verified`: [Kiểm chứng Linux và tiến độ build Mac](../validation/TECHNICAL_VALIDATION.md), [script Linux](../../spikes/overlay/linux-check.sh), [cấu hình Tauri](../../spikes/overlay/src-tauri/tauri.conf.json), [workflow Mac](../../.github/workflows/spike-macos.yml). Workflow chuyển từ runner đã nghỉ sang `macos-latest`; build `verified` trên CI `macos-latest` (macOS 26.7.2 arm64), runtime `unknown`.

`observed` trên Mac thật (macOS 15.7.7, Apple M1, 2026-12-03): build đầu kéo thả FAIL khi kéo tay. Đối chứng A/B bằng chuột giả lập (overlay không active): build cũ 0/3, build bật `acceptFirstMouse` 3/3. Click-through qua socket 2/2. Trong suốt, Retina, menu bar: người dùng báo PASS, không có artefact. Chưa có lượt kéo tay trên build đã sửa. Không có yêu cầu cứng nào buộc phải so sánh Electron ở thời điểm này; nếu kéo tay trên build mới vẫn FAIL thì phải viết so sánh đó.

## Rủi ro

`verified`: Spike bật `macOSPrivateApi`. Tham khảo chính thức Tauri: [cấu hình `macOSPrivateApi`](https://v2.tauri.app/reference/config/#macosprivateapi), [phân phối](https://v2.tauri.app/distribute/) (truy cập 2026-12-02). `proposed`: Không lập kế hoạch phân phối qua Mac App Store với cấu hình dùng private API; kiểm tra lộ trình ký/notarize ngoài Store riêng trước phát hành. Ký, notarize và tương thích runtime Mac đều `unknown`, chờ người dùng chạy [MAC_CHECKLIST.md](../validation/MAC_CHECKLIST.md) cho phần runtime. Linux phụ thuộc compositor; tọa độ tray của phép thử hiện cố định (`verified`), không phải giao kèo UI.
