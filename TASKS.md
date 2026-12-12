# Backlog U2AC — P1 đến P4

**Trạng thái: P1–P2 đã hoàn thành; G1 và G2 đã được chủ dự án duyệt (03/12 và 04/12/2026). P3.1–P3.3 đã hoàn thành; G3 đã được chủ dự án duyệt ngày 05/12/2026 (xem docs/validation/G3_REPORT.md). P4 theo docs/superpowers/plans/2026-12-05-u2ac-p4-mvp.md (P4.1 đổi tiêu chí theo ADR-007): P4.1–P4.4 đã hoàn thành; G4 đã được chủ dự án duyệt ngày 06/12/2026 (xem docs/validation/G4_REPORT.md).** Chủ nhiệm theo Plan §8: A0 kiến trúc, A1 nền tảng, A2 provider, A3 renderer/pack, A4 trạng thái, A5 art, A6 QA/bảo mật. Mỗi hàng `proposed` là việc dự kiến; tiêu chí không phải kết quả kiểm. Remote/MCP (P5) nằm ngoài backlog này.

## WBS và tiêu chí chấp nhận

| Việc | Chủ nhiệm | Phụ thuộc | Tiêu chí chấp nhận | Trạng thái | Bằng chứng |
|---|---|---|---|---|---|
| P1.1 Chốt contract và bố cục | A0 | G0 | Tách app/crates/packages/integrations; giữ lịch sử upstream; khóa schema v1, view model và fixture dùng chung Rust/TS, có quy tắc version. | `done` | docs/validation/G1_REPORT.md |
| P1.2 Ingress/overlay native và IPC | A1 | P1.1 | Socket mặc định, kiểm owner/peer/quyền/size, chống quá tải; lỗi thư mục sai mode hiện rõ, không panic; GUI hồi click-through qua tray/menu bar. | `done` | docs/validation/G1_REPORT.md |
| P1.3 Reducer và vòng đời | A4 | P1.1, P1.2 (giao diện), fixture P0 | Queue 256 drop-oldest, dedup 1 024 ID; fixture song song/lồng, trùng/sai thứ tự/thiếu ID, duyệt, stale 10 phút, restart/reconnect pass; không suy thành công. | `done` | docs/validation/G1_REPORT.md |
| P1.4 Renderer và preview độc lập | A3 | P1.1, IPC P1.2 | Render fixture không cần agent, đổi pose không nháy, fallback và reduced motion; TS không suy vòng đời; preview pack và placeholder có license. | `done` | docs/validation/G1_REPORT.md |
| P1.5 Placeholder có quyền phân phối | A5 | P1.1, định dạng P1.4 | Giấy phép/notice rõ ràng, neo/tỉ lệ nhất quán, đủ pose cho luồng cơ bản, không dùng art chưa rõ quyền. | `done` | docs/validation/G1_REPORT.md |
| G1 Contract và render | A6 | P1.2–P1.5 | Cargo và TS contract test cùng bộ fixture; dựng overlay/preview không cần chạy agent. | `approved` | docs/validation/G1_REPORT.md |
| P2.1 Bridge và adapter hai CLI | A2 | G1 | Hook chính thức, mặc định socket, fail-open/no retry, chỉ allowlist, ma trận có phiên bản và gap; đo latency vắng/stale/live. | `done` | docs/validation/G2_REPORT.md (Task 7) |
| P2.2 Installer/uninstaller an toàn | A2 | P2.1 | Trust chính thức; idempotent, preserve cấu hình/quyền, backup/rollback và gỡ đúng phần quản lý; test config hỏng, sửa đồng thời, từ chối quyền. | `done` | docs/validation/G2_REPORT.md (Task 7) |
| P2.3 E2E và năng lực Desktop | A6 | P2.1–P2.2 | Cả hai CLI nối thẳng tới nhân vật khi chạy thật; test có tool, kết thúc, lỗi/ngắt nơi quan sát được và chạy khi companion tắt. Desktop kiểm riêng từng app hoặc ghi `untested` kèm giới hạn. | `done` | docs/validation/G2_REPORT.md (Task 7) |
| G2 Tích hợp local | A0 | P2.3 | Nhận trace thật hai CLI và xác nhận không tác động luồng agent hoặc cấu hình không liên quan. | `approved` | docs/validation/G2_REPORT.md |
| P3.1 Duyệt art và quyền sử dụng | A5 | G2, chọn hướng art | Có quyền dùng/phân phối bằng văn bản hoặc chọn art khác; duyệt mẫu neo/tỉ lệ trước sản xuất. | `done` | ADR-005 (Rose riêng, không phân phối; app chỉ phát hành gói CC0) |
| P3.2 Pose và animation | A5 | P3.1 | Bộ mục tiêu 21 pose theo Plan, nén phù hợp, alpha/neo/tỉ lệ đồng nhất, ánh xạ alias có tài liệu. | `done` | Mục tiêu 21 pose; bảng được duyệt và manifest thực dùng 18 pose riêng cho 18 trạng thái; 18 ảnh đang dùng lệch đáy tối đa 0,2%. docs/validation/G3_REPORT.md |
| P3.3 Import/switch và validator | A3 | G2, P3.1 | Import nguyên tử; reject traversal/symlink/format/kích thước/decode quá giới hạn; preview, fallback, cache có giới hạn, không flash, reduced motion. | `done` | Test nhập nguyên tử/khôi phục (`crates/character-pack/tests/install.rs`), kiểm gói (`crates/character-pack/tests/`), đổi gói và bản chép (`apps/desktop/src-tauri/src/packs.rs`), overlay/preview (`apps/desktop/test/`); bộ nhớ làm việc của bộ giải mã WebP chưa bị giới hạn (đánh đổi đã chấp nhận); docs/validation/G3_REPORT.md |
| G3 Visual QA và validation | A6 | P3.2–P3.3 | Pack hợp lệ; thử chuyển pack, malformed input, neo/scale và reduced motion trên WebView đích. | `approved` | docs/validation/G3_REPORT.md |
| P4.1 Một nhân vật quản lý mọi phiên, dòng tin theo phiên | A3 | G3, P1.3 | Đổi theo ADR-007: một nhân vật gộp mọi phiên (ưu tiên và tie-break ổn định); dòng tin cạnh nhân vật cho phiên cần duyệt/xong, có nhãn thư mục, tối đa 3 dòng + "+N"; không lấy focus, click-through; approval/lỗi không bị che. Bỏ chế độ nhiều nhân vật và chọn phiên. | `done` | Một nhân vật + cửa sổ dòng tin; test đạt. Kiểm thật: dòng "xong" của Claude trên Linux (observed); 4 phiên Codex trên Mac, đo chiều cao cửa sổ dòng tin. Nội dung chữ trên Mac untested. Xem docs/validation/G4_REPORT.md |
| P4.2 Đồng thời và phục hồi | A4 | G3, P4.1 (giao diện) | ≥10 phiên tổng hợp, xen kẽ hai provider, không lẫn trạng thái hoặc idle sớm; restart renderer/listener phân biệt disconnect/stale. | `done` | Test 12 phiên hai provider qua socket thật, phục hồi listener, mất kết nối ưu tiên hơn xem thử; giới hạn 64 phiên |
| P4.3 Packaging và tương thích | A1 | G3, P4.1 | Build sạch, smoke cài/chạy/gỡ/rollback; thử Mac Retina/Spaces/fullscreen, GNOME Xorg, Wayland và thay màn hình nếu có; ghi trạng thái ký/notarize và giới hạn. | `done` | Gói `.dmg`/`.deb` 0.2.0 (Mac ký ad-hoc), Release nháp theo tag; cài đè P3/nâng cấp/gỡ/rollback trên hai máy thật; ma trận docs/validation/COMPATIBILITY.md; build lại từ clone sạch trên Linux đạt. Hồ sơ sạch, Spaces/fullscreen/Wayland untested; bóng ma WebKitGTK còn |
| P4.4 Hiệu năng, bảo mật và tài liệu | A6 | P4.1–P4.3 | Đo CPU/RAM cả cây process, p95 event-to-frame và switch cache theo Plan §10; test IPC trái phép, dữ liệu thừa, pack/config xấu; không raw prompt, không mạng hay inference bắt buộc. Ghi chỉ tiêu chưa đạt. | `done` | CPU idle/animation đạt trên Linux sau bản sửa; RAM: RSS cộng dồn không đạt (~324–335 MiB), đổi chỉ tiêu sang PSS sau khi đo: Rose rảnh 138 MB đạt, Rose chờ duyệt sát ngưỡng (2/3 lượt vượt), Mac footprint 77 MB (một lần chụp trên gói thử, không phải PSS 3 lượt); độ trễ chưa kết luận, hoãn (docs/validation/PERFORMANCE.md). Rà bảo mật: không phát hiện lỗi nghiêm trọng/cao; cách ly IPC giữa user đã kiểm trên Linux và macOS (có đối chứng) |
| G4 Nghiệm thu MVP | A0 | P4.4 | Có hướng dẫn tái lập, ma trận và báo cáo phân phối; lỗi bảo mật nghiêm trọng/cao đã khắc phục hoặc tính năng bị tắt; trình người dùng nghiệm thu. | `approved` | Chủ dự án duyệt ngày 06/12/2026, với các giới hạn ở docs/validation/G4_REPORT.md mục 4 |

## Rose trong bản phát hành, chủ đề và quán tính

| Việc | Chủ nhiệm | Phụ thuộc | Tiêu chí chấp nhận | Trạng thái | Bằng chứng |
|---|---|---|---|---|---|
| Rose đi kèm và icon | A3 | G4 | Đóng gói Rose, ưu tiên bản đi kèm khi trùng ID; icon Rose cho ứng dụng và khay. | `done` | Bản `.deb` dựng cục bộ ngày 09/12 và kiểm bố cục đạt; CI Linux và macOS đạt cho gói Rose và kéo/quán tính. Chi tiết và liên kết lượt kiểm: docs/validation/ROSE_THEME_INERTIA.md. Cài sạch, nâng cấp và icon trên máy thật chưa kiểm. |
| Chủ đề hệ điều hành | A3 | G4 | Giao diện theo sáng/tối; Linux theo `org.freedesktop.appearance` → `color-scheme` của XDG desktop portal. Dark style Ubuntu 22.04 và tối GNOME/Adwaita đổi cài đặt này; chọn theme GTK tối thủ công mà không đổi `color-scheme` hoặc desktop không có cài đặt portal này không được theo. | `done` | Test chủ đề; chuyển chủ đề trên máy thật chưa kiểm. Xem docs/validation/ROSE_THEME_INERTIA.md |
| Quán tính khi thả | A1 | G4 | Thả nhanh thì trượt trong vùng làm việc; giảm chuyển động không trượt. | `done` | Test tính quán tính; thao tác và CPU trên máy thật chưa kiểm. Xem docs/validation/ROSE_THEME_INERTIA.md |

## Rose sống động và chủ động

| Việc | Trạng thái | Bằng chứng và giới hạn |
|---|---|---|
| Hình lớp, chuyển động nghỉ và đi dạo chủ động | Đã thực hiện; chưa nghiệm thu toàn bộ | Có các mức chủ động, đi dạo bằng nhún và đến gần; kiểm máy thật còn thiếu. Hình lớp chờ chủ dự án duyệt. [Kết quả kiểm](docs/validation/ROSE_LIVING_MOTION.md). |
| Chuỗi đi bộ | Chưa có | Chờ tạo và chủ dự án duyệt trên máy thật; hiện dùng tư thế có sẵn và nhún. |
| Chuỗi gõ phím | Chưa có | Chỉ thực hiện sau khi chuỗi đi bộ đạt cổng chất lượng. |
| Hiệu năng khi nghỉ | Đã đo, chấp nhận ngoại lệ CPU | PSS quan sát tăng trong mức cho phép nhưng chưa xác nhận đạt ngân sách; CPU tăng lên khoảng 11–12% một nhân trên Linux X11, chủ dự án đã chấp nhận. [Đo hiệu năng](docs/validation/PERFORMANCE.md). |

## Sổ rủi ro

| Rủi ro | Bằng chứng/trạng thái hiện tại | Xử lý đề xuất | Chủ nhiệm |
|---|---|---|---|
| Transparency và private API Mac | macOS 15.7.7/M1: build đầu kéo thả FAIL (cú bấm đầu bị dùng để kích hoạt cửa sổ); build có `acceptFirstMouse` đạt 3/3 bằng chuột giả lập, chưa kéo tay. Trong suốt/Retina: người dùng báo PASS, không có artefact. Config bật `macOSPrivateApi`; gói 0.2.0 chỉ ký ad-hoc, không ký Developer ID, chưa công chứng (`spctl` từ chối). | `proposed`: giữ `acceptFirstMouse`; P1 thêm phép kiểm kéo/click tự động trên Mac (app probe có quyền Accessibility riêng) và ảnh vùng overlay; quyết định ký/notarize trước phân phối. | A1 |
| Compositor Linux/Wayland | `verified`: GNOME Xorg có lần PASS; Wayland `untested`. | `proposed`: ma trận compositor, giảm cấp hoặc ghi unsupported theo dữ liệu thật. | A1 |
| Mất click đầu và phép thử tray dễ vỡ | `verified`: một lượt controller 0→0 sau map, tray tọa độ cố định. | `proposed`: P1: Tổng quát hóa tìm tray theo màn hình và kiểm cửa sổ đã sẵn sàng nhận click và tìm tray không dựa tọa độ; chạy lặp. | A1, A6 |
| Hook Desktop | Claude Desktop: 20 sự kiện. Codex Desktop: lượt đầu 0 sự kiện dù hook hiện đã bật; lượt thử lại sau khi duyệt lại hook 24 sự kiện; nguyên nhân lượt đầu `unknown` (đã loại thiếu `TMPDIR`, quarantine). | `proposed`: installer P1 phải kiểm sự kiện thật sự tới companion sau khi cài (health check) và hướng dẫn duyệt hook, không dựa vào trạng thái "bật"; theo dõi khi Codex Desktop đổi phiên bản engine. | A2 |
| Môi trường daemon / socket mặc định | `verified`: Codex TUI không thấy override terminal; có thể thiếu `session.ended`. | `proposed`: bind mặc định, override chỉ test, stale 10 phút, báo lỗi mode 0700 không panic. | A1, A4 |
| Khoảng trống tương quan | `verified`: permission thiếu ID tool, Claude thiếu ID turn, chỉ suy ra khi có duy nhất một tool phù hợp; hook có sẵn gây nhiễu. | `proposed`: fixture thiếu/trùng/sai thứ tự, dọn đúng phiên, đánh dấu suy ra, degrade nếu bằng chứng mâu thuẫn. | A4 |
| Không quan sát kết quả duyệt | `verified`: không có `approval.resolved` trong capture; hộp thoại từ chối thủ công của Claude không có event từ hook đã đăng ký. | `proposed`: không hiển thị đã duyệt; xóa pending theo tool/lượt hoặc chuyển stale, test song song. | A2, A4 |
| Giấy phép art | Người dùng tuyên bố (2026-12-03) Rose Chibi là ảnh tự tạo bằng AI, thuộc quyền sở hữu của mình; không có thẩm định pháp lý. MIT chỉ áp dụng cho mã upstream. | `proposed`: dùng Rose Chibi trong P1; `character-pack/` ngoài Git tới khi người dùng quyết định công bố; nếu phân phối công khai, ghi nguồn gốc ảnh trong pack manifest. | Người dùng |
| Riêng tư dữ liệu | `verified`: fixture qua grep mẫu nhạy cảm; bridge không ghi stdin; chẩn đoán Linux chỉ ghi vùng overlay trong thư mục riêng 0700. | `proposed`: không lưu raw/telemetry, allowlist, test rò và IPC cùng user, dùng fixture sạch cho công khai. | A2, A6 |
| An toàn cấu hình | P4 (05/12/2026): cài, nâng cấp, gỡ và rollback trên hai máy thật; sau khi gỡ, các tệp cấu hình được so (Mac 2, Linux 4) trùng bản sao lưu. Cài trên hồ sơ sạch `untested`. | `proposed`: trộn có kiểm tra, backup, ghi nguyên tử, giữ quyền và trust, gỡ riêng đăng ký của U2AC. | A2 |

Bằng chứng nền: [kiểm chứng kỹ thuật](docs/validation/TECHNICAL_VALIDATION.md), [kiến trúc](docs/architecture/ARCHITECTURE.md), [ma trận hook](docs/integration/PROVIDER_CAPABILITIES.md), [audit](docs/validation/UPSTREAM_AUDIT.md).
