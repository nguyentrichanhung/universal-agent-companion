# Rose extended features — release validation

Run date: 2026-12-07. Shared Ubuntu 22.04.5 x86-64 host, Linux
`5.15.0-204-generic`, Xeon Gold 6230 (40 logical CPUs), 125 GiB RAM,
WebKitGTK 4.1 `2.50.4`. Pre-Group-4 baseline `5d092dd`, candidate code
`10869e4` plus Task 12 and the audio URL fix, U2AC `0.2.0`. Desktop smoke
checks used separate HOME/XDG/socket directories, private Xvfb and synthetic
input. No real desktop, account, system packages or user profile changed. Packaging,
wire checks and playback checks have separate results below.

| Check | Result | Evidence / scope |
|---|---|---|
| Gate build, lint và kiểm thử của đợt trước | Đạt | 485 Rust tests (4 designated ignored), 307 workspace Vitest tests, 2 explicit desktop notice tests, 10 voice pytest tests (9 subtests); desktop TypeScript/Vite build and typechecks passed. |
| Missing/truncated capture, exact `1.1` bytes, typed hint allowlist | Pass | `python3 -m unittest discover -s tools/perf -p 'test_hook_extended.py'`; missing/partial socket captures rejected, duplicate keys rejected, p95 boundary tested. |
| Old hook → new app (`1.1`); new hook with missing flags → old app (`1.1`) | Pass (isolated ingress) | Actual binaries, private Unix sockets, desktop ingress status counters. See matrix command below. |
| Both switches enabled, new hook → new app (`1.2`); old app rejects the same `1.2` | Pass (isolated ingress) | New app published true/true from seeded disposable prefs; status incremented on the new app and did not increment on the old app. |
| Restore the old hook (`1.1`); replay `1.0` → new app | Pass (isolated ingress); **pending owner** (provider reinstall) | Switching the emitter back to the compiled old hook incremented the old app's count. New `u2ac-replay` replayed the generated `1.0` fixture to the new app. This did not run `u2ac-setup install` with real providers. |
| Hook performance (12,000 measured calls) | Pass (observed); **pending owner** (exclusive session) | [Workloads, command, p95 and deltas](PERFORMANCE.md#rose-nhóm-4--chi-phí-hook-opt-in). |
| Claude Code thật với hai cờ phân loại bật | **Đạt cho sự kiện, tư thế và thoại chữ** | 3 phiên thoát `0`, 18 sự kiện, 53 ảnh Rose và 13 ảnh lời thoại; [kết quả Claude](ROSE_DIALOGUE.md). Kiểm riêng âm thanh bên dưới. |
| Codex thật, thưởng/huy hiệu và hành vi khi tắt mọi tuỳ chọn | **Chưa kiểm trực tiếp** | Các mục còn lại trong danh sách kiểm tra nhà cung cấp bên dưới. |
| Weather hidden, stale or disabled | Pass (automated); **pending owner** (live) | Rust mock-transport polling, invalidation and stale-ticket tests; targeted private-Xvfb Tauri delivery test passed (main only). Run the live city/visibility checklist below. |
| Weather disabled, app and descendant network trace | Pass (private debug run); **pending owner** (installed release) | Full 600 s trace with WebKit descendants; zero traced Internet-family sockets/addresses. |
| Phụ thuộc gói Ubuntu | **Đạt** (cài bằng apt trong container Ubuntu sạch) | `gstreamer1.0-plugins-good` cung cấp bộ giải mã MP3 và đầu ra PulseAudio. Không cài trên hệ thống của chủ máy. |
| MP3 mono cục bộ và trường hợp thiếu bộ giải mã | **Đạt với WebKitGTK độc lập**; chưa so hai gói trước/sau thay đổi phụ thuộc | MP3 tổng hợp 1 s, 440 Hz, 24 kHz, 48 kb/s phát đến `ended` qua null sink. Khi loại các bộ giải mã MP3 khỏi tiến trình thử, 2 yêu cầu phát chỉ sinh 1 lần báo lỗi từ `createVoicePlayer`. Lượt đầu gặp `NotAllowedError`; cho phép tự phát như Wry thì phép thử chạy được. Đây không phải phép thử qua `asset://` trong gói đã cài. |
| MP3 qua `asset://` với giọng Rose đã duyệt — lịch sử (`bfe17bd`) | **Đạt trên Ubuntu sạch trong Docker** | **25/25** lượt đủ điều kiện phát PCM, gồm 24 lượt chính chia đều giữa «anh» và «chị»; 7 lượt đối chứng không phát clip mới (6 bản thu im lặng hoàn toàn; lượt lặp thăm dò còn đuôi PCM trước sự kiện lặp). Chưa nghe trực tiếp. |
| Thoại và giọng Rose trên gói cuối (`33fcc8b`) | **Đạt trên Ubuntu sạch trong Docker** | Voice ON **24/24**; voice OFF **2/2** hiện chữ, PCM bằng 0 và không mở clip. [Kết quả vòng 2](#phát-âm-thanh-gói-cuối--vòng-2). |
| Build `.app` và cài pack riêng trên macOS (`e85f4de`) | **PASS** | Build arm64, kiểm chữ ký và cài Rose Chibi 0.1.0 trong HOME riêng; fixture qua socket riêng được nhận. [`MACOS.md`](/home/workspace/u2ac-evidence/release-checks/macos/MACOS.md), [`build.log`](/home/workspace/u2ac-evidence/release-checks/macos/build.log), [`prepare.log`](/home/workspace/u2ac-evidence/release-checks/macos/prepare.log). Không thử DMG, công chứng hay nhà cung cấp thật. |
| WKWebView trên macOS, giọng ON (câu xưng anh) | **PASS** cho trình phát; **NOT VERIFIED** tiếng ra loa | Cây trợ năng có câu thoại, điều khiển phát/tạm dừng và đồng hồ phát tiến. Không thu loopback hay đo PCM. [`retina-live.log`](/home/workspace/u2ac-evidence/release-checks/macos/retina-live.log), [`shared-retina2.log`](/home/workspace/u2ac-evidence/release-checks/macos/shared-retina2.log). |
| WKWebView trên macOS, giọng OFF | **PASS** cho giao diện và trạng thái; **NOT VERIFIED** độ im lặng đầu ra | Prefs thử ghi `voice=False`, fixture vẫn hiện thoại chữ, không có điều khiển media trong mẫu. [`voice-setting.log`](/home/workspace/u2ac-evidence/release-checks/macos/voice-setting.log), [`voice-off.log`](/home/workspace/u2ac-evidence/release-checks/macos/voice-off.log). |

Lượt macOS ban đầu ngày 08/12/2026 **FAIL** toàn lượt: Rose bám nhầm mép chung 1×/2× và avatar nằm ngoài cả hai màn khi mở lại ở vị trí đã lưu trên Retina. Xem [`MACOS.md`](/home/workspace/u2ac-evidence/release-checks/macos/MACOS.md) và [chi tiết hai lỗi](ROSE_BODY_EFFECTS.md#kiểm-tra-trực-tiếp-trên-macos--08122026). [Kiểm tra lại sau khi sửa](ROSE_BODY_EFFECTS.md#kiểm-tra-lại-sau-khi-sửa-trên-macos) trên `db89a8d` **PASS** cho hai lỗi cửa sổ; kết quả âm thanh ở trên vẫn thuộc lượt ban đầu.

**Chưa kiểm khả năng phục hồi sau mất điện thật:** chủ dự án miễn phép thử này ([`DECISIONS.md`](/home/workspace/u2ac-evidence/release-checks/owner/DECISIONS.md)).

## Lịch sử: kiểm tra trên Ubuntu sạch — 07/12/2026 (UTC)

Bản `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065`, U2AC `0.2.0` amd64, `.deb` SHA-256 `bafac114b9c72e87f2f17bb92290e366cdd247edb56809d603c2640ca3413802`; cách đóng gói theo CI và log tại [`BUILD.md`](/home/workspace/u2ac-evidence/release-checks/build/BUILD.md). Pack Rose Chibi `0.1.0` dùng thoại đã duyệt từ `1ec72043e94770261d1345398fae98bb0bd73a33` và ảnh thay thế tổng hợp.

Cài bằng `apt-get install -y --no-install-recommends /tmp/u2ac_0.2.0_amd64.deb` trong Docker (Ubuntu 22.04.5 LTS amd64), trước khi thêm bộ công cụ đo; danh sách GStreamer không đổi sau bước đó. Không thấy thiếu thư viện phát MP3. GStreamer mở đúng asset ở **24/24** lượt chính (19 clip từ 13 câu thoại); đo PCM 24 kHz mono trên monitor PulseAudio, RMS **2.020,686–3.586,587**, peak **13.538–19.534** (s16). Lượt thăm dò phát thêm 1 lần. Cả bảy lượt đối chứng đều không mở clip mới: chế độ Im lặng hoặc gửi lặp khi vẫn xử lý, chưa qua khoảng nghỉ. Sáu bản thu im lặng hoàn toàn; riêng `probe/01/repeat` có 367 mẫu PCM khác 0 trong 22,1 ms đầu bản thu, trước sự kiện lặp khoảng 0,4 giây (phần đuôi của clip trước). Không tái hiện lỗi im lặng trước đây; thiếu log cũ để kết luận nguyên nhân. Null sink xác nhận có tín hiệu, không thay thế nghe trực tiếp.

**Hồ sơ lượt chạy gốc, không phải hướng dẫn chạy lại từ đầu.** [`AUDIO.md`](/home/workspace/u2ac-evidence/release-checks/audio/AUDIO.md) lưu các lệnh đã chạy, PCM, RMS/peak từng lượt và log GStreamer. `verify.sh` đọc các tệp `.exit` và kết quả do lượt chạy gốc tạo; không dùng lại các tệp đó để xác minh một lượt mới. `verify.log` của lượt gốc ghi mã `0` và xác nhận không còn tiến trình U2AC của phép thử.

## Phát âm thanh gói cuối — vòng 2

**Đạt (PASS)** trên Ubuntu 22.04 sạch. Đối chứng dương với gói `bfe17bd` phát PCM trước khi thử gói cuối. Gói `33fcc8b` với voice ON phát PCM ở **24/24** lượt đủ điều kiện (**12 anh, 12 chị; 12 câu thoại khác nhau**). Cả hai lượt voice OFF vẫn hiện thoại chữ, PCM bằng 0 và không mở clip. Xác minh qua monitor PulseAudio, không phải qua loa thật hay trên nền tảng khác.

[Báo cáo AUDIO.md](/home/workspace/u2ac-evidence/release-checks/round2/audio/AUDIO.md) liên kết `.deb`, SHA-256, [RMS/peak từng lượt](/home/workspace/u2ac-evidence/release-checks/round2/audio/results.tsv), ảnh voice OFF và log. `.deb` âm thanh có SHA-256 `d5952ee5ffa9c233a29538f19f1473e7fc9d91c78d868ed7e09002beb4fc443b`; nội dung sau giải nén [giống từng byte](/home/workspace/u2ac-evidence/release-checks/round2/audio/compare-perf-payload.log) với gói đo hiệu năng dù mã băm archive khác nhau.

**Gate gói cuối: đạt ngay lượt đầu, không chạy lại tuần tự.** [Log gate âm thanh](/home/workspace/u2ac-evidence/release-checks/round2/audio/gate.log) và [gate build gói đo hiệu năng](/home/workspace/u2ac-evidence/release-checks/round2/BUILD.md) xác nhận build desktop, fmt, Clippy `-D warnings`, kiểm thử Rust workspace, npm, notice và typecheck đạt. Gate **passed on serial retry** của [bản tối ưu thăm dò không giữ lại](/home/workspace/u2ac-evidence/release-checks/round2/ATTRIBUTION.md#optimisation-decision-not-retained) là lượt riêng.

**Gate khi cập nhật tài liệu vòng 2: passed on serial retry.** Build desktop, fmt và Clippy đạt; `cargo test --workspace` chạy song song vấp ngưỡng 150 ms của `stale_socket_fails_open`. Chạy lại Rust workspace với `RUST_TEST_THREADS=1` đạt (494 đạt, 4 bỏ qua), rồi npm (310), notice (1) và typecheck đều đạt. Xem [log lượt đầu](/home/workspace/u2ac-evidence/release-checks/round2/docs-round2-gate.log) và [log chạy lại](/home/workspace/u2ac-evidence/release-checks/round2/docs-round2-gate-serial.log). Đây không phải lượt gate khi build gói cuối.

## Lịch sử: gate của `bfe17bd` — 07/12/2026 (UTC)

Chạy [`gate.sh`](/home/workspace/u2ac-evidence/release-checks/docs/gate.sh) trên `bfe17bda433d0dd15d12d3cd6b8e81e12f23e065` với Node 22.23.3 và Rust 1.100.1. Lượt đầu dừng ở `cargo test --workspace` (mã `101`): `runtime::keyword_cues_expire_on_tick_and_pending_hints_stay_cleared_after_reenable` thất bại tại `runtime.rs:719`. Kiểm thử riêng và lượt chạy lại toàn bộ đều đạt mà không đổi mã nguồn. Lượt cuối thoát `0`: **490 kiểm thử Rust đạt, 4 bỏ qua**, **309 kiểm thử Vitest** và **1 kiểm thử notice** đạt; build, format, Clippy và typecheck đều đạt. Log: [`lượt đầu`](/home/workspace/u2ac-evidence/release-checks/docs/gate.log), [`kiểm tra riêng`](/home/workspace/u2ac-evidence/release-checks/docs/follow-up.log), [`lượt chạy lại`](/home/workspace/u2ac-evidence/release-checks/docs/gate-retry.log).

**Tái diễn trên Xvfb riêng:** cùng kiểm thử Rust thất bại tại `runtime.rs:719` (`cargo test --workspace`, mã `101`) rồi lượt chạy lại đạt (mã `0`) mà không đổi mã nguồn. Nguyên nhân được xác nhận ở vòng 2: kiểm thử trộn thời gian mô phỏng với dấu thời gian nhận sự kiện thực; `33fcc8b` chuyển sang đồng hồ kiểm thử có kiểm soát ([tái hiện và xác minh](/home/workspace/u2ac-evidence/release-checks/round2/CORRECTNESS.md)). Xem [lượt lỗi](/home/workspace/u2ac-evidence/release-checks/docs/rose-xvfb-gate.Sj0wy7.log) và [lượt chạy lại](/home/workspace/u2ac-evidence/release-checks/docs/rose-xvfb-retry.j72Jwk/gate.log).

## Hiệu năng phát hành — 08/12/2026 (UTC+09:00)

**Trước khi sửa (`bfe17bd`): không đạt (FAIL).** Trên Xvfb riêng, ba cặp, cả sáu lượt đo CPU ≥600 giây. So với 0.2.0 đã cài, lúc rảnh USS **+27,96 MB** (trần +15 MB), CPU **+1,3617 điểm phần trăm** (nhiễu baseline 0,2900 điểm); USS khi hiện bong bóng **+28,48 MB** so với 0.2.0 đã cài cùng tải; chỉ là đối chiếu lịch sử, không phải kết luận đặc tả thoại §6. Xem [phép đo ban đầu](PERFORMANCE.md#kiểm-tra-phát-hành--08122026-utc0900).

Đăng ký trước 1.272 đường dẫn MP3 tốn 10,7 MB heap riêng dù tắt giọng; `3e00c1a` chỉ cấp quyền khi cần phát clip. `ea73b99` bỏ các lần gửi phần lẻ độ no và đồng hồ chỉ dùng trong Sổ tay sang WebKit khoảng mỗi giây khi Sổ tay đóng; phép thử có kiểm soát giảm CPU 0,56 điểm phần trăm. Chưa cô lập được phần hồi quy CPU còn lại. Xem [nguyên nhân và bản sửa](PERFORMANCE.md#nguyên-nhân-và-bản-sửa).

**Lượt đo lịch sử sau khi sửa (`bbec487`): không đạt theo ngân sách cũ (FAIL).** Ba cặp xen kẽ cho mỗi phép so sánh, cả 9 lượt đo CPU lúc rảnh ≥600 giây trên Xvfb riêng. So với binary đã cài 0.2.0, USS lúc rảnh **+15,83 MB** (trần +15 MB) và CPU **+0,5100 điểm phần trăm** (nhiễu baseline 0,2433 điểm). Bong bóng so với bản sau Nhóm 1 (`5414954`) cùng tải: **+9,72 MB USS — PASS** (trần +40 MB); PSS quan sát **+10,68 MB**, dưới +40 MB nhưng **chưa xác minh nghiệm thu PSS theo §6** vì cây WebKitGTK 4.1 của chủ dự án vẫn chạy. Xvfb kết xuất phần mềm; không suy rộng CPU sang màn hình thật. Xem [SHA-256, phương pháp và dữ liệu đo lại](PERFORMANCE.md#đo-lại-sau-khi-sửa).

**Gói cuối vòng 2 (`33fcc8b`): đạt (PASS) ngân sách hiệu năng tổng hợp do chủ dự án chốt.** So với 0.2.0 đã cài trên Xvfb riêng, USS lúc rảnh **+15,05 MB** (trần **+20 MB**), CPU **+0,71 điểm phần trăm** (trần **+1,0 điểm**). So tổng hợp vẫn vượt mốc +15 MB và CPU vẫn tăng; [trạng thái theo đặc tả từng nhóm](PERFORMANCE.md#ngân-sách-theo-từng-đặc-tả-rose) không thay đổi.

Bong bóng so với bản sau Nhóm 1 `5414954` cùng tải: **+11,40 MB USS — PASS** (trần +40 MB); PSS quan sát **+12,18 MB**, dưới +40 MB nhưng **chưa xác minh nghiệm thu PSS theo §6** vì cây WebKitGTK 4.1 của chủ dự án vẫn chạy. Kết quả này không xác nhận yêu cầu CPU idle không tăng của §6. Gate gói cuối đạt ngay lượt đầu. Xem [nguồn baseline, quy kết và dữ liệu vòng 2](PERFORMANCE.md#vòng-2-gói-cuối-33fcc8b).

## Reproduce release checks

From a checkout with Node/Rust and project Linux build dependencies. Keep
both builds' binary directories; never replace the test baseline in place.
The archive command avoids changing the branch under test.

```sh
BASE=5d092dd
mkdir -p .qa/rose-old
(git archive "$BASE" | tar -xf - -C .qa/rose-old)
(cd .qa/rose-old && export CARGO_TARGET_DIR="$PWD/target" &&
  npm ci --no-audit --no-fund --loglevel=error && npm run build -w @u2ac/desktop &&
  cargo build --locked --release -p u2ac-hook-bridge -p u2ac-setup -p u2ac-desktop)
export OLD_BIN="$PWD/.qa/rose-old/target/release" NEW_BIN="$PWD/target/release"
export CARGO_TARGET_DIR="$PWD/target"
cargo build --locked --release -p u2ac-hook-bridge -p u2ac-character-pack -p u2ac-setup
for bin in u2ac-hook u2ac-setup u2ac-pack; do
  cp "$NEW_BIN/$bin" "$NEW_BIN/$bin-x86_64-unknown-linux-gnu"
done
npm run tauri -w @u2ac/desktop -- build --bundles deb \
  --config '{"bundle":{"externalBin":["../../../target/release/u2ac-hook","../../../target/release/u2ac-setup","../../../target/release/u2ac-pack"]}}' \
  -- --locked
DEB="$NEW_BIN/bundle/deb/U2AC_0.2.0_amd64.deb"
dpkg-deb -f "$DEB" Package Version Architecture Depends
U2AC_WIRE_OLD="$OLD_BIN" U2AC_WIRE_NEW="$NEW_BIN" dbus-run-session -- xvfb-run -a -n 130 \
  python3 -m unittest discover -s tools/perf -p 'test_hook_extended.py' -v
# Owner: rerun on a quiet, exclusive host without builds or other workload.
python3 tools/perf/hook_extended.py --baseline "$OLD_BIN/u2ac-hook" \
  --candidate "$NEW_BIN/u2ac-hook" --runs 1000
```

The rebuilt `U2AC_0.2.0_amd64.deb` (`u2ac`, `0.2.0`, `amd64`;
SHA-256 `85e080a6d3ef31c1689f5336086a1dea07f3a0095a11cadf7693040df635ff8e`)
reported:

```text
Depends: gstreamer1.0-plugins-good, libayatana-appindicator3-1, libwebkit2gtk-4.1-0, libgtk-3-0
```

`dpkg-deb -x` found the app, hook, setup and pack CLI under `usr/bin` and
`usr/lib/U2AC/gstreamer-1.0/libgsttauriasset.so`. The host's pre-existing
`gstreamer1.0-plugins-good` (`1.20.3-0ubuntu1.12`) exposed `mpg123audiodec`
via `gst-inspect-1.0`; this host already had other decoders and cannot be
used as the dependency-only baseline.

### So sánh hai gói trước/sau thay đổi phụ thuộc (chưa chạy)

Build the pre-dependency `.deb` using the same recipe on `10869e4`, which
already contains the playback code, and save it as `OLD_DEB`. On a clean
Ubuntu 22.04 VM snapshot with a working sound sink, install only the old
package and dependencies, check the fixture, then revert the VM snapshot
and repeat with `DEB`. Record the first actual failure, or note that it
played before the change. Do not preinstall codecs; installing the
inspection tool is a **separate** diagnostic step after the playback test.

```sh
D="$OLD_DEB"  # use D="$DEB" on the reverted candidate VM
sudo apt-get install --no-install-recommends "$D"
dpkg-deb -f "$D" Package Version Architecture Depends
dpkg-query -W 'gstreamer1.0-*' > gst-packages.txt
# After trying playback (install this only for diagnosis):
sudo apt-get install --no-install-recommends gstreamer1.0-tools
gst-inspect-1.0 mpg123audiodec
```

Create and transfer the fixture from the **build machine**, not by adding
FFmpeg to the minimal VM. A normal install uses `gstreamer1.0-plugins-good`
for `mpg123audiodec`; no other decoder dependency was added.

```sh
mkdir -p .qa/audio-fixture
cp -R characters/test-pack/. .qa/audio-fixture/
mkdir -p .qa/audio-fixture/voice/{anh,chi}
ffmpeg -v error -f lavfi -i sine=frequency=440:duration=1 -ar 24000 -ac 1 \
  -c:a libmp3lame -b:a 48k .qa/audio-fixture/voice/anh/tone.mp3
cp .qa/audio-fixture/voice/{anh,chi}/tone.mp3
python3 - <<'PY'
from pathlib import Path
import json
p = Path('.qa/audio-fixture')
m = json.loads((p / 'manifest.json').read_bytes())
m.update(id='audio-fixture', dialogue={'file': 'dialogue.vi.json', 'lang': 'vi'})
(p / 'manifest.json').write_text(json.dumps(m))
(p / 'dialogue.vi.json').write_text(json.dumps({
    'schema_version': '1.0', 'address': {'default': 'anh', 'choices': ['anh', 'chị']},
    'lines': {'work.start': [{'text': 'Thử âm thanh', 'audio': {
        'anh': 'voice/anh/tone.mp3', 'chị': 'voice/chi/tone.mp3'}}],
        'work.success': [{'text': 'Dòng không có âm thanh'}]},
}, ensure_ascii=False))
PY
```

In a disposable desktop account/profile, run
`U2AC_PACK_DIR=/abs/path/to/audio-fixture /usr/bin/u2ac-companion` on Linux
or `U2AC_PACK_DIR=/abs/path/to/audio-fixture /Applications/U2AC.app/Contents/MacOS/u2ac-companion`
on macOS. In the app, accept **Đọc thoại thành tiếng**, set **Nói nhiều**
and use daytime outside quiet hours. From the same isolated environment,
run the matching hook (`/usr/bin/u2ac-hook` on Linux,
`/Applications/U2AC.app/Contents/MacOS/u2ac-hook` on macOS):

```sh
printf '%s\n' '{"hook_event_name":"UserPromptSubmit","session_id":"audio-fixture","prompt":"synthetic"}' \
  | "$HOOK" --provider claude
```

Confirm the text bubble and a single audible tone. Restart or wait out speech
cooldown before retrying. In a throwaway VM copy without an MP3 decoder,
trigger two eligible voiced bubbles; ensure the fixed failure message occurs
only once and the text still shows. The standalone probe here used a
process-only `GST_PLUGIN_SYSTEM_PATH_1_0` and fresh `GST_REGISTRY`, excluding
`libgstmpg123`, `libgstlibav` and `libgstflump3dec`, not package removal.

### Original packaged Linux audio failure (before fix round 1)

Ran the extracted candidate executable under private Xvfb with the synthetic
fixture and voice enabled in the test prefs. The synthetic prompt advanced to
`STATE processing source=live`; the WebKitGTK pipeline requested the versioned
snapshot clip `asset://localhost/…/tone.mp3?v=1`. The bundled `tauriasset`
plugin (`0.0.2-17eb91d+`) decoded the URL to a file path ending in
`tone.mp3?v=1`, and the pipeline failed before playback. A private PulseAudio
sink monitor recorded 152,262 samples, peak 0. The MP3 decoder is present;
adding more decoders cannot fix a nonexistent filename. The package dependency
is still needed, but it does not make this release playable by itself.

Reproduced against the **bundled** plugin outside WebKitGTK, holding the
fixture and decoder constant:

```sh
mkdir -p .qa/deb-audio
dpkg-deb -x "$DEB" .qa/deb-audio
export GST_PLUGIN_PATH="$PWD/.qa/deb-audio/usr/lib/U2AC/gstreamer-1.0"
export GST_REGISTRY="$PWD/.qa/deb-audio/registry.bin"
URI=$(python3 -c 'import sys, urllib.parse; print("asset://localhost/" + urllib.parse.quote(sys.argv[1], safe=""))' \
  "$PWD/.qa/audio-fixture/voice/anh/tone.mp3")
strace -f -e openat gst-launch-1.0 -q uridecodebin "uri=$URI" ! audioconvert ! fakesink
strace -f -e openat gst-launch-1.0 -q uridecodebin "uri=$URI?v=1" ! audioconvert ! fakesink
```

Without the query: `openat(…/tone.mp3)` succeeds, exit 0. With the query:
`openat(…/tone.mp3?v=1) = -1 ENOENT`, exit 255. The follow-up fix omits the
query for voice URLs; each snapshot already has a unique directory. Image
cache-busting and the asset allowlist are unchanged. See the fix-round
results below.

### Danh sách kiểm tra nhà cung cấp và thời tiết

Use a fresh test account with provider access, an isolated profile and a
scratch Git repository. Do not capture raw provider events or paste real
prompts, commands or project paths into evidence. Start the installed app,
then run the installed setup and open each CLI from that profile:

```sh
P=$(mktemp -d)
export HOME="$P/home" XDG_CONFIG_HOME="$P/config" XDG_DATA_HOME="$P/data"
export XDG_CACHE_HOME="$P/cache" XDG_STATE_HOME="$P/state" CODEX_HOME="$P/codex"
export U2AC_SOCKET="$P/socket/ingress.sock"
install -d -m 0700 "$HOME" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME" "$XDG_CACHE_HOME" \
  "$XDG_STATE_HOME" "$CODEX_HOME" "$P/socket" "$P/project"
(cd "$P/project" && git init -q)
u2ac-companion &
u2ac-setup install
u2ac-setup status
# Separate interactive sessions from "$P/project", with disposable logins:
(cd "$P/project" && claude)
(cd "$P/project" && codex)  # use /hooks and approve the U2AC hooks
```

1. Verify defaults off and Cancel has no effect. Enable both hook switches
   individually and read their first-enable notices. Submit `cảm ơn`, `lỗi`,
   `deploy` in each CLI; have each run `git diff` and `docker ps` in the
   scratch project (the Docker check can fail if no test daemon is available;
   observe start independently from command outcome). Note poses/speech and
   that a thanks prompt awards progress once, not once per keyword.
2. Enable weather and search `Hà Nội` in Sổ tay; select the intended result.
   Check only the visible character effects, never over the badge. Hide and
   show, switch city while a forecast is pending, then disable/close while
   a search is pending. No stale result or effect should reappear.
3. Disable all four; retry and check pre-feature poses/presentation, no
   keyword reward, weather or voice, with basic events still accepted.
4. Exit the new app, clean stale flags if present and run
   `"$OLD_BIN/u2ac-setup" install` per [rollback instructions](../INSTALL.md).
   Launch `"$OLD_BIN/u2ac-companion"` and repeat a synthetic prompt in each
   provider; `"$OLD_BIN/u2ac-setup" status` should show activity again.

Local off-state evidence: debug candidate under Xvfb with a new profile and
no provider processes connecting to it. `timeout 600s strace -f` returned
124. `ps` confirmed `WebKitNetworkPr` and `WebKitWebProces` children;
2,572 trace lines contained no `AF_INET`/`AF_INET6` socket/address, only
local IPC among the address-bearing network calls. A mid-run `ss -tuapn`
snapshot had no TCP/UDP row matching the app or WebKit. This is not a
trace of the system-installed release.

For the disabled-weather test use a **new** profile (same setup of HOME/XDG
and private socket, no providers needed). Trace the release app and all
children for ten minutes; `124` is the normal timeout exit. Take `ss`
snapshots while the trace is running, matching only app and WebKit PIDs
identified via `ps`; system/portal processes outside the traced tree are
not evidence about the app.

```sh
timeout 600s strace -f -e trace=connect,sendto,sendmsg,socket \
  -o "$P/extended-off.trace" /usr/bin/u2ac-companion
# In a second terminal during the run:
ss -tuapn
# After timeout, inspect any Internet address families (including DNS):
grep -nE 'sa_family=AF_INET6?|socket\(AF_INET6?' "$P/extended-off.trace"
```

Record Internet destinations if any; distinguish Unix IPC/X11/D-Bus from
Internet connections. Keep raw traces outside Git and use only disposable
synthetic sessions.

## Approved Rose audition

Rose uses the **approved clone of the OmniVoice main voice** (voice ID 3),
not a designed voice. The owner is responsible for distribution rights for
the reference voice. The reference audio and transcript are not in Git;
only the generated clips are present (asset commit `1ec7204`).

Cài gói và đo tín hiệu trên Ubuntu sạch đã đạt; **còn chờ nghe trực tiếp và kiểm tra giao diện**. Trong hồ sơ thử mới, đóng ứng dụng, cài ảnh đã duyệt bằng `u2ac-pack` cùng bản phát hành rồi mở ứng dụng đã cài:

```sh
PATH="/usr/bin:$PATH" sh tools/install-rose-chibi.sh /absolute/path/to/approved-rose-art
/usr/bin/u2ac-companion
```

Confirm the installed pack reports Rose Chibi `0.1.0`. Enable voice from
Sổ tay and set volume to 60%, then compare a lower value and 0%. In normal
live sessions (not preview/demo), hear at least five distinct lines across
both `anh` and `chị`. Record result and selected addresses in order. Verify
one utterance at a time; interruption, hide, **Im lặng**, click-through
and voice off silence the player. Check **Ít nói** separately: the dialogue
spec defines it as reduced cadence, not mute; the extended voice spec names
**Im lặng** for suppression. For a line with no audio, also run the
synthetic fixture and accept a `work.success` text bubble without a clip;
missing audio must not suppress the text.

### Original post-gate observation (2026-12-07)

The rebuilt `u2ac` `0.2.0` amd64 artifact was extracted, not installed into
Ubuntu. Using its `u2ac-pack`, installed Rose Chibi `0.1.0` into a disposable
data directory with synthetic 512×512 art in place of the private images.
The installer accepted the versioned manifest and all 1,272 approved clips.
Five installed `work.start` clip selections decoded end-to-end (`ffmpeg -v
error -xerror -i CLIP -f null -`); that checks media bytes, not audition:

| Selected line | Address | File decode | Human audition |
|---|---|---|---|
| `work.start` #1 | anh | Pass | Not heard |
| `work.start` #2 | chị | Pass | Not heard |
| `work.start` #3 | anh | Pass | Not heard |
| `work.start` #4 | chị | Pass | Not heard |
| `work.start` #5 | anh | Pass | Not heard |

In the extracted release app under private Xvfb, the installed Rose pack was
loaded and a synthetic work start made the player request an approved `anh`
clip. The same versioned-asset pipeline failure occurred and the private
sink recorded 152,268 samples, peak 0. No successful five-line audition,
volume check or silence/lifecycle check can be claimed from a silent run.
This was the pre-fix result. No reference recording or transcript was
accessed for these checks.

### Fix round 1: packaged playback retest (2026-12-07)

Rebuilt and extracted `U2AC_0.2.0_amd64.deb`; `dpkg-deb -f` still lists
`gstreamer1.0-plugins-good`. Ran its `u2ac-companion` and `u2ac-hook` in
private profiles under Xvfb with consent and daytime set. For each
synthetic `UserPromptSubmit`, checked the `GST_DEBUG` player log for one
query-free `asset://` media load, and captured the private PulseAudio null
sink monitor as 24 kHz mono signed 16-bit PCM. The recorded repeats were:

| Condition | Asset outcome | Private PCM capture |
|---|---|---|
| Original 440 Hz fixture, pre-fix URL with query | `Resource not found` | 152,244 samples, peak **0** |
| Query-free post-fix attempts, including a tag-free variant | File opened | Silence (peak **0**); per-attempt sample counts not recorded here |
| Query-free retry, original MP3, detailed GStreamer tracing | File opened, no file-open error | 229,274 samples, peak **2,343** |
| Separate query-free process with decoder rank selecting `mpg123audiodec` | Same fixture played | Peak **2,342** |

Đây là kết quả lịch sử trên máy dùng chung. Lượt có trace và việc đổi thứ tự bộ giải mã không giải thích được lỗi im lặng. Kiểm tra phát hành trên Ubuntu sạch trong Docker ở trên không tái hiện lỗi; không đủ log cũ để kết luận nguyên nhân từng lượt.

The rebuilt `u2ac-pack` also installed the full Rose Chibi `0.1.0` pack
into a private data directory. The release app selected it from prefs and
played an `anh` greeting (peak 13,349). For deterministic coverage, five
disposable copies of the pack each kept one original `work.start` line,
without changing its MP3s. The extracted release loaded one clip per
prompt:

| Line | Address | Peak (60%) |
|---|---|---:|
| `work.start` #1 | anh | 15,916 |
| `work.start` #2 | chị | 15,981 |
| `work.start` #3 | anh | 10,731 |
| `work.start` #4 | chị | 11,018 |
| `work.start` #5 | anh | 13,541 |

On repeat with the same #1 clip, peak was 15,943 at 60%, 5,305 at 20%
and 0 at 0%. Starting in **Im lặng** produced no media load and peak 0.
Activating **Im lặng**, turning voice off from the tray, enabling
click-through, closing the avatar window, and interrupting with demo mode
each stopped an active clip. The monitor was silent from one second after
each action, with no second clip load. With voice disabled from startup,
the text bubble still appeared and no media loaded. A fixture line with
no clip also showed a bubble with voice enabled and no media load.
**Ít nói** still played the immediate `work.start` cue, as expected for reduced cadence
rather than mute. The workspace gate also covers playback acknowledgement
and keyed bubble-close handling.

Các số trên thuộc bản giải nén. Lượt cài trên Ubuntu sạch trong Docker được ghi riêng ở đầu tài liệu; nghe trực tiếp và so hai gói trước/sau thay đổi phụ thuộc vẫn chưa thực hiện. Kết quả trình phát WKWebView trên macOS được ghi riêng ở đầu tài liệu.
