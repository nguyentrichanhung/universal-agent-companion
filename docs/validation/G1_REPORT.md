# Báo cáo G1 — Contract và render (P1)

Ngày: 03/12/2026. Nhánh: `u2ac/p1`. Tiêu chí G1 (TASKS.md): test contract Cargo và TS chạy trên cùng một bộ fixture; overlay và cửa sổ xem trước dựng được mà không cần chạy agent.

**Duyệt:** chủ dự án duyệt G1 ngày 03/12/2026. Các mục chưa kiểm ở mục 6 chuyển sang các giai đoạn sau.

Nhãn bằng chứng: **verified** = controller tự chạy lại và đọc kết quả; **reported** = do subagent báo, controller chưa chạy lại; **untested** = chưa kiểm.

## 1. Kết quả theo tiêu chí

| Tiêu chí | Kết quả | Nhãn |
|---|---|---|
| Test contract Rust trên bộ fixture vàng (`fixtures/golden/*.jsonl`, schema `ui-snapshot.v1`, `pack-view.v1`) | 130 test Rust đạt, 0 lỗi (cả workspace) | verified (Linux) |
| Test contract TS trên cùng bộ fixture (ajv + Vitest, `resolvePose`) | 25 test đạt, typecheck đạt | verified (Linux) |
| fmt, clippy `-D warnings`, build frontend | đạt | verified (Linux) |
| CI Linux + macOS (fmt, clippy, test Rust/TS, build Tauri, artefact `u2ac-companion-macos-arm64`) | cả hai job xanh, có artefact | verified (GitHub Actions) |
| Overlay đổi pose không cần agent (kịch bản mẫu) | chuỗi đúng `idle → processing → reading → processing → coding → terminal → processing → waiting → processing → working → completed → idle`, nguồn `demo` | verified (Linux, 6/6 lượt) |
| Phát lại sự kiện Codex thật qua ingress | chuỗi đúng, nguồn `live` | verified (Linux, 6/6 lượt) |
| Cửa sổ xem trước (18 ô, xem trước pose, phát kịch bản mẫu) | mở được, đổi pose theo dòng `STATE` | reported (T7) |
| macOS: chạy app, kịch bản mẫu, phát lại, nhấp, xuyên nhấp, kéo, giữ vị trí, cài Rose Chibi | đạt (mục 3) | verified (Mac M1 qua SSH) |
| Agent thật trên Linux (`claude -p`, `codex exec`) với overlay bật | cả hai thoát 0, overlay đổi pose theo sự kiện thật (mục 4) | verified (Linux) |

## 2. `tools/g1/linux-check.sh` trên Linux

Máy: Ubuntu 22.04, GNOME Xorg `:0` 1920×1080. Bản build sau đợt sửa của review toàn nhánh.

| Gói | Lượt | Kết quả |
|---|---|---|
| Gói thử (CC0, kèm app) | 3 | mỗi lượt 12/12 PASS |
| Rose Chibi (cài bằng `tools/install-rose-chibi.sh` vào thư mục tạm) | 3 | mỗi lượt 11 PASS, mục huy hiệu SKIP (Rose có pose chờ riêng) |

Các mục: trong suốt; đúng gói; huy hiệu chờ (gói thử); kịch bản mẫu; không lấy tiêu điểm; nhấp; xuyên nhấp; khôi phục qua khay; kéo (132 px); giữ vị trí sau khởi động lại; HiDPI (640×640 ở scale 2); phát lại Codex. Không còn tiến trình sót sau mỗi lượt. Bản trước đợt sửa cũng đạt 3/3 cho mỗi gói.

Lưu ý: khi làm T7, implementer gặp lỗi tiêu điểm/khay/kéo ở một lượt Rose rồi đạt khi chạy lại; controller không tái hiện được trong 12 lượt sau đó. Nguyên nhân chưa rõ (giống hiện tượng chập chờn ở G0).

## 3. macOS (Mac M1, macOS 15.7.7)

Kiểm qua SSH bằng script kiểm của controller (không commit) và app probe có quyền Accessibility để giả lập chuột. App lấy từ artefact CI.

| Gói | Lượt | Kết quả |
|---|---|---|
| Gói thử (kèm app) | 2 lượt hợp lệ | mỗi lượt 9/9 |
| Rose Chibi (cài bằng `tools/install-rose-chibi.sh` vào thư mục dữ liệu của app, app chọn qua prefs) | 3 | mỗi lượt 9/9 |

Các mục: cửa sổ vuông 320×320; kịch bản mẫu đúng chuỗi, nguồn `demo`; không lấy tiêu điểm (Finder vẫn ở trước); phát lại Codex đúng chuỗi, nguồn `live`; nhấp; xuyên nhấp (cú nhấp rơi xuống Safari bên dưới); tắt xuyên nhấp; kéo 3/3 (khoảng 142 px, log `DRAG result=ok`); giữ vị trí sau khi mở lại.

Các lượt thất bại trước đó đều do script kiểm (so cả trạng thái `idle` lúc khởi động, hỏi vị trí ngay sau khi kéo, kéo cửa sổ ra ngoài mép màn hình), đã sửa script, không sửa app.

Chưa kiểm trên Mac: khôi phục xuyên nhấp qua menu bar bằng Accessibility (app probe được cấp quyền là bản cũ, chưa có thao tác này; đã khôi phục bằng điều khiển thử nghiệm qua socket); cửa sổ xem trước; đo hình học HiDPI.

Phát hiện khi kiểm: Mac không có Rust nên script cài Rose không chạy được; đã thêm `u2ac-pack` vào artefact macOS.

## 4. Agent thật trên Linux

Overlay chạy với socket mặc định (`$XDG_RUNTIME_DIR/u2ac/ingress.sock`), hook bản release mới chép đè hook dùng ở G0 (đã so khớp từng byte). Thư mục thử có sẵn từ G0, không đổi cấu hình người dùng.

- `claude -p` (đọc một tệp): thoát 0; overlay: `idle → processing → reading → processing → completed → idle`.
- `codex exec` (chạy `cat`): thoát 0; overlay: `processing → terminal → processing → idle`. Không thấy `completed`: hook gửi đủ `turn.completed` (đúng lượt) rồi `session.ended` gần như cùng lúc; trạng thái hoàn thành bị bỏ qua khi phiên kết thúc trong cùng nhịp. Không ảnh hưởng tiêu chí G1; đề xuất xử lý ở P2 (giữ trạng thái hoàn thành/lỗi ngắn hạn khi phiên kết thúc).

## 5. Review

- Mỗi task (1–8) có reviewer riêng (model khác implementer), tối đa 2 vòng sửa.
- Review toàn nhánh: yêu cầu sửa 2 Critical, 6 Important. Một đợt sửa, review lại: 7 mục đã xử lý.
- Để lại có quyết định (ghi trong ledger SDD):
  - Asset protocol của Tauri đọc lại đường dẫn sau khi kiểm gói (TOCTOU). Chỉ khai thác được bởi tiến trình cùng người dùng ghi vào thư mục gói; WebView không có quyền file/mạng. Chuyển sang P4.
  - `u2ac-replay` với `--delay-ms 0` có thể đảo thứ tự sự kiện (mỗi dòng một kết nối). Nhịp mặc định giữ đúng thứ tự. Chuyển sang P2 (đánh số thứ tự lúc nhận kết nối).

## 6. Chưa kiểm / giới hạn

- macOS: menu bar, cửa sổ xem trước, HiDPI chưa kiểm (mục 3); `peer_uid` trên macOS chỉ được kiểm gián tiếp (app nhận sự kiện qua socket).
- Kiểm macOS chạy qua Tailscale, khi chủ máy có thể đang dùng máy; một số lượt có thể bị ảnh hưởng bởi chuột thật.
- Wayland, Spaces/fullscreen trên macOS: chưa kiểm (như G0).
- Nguyên nhân Codex Desktop không gửi sự kiện ở lần chạy đầu (G0): vẫn chưa rõ; kiểm sức khoẻ sau cài đặt thuộc giai đoạn cài đặt.
