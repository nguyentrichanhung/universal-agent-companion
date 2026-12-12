# Rose sống động và chủ động — Kế hoạch triển khai

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rose có rig lớp chuyển động độc lập, chuỗi khung đi bộ (và gõ phím nếu đạt), và hành vi chủ động 4 mức (Tắt/Nhẹ/Vừa/Mạnh) điều khiển việc đi lại và rủ chơi.

**Architecture:** Pack schema 1.1 thêm khối `motion` tùy chọn (rig + clips), validate trong crate Rust `character-pack`, xuất qua `PackView.motion`. Lõi chuyển động thuần TS trong `@u2ac/character-engine` (đồng hồ, rig, trộn lớp, bộ chủ động) không gọi DOM; `overlay.ts` vẽ rig bằng DOM/CSS transform. Hình học đi dạo nằm trong Rust (`roam.rs`, thuần) và lệnh `roam` di chuyển cửa sổ theo từng bước có số thế hệ.

**Tech Stack:** Rust (Tauri 2, serde, image/imagesize), TypeScript (Vite, Vitest), WebP.

**Spec:** `docs/superpowers/specs/2026-12-12-rose-living-motion-design.md`

## Global Constraints

- Không thêm thư viện JS/Rust mới. Không PixiJS/WebGL/Electron/Live2D/Spine.
- Pack schema `1.0` (kể cả `characters/test-pack`) phải hợp lệ và hiển thị y như 0.4.0; `fixtures/golden/pack-view.test-pack.json` không đổi.
- Mọi ảnh trong pack vẫn vuông, cạnh ≤ 2048 (`MAX_SIDE`), tổng pack ≤ 64 MiB; lớp rig là ảnh **toàn canvas** (512×512) trong suốt; sprite sheet là lưới vuông `columns × columns`.
- Mức chủ động: `off | light | medium | strong`, mặc định `light`. Mức chủ động **không** đổi tần suất nói; lời nói chỉ đi qua `SpeechDirector` theo menu Lời thoại.
- Agent bận (trạng thái thuộc `busyStates`) → không đi dạo, không theo con trỏ, không rủ chơi. `waiting`/`error`/`disconnected` giữ ảnh chính và huy hiệu như 0.4.0.
- Giảm chuyển động → không đi dạo/theo/đến gần, không chuỗi khung, không nghiêng/vẫy (chỉ còn chớp mắt).
- Đọc vị trí con trỏ toàn cục chỉ khi mức ≠ `off`; không ghi log vị trí con trỏ.
- Chữ giao diện tiếng Việt; không hiện ID kỹ thuật cho người dùng.
- Ngân sách hiệu năng (so với 0.4.0, cùng máy, cách đo trong `docs/validation/PERFORMANCE.md`): PSS lúc rảnh tăng ≤ 20 MB; CPU lúc rảnh tăng ≤ 1 điểm % (100% = một nhân); ảnh rig + clip đang nạp ≤ 24 MiB sau giải nén.

## Review Focus

1. **Kéo/bấm Rose giữa lúc đang đi** → dừng ngay tại chỗ, không giật về đường cũ, không lưu vị trí giữa đường làm "nhà" (test ở Task 7, Task 8).
2. **Màn hình phụ toạ độ âm / vùng làm việc nhỏ hơn vùng đi** → đích luôn kẹp trong vùng làm việc của màn hình hiện tại (test ở Task 7).
3. **Máy ngủ dậy hoặc tab bị ẩn lâu giữa chuỗi khung/đi dạo** → không phát bù khung, không nhảy cửa sổ (test ở Task 2, Task 8).
4. **Đổi sang pack 1.0 khi rig đang hiện hoặc Rose đang đi** → về ảnh tĩnh, đi dạo dừng, không lỗi console (test ở Task 3, Task 10).
5. **Cần duyệt đến khi Rose đang đi dạo** → huỷ đi dạo, huy hiệu hiện ngay, sau đó mới đến gần (test ở Task 9).

---

### Task 1: Schema 1.1 `motion` trong pack + ADR-009

**Files:**
- Create: `crates/character-pack/src/motion.rs`
- Modify: `crates/character-pack/src/lib.rs`, `crates/character-pack/src/manifest.rs` (`PackManifest`, `load_manifest`, `all_assets`), `crates/character-pack/src/view.rs` (`PackView`, `pack_view`)
- Create: `crates/character-pack/tests/motion.rs`, fixture `crates/character-pack/tests/fixtures/motion-pack/` (manifest 1.1 + ảnh nhỏ tạo bằng script `crates/character-pack/tests/fixtures/motion-pack/make.py`, cùng kiểu `characters/test-pack/make.sh`)
- Modify: `packages/character-engine/src/types.ts`
- Create: `docs/adr/ADR-009-dom-motion-renderer.md`

**Interfaces:**
- Produces (Rust):
  ```rust
  pub struct Motion { pub rig: Option<Rig>, pub clips: BTreeMap<String, Clip>, pub idle_rig: bool, pub walk: Option<String>, pub state_clips: BTreeMap<String, String> }
  pub struct Rig { pub layers: Vec<RigLayer> }
  pub struct RigLayer { pub id: String, pub asset: String, pub parent: Option<String>, pub z: i32, pub pivot: [f64; 2], pub role: LayerRole, pub variants: BTreeMap<String, String> }
  pub enum LayerRole { Body, Head, Eyes, Tail, Arm, Other }      // serde snake_case
  pub struct Clip { pub sheet: String, pub columns: u32, pub frames: u32, pub durations_ms: Vec<u32>, pub loop_mode: LoopMode, pub anchor: [f64; 2], pub locks: Vec<String> }
  pub enum LoopMode { Loop, Once }                                 // serde snake_case
  pub fn validate_motion(m: &Motion) -> Result<(), String>;
  pub fn motion_assets(m: &Motion) -> impl Iterator<Item = (String, &String)>;  // (label, path)
  ```
  `PackManifest.motion: Option<Motion>`; `PackView.motion: Option<MotionView>` (`skip_serializing_if = "Option::is_none"`), trong đó mọi `asset`/`sheet`/`variants` đã thành URL.
- Produces (TS, `types.ts`): `MotionView`, `RigLayerView`, `ClipView`, `LayerRole`, `LoopMode`, `PackView.motion?: MotionView` — cùng tên trường với JSON Rust (snake_case).

- [ ] **Step 1: Viết test thất bại** trong `crates/character-pack/tests/motion.rs`:
  - `schema_1_0_pack_unchanged`: `validate_dir("characters/test-pack")` OK và `pack_view(...).motion.is_none()`.
  - `schema_1_1_motion_pack_valid`: fixture `motion-pack` hợp lệ; `motion.rig.layers.len() == 4`; `motion.walk == Some("walk")`.
  - `motion_requires_1_1`: manifest `1.0` có khối `motion` → `Err` chứa `"motion chỉ dùng với schema_version 1.1"`.
  - `rejects_bad_motion` (bảng các trường hợp, mỗi trường hợp một `Err`): ID lớp trùng; `parent` không tồn tại; vòng `parent`; `durations_ms.len() != frames`; thời lượng `0`; `frames > columns * columns`; `frames == 0` hoặc `frames > 64`; `walk`/`state_clips` trỏ clip không có; `state_clips` khoá trạng thái không thuộc `PresentationState`; `locks` trỏ lớp không có; `pivot`/`anchor` ngoài `[0,1]` hoặc không hữu hạn; đường dẫn `../x.webp`; lớp `role: eyes` thiếu một trong `variants` `open|half|closed`; lớp khác có `variants`.
  - `rejects_non_square_sheet`: sheet 512×256 → lỗi tệp (dùng lại kiểm tra ảnh vuông hiện có).
- [ ] **Step 2:** `cargo test -p u2ac-character-pack --test motion` → FAIL (module chưa có).
- [ ] **Step 3: Cài đặt.** `load_manifest` chấp nhận `schema_version` `"1.0"` hoặc `"1.1"` (thông báo lỗi đổi thành `"schema_version phải là 1.0 hoặc 1.1"`); `motion` chỉ khi `1.1`. Mọi struct mới `deny_unknown_fields`. `all_assets` nối thêm `motion_assets` để `validate_dir` kiểm tệp, ảnh và an toàn đường dẫn như ảnh tư thế. `PackView.schema_version` giữ `"1.0"` (kiểu TS là literal); chỉ thêm `motion`.
- [ ] **Step 4:** `cargo test -p u2ac-character-pack` → PASS toàn bộ (gồm test cũ và golden). `npm test && npm run typecheck` → PASS.
- [ ] **Step 5: ADR-009.** Ghi: quyết định vẽ bằng DOM/CSS trong WebView Tauri thay vì Electron+PixiJS của `Hybrid_2D_Mascot_Architecture_v0.1.md`; lý do (ADR-001, RAM Linux, giữ hiệu ứng có sẵn, không thêm thư viện); điều kiện xem lại (cổng hiệu năng Task 5 không đạt). Ghi luôn quyết định sprite sheet WebP thay video WebM (WebM trong suốt trên WebView macOS chưa được kiểm).
- [ ] **Step 6: Commit** `feat(pack): optional motion block in schema 1.1`.

### Task 2: Lõi chuyển động thuần (đồng hồ, clip, rig, trộn lớp)

**Files:**
- Create: `packages/character-engine/src/motion.ts`
- Modify: `packages/character-engine/src/index.ts` (export)
- Test: `packages/character-engine/test/motion.test.ts`

**Interfaces:**
- Consumes: `MotionView`, `RigLayerView`, `ClipView` (Task 1).
- Produces:
  ```ts
  export interface LayerPose { id: string; url: string; z: number; pivot: [number, number]; rotateDeg: number; dx: number; dy: number; sx: number; sy: number; hidden: boolean }
  export interface RigInputs { mood: 'calm' | 'happy'; lookX: number | null; reduced: boolean }   // lookX ∈ [-1,1] khi con trỏ trong cửa sổ
  export class MotionClock { constructor(now: () => number); elapsed(): number; reset(): void }   // elapsed kẹp bước ≤ 250 ms
  export function clipFrameAt(clip: ClipView, elapsedMs: number): { index: number; done: boolean };
  export function evaluateRig(rig: RigLayerView[], tMs: number, inputs: RigInputs, rng: () => number, locked?: ReadonlySet<string>): LayerPose[];
  ```

- [ ] **Step 1: Viết test thất bại** (`motion.test.ts`, rng cố định):
  - `clipFrameAt` với `durations_ms [100,200,100]`: `0→0`, `99→0`, `100→1`, `299→1`, `300→2`; `loop` tại `400→0`; `once` tại `400→{index:2, done:true}`.
  - `MotionClock`: đồng hồ giả nhảy 10 phút → `elapsed()` chỉ tăng ≤ 250 ms (không phát bù sau ngủ); `reset()` → về 0.
  - Thở: lớp `body` có `sy` dao động trong `[0.985, 1.015]`, chu kỳ 4000 ms (`sy(t) == sy(t+4000)`), và `dx == dy == 0`.
  - Chớp mắt: trong 60 s mô phỏng (bước 16 ms) lớp `eyes` dùng URL `closed` ít nhất 10 lần và nhiều nhất 20 lần; mỗi lần đóng ≤ 150 ms; giữa hai lần chớp ≥ 3000 ms trừ chớp đôi (cách nhau ≤ 300 ms).
  - Nghiêng đầu: `lookX = 1` → `head.rotateDeg` tiến về `+6` và không vượt `6`; `lookX = null` → `|rotateDeg| ≤ 3`.
  - Đuôi: `|tail.rotateDeg| ≤ 8` khi `calm`, `≤ 14` khi `happy`.
  - `reduced: true` → mọi lớp `rotateDeg == 0`, `sx == sy == 1`; chớp mắt vẫn xảy ra.
  - `locked = {'body'}` → lớp `body` có `hidden: true`, các lớp khác giữ nguyên.
  - Một thuộc tính chỉ có một nguồn ghi: `evaluateRig` trả mỗi `id` đúng một lần, theo thứ tự `z` tăng dần.
- [ ] **Step 2:** `npm test -- motion` → FAIL.
- [ ] **Step 3: Cài đặt** trong `motion.ts`. Chuyển động công thức chọn theo `role` (`body`: thở; `eyes`: chớp; `head`: nghiêng; `tail`: lò xo-giảm chấn đơn giản tính theo `tMs`, không trạng thái ngoài). Lịch chớp mắt sinh từ `rng` và giữ trong một `Map` theo `rig` (WeakMap) để cùng `tMs` cho cùng kết quả.
- [ ] **Step 4:** `npm test -- motion && npm run typecheck` → PASS.
- [ ] **Step 5: Commit** `feat(engine): pure motion clock, clip timing and rig evaluation`.

### Task 3: Vẽ rig trong overlay

**Files:**
- Create: `apps/desktop/src/rig-view.ts`
- Modify: `apps/desktop/overlay.html` (thêm `<div id="rig" hidden>` ngay sau hai `<img>`), `apps/desktop/src/style.css`, `apps/desktop/src/overlay.ts` (`render`, `syncVisibility`, `watchPack` callback)
- Test: `apps/desktop/test/rig-view.test.ts`

**Interfaces:**
- Consumes: `evaluateRig`, `MotionClock`, `LayerPose`, `PackView.motion`.
- Produces:
  ```ts
  export function layerTransform(p: LayerPose): string;              // chuỗi CSS transform, thuần
  export function usesRig(pack: PackView | undefined, pose: Pose, reduced: boolean): boolean;
  export interface RigView { show(poses: LayerPose[]): void; hide(): void; visible(): boolean }
  export function createRigView(root: HTMLElement): RigView;          // tái dùng <img> theo id lớp, không tạo lại mỗi khung
  ```

- [ ] **Step 1: Viết test thất bại:**
  - `layerTransform`: pose `rotateDeg 5, dx 2, dy -1, sx 1, sy 1.01` → đúng `"translate(2px, -1px) rotate(5deg) scale(1, 1.01)"`; `transform-origin` lấy từ `pivot` (kiểm qua hàm `layerOrigin(p)` trả `"50% 80%"` cho `[0.5, 0.8]`).
  - `usesRig`: `true` khi `pack.motion.idle_rig` và `pose.reason ∈ {'state'}` với `pose.state ∈ {'idle','greet','sleeping'}`; `false` khi pack không có `motion`, khi `pose.reason` là `reaction|idle|night|calendar|drag|dock|variant|tool-kind`, và khi trạng thái là `waiting|error|disconnected`.
- [ ] **Step 2:** `npm test -- rig-view` → FAIL.
- [ ] **Step 3: Cài đặt.** Trong `render()`: nếu `usesRig(...)` thì ẩn ảnh tĩnh qua `swapper` hiện có (nhún–bật như đổi tư thế), hiện `#rig`, chạy vòng `requestAnimationFrame` vẽ tối đa 30 khung/s (bỏ khung nếu chưa đủ 33 ms) và chỉ đổi DOM khi `LayerPose` khác khung trước. Ngược lại ẩn `#rig`, dừng vòng lặp. `syncVisibility` ẩn → dừng vòng lặp và `clock.reset()`. Đổi pack → `hide()` và xoá `<img>` lớp cũ. `lookX` lấy từ `pointermove` trong cửa sổ (`null` khi `pointerleave`). `mood: 'happy'` trong 10 s sau khi vào `completed` hoặc sau mục menu `praise`, ngoài ra `'calm'`. Hiệu ứng thân hiện có (`syncBodyEffect`, nghiêng khi kéo) áp lên `#rig` như lên `<img>` đang hiện. Lớp nền Linux `opaque-backdrop` giữ nguyên.
- [ ] **Step 4:** `npm test && npm run typecheck && npm run build -w apps/desktop` → PASS. Chạy `test-pack` (không có motion) bằng app build → hiển thị như 0.4.0 (ghi tay vào báo cáo task).
- [ ] **Step 5: Commit** `feat(desktop): render rig layers for resting states`.

### Task 4: Rig thật của Rose (tác vụ ảnh) — cổng G-R1

**Files:**
- Create: `characters/rose-chibi/assets/rig/{body,head,eyes-open,eyes-half,eyes-closed,tail}.webp` (512×512, cùng toạ độ với `dsh-whale-state-idle-cute.webp`)
- Create: `tools/rose-rig/README.md` (cách tái tạo: ảnh gốc, công cụ, các bước vẽ bù)
- Modify: `characters/rose-chibi/manifest.json` → `schema_version: "1.1"`, khối `motion` với `idle_rig: true`, `rig` 4 lớp (`body`, `head` parent `body`, `eyes` parent `head` với `variants open/half/closed`, `tail` parent `body`)
- Modify: `crates/character-pack/tests/rose_extended.rs` (hoặc file test Rose tương ứng) thêm `rose_motion_valid`

- [ ] **Step 1:** Test `rose_motion_valid`: Rose hợp lệ, `motion.rig.layers.len() == 4`, tổng pack ≤ 64 MiB → FAIL trước khi có ảnh.
- [ ] **Step 2:** Tách lớp từ `idle-cute`: cắt theo đường viền, vẽ bù phần thân dưới đầu và gốc đuôi để xoay ±6°/±14° không lộ lỗ; ghép lại cả 4 lớp ở tư thế trung tính phải trùng ảnh gốc (sai khác điểm ảnh ≤ 2% trên vùng alpha > 0 — viết kiểm tra trong `tools/rose-rig/check.py`, chạy được bằng `python3`).
- [ ] **Step 3:** `cargo test -p u2ac-character-pack` và `python3 tools/rose-rig/check.py` → PASS.
- [ ] **Step 4: Cổng G-R1.** Dựng app, quay 10 s Rose rảnh trên Linux và macOS (nếu có máy), gửi chủ dự án. **Dừng ở đây đến khi chủ dự án duyệt**; sửa theo góp ý.
- [ ] **Step 5: Commit** `feat(rose): layered rig for resting states`. Ảnh mới thuộc `characters/rose-chibi/LICENSE`.

### Task 5: Cổng hiệu năng sau giai đoạn 1

**Files:**
- Modify: `docs/validation/PERFORMANCE.md` (mục mới "Rose rig — so sánh với 0.4.0")

- [ ] **Step 1:** Đo `main` (0.4.0) và nhánh này theo đúng thủ tục mục "Rose Nhóm 1 — so sánh lúc rảnh trên X11" (PSS `smaps_rollup` mỗi 5 s, `python3 tools/perf/perf.py tree PID --workload idle --duration 60 --interval 1`, 3 lượt × 60 s sau 30 s chờ, cỡ Vừa).
- [ ] **Step 2:** So với ngân sách trong Global Constraints. Ghi số, máy, điều kiện.
- [ ] **Step 3:** Đạt → commit `docs(perf): rig idle cost`, đi tiếp. **Không đạt → dừng, báo chủ dự án số đo và đề xuất (giảm nhịp vẽ, giảm lớp, hoặc ADR đổi sang PixiJS); không nới tiêu chí.**

### Task 6: Cài đặt và khay "Mức chủ động"

**Files:**
- Modify: `apps/desktop/src-tauri/src/prefs.rs` (`Prefs.proactive_level`), `apps/desktop/src-tauri/src/main.rs` (dựng menu khay, `on_menu_event`)
- Create: `apps/desktop/src-tauri/src/proactive_tray.rs` (theo mẫu `SpeechTray` trong `bubble.rs`)
- Modify: `apps/desktop/src/ipc.ts` (`Prefs.proactive_level`)

**Interfaces:**
- Produces: `pub enum ProactiveLevel { Off, Light, Medium, Strong }` (`#[serde(rename_all = "snake_case")]`, `Default = Light`) trong `prefs.rs`; TS `type ProactiveLevel = 'off' | 'light' | 'medium' | 'strong'` trong `packages/character-engine/src/types.ts`; `Prefs.proactive_level` phát qua `PREFS_EVENT` như các trường khác.

- [ ] **Step 1: Test thất bại** (`prefs.rs` tests): prefs JSON 0.4.0 không có trường → `proactive_level == Light`; khứ hồi `"strong"`; giá trị lạ `"wild"` → dùng mặc định như các trường hỏng khác của `Prefs` (theo cách `prefs.rs` đang xử lý lỗi đọc).
- [ ] **Step 2:** `cargo test -p u2ac-desktop prefs` → FAIL.
- [ ] **Step 3: Cài đặt.** Submenu `"Mức chủ động"` gồm 4 `CheckMenuItem` id `proactive:off|light|medium|strong`, nhãn `"Tắt"`, `"Nhẹ"`, `"Vừa"`, `"Mạnh"`; chọn một → các mục khác bỏ chọn, lưu, phát `PREFS_EVENT`. Đặt ngay sau `"Lời thoại"` trong menu.
- [ ] **Step 4:** `cargo test -p u2ac-desktop && cargo clippy --workspace -- -D warnings` → PASS.
- [ ] **Step 5: Commit** `feat(desktop): proactive level tray setting`.

### Task 7: Hình học đi dạo (Rust, thuần)

**Files:**
- Create: `apps/desktop/src-tauri/src/roam.rs` (khai báo trong `lib.rs`)
- Test: trong `roam.rs` (`#[cfg(test)]`)

**Interfaces:**
- Consumes: `ProactiveLevel` (Task 6), `body::Rect`.
- Produces:
  ```rust
  pub enum RoamKind { Wander, Follow, Approach, Home }   // serde snake_case
  pub fn roam_target(level: ProactiveLevel, kind: RoamKind, win: Rect, work: Rect, home: (i32, i32), cursor: Option<(i32, i32)>, roll: f64) -> Option<(i32, i32)>;
  pub fn walk_path(start: (i32, i32), end: (i32, i32), speed_px_s: f64, frame_ms: u64) -> Vec<(i32, i32)>;
  pub struct RoamGen(/* AtomicU32 */);
  impl RoamGen { pub fn start(&self) -> u32; pub fn cancel(&self); pub fn is_current(&self, g: u32) -> bool }
  pub const WALK_SPEED: f64 = 90.0;   // px logic/giây
  pub const WALK_FRAME_MS: u64 = 33;
  pub const FOLLOW_STOP: i32 = 120;
  ```
  Toạ độ `win/work/home/cursor` cùng hệ mà `nudge_window` đang dùng (điểm logic trên macOS, vật lý trên Linux); bên gọi quy đổi `WALK_SPEED` theo `scale_factor` trên Linux.

- [ ] **Step 1: Test thất bại:**
  - `off_never_moves`: mọi `kind` với `Off` → `None`.
  - `light_wander_stays_in_band`: `work = (0,0,1920,1040)`, `win 256×256`, `home = (800, 784)`; 100 giá trị `roll` → `y == 784`, `|x − 800| ≤ 1920/6`, và cả cửa sổ nằm trong `work`.
  - `light_approach_stays_in_band`: con trỏ ở `(100, 100)` → `y == home.y`, `x` kẹp vào dải.
  - `medium_wander_on_edges`: đích nằm sát mép dưới, trái hoặc phải của `work` (cách mép ≤ 0 px theo khung cửa sổ).
  - `strong_wander_anywhere_inside`: đích trong `work`.
  - `follow_stops_short`: khoảng cách tâm cửa sổ đến con trỏ sau khi đến = `FOLLOW_STOP` (±1 px), hoặc `None` nếu đã gần hơn `FOLLOW_STOP`.
  - `negative_monitor`: `work = (−1920, −200, 1920, 1080)` → đích trong `work`.
  - `window_larger_than_work` → `None`.
  - `walk_path`: 90 px ở 90 px/s, 33 ms → 31 hoặc 32 điểm, điểm cuối đúng `end`, các bước đều (sai khác ≤ 1 px); `start == end` → rỗng.
  - `RoamGen`: `start` rồi `cancel` → `is_current(g) == false`; `start` hai lần → chỉ thế hệ mới là hiện hành.
- [ ] **Step 2:** `cargo test -p u2ac-desktop roam` → FAIL.
- [ ] **Step 3: Cài đặt** (dùng `roll` cho mọi lựa chọn ngẫu nhiên; `Home` → `home` kẹp trong `work`).
- [ ] **Step 4:** `cargo test -p u2ac-desktop roam` → PASS.
- [ ] **Step 5: Commit** `feat(desktop): roam targets and walk paths per proactive level`.

### Task 8: Lệnh `roam` và huỷ khi người dùng chạm

**Files:**
- Modify: `apps/desktop/src-tauri/src/main.rs` (lệnh mới, đăng ký trong `invoke_handler`, `Shell.roam`, xử lý `WindowEvent::Moved`, `drag_button`, `start_drag`, `change_motion`, `set_click_through`/ẩn hiện, đổi pack), `apps/desktop/src-tauri/src/keyboard.rs` (`nudge_window` cập nhật nhà và huỷ đi)

**Interfaces:**
- Consumes: Task 7.
- Produces:
  ```rust
  #[tauri::command] fn roam(window: WebviewWindow, shell: State<'_, Shell>, kind: RoamKind) -> Result<RoamStarted, &'static str>;
  #[derive(Serialize)] struct RoamStarted { generation: u32, facing: Facing /* "left" | "right" */, duration_ms: u64 }
  ```
  Sự kiện `"u2ac://roam-ended"` gửi `{ generation: u32, reason: "arrived" | "cancelled" }` tới cửa sổ `main`.
  `Shell.roam: RoamState { gen: RoamGen, home: Mutex<Option<(i32, i32)>> }`.

- [ ] **Step 1: Test thất bại** (hàm thuần tách ra `roam.rs`):
  - `roam_allowed(level, reduced, docked, visible) -> Result<(), &'static str>`: `Off` → `Err("off")`; `reduced` → `Err("reduced")`; `docked` → `Err("docked")`; ẩn → `Err("hidden")`; còn lại `Ok`.
  - `home_after_user_move`: `RoamState::user_moved((x,y))` đặt nhà; vị trí do đi dạo **không** đổi nhà.
- [ ] **Step 2:** `cargo test -p u2ac-desktop roam` → FAIL.
- [ ] **Step 3: Cài đặt.**
  - `roam`: kiểm `roam_allowed`; đọc `window.cursor_position()` **chỉ** khi `kind ∈ {Follow, Approach}`; tính đích, `walk_path`, `gen.start()`, phát từng bước trên main thread (`run_on_main_thread` + bộ hẹn giờ cùng kiểu `x11_drag::play_fling`/`mac_drag::play_fling`, `set_position(avatar_position(x, y))`), dừng khi `!gen.is_current(g)`; xong → `roam-ended {arrived}`.
  - Huỷ (`gen.cancel()` + `roam-ended {cancelled}`) ở: `drag_button(pressed)`, `start_drag`, `nudge_window`, bật Giảm chuyển động, ẩn Rose, đổi pack, đổi mức chủ động sang `off`, nấp cạnh.
  - `WindowEvent::Moved`: khi đang đi (thế hệ hiện hành đang phát) **không** ghi `prefs.x/y` mỗi bước; ghi một lần khi đến nơi. `sync_notices` vẫn gọi để dòng tin theo Rose.
  - Nhà: khởi tạo từ vị trí cửa sổ lúc mở app; cập nhật khi thả xong (`complete_drag`/`dock_on_drop`) và khi `nudge_window`.
- [ ] **Step 4:** `cargo test --workspace && cargo clippy --workspace -- -D warnings` → PASS. Kiểm tay trên X11: gọi `roam` từ devtools, kéo Rose giữa đường → dừng tại chỗ; ghi vào báo cáo task.
- [ ] **Step 5: Commit** `feat(desktop): roam command with cancellation on user input`.

### Task 9: Bộ chủ động (TS, thuần)

**Files:**
- Create: `packages/character-engine/src/proactive.ts` (export trong `index.ts`)
- Test: `packages/character-engine/test/proactive.test.ts`

**Interfaces:**
- Consumes: `UiSnapshot`, `busyStates`, `needsAttention` (`extended.ts`), `ProactiveLevel`.
- Produces:
  ```ts
  export type ProactiveIntent = { kind: 'wander' | 'follow' | 'approach' | 'home' } | { kind: 'invite' };
  export interface ProactiveInput { snapshot: UiSnapshot; nowMs: number; level: ProactiveLevel; reduced: boolean; docked: boolean; walking: boolean; speechSilent: boolean }
  export class ProactiveDirector {
    constructor(rng: () => number);
    touched(nowMs: number): void;        // rê/bấm/kéo/phím
    tick(input: ProactiveInput): ProactiveIntent | null;   // tối đa một ý định mỗi lần
  }
  ```

- [ ] **Step 1: Test thất bại** (đồng hồ giả, rng cố định):
  - `off` → không bao giờ có ý định trong 2 giờ mô phỏng.
  - Lịch đi dạo khi rảnh: khoảng cách giữa hai `wander` ∈ `light [5,10] phút`, `medium [2,4] phút`, `strong [1,2] phút`.
  - Nhẹ: sau mỗi `wander` đến nơi, trong `[8,15] s` có `home`. Vừa/Mạnh: tỉ lệ `home` trong các ý định đi lại ≈ 30% (±10% trên 1000 lượt).
  - `follow`: `light` không bao giờ; `medium` ≈ 20%, `strong` ≈ 50% số lượt chọn đi lại.
  - `invite`: `light` không bao giờ; `medium` ≤ 1 lần/60 phút; `strong` ≤ 1 lần/30 phút; `speechSilent` → không `invite`.
  - Agent bận (`coding`, `processing`, …) → không ý định nào; lời thoại không liên quan (không kiểm ở đây).
  - `touched(t)` → không ý định trong 120 s sau `t`.
  - `reduced` hoặc `docked` → không ý định đi lại (`invite` vẫn được ở Vừa/Mạnh).
  - Chuyển sang `waiting` (hoặc `pending_approvals` tăng) và chuyển sang `completed`: tick kế tiếp trả `approach` một lần, ở mọi mức trừ `off`, kể cả khi `walking` (overlay sẽ huỷ đi dạo trước) — Review Focus 5.
  - Sau `approach`, nếu rảnh 60 s → `home`.
  - `walking: true` → không ý định mới trừ `approach`.
- [ ] **Step 2:** `npm test -- proactive` → FAIL.
- [ ] **Step 3: Cài đặt** (chọn có trọng số sau mỗi lượt rảnh: đứng nghỉ / đi lại / rủ chơi, theo giới hạn trên).
- [ ] **Step 4:** `npm test && npm run typecheck` → PASS.
- [ ] **Step 5: Commit** `feat(engine): proactive director with four levels`.

### Task 10: Nối bộ chủ động vào overlay (đi dạo, đến gần)

**Files:**
- Modify: `apps/desktop/src/overlay.ts`, `apps/desktop/src/style.css`
- Test: `apps/desktop/test/overlay-roam.test.ts` (kiểm hàm thuần tách ra, ví dụ `walkPresentation`)

**Interfaces:**
- Consumes: `ProactiveDirector` (Task 9), lệnh `roam` và sự kiện `u2ac://roam-ended` (Task 8), `Prefs.proactive_level` (Task 6), `clipFrameAt` (Task 2).
- Produces: `export function walkPresentation(pack: PackView | undefined, reduced: boolean): 'clip' | 'rig-bob' | 'static-bob'`.

- [ ] **Step 1: Test thất bại:** `walkPresentation`: pack có `motion.walk` → `'clip'`; có rig không có walk → `'rig-bob'`; pack 1.0 → `'static-bob'`; `reduced` → luôn `'static-bob'` (thực tế không đi, chỉ để an toàn).
- [ ] **Step 2:** `npm test -- overlay-roam` → FAIL.
- [ ] **Step 3: Cài đặt.**
  - Gọi `proactive.tick(...)` trong ticker 1 s hiện có. Ý định đi lại → `invoke('roam', { kind })`; trong lúc đi: hiện `walkPresentation` (clip phát theo `clipFrameAt` qua `background-position` trên `#rig` dùng sheet; `rig-bob`/`static-bob` là nhún dọc 2 px chu kỳ 400 ms bằng lớp CSS `anim-walk-bob`), lật ngang theo `facing`; `roam-ended` → về tư thế bình thường.
  - `approach`: nếu đang đi thì để Rust huỷ (lệnh `roam` mới thay thế thế hệ cũ); khi đến nơi diễn tư thế hiện có cho trạng thái (`waiting` giữ huy hiệu). 
  - `touched` gọi ở `pointerdown`, `pointerenter`, phím trong chế độ bàn phím.
  - Đổi pack giữa chừng → dừng hiển thị đi, chờ `roam-ended` (Rust đã huỷ ở Task 8).
- [ ] **Step 4:** `npm test && npm run typecheck && npm run build -w apps/desktop` → PASS. Kiểm tay trên X11 bằng bản debug: gọi `invoke('roam', { kind })` từ devtools cửa sổ `main` cho từng mức và từng `kind`, và để app rảnh đủ lâu ở mức Mạnh để thấy một lượt tự đi. Ghi kết quả vào báo cáo task.
- [ ] **Step 5: Commit** `feat(desktop): proactive roaming and approach in overlay`.

### Task 11: Rủ chơi (`invite.game`)

**Files:**
- Modify: `crates/character-pack/src/dialogue.rs` (`KEYS` thêm `"invite.game"`), `packages/character-engine/src/speech.ts` (`SpeechEvent` thêm `{ type: 'invite.game' }`, ứng viên `invite.game` như các sự kiện khác), `characters/rose-chibi/dialogue.vi.json` (6 câu `invite.game`, giọng Rose, xưng hô theo `address`), `tools/check-rose-dialogue.py` + `tools/test_check_rose_dialogue.py` (số lượng mong đợi), `apps/desktop/src-tauri/src/notebook.rs` (`open_notebook_at(app, tab: Option<&str>)`, lệnh `open_games`), `apps/desktop/src/notebook.ts` (đọc `?tab=games` hoặc sự kiện `u2ac://notebook-tab` → chọn thẻ Trò chơi, chỉ số 4), `apps/desktop/src/overlay.ts`
- Test: `packages/character-engine/test/speech-invite.test.ts`, test Rust trong `dialogue.rs`

**Interfaces:**
- Consumes: `ProactiveIntent { kind: 'invite' }` (Task 9).
- Produces: lệnh `open_games(window) -> Result<(), &'static str>` (chỉ cửa sổ `main`).

- [ ] **Step 1: Test thất bại:**
  - Rust: dialogue có `invite.game` hợp lệ; Rose có đúng 6 câu `invite.game`.
  - TS: `SpeechDirector.pick` với `event: { type: 'invite.game' }` ở `chatty`/`quiet` → câu khóa `invite.game`; ở `silent` → `null`; khi `needsAttention` → `null`.
  - `python3 -m unittest tools/test_check_rose_dialogue.py` cập nhật số đếm.
- [ ] **Step 2:** chạy các test trên → FAIL.
- [ ] **Step 3: Cài đặt.** Overlay nhận `invite` → gửi sự kiện lời thoại `invite.game`; chỉ khi bong bóng được hiện (`ack.displayed`) mới mở cửa sổ 20 s; bấm Rose trong 20 s → `invoke('open_games')` thay cho phản ứng bấm thường; hết 20 s → bấm như cũ.
- [ ] **Step 4:** `cargo test --workspace && npm test && npm run typecheck && python3 -m unittest tools/test_check_rose_dialogue.py` → PASS.
- [ ] **Step 5: Commit** `feat(rose): invite to play from proactive director`.

### Task 12: Chuỗi đi bộ của Rose (tác vụ ảnh) — cổng G-R2

**Files:**
- Create: `characters/rose-chibi/assets/clips/walk.webp` (sheet vuông, khung 256×256, 8–16 khung, `columns = 4`), `tools/rose-rig/walk/README.md` (prompt AI, ảnh tham chiếu, các bước chỉnh tay)
- Modify: `characters/rose-chibi/manifest.json` (`motion.clips.walk`, `motion.walk: "walk"`), `tools/rose-rig/check.py` (kiểm đường đáy chân: hàng alpha > 0 thấp nhất mọi khung lệch ≤ 2 px)

- [ ] **Step 1:** Thêm kiểm tra đường đáy và `rose_motion_valid` đòi có `walk` → FAIL.
- [ ] **Step 2:** Tạo khung chính bằng AI từ ảnh Rose, chỉnh tay từng khung: đúng nét/màu/tỉ lệ, không nhấp nháy, đường đáy chân cố định; ghép sheet; đặt thời lượng khung (tổng một vòng 800–1000 ms).
- [ ] **Step 3:** `cargo test -p u2ac-character-pack && python3 tools/rose-rig/check.py` → PASS; tổng ảnh rig + clip đang nạp ≤ 24 MiB sau giải nén (16 khung × 256² × 4 B = 4 MiB cho walk).
- [ ] **Step 4: Cổng G-R2.** Quay Rose đi dạo trên máy thật, gửi chủ dự án. **Chưa duyệt thì gỡ `motion.walk` khỏi manifest (đi dạo dùng `rig-bob`) và không làm Task 13.**
- [ ] **Step 5: Commit** `feat(rose): walk cycle`.

### Task 13: Chuỗi gõ phím (chỉ khi G-R2 đạt)

**Files:**
- Create: `characters/rose-chibi/assets/clips/typing.webp`
- Modify: `characters/rose-chibi/manifest.json` (`motion.clips.typing` với `locks: ["body", "head"]` hoặc theo lớp thực tế, `state_clips: { "coding": "typing", "working": "typing" }`), `apps/desktop/src/overlay.ts` (trạng thái có `state_clips` → phát clip lặp thay ảnh tĩnh; huy hiệu/nhãn bận giữ nguyên; giảm chuyển động → ảnh tĩnh cũ)
- Test: thêm vào `apps/desktop/test/rig-view.test.ts`: `usesClip(pack, pose, reduced)` đúng cho `coding`/`working`, sai khi `reduced` hoặc pack không có clip.

- [ ] **Step 1–4:** như Task 12 (test thất bại → tạo ảnh → test + check → cổng duyệt của chủ dự án).
- [ ] **Step 5: Commit** `feat(rose): typing cycle for coding states`.

### Task 14: Tài liệu và kiểm chứng

**Files:**
- Modify: `README.md` (mục Rose: mức chủ động, chuyển động mới, giới hạn), `TASKS.md` (bảng mới "Rose sống động và chủ động"), Create: `docs/validation/ROSE_LIVING_MOTION.md` (kết quả kiểm tay theo §6 của spec: 3 mức, kéo giữa đường, cần duyệt khi đang đi, ngủ/thức máy, nhiều màn hình nếu có; ghi rõ mục chưa kiểm)

- [ ] **Step 1:** Viết tài liệu theo đúng giọng các tệp `docs/validation/ROSE_*.md` hiện có (ghi `chưa kiểm` cho phần chưa chạy trên máy thật).
- [ ] **Step 2:** `cargo test --workspace && npm test && npm run typecheck && npm run build -w apps/desktop` → PASS.
- [ ] **Step 3: Commit** `docs: Rose living motion validation`.
