# Checklist Mac — U2AC P1

Bản build chưa ký/notarize; ghi PASS, FAIL hoặc không kiểm được và lý do. Đây không phải bằng chứng G1 cho tới khi chạy trên Mac thật.

## Chuẩn bị

1. Tải artefact `u2ac-companion-macos-arm64` từ GitHub Actions và giải nén vào một thư mục riêng.
2. Giải nén `U2AC.app.zip`, gỡ quarantine nếu cần và chạy ứng dụng:

```sh
ditto -x -k U2AC.app.zip .
xattr -dr com.apple.quarantine U2AC.app bin
chmod +x bin/*
unset U2AC_SOCKET
open U2AC.app
```

Binary bên trong là `U2AC.app/Contents/MacOS/u2ac-companion`; `bin/` gồm `u2ac-hook`, `u2ac-replay`, `u2ac-listen`. Không chạy listener cùng lúc với ứng dụng vì cùng bind socket mặc định `$(getconf DARWIN_USER_TEMP_DIR)u2ac/ingress.sock`.

3. Pack thử có sẵn trong app. Để dùng Rose Chibi, dùng checkout nguồn và thư mục ảnh riêng theo hướng dẫn `tools/install-rose-chibi.sh` trong README; không đưa ảnh lên Git.

## Kiểm tra

- Phiên bản macOS, chip, màn hình và mã build: ______
- Nền trong suốt, hiển thị sắc nét Retina: ______
- Kéo ngay sau mở 3 lần; bật xuyên nhấp rồi khôi phục qua menu bar: ______
- Mở Xem trước, chọn các trạng thái, chạy kịch bản mẫu; kiểm giảm chuyển động: ______
- Không cướp focus khi đổi pose; ẩn/hiện và thoát qua menu bar: ______
- Nếu có màn hình thứ hai/Spaces/fullscreen, ghi hành vi: ______

Không gửi ảnh chụp màn hình hoặc payload hook thô. Bằng chứng G0 lịch sử nằm trong các báo cáo validation và Git history.
