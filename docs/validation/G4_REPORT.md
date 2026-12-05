# Báo cáo G4 — Nghiệm thu MVP (P4)

Ngày: 05/12/2026. Nhánh: `u2ac/p4`. Bản kiểm: Release nháp `v0.2.0-rc.3` (gói CI). Tiêu chí G4 (TASKS.md): có hướng dẫn tái lập, ma trận và báo cáo phân phối; lỗi bảo mật nghiêm trọng/cao đã khắc phục hoặc tính năng bị tắt; trình người dùng nghiệm thu. Phạm vi P4 đổi theo [ADR-007](../adr/ADR-007-single-character-notices.md): một nhân vật cho mọi phiên, cộng cửa sổ dòng tin theo phiên.

Nhãn bằng chứng: **verified** = controller tự chạy và đọc kết quả (số đo, tệp, cấu hình, trạng thái cửa sổ); **observed** = nhìn thấy trên màn hình, không đo; **untested** = chưa kiểm.

Máy Linux: Ubuntu 22.04.5, GNOME trên Xorg, Xeon Gold 6230, NVIDIA RTX A5000, WebKitGTK 2.50.4; máy dùng chung, tải nền 18–33. Máy Mac: M1, macOS 15.7.7, điều khiển qua SSH (Tailscale). Cấu hình thật của hai máy chỉ được đụng khi chủ dự án có mặt; trước khi kiểm đã sao lưu cấu hình Claude/Codex và prefs của app.

## 1. Kết quả theo tiêu chí

| Tiêu chí | Kết quả | Nhãn |
|---|---|---|
| Test Rust toàn workspace, clippy `--all-targets -D warnings`, fmt | 321 test đạt, 0 lỗi, 2 bỏ qua có chủ ý (cần CLI thật hoặc Xvfb; test Xvfb chạy riêng thì đạt) | verified (Linux) |
| Test TS (Vitest), typecheck | 43 test đạt | verified (Linux) |
| CI Linux + macOS, gói `.deb` và `.dmg` | xanh trên bản cuối có thay đổi mã; tag `v0.2.0-rc.3` tạo Release nháp có `.deb`, `.dmg`, `SHA256SUMS`, tải về khớp checksum | verified (GitHub Actions) |
| Một nhân vật gộp mọi phiên; dòng tin "cần duyệt"/"xong" có nhãn thư mục, tối đa 3 dòng + "+N", "xong" 10 s | test reducer, runtime, cửa sổ dòng tin và test 12 phiên hai provider qua socket thật. Linux: dòng "Claude · beta — xong" hiện cạnh Rose sau một prompt Claude thật. Mac: 4 phiên Codex thật song song, cửa sổ dòng tin hiện bên trái nhân vật và cao dần 1 → 4 dòng (3 dòng + "+1"), tự ẩn sau ~10 s; nội dung chữ trên Mac chưa nhìn thấy | verified (test, hình học cửa sổ Mac); observed (Linux) |
| Đồng thời và phục hồi | 12 phiên tổng hợp; listener mất socket rồi dựng lại giữ các dòng tin đã biết; mất kết nối ưu tiên hơn xem thử/kịch bản mẫu | verified (test) |
| Cài từ gói, nâng cấp từ P3, gỡ, rollback | cả hai máy, xem mục 3 và [ma trận tương thích](COMPATIBILITY.md) | verified |
| Hướng dẫn tái lập | [INSTALL](../INSTALL.md) (cài, nâng cấp, gỡ, quay về bản trước), README (build từ mã nguồn); build lại từ clone sạch: xem mục 6 | verified |
| Hiệu năng (Plan §10) | CPU idle và CPU animation **đạt** trên Linux sau bản sửa; RAM **không đạt**; độ trễ và Mac **chưa kết luận**. Chi tiết ở [PERFORMANCE](PERFORMANCE.md) và mục 4 | verified |
| Bảo mật | [Rà bảo mật](SECURITY_REVIEW.md): không phát hiện lỗi nghiêm trọng/cao. Mục cao còn treo (cách ly IPC giữa các user) đã kiểm trên Linux bằng user `nobody`; chưa kiểm trên macOS. Nhãn phiên độc hại đi qua hook thật không lọt vào stdout/stderr của app (test end-to-end) | verified (Linux) |
| Báo cáo phân phối | gói chưa ký Developer ID, chưa công chứng; `spctl` từ chối app trên Mac; Linux chỉ `.deb`, chỉ X11/XWayland | verified |

## 2. Sự cố tìm thấy khi kiểm và đã sửa

- **Review toàn nhánh** (sau khi gộp T1–T8) tìm 4 lỗi quan trọng mà review từng task không thấy. Cả 4 đã sửa, mỗi bản sửa có review riêng:
  - Codex có thể giữ dòng "cần duyệt" sau khi lượt đã kết thúc (app mở giữa lượt, hoặc yêu cầu đến trễ). Yêu cầu duyệt giờ gắn với mã lượt.
  - Mất tệp socket khi app đang chạy thì app không tự dựng lại. Ingress giờ kiểm đường dẫn định kỳ, không xoá socket của tiến trình khác, và giữ listener mở tới khi dọn xong đường dẫn của chính nó.
  - Xem thử hoặc kịch bản mẫu che mất trạng thái mất kết nối.
  - Tên thư mục dài che mất số thứ tự và chữ "cần duyệt"/"xong"; giờ chỉ cắt phần tên.
- **CPU khi rảnh 51–53% một lõi trên Linux** (đo trên `rc.2`). Nguyên nhân: vòng lặp CSS vô hạn trên cửa sổ trong suốt của WebKitGTK, vẽ lại bằng phần mềm. Sửa: vòng lặp vẽ theo bước; tư thế nghỉ (idle, sleeping, unknown, disconnected) chạy 2 chu kỳ rồi đứng yên. Sau sửa: 0,18–0,47%.

## 3. Kiểm trên máy thật

Chi tiết theo nền tảng ở [ma trận tương thích](COMPATIBILITY.md). Tóm tắt:

- **Cài và nâng cấp:** cài P3 0.1.0, rồi cài gói 0.2.0 (`apt install` trên Linux, chép `U2AC.app` từ `.dmg` trên Mac), chạy `u2ac-setup install`; Claude Code và Codex đều xác nhận plugin 0.2.0.
- **Gỡ:** sau `u2ac-setup uninstall` (và `apt remove`), các tệp cấu hình Claude/Codex trùng bản sao lưu trước khi kiểm (Linux 4 tệp, Mac 2 tệp).
- **Rollback:** gói cũ + `u2ac-setup install` của bản cũ. App P3 đọc được prefs do 0.2.0 ghi và nhận sự kiện thật (Mac: Codex; Linux: Claude).
- **Trạng thái cuối theo yêu cầu chủ dự án:** cả hai máy giữ 0.2.0 (`rc.3`), app đang chạy.

**Mục còn treo từ G2:**

| Mục | Kết quả | Nhãn |
|---|---|---|
| `status` sau một prompt thật | báo đã nhận sự kiện (Linux: Claude; Mac: Codex) | verified |
| Codex có đòi duyệt lại hook sau khi nâng cấp | **có:** sau nâng cấp, `codex exec` không tạo sự kiện cho tới khi chủ dự án duyệt lại `/hooks` | verified (`status`) |
| Nâng cấp plugin Claude | `u2ac-setup install` của bản mới nâng plugin 0.1.0 → 0.2.0; hook Claude chạy ngay, không cần duyệt | verified (Linux) |

## 4. Không đạt hoặc chưa kết luận

- **RAM trên Linux không đạt:** RSS cộng dồn 324–335 MiB (PSS app Rose 159 MiB), mục tiêu < 150 MB. Phần lớn là WebKitGTK; chưa có cách giảm trong P4.
- **Độ trễ sự kiện → khung hình (Linux):** theo phương pháp đã duyệt, 96/100 sự kiện bỏ sót vì bóng ma WebKitGTK làm khung không khớp ảnh tham chiếu, nên p95 = +∞ ("proxy ≥ 100 ms"). Phép bổ sung (khung đầu tiên đổi > 10%) cho p95 33 ms nhưng không chứng minh đúng pose đích. Chỉ tiêu chưa kết luận.
- **Hiệu năng Mac chưa kết luận:** các tiến trình WebKit của macOS không thuộc cây tiến trình của app nên script đo bỏ sót; lúc đo có thể máy đang khoá.
- **Bóng ma ảnh cũ trên Linux:** vẫn còn; báo lỗi đã soạn ở [docs/upstream](../upstream/webkitgtk-transparent-ghost.md), chủ dự án gửi lên WebKit Bugzilla.
- **untested:** nội dung chữ dòng tin trên Mac (chụp màn hình qua SSH chỉ ra hình nền); prompt Claude thật trên Mac; Spaces, fullscreen, đổi màn hình; Wayland; Gatekeeper với bản tải bằng trình duyệt; đổi pack cache nóng; cách ly IPC trên macOS.

## 5. Phát hành

- `v0.2.0-rc.1`: thử luồng phát hành, kiểm checksum, rồi xoá bản nháp và tag.
- `v0.2.0-rc.2`: dùng cho phần cài/nâng cấp/gỡ/rollback; bản nháp còn trên GitHub.
- `v0.2.0-rc.3`: bản cuối có bản sửa CPU; bản nháp còn trên GitHub, đang cài trên cả hai máy. Một lần CI của tag `rc.2` lỗi do test thời gian thực chập chờn trên macOS (có từ trước P4); chạy lại thì xanh.
- Sau khi G4 được duyệt: gộp `u2ac/p4` vào `main`, đặt tag `v0.2.0` để tạo Release (nháp), xoá các bản nháp rc.

## 6. Build lại từ clone sạch

Kết quả: xem phần cập nhật dưới đây.

## 7. Sự cố môi trường trong lúc làm

- Toolchain Rust `stable` trên máy Linux mất linker `rust-lld` (do một tiến trình rustup khác); đã gỡ và cài lại `stable` (nay 1.100.1) khi chủ dự án đồng ý.
- `.git/index.lock` rỗng bị treo nhiều lần, không tiến trình nào giữ; đã xoá sau khi kiểm `fuser`.

## 8. Đề nghị

Đề nghị chủ dự án nghiệm thu G4 với các giới hạn ở mục 4, đặc biệt **RAM không đạt** và **độ trễ chưa kết luận**, hoặc yêu cầu xử lý trước khi duyệt.
