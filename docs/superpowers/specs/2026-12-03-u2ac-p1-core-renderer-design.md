# U2AC P1 — Core & renderer: thiết kế

Ngày 2026-12-03. Nhánh `u2ac/p1` tách từ `u2ac/phase0` (G0 đã duyệt). Nguồn yêu cầu: Plan v0.1 §4–§7, §9 (P1, G1), §10; ADR-001…005 (ACCEPTED); TASKS.md (P1.1–P1.5).

## 1. Mục đích

Biến bằng chứng spike của Phase 0 thành lõi thật mà các phase sau xây lên. Đây là những phần P2–P4 sẽ dùng, không phải viết lại:
- contract sự kiện,
- reducer có thẩm quyền,
- ingress,
- renderer,
- định dạng pack.

**Điều kiện G1 (Plan §9):**
- Contract test chạy đạt trên Rust và TypeScript, dùng chung một bộ fixture.
- Nhân vật hiển thị và đổi pose được mà không cần agent nào chạy.

**Thành công nhìn từ người dùng:**
- Mở app thì thấy Rose Chibi đứng trên desktop (Linux và Mac).
- Mở cửa sổ Xem trước từ tray/menu bar, bấm vào từng trạng thái để xem pose.
- Chạy kịch bản mẫu để thấy nhân vật đi qua một vòng làm việc đầy đủ. Kịch bản đi qua reducer thật, không đi đường tắt.
- Hook của Phase 0 (đã cài trong các project thử) vẫn đẩy được sự kiện vào app. Hook vẫn là bản spike; installer thuộc P2.

## 2. Mục tiêu, ngoài phạm vi, phản mục tiêu

**Trong P1:**
1. Tái cấu trúc repo theo phương án B: upstream vào `legacy/`.
2. Crate Rust: `event-protocol`, `companion-core`, `character-pack`, `hook-bridge`.
3. App desktop Tauri 2 (`apps/desktop`): ingress, IPC, tray/menu bar, overlay, cửa sổ Xem trước.
4. Gói TS `character-engine`: logic trình bày thuần, kiểm bằng Vitest.
5. Pack thử nghiệm tự tạo, commit được.
6. Script chuyển Rose Chibi sang pack v1 ở máy người dùng.
7. CI Linux + macOS.
8. Bằng chứng G1.

**Ngoài P1 (thuộc phase khác):**
- Installer/uninstaller hook và health check sau cài (P2).
- Nối thật hai CLI end-to-end và ma trận phiên bản (P2).
- Import/đổi pack qua giao diện (P3).
- Chọn phiên, chế độ nhiều nhân vật, cài đặt đầy đủ (P4).
- Đóng gói, ký/notarize (P4).
- Remote, MCP (P5).

**Phản mục tiêu (dù chạy được vẫn coi là hỏng):**
- Renderer nhận bất kỳ dữ liệu provider nào ngoài trạng thái trình bày.
- Có hai reducer: TypeScript tự suy vòng đời.
- Hiển thị `completed` hay "đã duyệt" khi không quan sát được sự kiện tương ứng.
- App lỗi làm hook hoặc agent chậm hay hỏng.
- Ảnh Rose Chibi lọt vào Git.

## 3. Ràng buộc

- Stack theo ADR-001 (ACCEPTED): Tauri 2.13, Rust stable, TypeScript + Vite + Vitest. Không thêm framework UI; dùng DOM thuần như Plan §4.2.
- macOS bắt buộc `acceptFirstMouse: true` và `macOSPrivateApi` (đã kiểm ở G0).
- Socket mặc định:
  - Linux: `$XDG_RUNTIME_DIR/u2ac/ingress.sock`.
  - macOS: `<confstr user temp>/u2ac/ingress.sock`.
  - `U2AC_SOCKET` chỉ dùng cho test.
  - Thư mục 0700, socket 0600.
- Event v1 giữ nguyên (`host_id` = `local`, ID băm, allowlist `payload.tool_category`). P1 không đổi schema event; mọi thay đổi phải qua ADR.
- Không lưu raw payload, không telemetry, không mạng.
- `character-pack/` và mọi ảnh Rose Chibi nằm ngoài Git. Repo public.

## 4. Cách làm đã chọn

**Bố cục repo — phương án B (người dùng chọn):**
- Chuyển toàn bộ gói npm upstream vào `legacy/`: `assets/ lib/ scripts/ test/ tools/ package.json README* CHANGELOG.md cordis.patch.yml`.
- Gốc repo chỉ còn U2AC. Giữ `LICENSE` MIT gốc và thêm `THIRD_PARTY_NOTICES.md` cho phần CSS/logic port từ upstream.
- Xoá workflow npm/badges của upstream. Gói npm `dsh-whale-musume` không phát hành từ repo này nữa.
- Các phương án đã loại:
  - A, song song: repo có hai sản phẩm, CI lẫn lộn.
  - C, repo mới: mất lịch sử G0.

**TypeScript và contract (đề xuất của tôi):**
- TypeScript **không** đọc event.
- Rust reducer xuất một `UiSnapshot` đã gọn. TS chỉ biến snapshot thành pose và animation.
- Contract chung gồm hai schema:
  - `schemas/ui-snapshot.v1.schema.json` (mới);
  - `schemas/character-pack.v1.schema.json`.
- Fixture "vàng" do Rust sinh, commit vào repo, rồi TS kiểm trên chính các file đó.
- Hai phương án đã loại:
  - Sinh kiểu TS từ schema event: kéo dữ liệu provider sang phía renderer, trái nguyên tắc §4.1.
  - Reducer TS song song: ADR-003 cấm.

## 5. Bố cục đích

```text
apps/desktop/
  src-tauri/        # Tauri: main, ingress, ipc, tray, windows, prefs
  src/              # overlay.ts, preview.ts, style.css (Vite)
crates/
  event-protocol/   # AgentEvent, validate, normalize (từ spike)
  companion-core/   # Sessions, reducer, aggregate, stale, UiSnapshot
  character-pack/   # manifest v1, validate pack dir, giới hạn, fallback chain
  hook-bridge/      # u2ac-hook, u2ac-replay, u2ac-listen (từ spike, giữ hành vi)
packages/
  character-engine/ # TS thuần: snapshot + pack → pose/animation, timing
characters/test-pack/  # pack thử nghiệm tự vẽ (SVG→PNG), commit được
schemas/  fixtures/  docs/  legacy/  tools/
```

- Cargo workspace ở gốc; npm workspaces ở gốc với `apps/desktop` và `packages/character-engine`.
- Xoá `spikes/` sau khi port xong. Lịch sử Git giữ bản cũ.
- `tools/install-rose-chibi.sh` copy ảnh được tham chiếu từ `character-pack/` (ngoài Git) vào thư mục dữ liệu người dùng, kèm manifest v1 đã commit (`schemas/examples/rose-chibi.manifest.v1.json`). Script không commit ảnh.

## 6. Thiết kế từng phần

### 6.1 `event-protocol`
- Port nguyên `event.rs`, `validate`, `normalize.rs` và test từ spike.
- Thêm test chạy mọi fixture thật trong `fixtures/` qua `validate`.

### 6.2 `companion-core` — reducer có thẩm quyền
Đầu vào: `AgentEvent` đã validate, kèm `ingest_ms`. Đầu ra: `UiSnapshot`.

Trạng thái giữ theo khóa phiên `(provider, host_id, session_id)`:
- lượt đang chạy;
- các tool đang chạy, theo `tool_call_id`;
- các approval đang chờ, kể cả loại chưa gắn được vào tool;
- thời điểm quan sát cuối;
- trạng thái kết thúc gần nhất (`completed`/`failed`/`interrupted`) cùng thời điểm.

**Quy tắc** (giữ các quy tắc G0 và test hiện có, thêm phần sau):
- **Dedup:** giữ 1 024 `event_id` gần nhất; event trùng bị bỏ.
- **Ingress queue:** tối đa 256, đầy thì bỏ event cũ nhất và tăng bộ đếm `dropped`.
- **Phiên stale:** không có event 10 phút (hằng số, test được bằng đồng hồ giả) thì phiên thành `unknown`. Chỉ hiện `unknown` khi phiên còn hoạt động dở; phiên đã idle thì chỉ bị bỏ khỏi danh sách.
- **Hiệu ứng kết thúc:** `completed` 2 s, `error` 4 s, `interrupted` 2 s, sau đó trở về `idle` nếu không còn việc.
- **Ngủ:** không có phiên nào hoạt động trong 10 phút thì `sleeping`.
- **Mất kết nối:** ingress không bind được, hoặc sau khi đã chạy thì bị lỗi, sinh `disconnected` ở cấp app. Đây không phải trạng thái phiên.
- **Phục hồi** *(quyết định của tôi)*:
  - Khi ingress lỗi, app thử bind lại mỗi 5 s và không cần khởi động lại.
  - Trạng thái phiên trong bộ nhớ được giữ trong lúc ingress lỗi.
  - P1 không lưu phiên xuống đĩa. Sau khi khởi động lại app, mọi phiên biến mất cho tới event kế tiếp; một approval đang chờ từ trước sẽ không hiện cho tới khi agent gửi event mới.
  - Phục hồi đầy đủ sau khởi động lại thuộc P4.2.
- **Gộp nhiều phiên (một nhân vật):**
  - Ưu tiên: approval chờ > lỗi đang hiển thị > tool đang chạy > đang xử lý > hiệu ứng kết thúc > idle/sleeping.
  - Hòa: phiên có lần quan sát mới nhất thắng; nếu vẫn hòa thì so khóa phiên theo thứ tự từ điển.
  - Từ 2 phiên đang chạy trở lên, snapshot có `active_sessions` ≥ 2. Renderer có thể dùng `multi_agent` nếu pack có pose đó.
- Không bao giờ suy ra `approval.resolved` hay thành công.
- **Event không chỉ rõ lượt hay tool** *(quyết định của tôi)*:
  - `turn.completed/failed/interrupted` không có `turn_id`: đóng lượt đang mở của **chính phiên đó**. Mỗi phiên chỉ có một lượt mở; event của một phiên đến theo thứ tự trên kết nối của nó.
  - Có `turn_id` mà không khớp lượt đang mở: bỏ qua, để event cũ không xoá việc mới.
  - `subagent.started/ended`: chỉ tăng/giảm bộ đếm con (không xuống dưới 0). Không bao giờ kết thúc lượt hay tool. Bộ đếm > 0 và không có tool đang chạy thì `working`.

**`UiSnapshot` v1** (JSON, có schema):

```json
{ "schema_version": "1.0", "state": "coding", "active_sessions": 1,
  "pending_approvals": 0, "connection": "listening",
  "transient_until_ms": null, "seq": 42 }
```

- `state` là một trong 18 trạng thái trình bày của Phase 0.
- `connection` là một trong `listening`, `disconnected`, `error`.
- `seq` tăng đơn điệu, để renderer bỏ snapshot đến trễ.
- Snapshot không có ID, provider, tên phiên hay thời gian nguồn.

**Fixture vàng:** `fixtures/golden/*.jsonl` gồm các cặp (event, snapshot sau event). Nguồn:
- 4 fixture thật từ G0;
- kịch bản tổng hợp cho từng quy tắc: song song, lồng, trùng, sai thứ tự, thiếu ID, approval, ngắt, stale, sleep, gộp hai provider.

Rust sinh và kiểm các file này (`cargo test` báo lỗi nếu lệch). Có lệnh `UPDATE_GOLDEN=1` để ghi lại; mọi thay đổi phải đi qua review.

### 6.3 `character-pack`
- Manifest v1 giữ schema G0 (bắt buộc `idle`, fallback là `idle`, canvas vuông). Bổ sung:
  - `parents`: cây ngữ nghĩa mặc định do code định nghĩa, ví dụ `coding/reading/searching/terminal/testing → working → processing → idle` và `planning → processing`. Pack có thể chỉ định parent riêng nhưng không được tạo vòng.
  - Animation giữ đúng tên của schema v1 G0: `none`, `breathe-soft`, `sway-soft`, `hop-soft`, `react-soft`. Manifest Rose Chibi đã commit vẫn hợp lệ, không cần đổi. Muốn thêm animation thì thêm vào enum; đây là thay đổi tương thích ngược.
- **Kiểm thư mục pack:**
  - Đường dẫn: tương đối, không `..`, không symlink, không file ẩn.
  - Định dạng: chỉ PNG và WebP, nhận diện theo chữ ký file.
  - Kích thước: ≤ 4 MiB mỗi file, ≤ 64 MiB tổng; kích thước ảnh ≤ 2 048 px, đúng tỉ lệ canvas.
  - Không chấp nhận HTML/JS/CSS hay URL.
- Lệnh `u2ac-pack validate <dir>` in lỗi bằng tiếng Việt.
- Pack hợp lệ thì trả về `PackView` gửi cho TS: đường dẫn asset đã resolve, animation, anchor, và chuỗi fallback đã tính sẵn. TS không tự tính fallback.
- **Chọn pack khi khởi động:**
  1. `U2AC_PACK_DIR`, chỉ dùng cho dev và test;
  2. pack có tên trong prefs `active_pack`, nằm ở `<data dir>/characters/<id>/` (thư mục thật, không symlink); script Rose Chibi ghi `active_pack = "rose-chibi"`;
  3. pack thử nghiệm đóng gói kèm app.

  Pack nào không hợp lệ thì ghi lý do và chuyển sang lựa chọn kế tiếp. App không bao giờ crash vì pack.

### 6.4 `hook-bridge`
- Hook đã cài ở G0 trỏ tới bản copy ngoài repo: `/tmp/u2ac-p0/bin/` trên Linux, `~/u2ac-spike/bin/` trên Mac. Xoá `spikes/` không ảnh hưởng chúng. Smoke test G1 dùng binary build từ `crates/hook-bridge`, copy đè vào đúng đường dẫn đó và đối chiếu bằng `cmp`.
- Chuyển nguyên hành vi đã kiểm ở G0, gồm fail-open, deadline, kiểm socket/thư mục và capture 0600, sang crate dùng `event-protocol`. Hành vi không đổi.
- Test G0 đi theo crate.

### 6.5 App desktop (`apps/desktop`)
**Ingress:**
- Bind socket mặc định.
- Kiểm peer cùng uid: `SO_PEERCRED` trên Linux, `getpeereid` trên macOS.
- Tối đa 16 kết nối đồng thời; mỗi kết nối có deadline 5 s; mỗi dòng tối đa 64 KiB.
- Validate rồi đưa event vào queue → reducer.
- Socket hoặc thư mục sai quyền:
  - Không panic.
  - `connection = error`; tray hiện "Không mở được cổng sự kiện" kèm lý do ngắn.
  - App vẫn chạy để xem trước được.

**IPC tới WebView:**
- Event `u2ac://snapshot` mang `UiSnapshot`.
- Lệnh `get_snapshot`, `get_pack_view`.
- Lệnh dành cho cửa sổ Xem trước:
  - `preview_pose(state, ms)`: ghi đè trình bày, tối đa 10 s, không che approval/lỗi đang có.
  - `play_demo()`: phát kịch bản tổng hợp tích hợp sẵn qua một **reducer riêng** (cùng code, khác instance). Nó không bao giờ trộn vào phiên thật hay `active_sessions`.
  - **Quy tắc hiển thị khi xem trước/demo** *(quyết định của tôi)*:
    - Overlay hiện pose xem trước kèm nhãn nhỏ "Xem trước" ở góc.
    - Nếu snapshot thật có `waiting` hoặc `error`, trạng thái thật thắng ngay và demo/xem trước dừng.
    - Snapshot gửi WebView có trường `source: "live" | "preview" | "demo"` thay cho cờ `demo`.
- Capability Tauri tối thiểu. Không có fs/shell/http cho WebView.
- CSP như spike; asset protocol chỉ cấp cho từng file của pack đang dùng.

**Overlay:**
- Cửa sổ trong suốt, không viền, luôn trên cùng, không cướp focus, `acceptFirstMouse`.
- Kéo bằng ngưỡng 4 px (như spike).
- Click-through bật/tắt từ tray/menu bar.

**Tray/menu bar (tiếng Việt):**
- Ẩn/hiện; Click-through; Xem trước nhân vật; Giảm chuyển động; Thoát.
- Một dòng trạng thái kết nối, không bấm được.

**Prefs:**
- File JSON trong thư mục cấu hình của người dùng: vị trí, click-through, giảm chuyển động, tỉ lệ 0,5–2.
- Ghi nguyên tử (file tạm rồi rename).
- File hỏng thì dùng mặc định và đổi tên file hỏng thành `.bak`.
- Khởi động lại với click-through **luôn tắt**, để không ai bị kẹt với một overlay không bấm được.

**Cửa sổ Xem trước:**
- Cửa sổ thường.
- Lưới các trạng thái của pack. Mỗi ô có ảnh nhỏ, tên trạng thái và ghi chú "dùng pose của X" nếu trạng thái đó rơi về pose fallback.
- Bấm một ô thì `preview_pose`.
- Nút "Phát kịch bản mẫu".
- Công tắc giảm chuyển động.
- Thông tin pack: tên, phiên bản, cảnh báo của validator.

### 6.6 `character-engine` (TS)
Hàm thuần, chỉ dùng DOM ở lớp mỏng `overlay.ts`.
- `resolvePose(snapshot, packView, prefs) → { asset, animation, reducedMotion }`.
- Bộ lập lịch đổi ảnh dùng hai `<img>`: nạp xong ảnh mới mới đổi, nên không nháy trắng.
- Nạp trước pose lõi (`idle`, `processing`, `working`, `waiting`, `completed`, `error`). Các pose khác nạp khi cần, cache giới hạn 24 ảnh.
- Bỏ snapshot có `seq` cũ.
- **Phân biệt trạng thái không phụ thuộc pack** (Plan §5.5) *(quyết định của tôi)*:
  - Khi `waiting`, `error` hoặc `disconnected` phải hiển thị bằng pose fallback (pack không có pose riêng), hoặc bị `multi_agent` thay thế, overlay hiện thêm một huy hiệu nhỏ cạnh nhân vật: chấm vàng có dấu "?" cho chờ duyệt, đỏ "!" cho lỗi, xám cho mất kết nối.
  - Pack có pose riêng (như Rose Chibi) thì không có huy hiệu.
  - `multi_agent` không bao giờ thay `waiting`/`error`.
  - G1 kiểm bằng pack thử nghiệm, vốn cố ý thiếu các pose này.
- Khi `prefers-reduced-motion` hoặc tùy chọn bật: tắt animation, đổi ảnh tức thì.
- Khi cửa sổ ẩn: dừng mọi animation và timer.
- Keyframes port từ CSS upstream (`wm-breathe`, `wm-shake`), có ghi attribution.
- Vitest chạy trên `fixtures/golden` và trên ví dụ `PackView` (sinh từ test-pack bởi Rust, commit dưới dạng JSON). Contract test dùng ajv kiểm snapshot theo `ui-snapshot.v1.schema.json`. Phía Rust kiểm cùng schema bằng bộ kiểm JSON Schema trong test.

### 6.7 Pack thử nghiệm và Rose Chibi
- `characters/test-pack`: hình khối đơn giản (SVG xuất PNG), mỗi trạng thái một màu và nhãn chữ. Đủ để thấy pose đổi và để kiểm fallback: chỉ vẽ một phần trạng thái, phần còn lại rơi về cha. Giấy phép CC0, do dự án tự làm.
- Rose Chibi: `tools/install-rose-chibi.sh` cài vào `<data dir>/characters/rose-chibi`, ghi `active_pack` vào prefs, rồi chạy `u2ac-pack validate`. Chạy trên máy dev và trên Mac qua SSH.

### 6.8 CI và dọn repo
- Xoá `publish-npm.yml`, `refresh-badges.yml`, `test.yml` upstream và `spike-macos.yml`.
- Thêm `ci.yml`:
  - `ubuntu-latest`: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `npm ci`, `npm test` (Vitest + tsc), build Tauri.
  - `macos-latest`: test và build `.app`, upload artefact.
  - Chạy khi push nhánh `u2ac/**` và khi có PR.
- README.md mới bằng tiếng Việt, gồm: U2AC là gì, cách build/chạy, giới hạn hiện tại, phần upstream nằm ở `legacy/`.

## 7. Bằng chứng G1

1. `cargo test` + `npm test` xanh trên CI cả Linux và macOS. Golden fixture kiểm ở hai phía.
2. Linux GNOME Xorg (`:0`), port `linux-check.sh`, 3 lượt liên tiếp:
   - overlay hiện pack thử nghiệm và Rose Chibi;
   - kịch bản mẫu đi qua đủ chuỗi trạng thái;
   - không nháy (chụp vùng overlay);
   - click-through và khôi phục, kéo;
   - prefs giữ qua lần khởi động lại.
3. Mac thật qua SSH, dùng app probe có quyền Accessibility:
   - app chạy, Rose Chibi hiện;
   - kéo 3/3, click-through;
   - kịch bản mẫu.
   Xem trước và giảm chuyển động nhờ người dùng xem bằng mắt.
4. Hook G0 trên Linux đẩy sự kiện thật từ một phiên `claude -p` và một phiên `codex exec` vào app. Đây chỉ là smoke test; nghiệm thu tích hợp thuộc G2.
5. Review độc lập (R1, model khác người viết) trước khi trình G1.

## 8. Để người xây quyết

- Tên module và file bên trong mỗi crate.
- Cách tổ chức test.
- Cách lấy ảnh nhỏ cho lưới Xem trước.
- Thư viện kiểm JSON Schema phía Rust (chỉ dùng trong dev-dependency).
- Cách vẽ pack thử nghiệm.
- Thứ tự port, miễn sao luôn có test xanh sau mỗi bước.
