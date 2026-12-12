# Phương pháp đo hiệu năng P4

Phương pháp P4 được viết trước khi đo. Đo bản release đã gộp trên Ubuntu 22.04 Xorg và macOS Apple Silicon, mỗi máy ghi model CPU/RAM, OS và phiên bản, phiên bản app và cách build; ghi tải nền, nguồn điện, DPI, kích thước ảnh từng pose và số nhân vật hiển thị (một). Dùng pack thử hợp lệ, không ghi art hay dữ liệu thật vào repo. Dùng HOME, XDG và socket riêng tạm thời; không dùng cấu hình thật.

## Kiểm tra phát hành — 08/12/2026 (UTC+09:00)

**Trước khi sửa: không đạt theo ngân sách cũ (FAIL), 3/3 cặp hợp lệ trên Xvfb riêng `:97`, cả 6 lượt đo CPU ≥600 giây.** Xem [kết quả đo lại](#đo-lại-sau-khi-sửa). Theo [quyết định của chủ dự án](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md) sau lần thử thứ hai, dùng USS toàn cây để chấm ngân sách bộ nhớ; PSS phụ thuộc vào các trang WebKitGTK/JSC dùng chung và không dùng để chấm ngân sách bộ nhớ phát hành, nhưng vẫn là chỉ số của đặc tả thoại §6.

- Bản ứng viên `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065` chạy từ gói `u2ac_0.2.0_amd64.deb` giải nén, không cài. Bản đối chiếu (baseline) là `/usr/bin/u2ac-companion` 0.2.0, chạy trong phiên thử riêng; chưa xác định được commit Git của binary này. Xem mã băm trong [`PERF.md`](/home/workspace/u2ac-evidence/release-checks/perf/PERF.md).
- Hai bản dùng cùng Rose, hình học và cấu hình tương đương, với HOME/XDG, D-Bus và socket riêng. Làm nóng 30 giây rồi lấy 21 mẫu bộ nhớ mỗi lượt. USS là tổng `Private_Clean + Private_Dirty` của cây app và các tiến trình WebKit; CPU tính từ `utime+stime` của cây, không tính Xvfb hay D-Bus.
- Số USS khi hiện lời thoại chỉ là so sánh với **0.2.0 đã cài** cùng tải (`session.started → turn.started → tool.started`, cùng ở trạng thái `reading`). Kiểm bằng `xwininfo`: có bong bóng ở 9/9 mẫu ứng viên, không có ở 9/9 mẫu baseline. Không dùng số này để chấm [đặc tả thoại §6](../superpowers/specs/2026-12-07-rose-dialogue-design.md#6-kiểm-chứng): đặc tả so PSS với bản **sau Nhóm 1** cùng tải, như trong các lượt đo sau khi sửa.

| Chỉ số | Trung vị chênh lệch ứng viên − baseline theo cặp [min đến max] | Ngân sách / kết luận |
|---|---:|---|
| USS lúc rảnh | +27,96 MB [+27,31 đến +30,20] | ≤ +15 MB — **FAIL** |
| CPU lúc rảnh | +1,3617 điểm phần trăm [+0,9950 đến +1,8517] | ≤ 0,2900 điểm phần trăm (max − min của baseline) — **FAIL** |
| USS khi hiện lời thoại so với 0.2.0 đã cài cùng tải | +28,48 MB [+27,99 đến +32,01] | Chỉ đối chiếu lịch sử; không chấm §6 |

**Giới hạn:** Xvfb kết xuất phần mềm, không có compositor của phiên thật; không suy rộng số CPU sang `:0`. Máy vẫn có tải chung. [`PERF.md`](/home/workspace/u2ac-evidence/release-checks/perf/PERF.md) lưu dữ liệu từng PID, PSS, ảnh, `xwininfo` và `cleanup.log` trong `perf/xvfb/`. [Log dọn dẹp](/home/workspace/u2ac-evidence/release-checks/perf/xvfb/cleanup.log) xác nhận không còn tiến trình đo hoặc Xvfb riêng; cây U2AC của chủ máy (PID `2732576`) vẫn chạy.

**Thăm dò lịch sử, chỉ trên bản ứng viên:** PSS tăng **+5,03 MB** khi hiện bong bóng so với chính ứng viên lúc rảnh trong lượt 2,00 giây. Không có baseline cùng tải trong lượt này, nên không dùng để chấm trần +40 MB. Các lượt cũ không hợp lệ trên `:0` vẫn được lưu trong `PERF.md`.

### Nguyên nhân và bản sửa

- Đăng ký trước **1.272 đường dẫn MP3** vào phạm vi asset của Tauri tốn **10,7 MB heap riêng** ngay cả khi tắt giọng. `3e00c1a` chỉ cấp quyền cho đúng clip đã xác thực khi cần phát câu thoại.
- Nhóm 4 gửi thay đổi độ no phần lẻ và đồng hồ chỉ dùng trong Sổ tay sang WebKit khoảng một lần mỗi giây. `ea73b99` bỏ các lần gửi không làm đổi overlay khi Sổ tay đóng, nhưng vẫn gửi khi vượt ngưỡng độ no và giữ số liệu chính xác trong Sổ tay. Trong phép thử có kiểm soát, bỏ các lần gửi growth này giảm CPU **0,56 điểm phần trăm**; chưa cô lập được phần hồi quy CPU còn lại.

Hai commit hiệu năng nằm trong `5ce1b3d..ea73b99`. Xem [phép thử cô lập](/home/workspace/u2ac-evidence/release-checks/perffix/DEBUG.md).

### Đo lại sau khi sửa

**Lượt lịch sử `bbec487`: vẫn không đạt theo ngân sách cũ (FAIL).** Ba cặp xen kẽ cho mỗi phép so sánh, dùng chung ba lượt ứng viên; cả **9/9 lượt** đo CPU lúc rảnh ít nhất **600 giây** trên Xvfb riêng `:97`. Làm nóng 30 giây trước mỗi lượt. Đo toàn cây app gồm WebKit, không tính Xvfb hay D-Bus.

- Ứng viên là gói giải nén từ `bbec487`, gồm hai commit hiệu năng cùng bản sửa giữ thoại chữ khi tắt giọng. Đối chiếu lúc rảnh: `/usr/bin/u2ac-companion` đã cài, gói nguồn Debian `u2ac` `0.2.0`, SHA-256 binary `071e56f724731f7b4b692e6c32a2712b82ccf4318cef16e82a15a6c99a7d994d`; chưa xác định được commit Git nguồn.
- Đối chiếu bong bóng: bản sau Nhóm 1 tại `5414954` (`5414954110bb4e4a6feaff61e9e0f47e2fa032d6`), chạy từ gói giải nén. Hai bản cùng nhận `session.started → turn.started → tool.started` và vào trạng thái `reading`; ứng viên có bong bóng ở 9/9 mẫu, baseline không có. Xem [nguồn build và SHA-256 của các gói](/home/workspace/u2ac-evidence/release-checks/perffix/BUILD.md).

| Chỉ số | Trung vị chênh lệch theo cặp [min đến max] | Ngân sách / kết luận |
|---|---:|---|
| USS lúc rảnh so với 0.2.0 đã cài | +15,83 MB [+14,35 đến +16,25] | ≤ +15 MB — **FAIL** |
| CPU lúc rảnh so với 0.2.0 đã cài | +0,5100 điểm phần trăm [+0,1983 đến +0,6183] | ≤ 0,2433 điểm phần trăm (max − min của baseline) — **FAIL** |
| USS khi hiện bong bóng so với sau Nhóm 1 cùng tải | +9,72 MB [+8,68 đến +11,00] | ≤ +40 MB — **PASS** |
| PSS khi hiện bong bóng so với sau Nhóm 1 cùng tải | +10,68 MB [+8,17 đến +13,87] | Quan sát dưới +40 MB; **chưa xác minh nghiệm thu PSS theo đặc tả thoại §6** |

Cây WebKitGTK 4.1 của chủ dự án vẫn chạy; không xác lập được [điều kiện cô lập PSS](#đổi-chỉ-tiêu-ram-06122026). Kết quả USS của bong bóng không xác nhận PSS hay yêu cầu CPU idle không tăng của §6. Xvfb kết xuất phần mềm; không suy rộng số CPU sang màn hình thật. Kết quả lưu trữ trước quyết định cuối của chủ dự án: [báo cáo đo lại](/home/workspace/u2ac-evidence/release-checks/perf/PERF.md#sau-khi-sửa), [kết quả JSON](/home/workspace/u2ac-evidence/release-checks/perffix/measure/results.json) và [chuỗi mẫu](/home/workspace/u2ac-evidence/release-checks/perffix/measure/series.jsonl). Nhãn PSS **PASS** trong báo cáo và JSON chỉ cho biết số đo dưới +40 MB, không xác nhận nghiệm thu §6. Worktree đối chiếu Nhóm 1 đã được gỡ; [kiểm tra dọn dẹp](/home/workspace/u2ac-evidence/release-checks/perffix/measure/cleanup-verified.log) chỉ còn cây U2AC của chủ máy.

### Vòng 2: gói cuối `33fcc8b`

**Hiệu năng phát hành: đạt (PASS) ngân sách tổng hợp theo [quyết định cuối của chủ dự án](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md).** Áp dụng cho cả bốn nhóm Rose so với 0.2.0 đã cài trên Xvfb riêng, lấy USS làm chỉ số bộ nhớ chính: USS lúc rảnh **≤ +20 MB**, CPU lúc rảnh **≤ +1,0 điểm phần trăm của một lõi**. Gói cuối tăng **+15,05 MB USS** và **+0,71 điểm phần trăm CPU** (số làm tròn). Quyết định này chỉ áp dụng cho ngân sách tổng hợp, không miễn các ngưỡng đặc tả từng nhóm.

[Gate build và kiểm thử của gói](/home/workspace/u2ac-evidence/release-checks/round2/BUILD.md) đạt ngay lượt đầu, không cần chạy lại tuần tự. Gói `.deb` amd64 được đóng theo CI, giải nén để đo, không cài; SHA-256 `14afbefe0713094dec9a06ac8c373299dd72e8e656d63cd51a39cea793143555`.

- **Lúc rảnh:** so với `/usr/bin/u2ac-companion` từ gói Debian `u2ac` 0.2.0 đã cài (SHA-256 binary `071e56f724731f7b4b692e6c32a2712b82ccf4318cef16e82a15a6c99a7d994d`; chưa xác minh commit Git nguồn). Binary này dùng chung trang thực thi với cây của chủ máy, có thể hạ USS baseline. Giữ nguyên baseline đã chốt. Xem [mã băm xác minh trước khi đo](/home/workspace/u2ac-evidence/release-checks/round2/final/preflight.log).
- **Bong bóng:** so với gói sau Nhóm 1 `5414954` đã xác minh mã băm ([nguồn build](/home/workspace/u2ac-evidence/release-checks/perffix/BUILD.md)). Cùng kích hoạt và trạng thái `reading`; ứng viên có bong bóng ở 9/9 mẫu, baseline không có. Đây là tải và baseline của phép so PSS trong §6, không phải so với 0.2.0 đã cài hay với ứng viên lúc rảnh. Cây WebKitGTK 4.1 của chủ dự án vẫn chạy, nên [điều kiện cô lập PSS](#đổi-chỉ-tiêu-ram-06122026) chưa được xác lập, như ở lượt `bbec487`. PASS của USS không xác nhận PSS hay yêu cầu CPU idle không tăng của §6.

| Chỉ số | Trung vị chênh lệch theo cặp | Ngân sách / kết luận |
|---|---:|---|
| USS lúc rảnh | +15,048704 MB | Tổng hợp ≤ +20 MB — **PASS**; vượt ngưỡng USS lịch sử +15 MB đúng 48.704 byte |
| CPU lúc rảnh | +0,7133 điểm phần trăm | Tổng hợp ≤ +1,0 điểm — **PASS**; vượt cả mức không tăng và dải nhiễu baseline dùng trước đây (0,4900 điểm) |
| PSS lúc rảnh | +14,29 MB | Số bổ sung; không dùng để chấm phát hành |
| USS khi hiện bong bóng | +11,40 MB | ≤ +40 MB — **PASS** |
| PSS khi hiện bong bóng | +12,18 MB | Quan sát dưới +40 MB; **chưa xác minh nghiệm thu PSS theo đặc tả thoại §6** |

Ba cặp xen kẽ cho mỗi phép so sánh, dùng chung ba lượt ứng viên; cả **9/9 lượt đo CPU ≥600 giây**, không đo lại. Dùng trung vị chênh lệch từng cặp, so ngưỡng trước khi làm tròn (MB thập phân). Xvfb riêng `:108` kết xuất phần mềm; không suy rộng CPU sang compositor thật. [Chuỗi mẫu](/home/workspace/u2ac-evidence/release-checks/round2/final/series.jsonl) · [kiểm tra dọn dẹp](/home/workspace/u2ac-evidence/release-checks/round2/final/cleanup.log) (chỉ còn cây U2AC của chủ máy).

Kết quả lưu trữ trước quyết định cuối của chủ dự án: [báo cáo vòng 2](/home/workspace/u2ac-evidence/release-checks/perf/PERF.md#vòng-2) và [kết quả JSON](/home/workspace/u2ac-evidence/release-checks/round2/final/results.json). Hai tệp giữ nguyên kết quả tổng thể **FAIL** theo ngưỡng idle cũ (+15 MB USS và +0,4900 điểm CPU); kết quả phát hành theo ngân sách tổng hợp cuối cùng là **PASS** như trên. Nhãn PSS **PASS** trong hai tệp chỉ cho biết số đo dưới +40 MB, không xác nhận nghiệm thu §6.

#### Ngân sách theo từng đặc tả Rose

[Ngân sách, baseline và phương pháp riêng](/home/workspace/u2ac-evidence/release-checks/round2/BUDGETS.md) vẫn được giữ nguyên. Nếu áp các mức riêng cho cả gói, số đo tổng hợp vượt mốc +15 MB của G1 và không đáp ứng yêu cầu CPU không tăng của G2. Tuy nhiên, so sánh tổng hợp dùng USS và bản 0.2.0 đã cài, không thay thế phép so theo từng đặc tả.

| Nhóm | Ngưỡng đặc tả và trạng thái đo |
|---|---|
| G1 | PSS lúc rảnh ≤ +15 MB và CPU không tăng, trước/sau G1. [Tóm tắt lịch sử vòng sửa 4](#vòng-sửa-4-đo-lại-trên-màn-hình-thật-với-đầu-vào-chuột-tách-khỏi-cửa-sổ-thử) ghi +1,50 MB PSS (dưới trần về số học) và +0,04 điểm phần trăm CPU. Không có log và mẫu gốc để xác minh việc lấy mẫu và cô lập PSS trong lần rà soát này; CPU không tăng vẫn chưa kết luận. |
| G2 | CPU lúc rảnh không tăng so với sau G1: [lượt G2 riêng](ROSE_DIALOGUE.md) quan sát +0,23 điểm phần trăm, **không đạt**. PSS khi hiện bong bóng ≤ +40 MB so với sau G1 cùng tải: quan sát dưới trần ở hai lượt Xvfb, chưa xác minh nghiệm thu §6. |
| G3 | PSS lúc rảnh khi Sổ tay đóng ≤ +5 MB so với G1+G2: [đo riêng G3](ROSE_GROWTH.md) quan sát **đạt** (+1,12 MB); [sàng lọc vòng 2](/home/workspace/u2ac-evidence/release-checks/round2/ATTRIBUTION.md) cũng dưới trần (162,49 → 160,75 MB, **−1,74 MB**, `054c09a` → `656a50d`), không phải phép nghiệm thu gói cuối. Các ngưỡng mở/đóng lại được báo riêng trong báo cáo G3. |
| G4 | Không có ngưỡng idle; [p95 hook opt-in](#rose-nhóm-4--chi-phí-hook-opt-in) ≤ +2 ms: quan sát đạt, còn chờ lượt đo độc quyền của chủ dự án. |

**Mục còn chờ:** kiểm tra trực tiếp trên macOS; [SSH báo `No route to host` (mã `255`)](/home/workspace/u2ac-evidence/release-checks/owner/mac-ssh.log). Chủ dự án [miễn thử mất điện thật](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md); khả năng phục hồi trong tình huống đó vẫn chưa được kiểm.

#### Quy kết vòng 2 (sàng lọc, không chấm ngân sách)

[ATTRIBUTION.md](/home/workspace/u2ac-evidence/release-checks/round2/ATTRIBUTION.md) tách nhiễu baseline khỏi thay đổi theo nhóm: bản sao byte-identical của binary đã cài nhưng khác inode tăng **4,54 MB USS** so với lượt lặp đường dẫn cài, trong khi heap gần như không đổi. Trong sàng lọc nguồn, G1–G3 khoảng **99–101 MB USS**; G3→G4 tăng **16,96 MB** (heap native từ **8,11 lên 20,22 MB**), rồi G4→`33fcc8b` giảm **10,18 MB**, phù hợp phép loại bỏ cấp quyền MP3 trước có đối chứng. Phần chênh còn lại nằm ở nhiều loại ánh xạ; chưa quy được nguyên nhân cho phần CPU còn tăng. Không lặp lượt dài G3→G4 vì đã có sàng lọc và phép thử đối chứng cho bước nhảy lịch sử này.

Thử trì hoãn tạo WebView bong bóng không giữ được dư địa lúc rảnh với pack thật: câu chủ động làm nóng bong bóng ngay cả khi không có đầu vào. Không giữ bản thử; gate của riêng bản thử **passed on serial retry**, không phải gate gói cuối. [BUDGETS.md](/home/workspace/u2ac-evidence/release-checks/round2/BUDGETS.md) phân biệt PSS trước/sau G1, PSS bong bóng G2 so với sau G1, PSS Sổ tay đóng G3 so với G1+G2 và phép đo p95 hook G4 (không có ngân sách idle G4) với quy tắc phát hành USS/CPU so với 0.2.0 đã cài.

## Cách đo

1. Khởi chạy app release, chờ ổn định 30 giây, ghi PID gốc và kiểm tra cây bằng `ps` có WebKitWebProcess. Mở cửa sổ dòng tin trong kịch bản có thông báo; ghi rõ cửa sổ đang ẩn hay hiện. Không đo qua Xvfb để kết luận hiệu năng máy thực.
2. Chạy `python3 tools/perf/perf.py tree PID --workload idle --duration 60 --interval 1` (idle, ngưỡng 1%) hoặc `--workload animation` (ngưỡng 5%) ba lần cho mỗi trạng thái: idle không thông báo; animation bình thường và thông báo hiện. RSS là tổng RSS từng tiến trình con đệ quy đang sống, tính MiB (RSS chia 1024), gồm app và WebKitWebProcess của mọi cửa sổ; không phải bộ nhớ vật lý duy nhất vì trang chia sẻ bị đếm nhiều lần. Báo trung bình, min/max mỗi lượt và khoảng giữa ba lượt. So ngưỡng RAM bằng trung bình byte chưa làm tròn với 150.000.000 byte (150 MB thập phân); bằng ngưỡng là không đạt. Số hiển thị MiB không dùng trực tiếp để so ngưỡng.
3. CPU là tổng thời gian CPU user+system của cây chia thời gian thực, một lõi bận = 100%, không chia cho số lõi. Trên Linux script đọc bộ đếm `/proc` theo tick và thời điểm bắt đầu tiến trình; trên macOS dùng độ phân giải thực tế của trường CPU từ `ps` và thời điểm bắt đầu của `ps` (chỉ chính xác tới giây); tiến trình sinh và chết giữa hai mẫu hoặc mất trước mẫu tiếp theo có thể bị bỏ sót. Script cộng sai số một đơn vị bộ đếm cho mỗi vòng đời (hai tick trên Linux vì user và system là hai bộ đếm riêng) tiến trình được quan sát, không cộng lại ở mỗi mẫu; nếu PID gốc đổi vòng đời thì dừng. Trên macOS, PID tái sử dụng trong cùng một giây có thể không phân biệt được; nếu cây biến động nhanh thì không kết luận. Báo khoảng CPU; `CPU_verdict` là đạt nếu cận trên < ngưỡng (1% idle, 5% animation), không đạt nếu cận dưới ≥ ngưỡng, còn lại chưa kết luận. Nếu có tiến trình con thoát hoặc bị thay giữa hai mẫu (`child_exited=true`) thì không bao giờ báo đạt, vì thời gian CPU sau mẫu cuối của nó không đo được. Khoảng này chỉ bao phủ làm tròn bộ đếm, không bao phủ tiến trình bị bỏ sót. Kiểm tra cây; nếu WebKit không còn là con của app hoặc biến động nhanh, phép đo không đủ tin cậy, cần công cụ OS bao quát đầy đủ, không báo đạt. RSS và CPU có thể cao hơn khi cửa sổ notice hiện.
4. Cache lạnh: khởi động app mới sau khi ghi rõ cách làm lạnh cache và giới hạn quyền OS, không khẳng định lạnh nếu không xác minh. Cache nóng: chạy cùng kịch bản một lần rồi đo. Đổi pack nóng: dùng hai pack đã tải, luân phiên ít nhất 30 lần, đo từ thao tác chọn tới khung hình mới thực sự hiển thị; báo p50, p95 (nearest-rank), min/max, số mẫu và sai lệch giữa các lượt. Không tính riêng thời gian menu nếu tiêu chí đo bắt đầu từ thao tác chọn.
5. Độ trễ sự kiện tới khung hình: gửi ít nhất 100 sự kiện hợp lệ luân phiên gây đổi pose, từng sự kiện sau khi trạng thái trước đã ổn định. Mốc đầu là nhận đủ dòng sự kiện hợp lệ tại ingress; mốc cuối là khung hình pose mới **thực sự hiện** trên màn hình.
   - **Giá trị đo được là chỉ số thay thế (proxy):** "từ lúc harness gửi tới lúc khung hình đúng pose đích hiện". Mốc gửi đến trước mốc nhận ở ingress, nên proxy chỉ có thể lớn hơn độ trễ thật (ingress → khung hình). Khung chụp bằng X11 có thể sớm hơn lúc khung thực sự lên màn hình vật lý, nên proxy không chứng minh chỉ tiêu về màn hình vật lý. Kết quả chỉ ghi "proxy < 100 ms" hoặc "proxy ≥ 100 ms", nhãn `observed`; chỉ tiêu Plan §10 ghi "chưa kết luận" trong cả hai trường hợp.
   - **Linux (Xorg, màn hình thật, không Xvfb):** quay vùng nhân vật bằng `ffmpeg -f x11grab -framerate 60 -use_wallclock_as_timestamps 1 -i :0+X,Y -copyts -vsync passthrough` ra định dạng không nén khung, rồi xuất timestamp từng khung (`-f framemd5` hoặc `showinfo`) để kiểm timestamp vẫn là giây epoch. Nếu bị đưa về 0 thì phép đo không hợp lệ. Trước lượt đo, gửi một sự kiện hiệu chỉnh và kiểm mốc gửi với khung đổi đầu tiên chênh nhau trong khoảng 0–1 s; không khớp thì dừng. Harness ghi mốc gửi bằng cùng đồng hồ `CLOCK_REALTIME` mà ffmpeg dùng cho timestamp, đọc ngay trước khi ghi dòng sự kiện. Đây là timebase chung; không dùng monotonic ở bước này vì ffmpeg không ghi theo monotonic. Trước khi đo, chụp một khung tham chiếu cho mỗi pose đích khi đã đứng yên (đặt giảm chuyển động để bỏ animation). Khung hiển thị là khung đầu tiên sau mốc gửi khớp khung tham chiếu của pose đích: sai khác ≤ 2% điểm ảnh của vùng nhân vật. Chỉ dùng cặp pose nguồn/đích mà hai khung tham chiếu khác nhau > 20% điểm ảnh, để pose nguồn không thể khớp nhầm. Ghép theo thứ tự gửi, mỗi cửa sổ 1 s một sự kiện; sự kiện không có khung khớp trong 1 s là bỏ sót và được tính là +∞ khi xếp hạng p95. Ví dụ 94 mẫu nhanh và 6 mẫu bỏ sót trên 100 thì p95 là +∞ và không đạt. Sai số: ±1 khung (16,7 ms) cộng độ trễ chụp của X server (không đo được, ghi là giới hạn). Nếu khoảng hở khung > 50 ms quanh mẫu thì loại mẫu và ghi số mẫu bị loại.
   - **macOS:** chưa có cách căn timestamp của bản quay màn hình với mốc gửi qua SSH, nên p95 trên Mac ghi "chưa đo". Chỉ đo nếu chủ dự án chạy harness và quay trong cùng phiên đăng nhập, bằng công cụ ghi được timestamp đồng hồ thực cho từng khung.
6. Nhật ký chuyển trạng thái liên quan là `STATE <state> source=<source>` và `PACK source=... waiting=...` (còn có `DRAG` và `CLICK`); không chứa mốc ingress, định danh ghép hoặc mốc hiển thị. `python3 tools/perf/perf.py states` đọc stderr qua pipe và ghi mốc monotonic lúc **nhận dòng STATE**, chỉ dùng chẩn đoán; nó không đo event-to-frame. Cần thiết bị đo hoặc instrumentation bổ sung được duyệt sau khi gộp trước khi đo p95; không sửa mã desktop trong T8 này. Không lưu log có nội dung riêng tư.
7. Kiểm thêm ≥10 phiên tổng hợp; kiểm không gọi API/model và không cần mạng ngoài ở chế độ local. Ghi bằng chứng, cách đo, giá trị thật và trường hợp không đạt; không điều chỉnh số để đạt chỉ tiêu.

## Kết quả (05/12/2026)

Máy Linux: Xeon Gold 6230 (20 lõi vật lý, 40 CPU logic), 125 GiB, Ubuntu 22.04.5, GNOME Xorg, NVIDIA RTX A5000, tải nền 18–33 (máy dùng chung). Mac: M1, macOS 15.7.7. Các lượt đo CPU và RSS ban đầu: mỗi lượt 60 s, lấy mẫu mỗi giây; số trong bảng là trung bình của từng lượt, theo thứ tự chạy. Lượt đo PSS lấy mẫu mỗi 5 s (xem mục đổi chỉ tiêu).

| Chỉ số | Mục tiêu | Linux | Mac |
|---|---:|---|---|
| RAM toàn cây, một nhân vật — theo phương pháp ban đầu (RSS cộng dồn) | < 150 MB | **không đạt:** 323,6 MiB (pack thử, rảnh), 327,0 MiB (pack thử, đang chờ duyệt), 334,6 MiB (Rose, gói `rc.3`). Trên cấu hình Linux này, riêng cửa sổ WebKitGTK 4.1 trống đã vượt chỉ tiêu (xem mục đổi chỉ tiêu) | chưa kết luận (xem dưới) |
| RAM toàn cây — chỉ tiêu PSS (đổi ngày 06/12/2026, sau khi đo) | < 150 MB | sau bản giảm RAM: Rose rảnh 138,0 / 138,1 / 139,3 MB **đạt**; Rose đang chờ duyệt 151,5 / 145,8 / 150,9 MB **sát ngưỡng, 2/3 lượt vượt**; pack thử rảnh 136,0–136,1 MB, đang chờ duyệt 137,8–139,1 MB **đạt** | footprint 77 MB trong một lần chụp trên gói thử `rc.4`: dưới 150 MB ở lần chụp đó, không phải kết quả PSS 3 lượt (xem dưới) |
| CPU idle | < 1% một lõi | **đạt:** 0,47 / 0,38 / 0,18% (pack thử, bản build có bản sửa hoạt ảnh, trước khi đóng gói `rc.3`); 0,32% (Rose, gói `rc.3`) | chưa kết luận |
| CPU animation | < 5% một lõi | **đạt:** 2,91 / 3,37 / 3,34% (đang chờ duyệt, dòng tin hiện; cùng bản build). Sau bản giảm RAM: idle 0,35 / 0,37 / 0,33%, animation 3,71 / 3,55 / 3,66% | chưa đo |
| Sự kiện đến khung hình p95 | < 100 ms | **chưa kết luận:** phương pháp đo cho 96/100 lần bỏ sót, p95 = +∞ (xem dưới) | chưa đo |
| Đổi pack cache nóng | < 1 s | chưa đo | chưa đo |
| Phiên đồng thời | ≥ 10 | 12 phiên tổng hợp qua socket thật (test tự động) | 4 phiên Codex thật song song |
| Lời gọi model/API bổ sung; mạng ngoài bắt buộc | 0; 0 | không có mã gọi mạng; app chạy cục bộ, không cần dịch vụ ngoài. Một lần chụp `ss` không thấy kết nối TCP/UDP nào của các tiến trình trong cây app. Chưa theo dõi mạng suốt thời gian chạy | chưa đo |

**Trước bản sửa hoạt ảnh** (`0.2.0-rc.2`, cùng phương pháp): CPU idle 51–53%, khi chờ duyệt 36–53%; bật giảm chuyển động thì idle 0,35–0,43%. Nguyên nhân có thể: pack gán vòng lặp CSS vô hạn (`breathe-soft`, `sway-soft`) cho gần mọi trạng thái, và cửa sổ trong suốt của WebKitGTK vẽ lại toàn bộ ở mỗi khung. Bản sửa: vòng lặp vẽ theo bước, tư thế nghỉ dừng sau 2 chu kỳ. Phần đo trước/sau cho thấy mức cải thiện; nguyên nhân chưa được chứng minh riêng.

**Độ trễ (Linux):** 100 sự kiện xen kẽ hai pose Rose khác nhau 22% điểm ảnh, giảm chuyển động bật, hiệu chỉnh 74 ms (trong khoảng 0–1 s), timestamp ffmpeg là giây epoch. Theo phương pháp (khớp ảnh tham chiếu ≤ 2%): 96/100 bỏ sót, p95 = +∞. Lý do có thể: lỗi bóng ma của WebKitGTK để lại vết ảnh cũ nên khung mới không khớp ảnh tham chiếu ([báo lỗi](../upstream/webkitgtk-transparent-ghost.md)). Phép tính bổ sung **không thuộc phương pháp** (khung đầu tiên khác > 10% so với khung trước khi gửi) cho 0 bỏ sót, p50 21,5 ms, p95 33,0 ms, max 38,0 ms. Phép này không chứng minh khung đó là pose đích. Script đo chưa được review độc lập.

**Mac:** đo cây tiến trình của app được CPU trung bình 0,07–0,40% và RSS trung bình 9–26 MiB mỗi lượt (mẫu đơn lẻ 8,75–32,03 MiB). Không kết luận được, vì trên macOS các tiến trình WebKit (WebContent, GPU, Networking) không thuộc cây tiến trình của app nên script bỏ sót chúng. Lúc đo, màn hình có thể đang khoá (RSS giảm dần giữa các lượt).

## Đổi chỉ tiêu RAM (06/12/2026)

Chỉ tiêu RAM ở trên viết trước khi đo, tính bằng tổng RSS của cây tiến trình. Cách tính này đếm thư viện dùng chung (WebKitGTK, JavaScriptCore, driver đồ hoạ) một lần cho mỗi tiến trình. Trên cấu hình Linux này, ngay cả một cửa sổ WebKitGTK 4.1 trống, không có mã app (chương trình C tối thiểu, 3 lượt × 60 s), đã vượt chỉ tiêu RSS ban đầu: 291,7–293,2 MiB (306–307 MB). Kết quả "không đạt" theo RSS ở bảng trên được giữ nguyên.

Chủ dự án quyết định ngày 06/12/2026: đổi chỉ tiêu RAM sang **tổng PSS** (proportional set size: trang dùng chung được chia đều cho các tiến trình cùng dùng) và cắt giảm bộ nhớ. Đây là thay đổi chỉ tiêu **sau khi đã đo**.

**Cách đo PSS (Linux):** tắt app thật; chạy app với HOME/XDG tạm, chờ 20 s (thêm 10 s sau khi gửi sự kiện nếu đo trạng thái chờ duyệt); kiểm, trong các tệp `/proc/PID/maps` đọc được tại thời điểm ngay trước khi lấy mẫu, không có tiến trình nào khác ánh xạ `libwebkit2gtk-4.1` hoặc `libjavascriptcoregtk-4.1` (nếu có, PSS bị chia nhỏ và kết quả không hợp lệ); lấy `/proc/PID/smaps_rollup` của cả cây mỗi 5 s trong 60 s, 3 lượt; so trung bình với 150.000.000 byte. Trạng thái "chờ duyệt" gồm một phiên đang chạy công cụ và một phiên chờ duyệt, dòng tin hiện. Script đo lưu ngoài repo và chưa được review độc lập.

**Bản giảm RAM:** bộ nhớ đệm pose của overlay giữ tối đa hai mục (trước đây 24; WebKit có thể còn giữ ảnh đã giải mã riêng) và không giải mã sẵn các pose chính khi nạp pack; trên Linux, app đặt `WEBKIT_DISABLE_DMABUF_RENDERER=1` và `JSC_useJIT=false` khi khởi động, trừ khi người dùng đã tự đặt. Thử nghiệm cho thấy chế độ cache tối thiểu của WebKit (`DocumentViewer`) không giảm mà tăng nhẹ, nên không dùng.

| Trường hợp (PSS, MB) | Trước | Sau |
|---|---|---|
| Rose rảnh | 159,7 / 159,8 / 160,2 | 138,0 / 138,1 / 139,3 |
| Rose đang chờ duyệt | 166,8 / 167,9 / 170,1 | 151,5 / 145,8 / 150,9 |
| Pack thử rảnh | 148,9 / 148,2 / 148,7 | 136,1 / 136,1 / 136,0 |
| Pack thử đang chờ duyệt | 150,9 / 150,8 / 150,6 | 139,1 / 137,8 / 138,4 |

**Giới hạn:**
- Rose khi chờ duyệt vẫn sát ngưỡng: ở trạng thái này app giải mã thêm pose "chờ duyệt" riêng của Rose. Pack thử không có pose này nên dùng lại ảnh nghỉ; vì thế số đo của pack thử ở trạng thái chờ duyệt không đại diện cho pack có đủ pose. Bật giảm chuyển động không làm số đo của Rose giảm rõ (143,0–145,5 MiB).
- PSS phụ thuộc kích thước ảnh của pack; chưa có giới hạn ngân sách ảnh cho pack.
- Tắt dmabuf: một cặp ảnh chụp Rose sau nhiều lần đổi pose, trên bản thử nghiệm B, bật và tắt dmabuf: không thấy bóng ma nặng hơn rõ rệt trong cặp ảnh đó (`observed`). Bản cuối chưa được so bằng ảnh theo cách này. Chủ dự án báo đổi pose trên Mac mượt, không chớp trống, trên gói thử `rc.4` có phần giữ hai ảnh (`reported`).
- **Mac:** đo bằng `footprint` của macOS (cùng số "Memory" của Activity Monitor) cho tiến trình app và 4 tiến trình WebKit khởi động cùng giây với app (GPU, Networking, hai WebContent cho cửa sổ nhân vật và dòng tin): tổng 77 MB (app 26, WebContent 20 và 12, GPU 13, Networking 6). Đây là một lần chụp trên gói thử `0.2.0-rc.4` (chỉ có phần giữ hai ảnh), sau khi chủ dự án chạy Claude và Codex; chưa đo 3 lượt × 60 s.


## Rose Nhóm 1 — so sánh lúc rảnh trên X11 (07/12/2026)

So sánh `main` (`15287ee`) với Nhóm 1 (`ae73655`): bản release, một cửa sổ Rose cỡ Vừa, không gửi sự kiện, giảm chuyển động tắt, cửa sổ dòng tin ẩn. Cùng bộ ảnh Rose 512×512 (89 ảnh được dùng trên `main`, 92 ảnh trên Nhóm 1). Máy Linux như trên, màn hình thật `:0`, 1920×1080, 96 DPI, máy chủ không có pin trong `/sys/class/power_supply`; tải nền 1 phút khoảng 16–18 ở đầu/cuối các phép đo. Hai bản dùng HOME/XDG tạm và socket riêng, không làm lạnh cache hệ điều hành. Mỗi bản chờ 30 s sau khi cửa sổ hiện, rồi đo ba lượt 60 s; CPU dùng `perf.py tree` mỗi giây, PSS cộng `smaps_rollup` toàn cây mỗi 5 s.

**Giới hạn của lượt đo này:** không được phép tắt U2AC 0.2.0 đang chạy của chủ dự án; tiến trình đó và cây WebKit của nó cũng ánh xạ thư viện WebKitGTK/JSC. Các trang chia sẻ có thể bị chia PSS sang cây khác. Vì vậy PSS chỉ là số quan sát song song, **không dùng để xác nhận trần +15 MB**. Phải đo lại theo phương pháp PSS ở trên trong phiên riêng do chủ dự án cho phép.

Baseline vẽ Rose bình thường (`perf-main-start.png`); bản Nhóm 1 chỉ vẽ báo lỗi “Không tải được nhân vật” (`perf-g1-start.png`). Do hai bản không chạy cùng tải hiển thị, không dùng chênh lệch CPU hoặc PSS để kết luận đạt. Baseline nhận focus ngoài dự kiến khi hiện; đã trả focus về cửa sổ cũ khi phát hiện trong lượt một. Baseline vì thế cũng không có cùng điều kiện focus ở lượt một. Bản Nhóm 1 không chiếm focus khi hiện.

| Bản | Lượt | PSS, MB thập phân: trung bình (min–max) | CPU, % một lõi: trung bình [khoảng] |
|---|---:|---:|---:|
| `main` (`15287ee`) | 1 | 122,06 (120,63–123,17) | 1,45 [1,35–1,55] |
| `main` (`15287ee`) | 2 | 123,31 (122,31–124,52) | 3,01 [2,91–3,11] |
| `main` (`15287ee`) | 3 | 122,73 (121,69–124,05) | 2,94 [2,84–3,04] |
| Nhóm 1 (`ae73655`) | 1 | 112,59 (112,46–112,73) | 0,58 [0,48–0,68] |
| Nhóm 1 (`ae73655`) | 2 | 112,31 (112,10–112,54) | 0,47 [0,37–0,57] |
| Nhóm 1 (`ae73655`) | 3 | 112,10 (112,10–112,11) | 0,43 [0,33–0,53] |

Trung bình ba lượt: `main` 122,70 MB và 2,47%; Nhóm 1 112,33 MB và 0,49%. Chênh lệch PSS quan sát −10,37 MB không phải kết quả đạt trần, và CPU thấp hơn không chứng minh không có hồi quy. Cây ở cả sáu lượt có tiến trình WebKitWebProcess, không có tiến trình con thoát giữa các mẫu CPU. Dữ liệu gốc: `/tmp/u2ac-live-g1/perf-{main,g1}-*` (ngoài Git).

### Vòng sửa 1: đo lại khi bản Nhóm 1 đã vẽ Rose

Đã đo lại ba lượt 60 s với bản có sửa hiển thị, cùng cỡ Vừa và cấu hình riêng (`perf-r1c-*.{cpu,pss,maps}`). WebKitWebProcess có trong cây; các lần quét trước ba lượt chỉ thấy thư viện WebKitGTK/JSC trong cây thử. Không dừng tiến trình của chủ dự án để tạo điều kiện này. Tuy nhiên log app ghi ba `DRAG result=ok` ngoài kịch bản trong khoảng đo, nên không coi đây là tải idle. Không so các mẫu này với `main` ở bảng trước, vì baseline có WebKit dùng chung và không được đo cùng điều kiện.

| Lượt | PSS, MB thập phân: trung bình (min–max) | CPU, % một lõi: trung bình [khoảng] |
|---|---:|---:|
| 1 | 145,62 (142,99–150,07) | 6,25 [6,15–6,34] |
| 2 | 148,96 (147,19–153,73) | 0,58 [0,48–0,68] |
| 3 | 149,47 (148,87–150,47) | 2,35 [2,25–2,45] |

Không xác nhận trần +15 MB hoặc CPU idle không tăng. Cần phiên X11 dành riêng để lấy lại cả hai tập mẫu sạch sau cùng.

### Vòng sửa 2: baseline sạch, dừng phép so sánh vì có thao tác ngoài kịch bản

Bản release `main` (`15287ee`) được build lại trong thư mục tạm với duy nhất `focusable: false` để không lấy focus khi mở. Cả hai bản vẽ Rose cỡ Vừa ở `(900,390)` trên `:0`, dùng cấu hình riêng và không gửi sự kiện. Lượt đầu phải dừng phía Nhóm 1 do log có `DRAG result=ok` dù harness không gửi chuột. Thử lại với click-through bật ở **cả hai** bản trước 30 s chờ ổn định, cùng phương pháp 60 s như trên.

| `main`, click-through bật | PSS, MB thập phân: trung bình (min–max) | CPU, % một lõi: trung bình [khoảng] |
|---|---:|---:|
| 1 | 142,94 (141,13–144,71) | 1,35 [1,25–1,45] |
| 2 | 145,38 (144,37–146,21) | 1,31 [1,21–1,41] |
| 3 | 146,92 (145,93–147,76) | 1,30 [1,20–1,40] |

Các lượt baseline này không có thao tác app, và lần quét trước mỗi lượt chỉ thấy WebKitGTK/JSC ở cây thử. Ở bản Nhóm 1 đã xác nhận bật click-through, nhưng ngay trước lượt một log lại có `DRAG result=ok`, prefs ghi click-through tắt và cửa sổ đã bám dưới tại `(1600,760)`; harness không yêu cầu các thay đổi đó. Dừng thay vì dùng một lượt đo đã đổi tải. Bằng chứng: `/tmp/u2ac-live-g1/r2-ct-perf.log`, `perf-r2ct-*.{cpu,pss,maps}` và `evidence/r2/perf-interference-{prefs.json,geometry.log}`. **Trần +15 MB và CPU idle không tăng vẫn chưa được đánh giá**; cần phiên riêng không có thao tác để chạy đủ hai bản.

### Vòng sửa 3: phép đo dừng trước mẫu đầu

Thử lại cặp `main`/Nhóm 1 trên `:0` với bus D-Bus riêng không kích hoạt dịch vụ, để icon thử không nhận lệnh từ khay của phiên đang dùng. Bật click-through cho cả hai bằng lệnh kiểm qua socket riêng trước thời gian chờ ổn định. Ngay trong 30 s chờ của baseline, app ghi `DRAG result=ok` và prefs trở về `click_through: false`; harness không gửi chuột hoặc lệnh tắt. Dừng trước mẫu đầu và thoát bản thử, không dùng lượt này để so CPU/PSS. Log và prefs: `/tmp/u2ac-live-g1/r3-perf.log`, `perf-r3-main.log`, `evidence/r3/perf-interference-prefs.json`. Vòng này chưa kết luận được **+15 MB PSS / CPU idle không tăng**.

### Vòng sửa 4: đo lại trên màn hình thật với đầu vào chuột tách khỏi cửa sổ thử

**Tóm tắt lịch sử:** log và mẫu gốc không còn ở các đường dẫn tạm được ghi và không có trong bằng chứng của lần rà soát này. Hai ảnh còn lưu ([`main`](/home/workspace/u2ac-evidence/live-g1/evidence/r4/perf-b-main.png), [Nhóm 1](/home/workspace/u2ac-evidence/live-g1/evidence/r4/perf-b-g1.png)) chỉ cho thấy Rose lúc chụp, không xác minh cách lấy mẫu hay điều kiện cô lập PSS. Thiết lập và các kiểm tra dưới đây là ghi chép của lượt đo, không phải kết quả đã được xác minh lại.

So sánh baseline release `main` (`15287ee`, chỉ đặt `focusable: false` ở cấu hình build kiểm chứng để không lấy focus) với `.deb` release Nhóm 1 (mã `2e92e6d`). Chạy tuần tự trên `DISPLAY=:0`; một Rose cỡ Vừa 320×320 tại `(900,390)`, không bám mép, giảm chuyển động tắt, không gửi sự kiện, không hiện dòng tin. Mỗi bản dùng config/cache riêng, bus D-Bus riêng không kích hoạt dịch vụ; không bật lệnh điều khiển thử qua socket. Harness đặt vùng nhận đầu vào X11 rỗng cho riêng cửa sổ thử của **cả hai** bản, không sửa prefs click-through, để thao tác chuột ngoài kịch bản không đổi tải của Rose. Thấy một cảnh báo GDK ở lúc khởi động baseline, trước khi bắt đầu lấy mẫu (`perf-r4-main.log`); không dùng giai đoạn khởi động làm mẫu.

Sau 30 s chờ, đo PSS của cây qua `smaps_rollup` mỗi 5 s và CPU bằng `perf.py tree` mỗi 1 s, trong 60 s mỗi lượt. Trước và sau mỗi lượt kiểm tra tiến trình ánh xạ WebKitGTK 4.1 / JSC trong `/proc/*/maps` đọc được, cây WebKit, geometry, prefs và log thao tác. Đường dẫn tạm được ghi cho log và mẫu: `/tmp/u2ac-live-g1/perf-r4-*` và `/tmp/u2ac-live-g1/r4-perf.log`.

Chỉ thiết lập vùng nhận chuột rỗng một lần không đủ: baseline vẫn ghi `DRAG result=ok` cuối lượt thứ ba và prefs đổi sang `(1536,745)`. Loại lượt ba và không dùng hai lượt đầu làm tập đối chiếu hoàn chỉnh. Lượt lặp dùng thêm bộ lọc GDK **chỉ trong tiến trình đo** (`r4/idle-gtk.c`, `LD_PRELOAD` giống nhau ở cả hai bản) để bỏ sự kiện phím và chuột/chạm trước khi giao cho GTK. Không sửa binary, không lọc đầu vào của màn hình hay ứng dụng khác. Tập mẫu lặp được ghi với tiền tố `perf-r4b-*`.

| Bản | Lượt | PSS, MB thập phân: trung bình (min–max) | CPU, % một lõi: trung bình [khoảng] |
|---|---:|---:|---:|
| `main` | 1 | 142,95 (141,07–144,63) | 1,08 [0,98–1,18] |
| `main` | 2 | 144,51 (143,64–145,74) | 1,43 [1,33–1,53] |
| `main` | 3 | 143,52 (142,49–145,42) | 0,91 [0,81–1,01] |
| Nhóm 1 | 1 | 143,92 (142,18–145,74) | 2,22 [2,12–2,32] |
| Nhóm 1 | 2 | 145,17 (144,78–146,23) | 1,00 [0,90–1,10] |
| Nhóm 1 | 3 | 146,41 (145,75–147,80) | 0,32 [0,22–0,42] |

Cả sáu lượt có đủ 13 mẫu PSS, WebKitWebProcess ổn định, không tiến trình con nào thoát theo mẫu CPU và không tìm thấy ánh xạ WebKitGTK 4.1/JSC bên ngoài cây trong 12 lần quét trước/sau. Tải nền 1 phút khoảng 29–46. Ảnh idle sau warm-up giống hệt ở hai bản; geometry/prefs không đổi, không có `CLICK`, `DRAG` hay `POSE_MENU`. Bộ lọc đã bỏ 2 lần nhấn chuột ở `main`, 6 ở Nhóm 1. Cả hai bản đều có một cảnh báo `gdk_window_thaw_toplevel_updates` lúc khởi động, trước mẫu đầu; không có lại trong phép đo. Lượt tìm ID lúc khởi động baseline gặp `BadWindow` một lần rồi tìm lại đúng ID trước warm-up; không dùng ID cũ để lấy mẫu.

**PSS: số ghi trong bảng thấp hơn trần +15 MB, chưa xác minh nghiệm thu.** Trung bình 143,66 → 145,17 MB, chênh lệch lịch sử **+1,50 MB** (được báo từ số chưa làm tròn). Bảng đủ để đối chiếu chênh lệch gần đúng, nhưng không xác minh việc lấy mẫu hay cô lập PSS. **CPU không tăng: chưa kết luận.** Trung bình 1,14% → 1,18% (+0,04 điểm phần trăm), hai khoảng sai số bộ đếm trung bình chồng nhau (1,04–1,24% và 1,08–1,28%) và các lượt dao động. Các khoảng này không bao hàm nhiễu tải nền. Số liệu vòng này không xác nhận ngưỡng CPU; xem kết quả kiểm tra phát hành ở đầu tài liệu.

## Rose Nhóm 4 — chi phí hook opt-in

Dùng hai binary `cargo build --locked --release -p u2ac-hook-bridge`: bản
trước Nhóm 4 (`5d092dd`) và bản tích hợp Nhóm 4 (`10869e4`). Chạy trên một
máy với cùng cài đặt, lưu exit code và chỉ ghi số đo, không ghi nội dung:

```sh
python3 tools/perf/hook_extended.py --baseline "$OLD_BIN/u2ac-hook" \
  --candidate "$NEW_BIN/u2ac-hook" --runs 1000
```

Bốn nhóm tải (Claude/Codex × prompt/shell), mỗi nhóm có **1.000 mẫu cho
mỗi bản/chế độ** sau 20 lượt làm nóng: baseline không cờ, bản mới ghi hai
cờ `false`, bản mới ghi hai cờ `true`. Cùng một socket Unix riêng, mỗi
lượt chạy đúng một tiến trình, đo monotonic từ ngay trước launch đến exit
(gồm I/O với hook; kiểm dòng nhận được sau mốc exit). Xen kẽ một đầu vào
ngắn và một đầu vào vượt giới hạn 4 KiB prompt / 1 KiB shell để dùng hết
phần đầu bộ phân loại. Tất cả là dữ liệu tổng hợp. Ngoài lượt đo, kiểm
bản mới khi không có tệp cờ. Thiếu/dư dòng, đổi byte `1.1` (trừ UUID/giờ
mẫu), dữ liệu ngoài hợp đồng hint hoặc tiến trình có log đều làm lệnh thất
bại. p95 là nearest-rank; `on − baseline ≤ 2 ms` cho **từng** nhóm, so
trên số chưa làm tròn.

Lượt quan sát 07/12/2026: Ubuntu 22.04.5, Linux `5.15.0-204-generic`,
Xeon Gold 6230 (40 CPU logic), RAM 125 GiB, Cargo 1.100.1, Python 3.14.8.
Máy dùng chung (load một phút 29,58 → 27,80; có build nền), không cần GUI.

| Provider / đường hook | Baseline p95, ms | Bản mới tắt, ms | Bản mới bật, ms | Bật − baseline, ms |
|---|---:|---:|---:|---:|
| Claude / prompt | 3,550 | 3,692 | 4,162 | +0,612 |
| Claude / shell | 3,670 | 3,722 | 3,717 | +0,047 |
| Codex / prompt | 3,677 | 3,801 | 3,960 | +0,282 |
| Codex / shell | 3,799 | 4,020 | 4,557 | +0,758 |

Lượt trên đủ 12.000 mẫu và cả bốn so sánh đều đạt ngân sách, exit 0.
Lượt lặp sau khi bổ sung kiểm tra trùng khóa JSON (vẫn trên máy dùng chung,
load 25,38 → 28,33) cũng exit 0:

| Provider / đường hook | Baseline p95, ms | Bản mới tắt, ms | Bản mới bật, ms | Bật − baseline, ms |
|---|---:|---:|---:|---:|
| Claude / prompt | 5,615 | 6,042 | 4,512 | −1,103 |
| Claude / shell | 3,984 | 4,145 | 4,710 | +0,726 |
| Codex / prompt | 6,130 | 5,077 | 7,296 | +1,166 |
| Codex / shell | 6,334 | 6,921 | 4,752 | −1,582 |

Chưa phải phiên đo độc quyền: **pending owner** chạy lại cùng lệnh,
không build nền, ghi tải đầu/cuối và phiên bản hai binary. Không dùng
bảng này để kết luận CPU/PSS hay độ trễ khung hình của desktop.

## Rose rig — so sánh với 0.4.0 (12/12/2026)

**Gate bị chặn: CPU quan sát tăng khoảng +25,17 điểm phần trăm, vượt ngân sách +1 điểm; PSS chưa đủ điều kiện nghiệm thu.** Không điều chỉnh mã hay nới ngưỡng. Máy dùng chung, tải nền cao; cần đo lại trong phiên X11 riêng, xác minh rig thực sự đang vẽ và cô lập WebKit/JSC trước khi chốt nghiệm thu. Có thể xem xét giảm nhịp vẽ hoặc số lớp; đổi renderer cần ADR riêng.

- Ubuntu 22.04.5, Xeon Gold 6230, 125 GiB RAM, X11 `:0` 1920×1080, 96 DPI, không có pin trong `/sys/class/power_supply`. Bản release 0.4.0 `main` (`8695468`) build trong worktree và target riêng; bản rig `fd87de3` build release trên nhánh. Hai bản chạy tuần tự, HOME/XDG/socket riêng tại `/tmp`, không làm lạnh cache OS, một Rose 320×320 cỡ Vừa, giảm chuyển động tắt, không gửi sự kiện. Ảnh chụp sau khởi động cho thấy cả hai vẽ Rose; log giữ `idle`, không ghi thao tác. Không xác minh độc lập rig đã thực sự hiển thị thay vì fallback tĩnh, hoặc focus và hình học ổn định suốt phép đo.
- Sau ít nhất 30 s ổn định, ba lượt 60 s mỗi bản. CPU: `python3 tools/perf/perf.py tree PID --workload idle --duration 60 --interval 1`; khoảng là sai số bộ đếm, không bao gồm nhiễu tải. PSS: 13 mẫu mỗi lượt, mỗi 5 s, cộng `smaps_rollup` toàn cây bằng script tạm chưa review. Mỗi cây có app, WebKitNetworkProcess và WebKitWebProcess; `child_exited=false` ở sáu lượt CPU. Cây app thật của chủ máy vẫn chạy và có thể chia trang WebKit/JSC; không quét ánh xạ các tiến trình ngoài cây. Do đó PSS chỉ để quan sát, không xác nhận ngân sách +20 MB. Lượt baseline 3 giảm PSS/RSS mạnh ở cuối dù cây không đổi; chưa xác định nguyên nhân.
- Tải trung bình một phút đầu → cuối: baseline 48,79 → 40,73; rig 43,81 → 39,09. Không cô lập máy. Số dưới là MB thập phân và CPU % một lõi, làm tròn để trình bày.

| Bản | Lượt | PSS MB trung bình (min–max) | CPU % trung bình [khoảng] |
|---|---:|---:|---:|
| 0.4.0 | 1 | 176,95 (171,48–183,94) | 1,41 [1,31–1,51] |
| 0.4.0 | 2 | 172,61 (167,42–175,16) | 0,83 [0,73–0,93] |
| 0.4.0 | 3 | 165,07 (135,97–173,38) | 1,65 [1,55–1,75] |
| Rig | 1 | 188,13 (185,54–190,92) | 25,92 [25,82–26,02] |
| Rig | 2 | 187,64 (185,68–190,39) | 24,91 [24,81–25,01] |
| Rig | 3 | 190,53 (190,34–190,94) | 28,58 [28,48–28,68] |

Trung bình ba lượt: CPU 1,30 → 26,47% (+25,17 điểm, tính từ số `perf.py` in ra); PSS quan sát 171,54 → 188,77 MB (+17,22 MB), **không phải PASS PSS**. Năm ảnh rig `body`, `head`, `eyes-open`, `eyes-half`, `eyes-closed` đều 512×512 RGBA: 5 × 512 × 512 × 4 = 5.242.880 byte = **5 MiB**, dưới 24 MiB; không có clip ảnh bổ sung trong rig. Đây là kích thước pixel giải mã theo định dạng, không phải đo toàn bộ overhead bộ nhớ của WebKit.

Dữ liệu lượt đo, script lấy mẫu, log, ảnh chụp và tải nền: `/tmp/u2ac-task5/` (ngoài Git, có thể bị xóa). Worktree baseline đã gỡ; app thử đã dừng, app thật vẫn chạy. Lần khởi chạy thăm dò đầu trước phép đo khai báo shell sai khiến XDG trỏ tới `/home/goback-server/{config,data,cache,state,runtime}` thay vì `/tmp`; app thử tạo dữ liệu trong các đường dẫn đó, rồi được dừng. Không dùng lượt này trong bảng; các đường dẫn ngoài `/tmp` được giữ nguyên để tránh xóa nhầm dữ liệu.

### Đo lại sau khi giảm nhịp vẽ rig xuống 10 fps (12/12/2026)

**Gate vẫn bị chặn:** CPU idle trung bình **1,62 → 10,83% một lõi, +9,21 điểm phần trăm**, vượt ngân sách **+1 điểm**. Mức tăng quan sát thấp hơn lần đầu (+25,17 điểm), nhưng cả ba cặp đo lại đều vượt ngân sách. Không tinh chỉnh thêm hoặc nới ngưỡng.

- Cùng máy X11 `:0` và bản release đối chứng 0.4.0 build từ worktree riêng của lần đo đầu; ứng viên được build release lại. Mỗi lượt khởi động một Rose cỡ Vừa 320×320, giảm chuyển động tắt, không gửi sự kiện. Chuỗi chạy **0.4.0 → rig** lặp ba lần, mỗi lượt ổn định ít nhất 30 s (quan sát 30,005–30,893 s) rồi lấy mẫu CPU 60 s bằng `perf.py tree` như trên. Mỗi lượt có 56–57 mẫu, đủ 60 s, `child_exited=false`; cây có cả hai tiến trình WebKit và log giữ `idle`. Kích thước, vị trí và trạng thái hiển thị tại hai mốc kiểm tra không đổi; không giám sát focus liên tục.
- Trước khi chạy từng lượt, in và kiểm tra `HOME`, toàn bộ biến đường dẫn XDG, `TMPDIR` và `U2AC_SOCKET` đều ở thư mục lượt đo riêng dưới `/tmp/u2ac-task5b/`; bus phiên cũng tách riêng. Thử khởi động ban đầu thiếu cơ sở dữ liệu MIME nên GTK dừng, loại khỏi bảng; các lượt chính cùng đọc dữ liệu MIME, icon và giao diện hệ thống qua liên kết trong thư mục đo. Chỉ dừng các tiến trình thử; không sửa các thư mục của người dùng hoặc dừng app thật.
- Xác nhận rig đang vẽ: hai ảnh chụp trực tiếp cửa sổ ở lượt rig 1 (`frame-01.png`, `frame-11.png`, cách nhau khoảng 2,51 s trước khi lấy mẫu) cho thấy kính và mặt đổi góc trong khi khung cửa sổ giữ nguyên. Không bật ghi log gỡ lỗi. Ảnh không dùng để xác nhận thời lượng chớp; việc đó được kiểm tra bằng đồng hồ ảo trong test.

| Bản | Cặp | PSS MB trung bình (min–max) | CPU % trung bình [khoảng] | Tải 1 phút (khởi động / trước đo / sau đo) |
|---|---:|---:|---:|---:|
| 0.4.0 | 1 | 180,47 (175,96–183,55) | 1,75 [1,65–1,85] | 38,47 / 35,56 / 33,96 |
| Rig 10 fps | 1 | 195,41 (184,98–199,27) | 10,45 [10,35–10,55] | 33,96 / 38,37 / 36,34 |
| 0.4.0 | 2 | 180,91 (178,37–184,14) | 1,48 [1,38–1,58] | 36,34 / 40,27 / 42,11 |
| Rig 10 fps | 2 | 178,83 (177,05–179,51) | 11,54 [11,44–11,64] | 42,11 / 44,80 / 45,85 |
| 0.4.0 | 3 | 178,55 (176,82–180,31) | 1,63 [1,53–1,73] | 45,85 / 49,02 / 50,58 |
| Rig 10 fps | 3 | 195,38 (194,14–197,42) | 10,49 [10,39–10,59] | 50,58 / 56,62 / 58,22 |

CPU tăng lần lượt +8,70 / +10,06 / +8,86 điểm cho từng cặp. Khoảng CPU chỉ phản ánh sai số bộ đếm; máy vẫn dùng chung và tải tăng về cuối. PSS là tổng toàn cây (`smaps_rollup`, 13 mẫu mỗi 5 s), trung bình khoảng 179,98 → 189,87 MB (+9,90 MB tính trước khi làm tròn), **không phải PASS PSS** vì chưa cô lập ánh xạ WebKit/JSC bên ngoài cây. Kiểm tra lại ảnh trong thư mục release: năm ảnh RGBA 512×512, không có clip bổ sung, tổng **5 MiB** pixel giải mã (ngân sách 24 MiB; không gồm overhead WebKit). Dữ liệu thô, `env` đã kiểm tra, `uptime`, script và ảnh so sánh nằm ở `/tmp/u2ac-task5b/` (có thể bị xóa).

### Rose rig — phân tích chi phí (spike)

**Phần lớn chi phí đến từ đường cập nhật hiển thị, không phải timer và tính pose.** Rig 10 fps tăng **+10,27 điểm CPU** so với 0.4.0 (ngân sách +1); CSS scale liên tục còn đắt hơn (**+40,17 điểm**). Đề xuất bỏ thở liên tục khỏi rig, chỉ chớp và lắc nhẹ khi có dịp, rồi đo cấu hình đó trước khi nghiệm thu. Không đổi mã hoặc ngưỡng trong spike.

Ba vòng xen kẽ V0→V4, mỗi lượt 30 s ổn định và 60 s đo; Rose idle cỡ Vừa (320×320), giảm chuyển động tắt. Kiểm tra snapshot và ảnh trước mỗi lượt để xác nhận đúng pack và đúng kiểu chuyển động. V0 giữ nguyên 0.4.0: `breathe-soft` ở idle chỉ chạy 2 vòng (khoảng 6,8 s), nên ảnh đã tĩnh khi đo. V3 mới là phép thử CSS chạy vô hạn: một keyframe scale dọc `1 → 1,015 → 1`, neo đáy, chu kỳ 4 s. V4 giữ pose trung hòa với **3 lớp chồng từ 5 ảnh rig** (gồm các biến thể mắt).

CPU là % một lõi, PSS là MB thập phân; ô số liệu là trung bình của 3 lượt [thấp nhất–cao nhất]. Δ CPU ghép với V0 trong cùng vòng. Split dùng các mẫu `/proc/<pid>/stat` cùng cửa sổ với `perf.py tree`; PSS cộng toàn cây mỗi 5 s.

| Bản | CPU toàn cây | App chính | WebKit Web | Khác | PSS | Δ CPU (điểm) |
|---|---:|---:|---:|---:|---:|---:|
| V0 — 0.4.0, ảnh tĩnh sau ổn định | 1,44 [1,38–1,53] | 0,43 [0,42–0,43] | 0,96 [0,90–1,05] | 0,06 [0,05–0,07] | 175,68 [172,65–178,01] | — |
| V1 — rig 10 fps | 11,71 [9,85–14,51] | 1,54 [1,35–1,78] | 10,08 [8,38–12,66] | 0,09 [0,07–0,12] | 181,79 [177,10–187,15] | +10,27 [+8,43–+12,98] |
| V2 — timer và pose, không cập nhật DOM sau khung đầu | 2,03 [1,93–2,18] | 0,38 [0,37–0,40] | 1,55 [1,48–1,63] | 0,11 [0,08–0,15] | 182,10 [181,18–183,48] | +0,59 [+0,45–+0,80] |
| V3 — chỉ CSS scale liên tục | 41,62 [40,46–43,42] | 8,15 [7,94–8,55] | 33,36 [32,39–34,75] | 0,11 [0,10–0,12] | 178,47 [176,76–180,94] | +40,17 [+39,08–+41,89] |
| V4 — rig trung hòa, tĩnh | 1,43 [1,41–1,45] | 0,40 [0,38–0,42] | 0,94 [0,93–0,95] | 0,09 [0,08–0,10] | 178,90 [172,12–182,41] | −0,01 [−0,08–+0,03] |

- V2 trừ V4: **+0,60 điểm**, gồm thức timer và tính pose. V1 trừ V2: **+9,68 điểm**, trong đó **+8,53 điểm (~88%)** ở WebKit Web. Phép tách quy chi phí cho đường gọi `rig.show` trở đi, không phân riêng JS trong hàm này với style, paint hay compositing. V3 cho thấy bỏ timer nhưng vẫn cập nhật hình liên tục không giải quyết chi phí trên cấu hình này; chưa thử CSS theo nấc.
- Cùng WebKitGTK/X11: cửa sổ Tauri `transparent: true` (visual 32-bit) nhưng CSS Linux tô nền thân đục. `WEBKIT_DISABLE_DMABUF_RENDERER=1`, `JSC_useJIT=false`; `WEBKIT_DISABLE_COMPOSITING_MODE` không đặt, xác nhận từ môi trường tiến trình con WebKit. Không đo GPU hoặc CPU của Xorg/compositor ngoài cây. Tải máy dùng chung 34,58–56,14; PSS có thể chia trang với tiến trình ngoài cây nên chỉ tham khảo, không xác nhận ngân sách RAM.
