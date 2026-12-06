# Báo cáo G4 — Nghiệm thu MVP (P4)

Ngày: 05/12/2026, cập nhật 06/12/2026. Bản kiểm trên máy thật ngày 05/12, **trước bản giảm RAM**: Release nháp `v0.2.0-rc.2` (cài, nâng cấp, gỡ, rollback) và `v0.2.0-rc.3` (nhiều phiên, đo). Ngày 06/12: bản giảm RAM (mục 2) đổi mã sản phẩm; bằng chứng cho bản đó ghi riêng ở mục 2 và ở phần kiểm `rc.5` cuối mục 3, không thừa hưởng kết quả của `rc.3`. Tiêu chí G4 (TASKS.md): có hướng dẫn tái lập, ma trận và báo cáo phân phối; lỗi bảo mật nghiêm trọng/cao đã khắc phục hoặc tính năng bị tắt; trình người dùng nghiệm thu. Phạm vi P4 đổi theo [ADR-007](../adr/ADR-007-single-character-notices.md): một nhân vật cho mọi phiên, cộng cửa sổ dòng tin theo phiên.

Nhãn bằng chứng: **verified** = controller tự chạy và đọc kết quả (số đo, tệp, cấu hình, trạng thái cửa sổ); **reported** = chủ dự án báo; **observed** = nhìn thấy trên màn hình, không đo; **untested** = chưa kiểm.

Máy Linux: Ubuntu 22.04.5, GNOME trên Xorg, NVIDIA RTX A5000, WebKitGTK 2.50.4; máy dùng chung, tải nền 18–33. Máy Mac: M1, macOS 15.7.7, điều khiển từ xa qua SSH. Cấu hình thật của hai máy chỉ được đụng khi chủ dự án có mặt; trước khi kiểm đã sao lưu cấu hình Claude/Codex và prefs của app. Bản ghi lệnh, số đo và ảnh chụp lưu ngoài repo.

## 1. Kết quả theo tiêu chí

| Tiêu chí | Kết quả | Nhãn |
|---|---|---|
| Test Rust toàn workspace, clippy `--all-targets -D warnings`, fmt | trên bản trước bản sửa hoạt ảnh (bản sửa chỉ đổi mã TS/CSS): 321 test đạt, 0 lỗi, 2 bỏ qua có chủ ý (cần CLI thật hoặc Xvfb). Từ clone sạch, sau bản sửa test: 321 đạt, 0 lỗi, 2 bỏ qua (mục 6) | verified (Linux) |
| Test TS (Vitest), typecheck | 05/12, trước bản giảm RAM: 43 test đạt (8 tệp), typecheck đạt trên clone sạch. 06/12, nhánh giảm RAM: 42 test đạt (bỏ một test của hằng không còn dùng), typecheck đạt | verified (Linux) |
| CI Linux + macOS, gói `.deb` và `.dmg` | 05/12: xanh trên bản cuối trước bản giảm RAM; tag `v0.2.0-rc.3` tạo Release nháp có `.deb`, `.dmg`, `SHA256SUMS`, tải về khớp checksum | verified (GitHub Actions) |
| Một nhân vật gộp mọi phiên; dòng tin "cần duyệt"/"xong" có nhãn thư mục, tối đa 3 dòng + "+N", "xong" 10 s | có test tự động cho từng quy tắc (reducer, runtime, cửa sổ dòng tin, 12 phiên hai provider qua socket thật). Linux: dòng "Claude · beta — xong" hiện cạnh Rose sau một prompt Claude thật. Mac: 4 phiên Codex thật song song; lấy mẫu cửa sổ dòng tin ghi được chiều cao 44, 72, 100 và 128 px (khớp 1 đến 4 dòng). Nội dung chữ, "+N", nhãn trùng tên, thời gian tắt 10 s và vị trí so với nhân vật trên Mac chưa kiểm | verified (test; chiều cao cửa sổ Mac); observed (Linux); untested (phần còn lại trên Mac) |
| Đồng thời và phục hồi | 12 phiên tổng hợp; listener mất socket rồi dựng lại vẫn giữ các dòng tin đã biết; trạng thái mất kết nối không bị xem thử hay kịch bản mẫu che | verified (test) |
| Cài đè P3, nâng cấp, gỡ, rollback | cả hai máy, xem mục 3 và [ma trận tương thích](COMPATIBILITY.md). Cài trên hồ sơ sạch chưa kiểm | verified |
| Hướng dẫn tái lập | [INSTALL](../INSTALL.md) (cài, nâng cấp, gỡ, quay về bản trước); README (build từ mã nguồn). Build lại từ clone sạch trên Linux theo README: app build đạt; sau khi sửa một test phụ thuộc môi trường, toàn bộ test Rust đạt (mục 6) | verified (Linux) |
| Hiệu năng (Plan §10) | CPU idle và CPU animation **đạt** trên Linux sau bản sửa. RAM theo phương pháp ban đầu (RSS cộng dồn) **không đạt**; chủ dự án đổi chỉ tiêu sang PSS sau khi đo: Rose rảnh **đạt** (138–139 MB), Rose đang chờ duyệt **sát ngưỡng** (146–152 MB, 2/3 lượt vượt); Mac: footprint 77 MB trong một lần chụp trên `rc.4`, không phải kết quả PSS 3 lượt. Độ trễ **chưa kết luận**. Chi tiết ở [PERFORMANCE](PERFORMANCE.md) và mục 4 | verified |
| Bảo mật | [Rà bảo mật](SECURITY_REVIEW.md): không phát hiện lỗi nghiêm trọng/cao. Mục cao trước đó còn mở (cách ly IPC giữa các user) đã kiểm trên Linux và macOS, có đối chứng: kết nối từ user khác (root; trên Linux thêm `nobody` có quyền vượt phân quyền tệp) bị app bỏ qua; hook không gửi tới socket do `nobody` sở hữu. Có test end-to-end: nhãn phiên độc hại đi qua hook thật không lọt vào stdout/stderr của app | IPC: verified (Linux và macOS); kiểm log end-to-end: chỉ Linux |
| Báo cáo phân phối | gói Mac chỉ ký ad-hoc, không ký Developer ID, chưa công chứng; `spctl` từ chối app. Linux chỉ `.deb`, chỉ X11/XWayland | verified |

## 2. Sự cố tìm thấy khi kiểm và đã sửa

- **Review toàn nhánh** tìm 4 lỗi quan trọng mà review từng task không thấy. Cả 4 đã sửa, mỗi bản sửa có review riêng:
  - Codex có thể giữ dòng "cần duyệt" sau khi lượt đã kết thúc (app mở giữa lượt, hoặc yêu cầu đến trễ). Yêu cầu duyệt giờ gắn với lượt của nó.
  - Mất tệp socket khi app đang chạy thì app không tự dựng lại. Giờ app kiểm đường dẫn định kỳ, không xoá socket của tiến trình khác, và chỉ dọn đường dẫn của chính nó.
  - Xem thử hoặc kịch bản mẫu che mất trạng thái mất kết nối.
  - Tên thư mục dài che mất số thứ tự và chữ "cần duyệt"/"xong"; giờ chỉ cắt phần tên.
- **CPU khi rảnh 51–53% một lõi trên Linux** (đo trên `rc.2`). Nguyên nhân có thể: vòng lặp CSS vô hạn trên cửa sổ trong suốt của WebKitGTK. Bản sửa: vòng lặp vẽ theo bước; tư thế nghỉ (idle, sleeping, unknown, disconnected) chạy 2 chu kỳ rồi đứng yên. Sau sửa: 0,47 / 0,38 / 0,18% (3 lượt, pack thử).

- **RAM sau khi trình G4 lần đầu** (06/12/2026, theo yêu cầu chủ dự án): bộ nhớ đệm pose của overlay giữ tối đa hai mục và không giải mã sẵn các pose chính; trên Linux tắt dmabuf và JIT của WebKit. PSS của Rose rảnh giảm từ ~160 MB xuống ~138 MB; CPU vẫn đạt. Gói thử `0.2.0-rc.4` (chỉ có phần giữ hai ảnh) được chủ dự án cài trên Mac: đổi pose mượt, không chớp trống (`reported`).

## 3. Kiểm trên máy thật

Chi tiết theo nền tảng ở [ma trận tương thích](COMPATIBILITY.md). Tóm tắt:

- **Cài đè và nâng cấp:** cài P3 0.1.0, rồi cài gói 0.2.0 (`apt install` trên Linux, chép `U2AC.app` từ `.dmg` trên Mac), chạy `u2ac-setup install`; danh sách plugin của Claude Code và Codex đều báo 0.2.0.
- **Gỡ:** sau `u2ac-setup uninstall` (Linux thêm `apt remove`), các tệp cấu hình Claude/Codex được so đều trùng bản sao lưu (Mac 2 tệp, Linux 4 tệp). Trên Mac, app được dừng trước khi gỡ; thoát từ khay chưa kiểm.
- **Rollback:** gói cũ + `u2ac-setup install` của bản cũ. App P3 đọc được prefs do 0.2.0 ghi và nhận sự kiện thật (Mac: Codex; Linux: Claude).
- **Trạng thái sau lượt kiểm 05/12:** cả hai máy giữ 0.2.0 (`rc.3`). Ngày 06/12 chủ dự án cài gói thử `rc.4` trên Mac.

**Mục còn treo từ G2:**

| Mục | Kết quả | Nhãn |
|---|---|---|
| `status` sau một prompt thật | báo đã nhận sự kiện (Linux: Claude; Mac: Codex) | verified |
| Codex có đòi duyệt lại hook sau khi nâng cấp | trên Mac này: sau nâng cấp, companion báo chưa nhận sự kiện Codex nào; sau khi chủ dự án báo đã duyệt lại `/hooks`, companion nhận được sự kiện. Hướng dẫn: kiểm `/hooks` sau khi nâng cấp | verified (`status`); reported (duyệt) |
| Nâng cấp plugin Claude | `u2ac-setup install` của bản mới nâng plugin 0.1.0 → 0.2.0; hook Claude gửi sự kiện ngay, không phải duyệt | verified (Linux) |

### Kiểm bản `v0.2.0-rc.5` (06/12/2026, sau bản giảm RAM)

`rc.5` là bản đã gộp vào `main`; mã sản phẩm trùng `main` (sau tag chỉ đổi một dòng chú thích trong test). CI Linux và macOS xanh; gói tải về khớp checksum.

| Máy | Kiểm | Kết quả | Nhãn |
|---|---|---|---|
| Linux | Cài `.deb` đè bản `rc.3`, khởi động lại app | tệp chạy trùng tệp trong gói; một tiến trình app; các tiến trình WebKit nhận `WEBKIT_DISABLE_DMABUF_RENDERER=1` và `JSC_useJIT=false` | verified |
| Linux | Một prompt thật qua `claude -p` | log app ghi processing → completed → idle | verified |
| Linux | Một prompt thật qua `codex exec` | Codex trả lời; log app không có dòng trạng thái mới; `u2ac-setup status` báo companion chưa nhận sự kiện Codex kể từ khi khởi động. Có thể do chưa duyệt lại `/hooks` (chưa xác nhận) | verified |
| Mac | Chép `U2AC.app` từ `.dmg` đè gói thử `rc.4`, mở app | tệp chạy đổi sang bản `rc.5`; app chạy | verified |
| Mac | Một prompt qua `codex exec` (Codex trả lời) và một lần chạy `claude -p` qua SSH (báo `Not logged in`) | `u2ac-setup status` báo companion đã nhận sự kiện của cả Claude Code và Codex kể từ khi app khởi động; chưa xác định hook Claude nào đã gửi, và chưa có prompt Claude thành công trên Mac | verified (chỉ phần status) |

Chưa kiểm trên `rc.5`: RAM và CPU đã đo trên Linux ở bản build giảm RAM trước `rc.5`, chưa đo lại trên gói cài `rc.5`; Mac chưa có số đo CPU tương đương; dòng tin và nhiều phiên trên Mac.

## 4. Không đạt, chưa kết luận, chưa kiểm

- **RAM:** theo phương pháp ban đầu (RSS cộng dồn) Linux **không đạt** (323,6–334,6 MiB); riêng một cửa sổ WebKitGTK trống đã khoảng 306 MB. Chủ dự án đổi chỉ tiêu sang PSS sau khi đo và chọn cắt giảm. Sau bản giảm RAM: Rose rảnh 138–139 MB đạt; **Rose đang chờ duyệt 145,8–151,5 MB, 2/3 lượt vượt**; pack thử đạt. Mac: footprint 77 MB, một lần chụp trên gói thử. PSS phụ thuộc kích thước ảnh của pack; chưa có giới hạn ngân sách ảnh.
- **Độ trễ sự kiện → khung hình (Linux) chưa kết luận:** theo phương pháp đo, 96/100 lần bỏ sót, p95 = +∞. Lý do có thể là bóng ma WebKitGTK làm khung không khớp ảnh tham chiếu. Một phép tính bổ sung (khung đầu tiên đổi > 10%) cho p95 33 ms nhưng không chứng minh đúng pose đích. Script đo chưa được review độc lập.
- **Hiệu năng Mac:** CPU và độ trễ chưa đo đủ (script đo cây tiến trình bỏ sót các tiến trình WebKit của macOS); RAM chỉ có một lần chụp `footprint` (77 MB, gói thử). Chủ dự án quyết định hoãn phần còn lại.
- **Mạng:** không có mã gọi mạng. Một lần chụp `ss` trên Linux không thấy kết nối TCP/UDP nào của các tiến trình trong cây app; chưa theo dõi liên tục.
- **Bóng ma ảnh cũ trên Linux:** vẫn còn; báo lỗi đã soạn ở [docs/upstream](../upstream/webkitgtk-transparent-ghost.md), chủ dự án gửi lên WebKit Bugzilla.
- **untested:** nội dung dòng tin trên Mac (chụp màn hình qua SSH chỉ ra hình nền); prompt Claude thật trên Mac; cài trên hồ sơ sạch; thoát app từ khay trên Linux; Spaces, fullscreen, Retina, đổi màn hình; Wayland; Gatekeeper với bản tải bằng trình duyệt; đổi pack cache nóng.

## 5. Phát hành

- `v0.2.0-rc.1`: thử luồng phát hành, kiểm checksum, rồi xoá bản nháp và tag.
- `v0.2.0-rc.2`: dùng cho phần cài, nâng cấp, gỡ, rollback; bản nháp còn trên GitHub.
- `v0.2.0-rc.3`: có bản sửa CPU; bản nháp còn trên GitHub. Các số đo ngày 05/12 và phần kiểm nhiều phiên dùng bản này. Tới ngày 05/12, mã sản phẩm của nhánh trùng `rc.3`; bản giảm RAM ngày 06/12 đã đổi mã sản phẩm.
- `v0.2.0-rc.4`: gói thử từ nhánh thử nghiệm (chỉ phần giữ hai ảnh pose), cài trên Mac để chủ dự án dùng thử và để kiểm cách ly IPC trên macOS; không phải bản cuối. Một lần CI của tag `rc.2` lỗi do một test thời gian thực chập chờn trên macOS (có từ trước P4); chạy lại thì xanh.
- `v0.2.0-rc.5`: bản sau bản giảm RAM và bản sửa test chập chờn trên macOS; cài trên cả hai máy (cuối mục 3).
- G4 được duyệt ngày 06/12/2026; `u2ac/p4` đã gộp vào `main`. Tiếp theo: đặt tag `v0.2.0` trên `main` để tạo Release nháp, chủ dự án công bố; cài thử trên hai máy rồi mới xoá các bản nháp rc.

## 6. Build lại từ clone sạch (05/12/2026, trước bản giảm RAM)

Clone mới nhánh từ GitHub vào thư mục trống trên máy Linux, chạy đúng các lệnh trong README (`npm ci`, build frontend, `cargo test --workspace`, `npm test`, `npx tauri build --no-bundle`).

- **Lượt 1** (bản trước bản sửa test): build app đạt; 43 test TS đạt; Rust 320 test đạt, **1 lỗi**, 2 bỏ qua có chủ ý. Test lỗi là test của script cài Rose: nó giả lập "chưa có `u2ac-pack`" nhưng vẫn để `/usr/bin` trong PATH, mà gói `.deb` vừa cài đã đặt `u2ac-pack` ở đó. Lỗi nằm ở test, không ở sản phẩm (script dùng bản đã cài là đúng ý). Bản sửa: PATH của test chỉ chứa các lệnh script cần.
- **Lượt 2** (cùng thư mục clone, kéo thêm bản sửa test và bản cập nhật tài liệu): Rust 321 test đạt, 0 lỗi, 2 bỏ qua có chủ ý; clippy `--workspace --all-targets -D warnings` và fmt sạch. Sau đó, trên cùng thư mục ở bản cuối ngày 05/12: 43 test TS đạt, typecheck đạt. Lượt 2 không build lại app; từ lượt 1 tới bản cuối chỉ đổi một tệp test Rust và tài liệu.

Nhãn: verified (Linux). Chưa build lại từ clone sạch trên Mac; CI macOS build từ checkout mới ở mỗi lần chạy, và chạy test của script trên macOS.

## 7. Sự cố môi trường trong lúc làm

- Toolchain Rust `stable` trên máy Linux bị mất linker `rust-lld`, chưa rõ nguyên nhân; đã gỡ và cài lại `stable` (nay 1.100.1) khi chủ dự án đồng ý.
- Tệp khoá rỗng của Git bị treo nhiều lần, không tiến trình nào giữ; đã xoá sau khi kiểm.

## 8. Đề nghị

Chủ dự án đã chấp nhận bản giảm RAM hiện tại, với Rose khi chờ duyệt trên Linux sát ngưỡng (2/3 lượt vượt 150 MB) (`reported`), và hoãn phần độ trễ và hiệu năng Mac. **Chủ dự án duyệt G4 ngày 06/12/2026** (`reported`), với các giới hạn ở mục 4.
