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
  install` của bản mới. Cập nhật `.deb` không thay hook đã cài cho provider;
  chạy lại lệnh cài để dùng các công tắc phân loại mới. App mới nhận `1.0`,
  `1.1` và `1.2`; hook trước Nhóm 4 vẫn gửi `1.1`. Hook mới chỉ gửi `1.2`
  khi thật sự có hint. App trước Nhóm 4 không nhận `1.2`.
- **Gỡ:** thoát U2AC và chạy `u2ac-setup uninstall` (trên macOS:
  `/Applications/U2AC.app/Contents/MacOS/u2ac-setup uninstall`) trước khi
  xoá `U2AC.app` hoặc chạy `sudo apt remove u2ac` trên Ubuntu. U2AC không
  xoá các phê duyệt hook mà bạn đã lưu trong Codex.
- **Quay về bản trước:** nếu có thể, tắt **Chủ đề prompt** và **Loại lệnh
  shell** trong bản mới, rồi thoát app. Nếu còn `features.json` trong thư
  mục socket riêng của app đã thoát, xóa **chỉ** tệp đó (không xóa cả thư
  mục): trên Ubuntu, thường là `$XDG_RUNTIME_DIR/u2ac/features.json` hoặc
  `/tmp/u2ac-$(id -u)/features.json` khi không có `XDG_RUNTIME_DIR`; trên
  macOS là `$(getconf DARWIN_USER_TEMP_DIR)/u2ac/features.json`. Nếu đã tự
  đặt `U2AC_SOCKET`, dùng thư mục cha của socket đó. Gỡ plugin/hook bằng
  `u2ac-setup uninstall` của bản hiện tại trước khi thay app, sau đó
  **chạy `u2ac-setup install` của chính bản trước** theo
  [ADR-007](adr/ADR-007-single-character-notices.md). Không tắt tất cả sự
  kiện: hook cũ khôi phục định dạng mà app cũ hiểu. Với bản 0.1.0, dùng
  artefact macOS chứa `U2AC.app.zip` và chạy `bin/u2ac-setup install` từ
  thư mục đã giải nén ở vị trí cố định; giữ `bin` và `share` cạnh nhau.
  Trên Linux, bản 0.1.0 chưa có `.deb`; gỡ gói hiện tại và dùng lại bộ đã
  build ở chế độ release của bản 0.1.0.

### Riêng khi quay từ Nhóm 4 về Nhóm 3

**Không mở Nhóm 3 trên hồ sơ của Nhóm 4 trước khi làm các bước dưới đây.**
Dùng `data` là thư mục dữ liệu U2AC (không phải thư mục cấu hình): trên
Ubuntu là `${XDG_DATA_HOME:-$HOME/.local/share}/io.u2ac.companion`, trên
macOS là `$HOME/Library/Application Support/io.u2ac.companion`. Thoát U2AC
trước khi sửa hồ sơ. Từ checkout Nhóm 4, với Python 3 và biến `data` đã đặt:

```sh
umask 077
backup=$(mktemp -d "$data/rose-g4-backup.XXXXXX")
# Nếu chưa có growth.json (chưa dùng sổ tay), bỏ qua bước chuyển đổi này.
save="$data/growth/growth.json"
if [ -f "$save" ]; then
  cp -p "$save" "$backup/growth.json" &&
    python3 tools/rollback-rose-g4.py "$backup/growth.json" "$save.g3" &&
    mv -f "$save.g3" "$save"
fi
```

Nếu bước nào báo lỗi, dừng lại và giữ bản sao. Nếu đã lỡ mở Nhóm 3 và bị
reset, tìm bản gốc `growth.corrupt-*.json` trong thư mục `growth`; sao lưu
cả bản gốc đó lẫn tệp hiện hành rồi dùng **bản gốc** làm đầu vào cho bước
chuyển đổi trên. Tệp tương thích giữ tiến trình, nhật ký và thành tích;
chỉ bỏ bộ đếm từ khóa mà Nhóm 3 không hiểu (kể cả tệp cũ có bộ đếm `0`).
Bản gốc giữ nguyên trong `backup`. Khi dùng lại Nhóm 4, có thể chép lại
bản gốc lúc app đã thoát để lấy lại bộ đếm, nhưng việc này thay thế toàn bộ
bản lưu, kể cả tiến trình kiếm thêm trong Nhóm 3. Hãy sao lưu bản lưu Nhóm 3
trước nếu chọn cách này.

Với mã xuất `U2AC1`, lưu mã Nhóm 4 vào `original.txt`, giữ nguyên tệp đó,
và chạy `python3 tools/rollback-rose-g4.py --portable original.txt g3.txt`.
Dán mã trong `g3.txt` vào Nhóm 3. Công cụ tạo mã kiểm tra mới và không ghi
đè tệp có sẵn.

**Gói nhân vật:** Nhóm 4 ghi đè `rose-chibi` cùng ID/phiên bản nhưng thoại
có trường mới mà Nhóm 3 không đọc được. Trước khi nâng cấp, sao chép thư
mục `"$data/characters/rose-chibi"` ra ngoài `characters` để có bản Nhóm 3.
Khi quay về, nếu gói Nhóm 4 đang cài, chuyển nó ra khỏi kho bằng
`mv "$data/characters/rose-chibi" "$backup/rose-chibi"`. Dùng
`u2ac-pack install '/đường/dẫn/bản-sao-Rose-Nhóm-3' "$data/characters"` với
`u2ac-pack` của **Nhóm 3**. Nếu không có bản sao, chạy
`sh tools/install-rose-chibi.sh '/đường/dẫn/ảnh/Rose'` từ checkout Nhóm 3
với `u2ac-pack` tương ứng trong `PATH`. Chạy `u2ac-pack validate
"$data/characters/rose-chibi"` bằng CLI cũ trước khi mở Nhóm 3. Để quay lại
Nhóm 4, cài lại gói từ bản sao Nhóm 4 bằng CLI Nhóm 4. Các bước về hook ở
trên vẫn cần thực hiện riêng.

[Phạm vi opt-in và quyền giọng Rose](adr/ADR-008-optional-extended-features.md)
· [Kiểm định phát hành](validation/ROSE_EXTENDED.md).

## Giới hạn đã biết

- App macOS chưa ký bằng Developer ID và chưa được Apple công chứng.
- Trên Linux, WebKitGTK có thể để lại bóng ảnh cũ trong cửa sổ nhân vật.
  Chưa kiểm tra Wayland.
