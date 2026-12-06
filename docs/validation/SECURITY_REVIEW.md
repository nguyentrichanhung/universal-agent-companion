# Rà soát bảo mật P4

Phạm vi: Plan v0.1 §6 và bảng Security §10, đối chiếu mã và test của T8, cập nhật bằng chứng về nhãn sau khi gộp T1/T2/T4 và kiểm thử T6. `thiếu` nghĩa là chưa tìm thấy bằng chứng đủ, không chứng minh có lỗ hổng. Các test được nêu là bằng chứng theo phạm vi của chính test, không bảo đảm toàn bộ hệ thống.

| Yêu cầu | Bằng chứng / khoảng trống |
|---|---|
| Không telemetry, dịch vụ ngoài mặc định | thiếu test chặn mọi kết nối ngoài; cần kiểm trên bản gộp. |
| Input hook chỉ cục bộ, allowlist, không log nội dung thô | `crates/event-protocol/tests/normalize.rs::never_leaks_raw_content`; thiếu kiểm toàn bộ log/tệp. |
| IPC chỉ user hiện tại, kiểm peer | `crates/event-protocol/tests/new_contract.rs::peer_uid_matches_own_uid`; thiếu test tự động từ peer UID khác; đã kiểm thủ công trên Linux và macOS (xem mục Cao bên dưới). |
| Quyền socket/thư mục và chủ sở hữu | `crates/hook-bridge/tests/fail_open.rs::sender_rejects_socket_open_to_others`, `sender_and_listener_reject_existing_unsafe_directory`; `crates/event-protocol/src/socket.rs::tests::rejects_existing_private_directory_owned_by_another_user` có thể tự bỏ qua khi không có thư mục phù hợp. `crates/event-protocol/src/socket.rs::tests::socket_owner_must_match_expected_uid` dùng socket thật, giữ nguyên quyền và thư mục, thay UID kỳ vọng để kiểm nhánh chủ sở hữu; test tự động chưa dùng socket thật do user khác tạo; đã kiểm thủ công trên Linux và macOS (xem mục Cao bên dưới). |
| Xác thực thông điệp, giới hạn kích thước | `apps/desktop/src-tauri/tests/ingress.rs::drops_invalid_and_oversized_lines` gửi JSON sai, sự kiện sai và dòng > MAX_LINE rồi xác nhận sự kiện hợp lệ tiếp theo; `crates/event-protocol/src/socket.rs::tests::read_lines_caps_and_drains_oversized_lines`. |
| Giới hạn bộ nhớ, hàng đợi, kết nối và tốc độ | `apps/desktop/src-tauri/tests/ingress.rs::ingress_bounds_connections`, `ingress_bounds_slow_peer`, `ingress_drops_oldest_during_paused_consumer_burst`; thiếu test giới hạn tốc độ yêu cầu tổng thể. |
| Đầu vào provider không tin cậy | `crates/hook-bridge/tests/fail_open.rs::oversized_and_malformed_input_fail_open`; `crates/event-protocol/tests/schema.rs::rejects_invalid_values_in_known_event_fields`. |
| Pack không tin cậy: traversal, symlink, ảnh quá lớn/sai | `crates/character-pack/tests/view.rs::rejects_parent_traversal`, `rejects_symlink_asset`, `rejects_oversized_file`; `crates/character-pack/tests/pack.rs::check_assets_rejects_missing_oversized_and_symlink_components`, `truncated_png_is_rejected`. |
| Capability tối thiểu, CSP và asset, không cấp filesystem/shell tuỳ ý cho WebView | thiếu test chính sách tự động; cấu hình hiện khai báo listen/unlisten và CSP trong `apps/desktop/src-tauri/capabilities/default.json`, `tauri.conf.json`. Cần rà bản gộp, đặc biệt cửa sổ notice. |
| Remote relay xác thực host, nguồn, mã hoá, schema, thu hồi, replay/reconnect; không listener công khai | Ngoài phạm vi MVP local; thiếu test, bắt buộc trước khi thêm relay. |
| Không vượt sandbox/network hoặc thay đổi quyền duyệt provider | `crates/setup/tests/cli.rs::status_reads_codex_approval_without_editing_it` chỉ kiểm status; thiếu test tổng thể cài đặt/luồng chạy. Tính năng cloud ngoài phạm vi. |
| MCP visual không shell, duyệt, đọc source hoặc sửa cấu hình; kiểm tham số, độ dài, render an toàn | MCP visual ngoài phạm vi MVP; thiếu test, bắt buộc trước khi bật. |
| Companion dừng/hỏng không chặn hoặc kết thúc agent | `crates/hook-bridge/tests/fail_open.rs::absent_socket_fails_open`, `stale_socket_fails_open`, `open_stdin_exits_successfully_without_sending`; thiếu test với agent thật trong mọi tình huống. |
| Dependency/license, lockfile, build tái lập | thiếu bằng chứng review dependency/license và tái lập build sạch; lockfile không tự chứng minh tái lập. |
| Backup cấu hình và rollback an toàn | `crates/setup/tests/cli.rs::install_rolls_back_provider_on_failure`, `status_marks_unsafe_and_malformed_configs_unchecked`; thiếu kiểm mọi cấu hình và rollback gói đã cài. |
| Nhãn độc HTML, bidi, Unicode dài tới NoticeList; hiển thị chữ thô | `apps/desktop/src-tauri/tests/ingress.rs::hostile_hook_label_reaches_notice_without_logging` chạy `u2ac-hook` thật qua socket tới `Runtime`, kiểm chính xác nhãn 48 code point (giữ HTML thô và dấu nhận biết, bỏ bidi). `apps/desktop/test/notice.test.ts::notice_text_is_not_html` kiểm bộ kết xuất dùng chữ thô. |
| Không có đường dẫn đầy đủ, prompt, nhãn trong log/snapshot/tệp | `crates/event-protocol/tests/normalize.rs::never_leaks_raw_content` kiểm event chuẩn hoá. `hostile_hook_label_reaches_notice_without_logging` kiểm snapshot nhân vật và log của luồng hook → ingress → `Runtime`; `companion_notice_dispatch_does_not_log_private_data` kiểm stdout và stderr của app Tauri thật. Không thấy `/home`, `SECRET_PATH`, dấu nhận biết của nhãn, prompt hay mã phiên thô của mẫu thử. Chưa kiểm toàn bộ tệp được lưu hay các luồng khác. |

## Phạm vi kiểm log đầu-cuối

Hai test trên dùng HOME/XDG tạm và cùng mẫu hook. Test app thật chờ `STATE waiting source=live`, rồi gửi `SessionEnd` và chờ `STATE idle source=live` để lượt gửi thông báo trước đó đã chạy. Sau đó test kiểm riêng toàn bộ stdout và stderr, không lọc theo dòng `STATE`. Đã đạt trên Linux/Xvfb (1 test); thử tạm ghi nhãn tại điểm gửi thông báo làm test thất bại với từng luồng, stdout và stderr. Chưa chạy trên macOS và chưa kiểm các tệp app lưu.

Chạy lại trên Linux với Xvfb (không dùng màn hình thật):

```sh
xvfb-run -a dbus-run-session -- nice -n 19 cargo test --locked -j 6 -p u2ac-desktop \
  --test ingress companion_notice_dispatch_does_not_log_private_data -- --ignored --exact
```

Quyền đọc và tín hiệu IPC có test riêng trong `apps/desktop/src-tauri/src/main.rs`: `notice_command_only_answers_the_notice_window` và `wildcard_listener_in_another_window_receives_no_notice_label`.

## Phân loại và xử lý

- **Cao — đã kiểm trên Linux và macOS (06/12/2026):** cách ly IPC với user khác. Trên máy Ubuntu, app `0.2.0-rc.3` chạy với HOME/XDG tạm; mỗi phép kiểm có đối chứng dương. **Phía app:** root (uid 0) và user `nobody` được cấp `CAP_DAC_OVERRIDE` (nên vượt được quyền thư mục 0700 và socket 0600) kết nối được nhưng bị app đóng kết nối, trạng thái không đổi; `nobody` không có quyền đó thì bị hệ điều hành từ chối (`EACCES`). Đối chứng: user chạy app gửi cùng sự kiện thì trạng thái đổi. **Phía hook:** trong thư mục 0700 của mình, socket 0600 thuộc `nobody`: hook không gọi `connect` (theo `strace`), listener không nhận gì, hook thoát 0. Đối chứng: socket thuộc mình thì hook gọi `connect` một lần và listener nhận 305 byte. Lần kiểm phía hook ngày 05/12 gọi hook sai tham số nên hook dừng trước khi kiểm socket; kết quả đó không có giá trị và đã được thay bằng lần này. Bản ghi lệnh và kết quả lưu ngoài repo. Nhãn: verified (Linux). **macOS** (15.7.7, M1, gói thử `0.2.0-rc.4`; phần ingress và hook giống `rc.3`): app chạy với HOME và socket tạm. Root kết nối được nhưng bị app ngắt, trạng thái không đổi; đối chứng: user chạy app gửi cùng sự kiện thì trạng thái đổi. Socket 0600 thuộc `nobody` trong thư mục 0700 của mình: listener không nhận kết nối nào trong 8 s, hook thoát 0; đối chứng: socket thuộc mình thì listener nhận 302 byte. Trên macOS không quan sát lời gọi `connect` (không dùng `dtruss`); kết luận dựa vào listener. Lần chạy đầu phần hook trên Mac lỗi script (đổi chủ socket sang uid âm) và đã chạy lại. Nhãn: verified (macOS).
- **Nhãn và log trên luồng đã kiểm — không phát hiện vi phạm:** nhãn được làm sạch tới `NoticeList`, hiển thị dưới dạng chữ thô và không xuất hiện trong log của kịch bản trên. Kết quả không bao phủ mọi nguồn log và tệp của app.
- **Trung bình — thiếu bằng chứng:** kiểm kết nối ngoài, tốc độ tổng thể, capability/CSP, backup/rollback, dependency và build sạch như bảng trên.
- Các relay và MCP chưa triển khai là điều kiện bắt buộc trước khi bật, không phải phát hiện trong MVP hiện tại.

Không phát hiện lỗi nghiêm trọng/cao trong rà soát này. Mục cao duy nhất chưa xác minh trước đó (cách ly IPC giữa các user) đã có bằng chứng trên Linux và macOS, có đối chứng dương. Không dùng dữ liệu hay cấu hình thật để kiểm.
