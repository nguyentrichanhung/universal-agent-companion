# Cài U2AC

U2AC 0.2.0 có gói `.dmg` cho macOS Apple Silicon và gói `.deb` cho Ubuntu
22.04 x86_64. Tải gói phù hợp và `SHA256SUMS` từ cùng một bản phát hành U2AC.

## Kiểm tra tệp tải về

Trong Terminal, vào thư mục chứa gói và `SHA256SUMS`. Chạy lệnh phù hợp
với hệ điều hành:

```sh
# macOS
grep -E '\.dmg$' SHA256SUMS | shasum -a 256 -c -
# Ubuntu
grep -E '\.deb$' SHA256SUMS | sha256sum -c -
```

Chỉ cài khi lệnh báo `OK` cho tệp gói. Tổng kiểm phát hiện tệp hỏng hoặc
không khớp, nhưng không thay cho chữ ký phát hành. Chỉ tải từ trang phát
hành chính thức của dự án.

## macOS (Apple Silicon)

1. Mở tệp `.dmg`, kéo `U2AC.app` vào `/Applications`, sau đó tháo ổ đĩa
   ảnh. Không chạy `u2ac-setup` từ ổ đĩa ảnh: hook cần đường dẫn cố định.
2. App chỉ ký cục bộ (ad-hoc), không có chữ ký Developer ID và chưa được
   Apple công chứng. Nếu macOS chặn bản tải về mà bạn đã xác minh, dùng
   **Cài đặt hệ thống → Quyền riêng tư & Bảo mật → Vẫn mở** (Open Anyway)
   sau lần mở bị chặn, hoặc gỡ cờ cách ly chỉ cho bản app đã chép:

   ```sh
   xattr -dr com.apple.quarantine /Applications/U2AC.app
   ```

3. Mở U2AC từ `/Applications`. Trong Terminal, dùng tài khoản của bạn,
   không dùng `sudo`:

   ```sh
   /Applications/U2AC.app/Contents/MacOS/u2ac-setup install
   /Applications/U2AC.app/Contents/MacOS/u2ac-setup status
   ```

## Ubuntu 22.04 (x86_64)

Cài gói trong thư mục tải về, sau đó mở U2AC từ menu ứng dụng. Chỉ dùng
`sudo` khi cài hoặc gỡ gói hệ thống, không dùng khi cài plugin:

```sh
sudo apt install ./u2ac_0.2.0_amd64.deb
u2ac-setup install
u2ac-setup status
```

## Duyệt hook và kiểm tra hoạt động

Cần có Claude Code hoặc Codex trong `PATH`. `u2ac-setup install` cho xem kế
hoạch trước khi thay đổi cấu hình. Với Codex, mở một phiên tương tác, gõ
`/hooks`, xem và duyệt các hook của U2AC. Khi nâng cấp, mở lại `/hooks` để
kiểm tra xem Codex có yêu cầu duyệt lại không. Để kiểm tra, gửi một yêu cầu
từ CLI khi U2AC đang chạy, rồi chạy lại `u2ac-setup status` (dùng đường dẫn
đầy đủ ở trên trên macOS).

## Cài gói nhân vật

Dùng **Nhập gói…** trong menu khay, hoặc chạy `u2ac-pack install`
với thư mục nguồn có `manifest.json` và thư mục lưu gói. Trên macOS:

```sh
/Applications/U2AC.app/Contents/MacOS/u2ac-pack install '/đường/dẫn/gói' "$HOME/Library/Application Support/io.u2ac.companion/characters"
```

Trên Ubuntu:

```sh
u2ac-pack install '/đường/dẫn/gói' "${XDG_DATA_HOME:-$HOME/.local/share}/io.u2ac.companion/characters"
```

Nếu có ảnh Rose riêng, thoát U2AC và chạy từ thư mục mã nguồn của bản tương
ứng: `sh tools/install-rose-chibi.sh '/đường/dẫn/ảnh/Rose'`. Trên macOS,
chạy `export PATH="/Applications/U2AC.app/Contents/MacOS:$PATH"` trước để
script dùng bộ cài gói đi kèm. Ảnh Rose không nằm trong bản phát hành.

## Nâng cấp, gỡ và quay về bản trước

- **Nâng cấp:** thoát U2AC, cài bản mới thay bản cũ rồi chạy `u2ac-setup
  install` của bản mới để cập nhật cả plugin và lệnh hook. App mới nhận
  sự kiện từ hook cũ, nhưng app cũ không nhận sự kiện từ hook mới.
- **Gỡ:** thoát U2AC và chạy `u2ac-setup uninstall` (trên macOS:
  `/Applications/U2AC.app/Contents/MacOS/u2ac-setup uninstall`) trước khi
  xoá `U2AC.app` hoặc chạy `sudo apt remove u2ac` trên Ubuntu. U2AC không
  xoá các phê duyệt hook mà bạn đã lưu trong Codex.
- **Quay về bản trước:** khi bản hiện tại còn trên máy, thoát app và gỡ
  plugin/hook bằng `u2ac-setup uninstall` của bản đó. Sau đó thay app bằng
  bản trước và **chạy `u2ac-setup install` của chính bản trước**. Nếu chỉ
  thay app, hook mới vẫn gửi sự kiện theo định dạng mới nên app cũ không
  phản ứng. Với bản 0.1.0, dùng artefact macOS chứa `U2AC.app.zip` và chạy
  `bin/u2ac-setup install` từ thư mục đã giải nén ở vị trí cố định; giữ
  `bin` và `share` cạnh nhau. Trên Linux, bản 0.1.0 chưa có `.deb`; gỡ
  gói hiện tại và dùng lại bộ đã build ở chế độ release của bản 0.1.0.

## Giới hạn đã biết

- App macOS chưa ký bằng Developer ID và chưa được Apple công chứng.
- Trên Linux, WebKitGTK có thể để lại bóng ảnh cũ trong cửa sổ nhân vật.
  Chưa kiểm tra Wayland.
