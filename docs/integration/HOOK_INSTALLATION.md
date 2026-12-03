# Cài hook U2AC

## Yêu cầu

Linux hoặc macOS, ứng dụng U2AC và ít nhất một CLI Claude Code hoặc Codex trên `PATH`. Bản kiểm cơ chế plugin trên Linux dùng Claude Code 2.1.334 và Codex CLI 0.172.0. CLI khác hoặc phiên bản khác có thể hoạt động khác; xem [ma trận năng lực](PROVIDER_CAPABILITIES.md). Chạy companion để nhận sự kiện; agent vẫn chạy khi companion tắt.

Sau khi tải artefact macOS từ CI, giải nén và chạy các ví dụ bên dưới từ thư mục giải nén:

```sh
mkdir -p u2ac-macos
tar -xzf u2ac-companion-macos-arm64.tar.gz -C u2ac-macos
cd u2ac-macos
```

Bản artefact macOS phải giữ nguyên cấu trúc: `bin/u2ac-setup` và `bin/u2ac-hook` cạnh nhau, mẫu ở `share/u2ac/plugin/`. Trong repo có thể build hook bằng `cargo build --release -p u2ac-hook-bridge`, rồi chạy `cargo run --release -p u2ac-setup -- install` để Cargo cung cấp môi trường phát triển và tìm mẫu trong repo. Không tách riêng binary khỏi tài nguyên đi kèm.

## Cài và duyệt

```sh
./bin/u2ac-setup install
```

Lệnh in kế hoạch, yêu cầu xác nhận và cài plugin cấp user qua CLI chính thức của từng provider có mặt. Có thể dùng `--yes` để bỏ qua xác nhận. Provider thiếu được bỏ qua; nếu một provider lỗi, provider còn lại đã cài thành công được giữ nguyên. Lệnh báo các file cấu hình có thay đổi sau rollback, không chép nội dung cấu hình để phục hồi.

Với Codex, tự xem và duyệt hook bằng `/hooks` trong CLI hoặc **Settings > Hooks** trong app. U2AC không tự duyệt hay thay đổi trust. Việc duyệt lại sau cập nhật plugin chưa được kiểm chứng.

## Kiểm tra

```sh
./bin/u2ac-setup status
./bin/u2ac-setup status --json
```

Trạng thái cho biết CLI, plugin, bản hook đi kèm, trust Codex và companion. Nếu thấy **chưa nhận sự kiện nào**, chạy một lệnh với agent, kiểm tra duyệt hook Codex và thử khởi động lại app Desktop. Một sự kiện đã nhận chỉ chứng minh companion nhận từ provider kể từ khi app khởi động, không chứng minh plugin hay từng app Desktop đang hoạt động: sự kiện cũng có thể đến từ đăng ký khác.

Nếu báo đăng ký trùng, kiểm tra hook U2AC ngoài plugin ở cấu hình user và thư mục hiện tại; chỉ bỏ đăng ký cũ sau khi tự xác nhận. `status` không quét toàn bộ máy. Nếu báo không kiểm tra được file cấu hình, kiểm tra quyền, định dạng và loại file. Nếu socket sai quyền, kiểm tra thư mục và socket thuộc user hiện tại, lần lượt mode 0700 và 0600; khởi động lại companion sau khi xử lý. Nếu không thấy CLI, kiểm tra `PATH`. Nếu thiếu mẫu hoặc hook, khôi phục đầy đủ cấu trúc artefact.

## Gỡ

```sh
./bin/u2ac-setup uninstall
```

Xác nhận để gỡ plugin và marketplace U2AC bằng lệnh của provider rồi xoá marketplace cục bộ. `--yes` bỏ qua xác nhận. U2AC không tự xoá trust Codex; mục trust còn lại do Codex quản lý có thể vô hại. Provider có thể để lại cache, khoá rỗng hoặc thay đổi định dạng file cấu hình; không tự ghi đè các file này để khôi phục.

## Giới hạn đã biết

Cài/gỡ plugin đã kiểm trong HOME tạm trên Linux; việc plugin thực sự gửi sự kiện qua CLI, trust và duyệt lại Codex, macOS và từng app Desktop còn `untested` theo [ma trận](PROVIDER_CAPABILITIES.md). Ở G0, Codex Desktop từng không gửi sự kiện ở lượt đầu dù hook bật; nguyên nhân chưa rõ. G2 sẽ kiểm đường cài sản phẩm và cấu hình thật khi được chủ dự án cho phép. Các hook project cũ có thể gây sự kiện trùng.
