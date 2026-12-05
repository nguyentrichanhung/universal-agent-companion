# U2AC P3 — Gói nhân vật: nhập, đổi, kiểm — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Nhập gói nhân vật từ thư mục và đổi gói ngay trong app, không khởi động lại; gói hỏng hoặc độc hại không thay được gói đang chạy.

**Architecture:** `crates/character-pack` thêm giải mã ảnh có giới hạn và module `install` (chép → kiểm bản chép → đổi tên nguyên tử, khoá, khôi phục khi bị ngắt). App Tauri giữ gói hiện tại trong trạng thái đổi được, dựng menu khay "Nhân vật", mở hộp thoại thư mục từ Rust, phát `u2ac://pack`. Overlay/xem trước nghe sự kiện và giải mã trước khi thay ảnh.

**Tech Stack:** Rust (crate `image` 0.25 chỉ bật `png`,`webp`; `tauri-plugin-dialog` 2), Tauri 2, TypeScript + Vitest.

**Spec:** `docs/superpowers/specs/2026-12-04-u2ac-p3-character-packs-design.md`

## Global Constraints

- Không đổi schema `character-pack.v1`, `pack-view.v1`, `ui-snapshot.v1`, reducer, luật chọn gói khi khởi động (biến môi trường thử nghiệm → `active_pack` → gói đi kèm).
- Giới hạn: 4 MiB/file, 64 MiB/gói, ảnh vuông cạnh ≤ 2048 px, chỉ PNG/WebP, 5 hiệu ứng có sẵn.
- Gói cài vào `<data dir>/characters/<id>/`; `id` khớp `^[a-z0-9-]{1,64}$`; `test-pack` (gói đi kèm) là id dành riêng.
- WebView không có quyền đọc file, mở hộp thoại hay mạng: không thêm permission dialog/fs vào `capabilities/default.json`.
- Văn bản cho người dùng tiếng Việt, không có đường dẫn hay ID kỹ thuật; mã và định danh tiếng Anh.
- Ảnh Rose (`character-pack/`) không vào Git; test tự động chỉ dùng thư mục tạm.
- Mỗi commit qua `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, test của crate bị đổi; TS qua `npm test` và `npm run typecheck`.

## Review Focus

1. **Nhập lại gói cùng `id` khi gói đó đang dùng:** overlay phải hiện ảnh mới, không phải ảnh WebView đã cache (cùng URL). → Task 3: URL ảnh có `?v=<lần nạp>`; test `asset_urls_change_on_each_load`.
2. **Nguồn là chính thư mục đã cài** (người dùng chọn `characters/<id>`): nhập thành công, gói còn nguyên. → Task 2: `install_from_installed_dir_keeps_pack`.
3. **Thư mục nguồn có file thừa** (HTML, CSS, ảnh không dùng, file ẩn — như thư mục `character-pack/` của Rose): chỉ chép file manifest tham chiếu, nhập thành công. → Task 2: `install_copies_only_referenced_files`.
4. **Hai lần nhập chồng nhau** (app và script, hoặc bấm hai lần): lần sau bị từ chối với lý do "đang nhập", không hỏng gì. → Task 2: `concurrent_install_is_refused`.
5. **File nguồn không đọc được giữa chừng:** thư mục tạm bị xoá, gói cũ giữ nguyên. → Task 2: `failed_copy_keeps_old_pack`.

---

### Task 1: Giải mã ảnh thật khi kiểm gói

**Files:**
- Modify: `crates/character-pack/Cargo.toml` (thêm `image = { version = "0.25", default-features = false, features = ["png", "webp"] }`)
- Modify: `crates/character-pack/src/validate.rs` (`validate_image`)
- Test: `crates/character-pack/tests/pack.rs`

**Interfaces:**
- Produces: `validate_dir` từ chối ảnh không giải mã được, lý do `"ảnh không giải mã được"`; hằng `pub const MAX_DECODE_BYTES: u64 = 64 << 20;`.

- [ ] **Step 1: Viết test hỏng** trong `tests/pack.rs`, mỗi test dựng gói tạm từ gói thử nghiệm rồi thay ảnh `idle`:
  - `truncated_png_is_rejected`: giữ 64 byte đầu của PNG hợp lệ (header + IHDR đúng) → `validate_dir` trả `Err`, có lỗi chứa `"ảnh không giải mã được"`.
  - `corrupt_webp_payload_is_rejected`: WebP hợp lệ, ghi đè 32 byte ở giữa phần dữ liệu bằng `0xFF` → `Err`.
  - `webp_bytes_in_png_name_are_rejected`: đặt nội dung WebP vào file `.png` → `Err`.
  - `valid_pack_still_passes`: gói thử nghiệm nguyên vẹn → `Ok`.
- [ ] **Step 2:** `cargo test -p u2ac-character-pack --test pack` → 3 test đầu FAIL.
- [ ] **Step 3: Sửa `validate_image(p: &Path, errors: &mut Vec<PackError>)`**: sau kiểm magic/kích thước hiện có, mở bằng `image::ImageReader::open(p)?.with_guessed_format()`, yêu cầu định dạng đoán ra khớp phần mở rộng (`ImageFormat::Png` cho `.png`, `ImageFormat::WebP` cho `.webp`), đặt `Limits { max_image_width: Some(2048), max_image_height: Some(2048), max_alloc: Some(MAX_DECODE_BYTES) }`, gọi `decode()`. Lỗi → `PackError::File(p, "ảnh không giải mã được".into())`.
- [ ] **Step 4:** `cargo test -p u2ac-character-pack` → PASS (cả test cũ).
- [ ] **Step 5: Commit** `feat(pack): decode every image with bounded limits`

### Task 2: Cài gói nguyên tử, liệt kê, khôi phục; `u2ac-pack install`

**Files:**
- Create: `crates/character-pack/src/install.rs`
- Modify: `crates/character-pack/src/lib.rs` (export), `crates/character-pack/src/bin/u2ac-pack.rs`
- Test: `crates/character-pack/tests/install.rs`

**Interfaces:**
- Consumes: `validate_dir`, `load_manifest`, `PackError` (Task 1).
- Produces:
  - `pub const BUNDLED_ID: &str = "test-pack";`
  - `pub struct PackEntry { pub id: String, pub name: String, pub version: String }`
  - `pub fn install_pack(source: &Path, characters: &Path) -> Result<PackEntry, Vec<PackError>>`
  - `pub fn list_packs(characters: &Path) -> Vec<PackEntry>` — chỉ thư mục con có tên là id hợp lệ, bỏ `.import-*`, `.old-*`, gói không qua `validate_dir`; sắp theo `name` rồi `id`.
  - `pub fn recover(characters: &Path) -> std::io::Result<()>`
  - Lỗi khoá: `PackError::Manifest("đang có một lần nhập gói khác".into())`.
  - CLI: `u2ac-pack install <thư mục> <thư mục characters>` in `Đã cài: <name> <version>`.

Quy trình `install_pack` (spec §5, §6.1):
1. `fs::create_dir_all(characters)`; khoá độc quyền không chờ (`File::try_lock`) trên `characters/.import.lock` (không xoá file khoá); bận → lỗi khoá.
2. `recover(characters)`.
3. Đọc `source/manifest.json` (file thường, không symlink, ≤ 4 MiB) qua `load_manifest`; `id` sai mẫu hoặc bằng `BUNDLED_ID` → `PackError::Manifest("tên gói không hợp lệ hoặc trùng gói đi kèm")`.
4. Tạo `characters/.import-<uuid>/`; chép `manifest.json` và từng `asset` mà manifest tham chiếu (mỗi thành phần đường dẫn không symlink, file thường, ≤ 4 MiB; dừng ở lỗi đầu tiên).
5. `validate_dir(staging)` — kiểm bản chép, không tin nguồn.
6. Nếu `characters/<id>` có: đổi tên thành `.old-<uuid>`; đổi tên staging thành `<id>`; xoá `.old-*`. Lỗi đổi tên lần hai → trả `.old-*` về `<id>`.
7. Mọi lỗi: xoá staging, giữ gói cũ.

`recover`: với mỗi `.old-<x>`: nếu id tương ứng (đọc từ manifest bên trong) không còn thư mục `<id>` → đổi tên `.old-<x>` về `<id>`; còn → xoá `.old-<x>`. Xoá mọi `.import-*`.

- [ ] **Step 1: Viết test hỏng** `tests/install.rs` (thư mục tạm, gói nguồn dựng từ `characters/test-pack` với `id` = `"demo-pack"`):
  - `install_then_list`: cài → `list_packs` trả đúng một `PackEntry { id: "demo-pack", .. }`; `characters/demo-pack/manifest.json` tồn tại; không còn `.import-*`.
  - `install_copies_only_referenced_files`: nguồn thêm `index.html`, `.hidden`, `extra/unused.png` → cài OK, đích không có ba file đó.
  - `install_from_installed_dir_keeps_pack`: cài, rồi cài lại với nguồn là `characters/demo-pack` → OK, `validate_dir` của gói đích OK.
  - `reinstall_same_id_replaces`: cài bản `version` `1.0.0`, rồi bản `2.0.0` → `list_packs` một mục, `version == "2.0.0"`, không còn `.old-*`.
  - `bundled_id_is_refused`: nguồn có `id` `"test-pack"` → `Err`, không tạo thư mục.
  - `broken_source_keeps_old_pack`: cài bản tốt, rồi nhập bản có ảnh `idle` cắt cụt → `Err`; bản tốt còn nguyên, không còn `.import-*`.
  - `failed_copy_keeps_old_pack`: cài bản tốt, nguồn mới có một ảnh `chmod 000` → `Err`; như trên. (Bỏ qua nếu chạy bằng root.)
  - `symlinked_asset_is_refused`: nguồn có ảnh là symlink → `Err`.
  - `concurrent_install_is_refused`: giữ khoá `characters/.import.lock` bằng `File::lock` trong test → `install_pack` trả lỗi chứa `"đang có một lần nhập gói khác"`.
  - `recover_restores_or_drops_old`: dựng tay `characters/.old-a/` (manifest id `demo-pack`, không có `demo-pack/`) → `recover` đổi về `demo-pack/`; dựng `.old-b` khi `demo-pack/` có → bị xoá; `.import-c` → bị xoá.
  - `list_skips_invalid_and_hidden`: thư mục `broken/` (manifest hỏng), `.old-x/`, `Bad_Name/` → không xuất hiện.
- [ ] **Step 2:** `cargo test -p u2ac-character-pack --test install` → FAIL (chưa có module).
- [ ] **Step 3: Viết `install.rs`** theo quy trình trên; `u2ac-pack install` gọi `install_pack` (lỗi in từng dòng ra stderr, exit 1).
- [ ] **Step 4:** `cargo test -p u2ac-character-pack` → PASS.
- [ ] **Step 5: Commit** `feat(pack): atomic install, list and recovery`

### Task 3: App đổi gói không khởi động lại, menu "Nhân vật", nhập qua hộp thoại

**Files:**
- Modify: `apps/desktop/src-tauri/Cargo.toml` (thêm `tauri-plugin-dialog = "2"`)
- Modify: `apps/desktop/src-tauri/src/main.rs` (Shell, `load_pack`, menu, lệnh, plugin)
- Modify: `apps/desktop/src-tauri/src/packs.rs`, `apps/desktop/src-tauri/src/prefs.rs`
- Test: unit test trong `packs.rs`, `prefs.rs`

**Interfaces:**
- Consumes: `install_pack`, `list_packs`, `recover`, `BUNDLED_ID`, `PackEntry` (Task 2).
- Produces (Task 4 dùng):
  - Sự kiện `u2ac://pack`, payload = `PackOutput` (cùng JSON với `get_pack_view`), phát tới mọi cửa sổ sau mỗi lần đổi gói thành công.
  - Lệnh `get_pack_view` trả `PackOutput` của gói hiện tại (bản sao).
  - `asset_url` mỗi lần nạp gói có hậu tố `?v=<n>` (`n` tăng mỗi lần nạp).
- Nội bộ:
  - `packs::user_reasons(errors: &[PackError], max: usize) -> Vec<String>` — tối đa `max` lý do, không đường dẫn, bỏ trùng.
  - `prefs::save_active_pack(path: &Path, id: Option<&str>) -> io::Result<()>` — khoá, đọc, chỉ đổi `active_pack`, ghi nguyên tử (giống `save`). `save` giữ nguyên hành vi không ghi đè `active_pack`.

Hành vi (spec §6.1, §6.2):
- Khởi động: gọi `recover(<data dir>/characters)` trước `load_pack`.
- Menu khay thêm submenu "Nhân vật": mỗi gói của `list_packs` (CheckMenuItem, nhãn = `name`, dấu chọn ở gói đang dùng), mục gói đi kèm (nhãn = tên trong manifest gói đi kèm), dấu phân cách, "Nhập gói…". Dựng lại submenu sau mỗi lần nhập/đổi.
- "Nhập gói…": `app.dialog().file().pick_folder(cb)`; huỷ → không làm gì. Đang nhập → mục bị khoá. Công việc chạy trong `thread::spawn`, không chặn luồng chính.
- Đổi gói (chọn menu hoặc sau khi nhập): `validate_dir` lại gói, cấp `allow_file` cho file của gói, dựng `PackView` với URL mới, thay `Shell.pack`, `save_active_pack`, phát `u2ac://pack`. Lỗi → giữ gói hiện tại, bỏ gói hỏng khỏi menu. Không gọi `forbid_file` cho gói cũ.
- Dòng trạng thái khay nối thêm thông báo gói: thành công `"Đã nhập và chuyển sang <name>"` / `"Đã chuyển sang <name>"`; thất bại `"Không nhập được gói: <lý do 1>; <lý do 2>; <lý do 3>"`.

- [ ] **Step 1: Viết test hỏng:**
  - `packs::tests::user_reasons_hide_paths_and_cap`: 5 lỗi `PackError::File` khác nhau + 1 trùng → 3 chuỗi, không chuỗi nào chứa `/`.
  - `packs::tests::asset_urls_change_on_each_load`: hàm dựng URL `fn versioned(url: &str, n: u64) -> String` cho `"asset://localhost/a.png"`, `1` → `"asset://localhost/a.png?v=1"`; `2` khác `1`.
  - `prefs::tests::save_active_pack_keeps_other_settings`: prefs có `reduced_motion: true`, `scale: 1.5` → `save_active_pack(path, Some("demo-pack"))` → đọc lại: `active_pack == Some("demo-pack")`, hai giá trị kia giữ nguyên.
  - `packs::tests::switch_to_invalid_pack_keeps_current`: hàm thuần `fn switch_target(characters: &Path, id: &str) -> Result<ValidPack, Vec<String>>` với thư mục hỏng → `Err` có lý do; id sai mẫu → `Err`.
- [ ] **Step 2:** `cargo test -p u2ac-desktop` → FAIL.
- [ ] **Step 3: Cài đặt** theo Hành vi; đăng ký `.plugin(tauri_plugin_dialog::init())`; `Shell.pack` thành `Mutex<PackOutput>`; `PackOutput: Clone`.
- [ ] **Step 4:** `cargo test -p u2ac-desktop`, `cargo clippy --workspace --all-targets -- -D warnings` → PASS. Chạy app dưới HOME tạm trên Xorg (`DISPLAY=:0`), nhập gói thử nghiệm đổi id qua hộp thoại, kiểm `prefs.json` có `active_pack` mới, menu có dấu chọn đúng.
- [ ] **Step 5: Commit** `feat(desktop): switch and import character packs from the tray`

### Task 4: Overlay và cửa sổ xem trước theo gói mới

**Files:**
- Modify: `apps/desktop/src/ipc.ts`, `apps/desktop/src/overlay.ts`, `apps/desktop/src/preview.ts`
- Test: `apps/desktop/test/overlay.test.ts`, Create: `apps/desktop/test/preview.test.ts`

**Interfaces:**
- Consumes: sự kiện `u2ac://pack` (payload `PackOutput`), lệnh `get_pack_view` (Task 3).
- Produces: `export async function watchPack(apply: (pack: PackOutput) => void): Promise<void>` trong `ipc.ts`, cùng kiểu `watchPrefs` (nghe trước, lấy giá trị đầu nếu chưa nhận sự kiện).

Hành vi: overlay nhận gói mới → tạo `LruCache` mới (bỏ cache gói cũ), giải mã trước `CORE_STATES` của gói mới, rồi `render()`; ảnh cũ ở lại tới khi ảnh mới của trạng thái hiện tại giải mã xong (luồng hai lớp ảnh hiện có). Ảnh mới hỏng → hành vi P1 (ẩn, huy hiệu lỗi). Xem trước: dựng lại tiêu đề, cảnh báo, lưới pose.

- [ ] **Step 1: Viết test hỏng:**
  - `overlay.test.ts` › `keeps the old pose visible until the new pack's pose decodes`: gói A hiện `idle`; phát `u2ac://pack` với gói B có `decode()` của ảnh `idle` chờ một promise do test giữ → lớp đang hiện vẫn là ảnh A; giải promise → lớp hiện là ảnh B, lớp A ẩn.
  - `overlay.test.ts` › `applies reduced motion to the new pack`: prefs `reduced_motion: true`, đổi gói → lớp hiện có class `anim-none`.
  - `preview.test.ts` › `rebuilds the grid for a new pack`: dựng xem trước với gói A (18 ô), phát gói B tên khác → tiêu đề chứa tên B, lưới vẫn 18 ô, ảnh ô đầu là URL của B.
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3: Cài đặt** `watchPack`; overlay/preview dùng nó thay cho `invoke('get_pack_view')` một lần.
- [ ] **Step 4:** `npm test`, `npm run typecheck` → PASS.
- [ ] **Step 5: Commit** `feat(desktop): overlay and preview follow pack switches`

### Task 5: Script Rose dùng `u2ac-pack install`; quyền art; bảng pose Rose

**Files:**
- Modify: `tools/install-rose-chibi.sh`, `crates/character-pack/tests/installer.rs`
- Modify: `schemas/examples/rose-chibi.manifest.v1.json` (`id` → `"rose-chibi"`, khớp thư mục đã cài từ P1; ảnh trạng thái theo bảng chủ dự án duyệt)
- Modify: `docs/adr/ADR-005-character-format.md` (mục Rủi ro: quyền art)

**Interfaces:**
- Consumes: `u2ac-pack install <src> <characters>` (Task 2).

- [ ] **Step 1: Sửa test** `installer.rs` cho luồng mới: script dựng thư mục tạm (manifest + ảnh tham chiếu như nay), gọi `u2ac-pack install "$tmp" "$data/characters"`, rồi ghi `active_pack = "rose-chibi"`. Giữ các test hiện có (từ chối khi app chạy, khoá, symlink, Darwin HOME tạm); `concurrent_installer_is_refused...` dùng khoá của `u2ac-pack`.
- [ ] **Step 2:** `cargo test -p u2ac-character-pack --test installer` → FAIL.
- [ ] **Step 3: Sửa script:** bỏ phần `mv`/`.old` tự viết, gọi `u2ac-pack install` (hoặc `cargo run ... -- install` khi không có binary); bỏ khoá `.rose-chibi.lock` tự viết.
- [ ] **Step 4:** `cargo test -p u2ac-character-pack` → PASS. Commit `refactor(tools): Rose installer uses u2ac-pack install`.
- [ ] **Step 5: Bảng pose (controller + chủ dự án):** từ `character-pack/assets/generated/` dựng bảng đối chiếu 18 trạng thái → ảnh hiện tại và ảnh đề xuất (ImageMagick `montage`, lưu ngoài repo, `/tmp/u2ac-p3/rose-board.png`); đo đáy alpha (`alpha > 8`) và chiều cao bbox mỗi ảnh, ghi pose lệch đáy > 4% chiều cao canvas so với `idle` (pose ngủ/ngồi ghi chú). Gửi chủ dự án; sửa manifest mẫu theo bảng được duyệt.
- [ ] **Step 6:** ADR-005: thay mục quyền art `unknown` bằng: Rose Chibi do chủ dự án sở hữu, dùng riêng, không phân phối, không vào repo; gói thử nghiệm CC0. Commit `docs: Rose pose mapping and art rights (P3.1, P3.2)`.

### Task 6: Kiểm G3 và báo cáo (controller, chủ dự án có mặt cho Mac)

**Files:**
- Create: `docs/validation/G3_REPORT.md`; Modify: `TASKS.md` (P3.1–P3.3 `done` kèm bằng chứng, G3 `proposed`)

- [ ] **Step 1:** CI Linux + macOS xanh trên đầu nhánh.
- [ ] **Step 2 (Linux Xorg, HOME tạm):** nhập gói thử nghiệm đổi id và Rose; đổi qua lại 20 lần trong khi phát kịch bản mẫu; chụp màn hình vùng nhân vật theo nhịp ≤ 100 ms, không khung nào trong suốt hoàn toàn; nhập lần lượt các gói hỏng của Task 1–2 qua hộp thoại → gói đang chạy không đổi, dòng trạng thái có lý do; bật giảm chuyển động → không ảnh nào có class `anim-*` khác `anim-none` (qua log thử nghiệm); nhập lại Rose khi Rose đang dùng → overlay hiện ảnh mới.
- [ ] **Step 3 (Mac, chủ dự án có mặt):** cài artefact CI vào thư mục tạm, lặp Step 2 phần nhập/đổi/giảm chuyển động; cài lại Rose bằng script với manifest đã duyệt.
- [ ] **Step 4:** Viết `G3_REPORT.md` theo mẫu G1/G2 (nhãn `verified`/`observed`/`untested`, không SHA/ID); review độc lập; commit, push.

## Thứ tự và làn song song

- Làn 1: Task 1 → Task 2 (cùng crate).
- Sau Task 2: Task 3, Task 4, Task 5 (Step 1–4) song song trong ba worktree (khác file; Task 4 chỉ dựa vào Interfaces của Task 3).
- Task 5 Step 5–6 và Task 6 do controller làm cùng chủ dự án.
