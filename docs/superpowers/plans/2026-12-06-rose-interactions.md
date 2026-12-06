# Pack-declared interactions (Rose 89/92) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Packs may declare extra poses and interaction rules; the overlay reacts to clicks, triple clicks, drags, a context menu, idle time, night and holidays, and rotates state variants — Rose uses 89/92 poses.

**Architecture:** Manifest v1 gains optional `poses` + `interactions`; Rust validates them, includes pose files in the validated file set and exposes them in `PackView`. A pure TS `PoseDirector` in `@u2ac/character-engine` picks the image; `overlay.ts` feeds it pointer/time input. A Tauri command pops a native menu.

**Tech Stack:** Rust (serde, tauri 2 menu), TypeScript, vitest.

**Spec:** `docs/superpowers/specs/2026-12-06-rose-interactions-design.md`

## Global Constraints

- Schema stays `"1.0"`; both new manifest keys are optional; a pack without them behaves exactly as today (test-pack golden only gains empty fields).
- `waiting`, `error`, `disconnected` always show the plain state image (`resolvePose`), never a variant/reaction; manifest rejects `variants` for them.
- Only snapshots with `source: "live"` get variants, reactions, idle, night, calendar.
- Limits: ≤128 poses, ≤16 zones, ≤64 entries per list, ≤6 menu items, menu label 1–24 chars, zone coords 0..1 with x0<x1, y0<y1, months 1–12, date `MM-DD` or `YYYY-MM-DD` and a real calendar date.
- Pose assets go through the same checks as state assets (safe path, no symlink, ≤4 MiB, decoded by `walk`).
- Timings: reaction 2600 ms; burst = 3 clicks within 1200 ms; idle first after 60 s idle, show 8 s, next gap random 45–90 s; night 23:00–05:59 local; drag ends on pointerup/blur or 10 s.
- Image cache stays `LruCache(2)`; no preloading of all poses. No network. User-visible strings Vietnamese.
- Rose pack: 89 poses reachable (all except `home-peek`, `settings-peek`, `workbench-peek`).

## Review Focus

- Click-through enabled → no pointer events reach the overlay; nothing must break (no events = no reactions). Covered implicitly; no test.
- Pack switch while a reaction/idle pose is showing → director must reset (stale pose id from old pack). Test in Task 3: `reset_on_new_view`.
- Pose id referenced in `interactions` but missing in `poses` → manifest error, never a runtime crash. Test in Task 1.
- Snapshot jumps to `waiting` mid-reaction → attention image immediately. Test in Task 3.
- Window hidden → interval stopped, no CPU. Task 4 reuses the `visibilitychange` handler.

---

### Task 1: Manifest `poses` + `interactions` (Rust)

**Files:**
- Modify: `crates/character-pack/src/manifest.rs`, `crates/character-pack/src/validate.rs` (files set), `crates/character-pack/src/lib.rs` (re-exports)
- Test: `crates/character-pack/tests/pack.rs`

**Interfaces — Produces** (all `#[serde(default)]`, `Serialize + Deserialize + Clone + Debug`):
```rust
pub struct PackManifest { /* existing */ #[serde(default)] pub poses: BTreeMap<String, PoseEntry>, #[serde(default)] pub interactions: Interactions }
pub struct PoseEntry { pub asset: String, pub animation: String }
pub struct Zone { pub id: String, pub x0: f64, pub y0: f64, pub x1: f64, pub y1: f64, pub poses: Vec<String> }
pub struct MenuItem { pub id: String, pub label: String, pub poses: Vec<String> }
pub struct IdleEntry { pub pose: String, #[serde(default)] pub months: Vec<u8> }
pub struct CalendarEntry { pub date: String, pub poses: Vec<String> }
pub struct Interactions { zones: Vec<Zone>, busy_click: Vec<String>, burst: Vec<String>, drag: Option<String>,
  menu: Vec<MenuItem>, idle: Vec<IdleEntry>, night: Vec<String>, calendar: Vec<CalendarEntry>,
  variants: BTreeMap<String, Vec<String>> }   // all pub, all #[serde(default)]
```
(`burst` is a plain list — simplification of the spec's `{poses}` object.)

- [ ] **Step 1: Failing tests** in `tests/pack.rs`:
  - `manifest_without_interactions_is_valid` — existing minimal manifest loads; `poses.is_empty()`, `interactions.zones.is_empty()`.
  - `interaction_pose_must_exist` — `"drag":"nope"` → `Err` containing `interactions.drag`.
  - `pose_asset_must_be_safe` — pose asset `"../x.webp"` → `Err` containing `poses.`.
  - `variants_reject_attention_states_and_unknown_states` — `variants.waiting` → Err; `variants.bogus` → Err; `variants.completed` OK.
  - `interaction_limits` — 7 menu items → Err; label of 25 chars → Err; zone `x0:0.5,x1:0.4` → Err; month 13 → Err; date `"02-30"` → Err; `"2027-02-06"` OK; `"12-25"` OK.
  - `validate_dir_includes_pose_files` — fixture dir with an extra pose image referenced from `poses`; `ValidPack.files` contains it; a missing pose file → `Err`.
- [ ] **Step 2:** `cargo test -p u2ac-character-pack --test pack` → new tests FAIL (compile error on missing fields).
- [ ] **Step 3:** Implement: types above; in `load_manifest` validate pose assets with `safe_asset` + animation list, every referenced id ∈ `poses`, limits above, variants keys ∈ `PresentationState::ALL` minus waiting/error/disconnected; date check by month-day table (Feb 29 allowed for `MM-DD`, leap rule for `YYYY-`). Errors Vietnamese with the field path, e.g. `"interactions.drag: tư thế nope không có trong poses"`. In `validate_dir` and `check_assets`, iterate `states.values().map(|e| &e.asset).chain(poses.values().map(|p| &p.asset))`.
- [ ] **Step 4:** `cargo test -p u2ac-character-pack` → all PASS.
- [ ] **Step 5:** Commit `feat(pack): optional poses and interactions in manifest v1`.

### Task 2: PackView carries poses + interactions; schemas; TS types

**Files:**
- Modify: `crates/character-pack/src/view.rs`, `schemas/character-pack.v1.schema.json`, `schemas/pack-view.v1.schema.json`, `fixtures/golden/pack-view.test-pack.json`, `packages/character-engine/src/types.ts`
- Test: `crates/character-pack/tests/view.rs`, existing schema tests (`example_validates_against_schema`, golden tests)

**Interfaces — Produces:**
```rust
pub struct ResolvedPose { pub asset_url: String, pub animation: String }
pub struct PackView { /* existing */ pub poses: BTreeMap<String, ResolvedPose>, pub interactions: Interactions }
```
```ts
export interface ResolvedPose { asset_url: string; animation: Animation }
export interface Interactions { zones: Zone[]; busy_click: string[]; burst: string[]; drag: string | null;
  menu: { id: string; label: string; poses: string[] }[]; idle: { pose: string; months: number[] }[];
  night: string[]; calendar: { date: string; poses: string[] }[]; variants: Partial<Record<PresentationState, string[]>> }
export interface Zone { id: string; x0: number; y0: number; x1: number; y1: number; poses: string[] }
// PackView gains: poses: Record<string, ResolvedPose>; interactions: Interactions
```
- [ ] **Step 1: Failing test** `view.rs::pose_urls_are_resolved` — pack with one pose: `view.poses["p"].asset_url == url_for(path)`, `view.interactions.drag == Some("p")`.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Fill `poses` via the same `p.files` lookup as states; clone `interactions`. Schemas: add both optional properties (character-pack) / required properties (pack-view) mirroring the Rust types. Regenerate the golden by adding `"poses": {}` and the empty `interactions` object (`drag: null`).
- [ ] **Step 4:** `cargo test --workspace` and `npm test` → PASS.
- [ ] **Step 5:** Commit `feat(pack): expose poses and interactions in PackView`.

### Task 3: `PoseDirector` (pure TS)

**Files:**
- Create: `packages/character-engine/src/director.ts`; export from `index.ts`
- Test: `packages/character-engine/test/director.test.ts`

**Interfaces:**
- Consumes: `resolvePose`, `PackView`, `UiSnapshot` (Task 2).
- Produces:
```ts
export type Pose = ReturnType<typeof resolvePose> & { reason: 'state' | 'variant' | 'drag' | 'reaction' | 'idle' | 'night' | 'calendar' };
export class PoseDirector {
  constructor(rng?: () => number);                 // default Math.random
  setView(view: PackView | undefined): void;       // clears reaction/idle/variant
  setSnapshot(snap: UiSnapshot, now: number): void;// state change → new variant pick, resets idle clock
  click(nx: number, ny: number, now: number): void;// canvas-normalised coords
  menu(id: string, now: number): void;
  setDragging(on: boolean): void;
  pick(now: Date, reducedMotion: boolean): Pose | undefined; // also advances the idle schedule
}
export function zoneAt(zones: Zone[], nx: number, ny: number): Zone | undefined;
```
Precedence (spec 5.3/5.5): non-live or attention → base; dragging → `drag`; reaction (until +2600) → reaction; idle-like (`idle`,`sleeping`,`greet`) → calendar today (pick stable per day) → night → idle show (≥60 s idle, 8 s, gap 45–90 s, `months` filter on `now.getMonth()+1`) → base; else variant chosen on state entry from `[base, ...variants[state]]`. Busy (non idle-like) click → `busy_click`; else zone poses; 3rd click within 1200 ms → `burst`. Empty lists → no change. Animation `none` when reducedMotion. Badge/label/settle from `resolvePose`.

- [ ] **Step 1: Failing tests** (fake `now`, rng returning fixed values, minimal view built from the golden + poses `a..f`):
  - `no_interactions_matches_resolvePose` for every state.
  - `attention_beats_everything` — dragging + reaction active + state `waiting` → reason `state`.
  - `preview_source_gets_base_only`.
  - `zone_click_shows_reaction_for_2600ms` — at +2599 reason `reaction`, at +2600 `state`.
  - `busy_click_uses_busy_pool` (state `coding`).
  - `third_click_within_1200ms_bursts`; clicks at 0/700/1300 do not.
  - `variant_stable_within_state_and_repicked_on_change`.
  - `idle_show_after_60s_for_8s_then_gap` — with rng→0 gap = 45 s.
  - `idle_months_filter` — entry `months:[12]` never chosen in June.
  - `night_and_calendar` — 23:30 → night; `12-25` → calendar; `YYYY-MM-DD` matches only that year.
  - `reset_on_new_view` — after `setView(other)` an active reaction is gone.
  - `zoneAt_first_match`.
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `npm test && npm run typecheck` → PASS.
- [ ] **Step 5:** Commit `feat(engine): PoseDirector for interactions and variants`.

### Task 4: Overlay wiring + native menu

**Files:**
- Modify: `apps/desktop/src/overlay.ts`, `apps/desktop/src-tauri/src/main.rs` (command + menu event), `apps/desktop/src-tauri/capabilities/*` if the command needs listing
- Test: `apps/desktop/test/overlay.test.ts`

**Interfaces:**
- Consumes: `PoseDirector`, `zoneAt` (Task 3).
- Produces: Tauri command `show_pose_menu(window)` (main only; no-op if pack has no menu); menu item ids `pose-menu:<id>`; event `u2ac://pose-menu` payload `string` (item id) emitted to `main`.

- [ ] **Step 1: Failing test** `overlay.test.ts::click_on_head_shows_zone_pose` — view with `zones:[head 0..1]` + pose `r`; dispatch click at image centre → after flush the visible layer `src === r.asset_url`. And `contextmenu_invokes_show_pose_menu`.
- [ ] **Step 2:** `npm test` → FAIL.
- [ ] **Step 3:** overlay: replace direct `resolvePose` in `render()` with `director.pick(new Date(), reducedMotion)`; `update` → `director.setSnapshot`; `watchPack` → `director.setView`; click → map `clientX/Y` to canvas via the visible `<img>` `getBoundingClientRect()` (square, object-fit contain) → `director.click` → `render()`; keep `report_click`. `start_drag` → `setDragging(true)`; `pointerup`/`window blur`/10 s timeout → false. `contextmenu` → `preventDefault` + `invoke('show_pose_menu')`. Listen `u2ac://pose-menu` → `director.menu`. 1 s `setInterval` calling `render()` only while `!document.hidden` (render already skips when the chosen asset is unchanged). Rust: build `Menu` from current pack `interactions.menu`, `window.popup_menu(&menu)`; in the app `on_menu_event` route `pose-menu:` ids → `emit_to("main", "u2ac://pose-menu", id)`.
- [ ] **Step 4:** `npm test`, `cargo test --workspace`, `cargo clippy --workspace -- -D warnings` → PASS.
- [ ] **Step 5:** Manual on Linux `:0`: right-click opens menu? If it fails or focus sticks, per spec 5.5 move items into a tray submenu "Tương tác" (same ids/event) and drop `contextmenu`. Record outcome.
- [ ] **Step 6:** Commit `feat(desktop): click, drag, menu and idle interactions`.

### Task 5: Rose manifest (89 poses) + installer + live check

**Files:**
- Modify: `schemas/examples/rose-chibi.manifest.v1.json`, `tools/install-rose-chibi.sh`, `crates/character-pack/tests/pack.rs`, `docs/adr/ADR-005-character-format.md` (one line), `README.md` (short feature note)
- Create: `docs/validation/ROSE_INTERACTIONS.md`

- [ ] **Step 1: Failing test** `rose_example_reaches_89_poses` — union of state asset paths, pose ids referenced anywhere in `interactions` resolved to assets → 89 distinct `assets/generated/*.webp`; no `*-peek` asset.
- [ ] **Step 2:** Run → FAIL.
- [ ] **Step 3:** Write `poses` (89 non-peek ids → `assets/generated/dsh-whale-<…>.webp`, `animation` react-soft for reactions, breathe-soft otherwise) and `interactions` per spec table 5.4 (zones from the upstream hit_zones; menu Cho ăn/Chọc/Khen; calendar 12-25, 10-31, 02-14, Tết 2026-02-17/2027-02-06/2028-01-26, Trung thu 2026-09-25/2027-09-15/2028-10-03). Installer python: asset set = states ∪ poses assets.
- [ ] **Step 4:** `cargo test --workspace`, `npm test` → PASS; `bash tools/install-rose-chibi.sh` succeeds.
- [ ] **Step 5:** Live on Linux `:0`: run the built app with Rose; time pack load (log), click head/belly/tail, triple click, drag, menu, wait 60 s idle, run one Claude prompt. Write results (observed/untested) to `docs/validation/ROSE_INTERACTIONS.md`; screenshots if time allows.
- [ ] **Step 6:** Commit `feat(rose): 89-pose manifest, installer and live check`.
