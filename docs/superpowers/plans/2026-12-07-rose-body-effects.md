# Rose Body and Effects (Group 1) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give Rose particles on click, a squash–swap–pop pose transition, tilt-while-dragging and hop-on-drop, four sizes, screen-edge docking with the 3 peek images (92/92 poses), a busy glow + "Đang làm" label, and an opt-in keyboard mode reached by Ctrl+Alt+R.

**Architecture:** The pack declares the new data: `interactions.dock` and `menu[].effect`. Rust validates it, owns window geometry (size, dock snapping, keyboard nudge, focus) and persists it in prefs. The overlay WebView renders: `PoseDirector` (pure TS) picks the pose, including the dock pose. Small pure helpers (`effects.ts`, `swap.ts`) drive particles, tilt and the transition, and `overlay.ts` wires them to the DOM. Every geometry or selection decision is a pure function with a unit test.

**Tech Stack:** Rust (Tauri 2.13, serde), TypeScript (vitest), CSS animations. One new crate: `tauri-plugin-global-shortcut` v2.

**Spec:** `docs/superpowers/specs/2026-12-07-rose-body-effects-design.md`

## Global Constraints

- Rust is the only place agent state is computed (ADR-003). Packs never hard-code Rose names into the app (ADR-005). Manifest `schema_version` stays `"1.0"`; every new field is optional.
- Old packs (`test-pack`, manifests without the new fields) choose images exactly as today.
- `waiting`, `error` and `disconnected` always show the main state image. Nothing (dock, particles, label) may hide the `#badge`.
- Reduced motion = `prefs.reduced_motion` **or** `matchMedia('(prefers-reduced-motion: reduce)').matches`. Under reduced motion: no particles, no spin, no tilt, no hop, instant swap.
- Only Linux X11 is live-checked in this plan. macOS behaviour of docking and keyboard mode stays untested until the owner's Mac check; say so in the README and the final report.
- Hidden window: no running animation, and all particles are removed.
- Click-through on: Rose never catches the mouse. Keyboard mode off: Rose never takes focus. Clicking Rose never takes focus, even in keyboard mode.
- Linux keeps the opaque backdrop (`.opaque-backdrop`); every effect stays inside the window.
- No new network access, no prompt content.
- Sizes: Mini 0.5, Nhỏ 0.75, Vừa 1.0 (default), Lớn 1.5; `prefs.scale` stays clamped to 0.5–2.0.
- Dock threshold: 24 logical px to an **outer** work-area edge. The image's cut line meets the screen edge with a gap ≤ 2 px. The window is always fully on-screen.
- Transition: squash about 90 ms, pop about 180 ms, total ≤ 300 ms, 1.6 s safety net, latest request wins.
- Tilt: at most ±8°. Particles: at most 30 alive.
- Busy states for the glow: `processing, planning, working, coding, reading, searching, terminal, testing, multi_agent`.
- Performance ceiling: idle PSS +15 MB at most, idle CPU unchanged.
- User-facing strings are Vietnamese. Code, comments and commit messages are English.

## Review Focus

1. **Docking on a multi-monitor desk.** A window dropped on the inner edge between two monitors must not dock. Test `dock_ignores_edge_shared_with_other_monitor` (Task 3).
2. **Changing size while docked or near an edge.** The resized window must stay fully on-screen and keep its docked edge flush. Tests `resize_keeps_dock_edge_flush` and `resize_clamps_into_work_area` (Task 2).
3. **A pause near an edge mid-drag.** Dock, then drag again: docking ends as soon as the next drag starts. Test `start_drag_clears_dock` (Task 3) plus the live check (Task 9).
4. **An attention state arriving while docked or mid-transition.** It must show the plain state image at once. Tests `attention_beats_dock` (Task 4) and `swap_latest_request_wins` (Task 6).
5. **The keyboard shortcut is taken by another app.** Mode stays on, the tray says so, nothing crashes. Test `shortcut_failure_keeps_mode_on_and_flags_tray` (Task 8).
6. **The window manager refuses focus.** The window must not stay focusable, which would let later clicks take focus. Test `focus_reverts_when_never_gained` (Task 8).
7. **Our own window moves (dock snap, resize, nudge) look like a drop.** They must not re-trigger `dock_on_drop`. Test `own_moves_do_not_retrigger_drop` (Task 5).

---

## File Structure

| File | Responsibility |
|---|---|
| `crates/character-pack/src/manifest.rs` | `DockPose`, `Dock`, `MenuItem.effect` parsing and validation |
| `schemas/character-pack.v1.schema.json`, `schemas/pack-view.v1.schema.json` | the new optional fields |
| `schemas/examples/rose-chibi.manifest.v1.json` | 3 peek poses, `dock`, menu effects |
| `fixtures/golden/pack-view.test-pack.json` | the new empty `dock` field |
| `apps/desktop/src-tauri/src/body.rs` (new) | pure geometry: resize anchor, dock detection, nudge clamp; unit tests |
| `apps/desktop/src-tauri/src/keyboard.rs` (new) | global shortcut register/unregister, focus enter/leave |
| `apps/desktop/src-tauri/src/prefs.rs` | `docked`, `keyboard_mode` |
| `apps/desktop/src-tauri/src/main.rs` | tray items, commands `dock_on_drop`, `nudge_window`, `release_focus`; `start_drag` clears the dock |
| `packages/character-engine/src/types.ts` | `Dock`, `DockSide`, `Effect`, `Reaction`, menu `effect`, `Pose.reason` `'dock'` |
| `packages/character-engine/src/director.ts` | dock priority; `click`/`menu` return a `Reaction` |
| `packages/character-engine/src/effects.ts` (new) | `particleBurst`, `tiltFor` |
| `apps/desktop/src/swap.ts` (new) | squash–swap–pop scheduler |
| `apps/desktop/src/keys.ts` (new) | `keyAction(event)` keymap |
| `apps/desktop/src/overlay.ts`, `overlay.html`, `style.css`, `packages/character-engine/src/animations.css` | DOM wiring, particle layer, glow, label, `#live`, dock classes |
| `apps/desktop/src/ipc.ts` | `Prefs` gains `scale`, `docked`, `keyboard_mode` |
| `docs/validation/ROSE_BODY_EFFECTS.md`, `docs/validation/PERFORMANCE.md`, `README.md` | live check, measurements, user docs |

---

### Task 0: Spike — runtime focus and global shortcut on X11 (throwaway)

**Files:** a throwaway branch `spike/keyboard-focus`, never merged.

- [ ] **Step 1: Prove focus toggling.** In a minimal patch of the app on `:0`, check each of these and record the results in `docs/validation/ROSE_BODY_EFFECTS.md` under "Spike":
  - with `tauri-plugin-global-shortcut`, register `CommandOrControl+Alt+R`;
  - in its handler, call `main.set_focusable(true)` then `main.set_focus()`;
  - check that the window receives `Focused(true)` and `keydown` events;
  - check that `set_focusable(false)` afterwards stops a mouse click from focusing it;
  - check that `echo $XDG_SESSION_TYPE` is `x11`.
- [ ] **Step 2: Decide.**
  - Any step fails: stop and report to the owner before Task 8. Tasks 1–7 do not depend on this.
  - Everything passes: delete the spike branch.

### Task 1: Manifest — dock poses and menu effects

**Files:**
- Modify: `crates/character-pack/src/manifest.rs` (`MenuItem`, `Interactions`, `check_interactions`)
- Modify: `schemas/character-pack.v1.schema.json`, `schemas/pack-view.v1.schema.json`, `fixtures/golden/pack-view.test-pack.json`
- Modify: `schemas/examples/rose-chibi.manifest.v1.json`
- Modify: `packages/character-engine/src/types.ts`
- Test: `crates/character-pack/tests/pack.rs`, `crates/character-pack/tests/view.rs`

**Interfaces:**
- Produces (Rust):
  - `pub struct DockPose { pub pose: String, pub inset: f64 }`
  - `pub struct Dock { pub left: Option<DockPose>, pub right: Option<DockPose>, pub bottom: Option<DockPose> }` (`#[serde(default)]`)
  - `Interactions.dock: Dock`
  - `MenuItem.effect: Option<String>`, one of `"hearts" | "anger" | "sparkle"`
- Produces (TS, `types.ts`):
  - `type DockSide = 'left' | 'right' | 'bottom'`
  - `interface DockPose { pose: string; inset: number }`
  - `Interactions.dock: Partial<Record<DockSide, DockPose>>`
  - `type Effect = 'hearts' | 'anger' | 'sparkle'`
  - menu item `effect?: Effect | null`
- `inset` is the fraction of the canvas that is empty on the docked side (0 ≤ inset < 0.5). The overlay shifts the image by it so the cut line meets the window edge.

- [ ] **Step 1: Write failing tests in `crates/character-pack/tests/pack.rs`**
  - `dock_and_effect_are_optional`: the test-pack manifest without the fields loads; `dock` is all `None`; every menu `effect` is `None`.
  - `dock_rejects_unknown_pose`: `dock.left.pose = "nope"` gives an error containing `interactions.dock.left: tư thế nope không có trong poses`.
  - `dock_rejects_bad_inset`: `inset` −0.1 and 0.5 each give an error containing `interactions.dock.left.inset`.
  - `dock_rejects_unknown_side`: `"top": {...}` is rejected. Add `#[serde(deny_unknown_fields)]` on `Dock` only.
  - `menu_effect_rejects_unknown_value`: `"effect": "fire"` gives an error containing `interactions.menu.feed.effect`.
  - Update the existing Rose test near line 420: also collect the three `dock` poses; assert `assets.len() == 92`; drop the `!a.ends_with("-peek.webp")` assertion; keep the `poses.len()` equation with `92 - 18`.
- [ ] **Step 2: Run `cargo test -p u2ac-character-pack` and expect the new tests to FAIL** (compile errors on the missing fields).
- [ ] **Step 3: Implement the structs and validation in `manifest.rs`**
  - Reuse the `list` closure for pose existence.
  - Error paths in Vietnamese, in the existing `interactions.<path>: …` style.
  - `inset` check: `(0.0..0.5).contains(&inset)`.
  - `effect` must be in `["hearts", "anger", "sparkle"]`.
- [ ] **Step 4: Update the Rose example manifest**
  - Add poses `settings-peek`, `workbench-peek`, `home-peek` (asset `assets/generated/dsh-whale-<name>.webp`, animation `none`).
  - Add `"dock"`: `left` → `settings-peek`, `right` → `workbench-peek`, `bottom` → `home-peek`. Each `inset` = the empty margin ÷ 512 on that side.
  - Measure the margins from the real images (alpha > 8), e.g. `convert <img> -alpha extract -threshold 3% -format %@ info:`. Expected near `character-pack/calibration/peek-calibration.json`: left 147, right 141, bottom 40. Record the measured values in the commit message.
  - Menu effects: `feed` → `hearts`, `poke` → `anger`, `praise` → `sparkle`.
- [ ] **Step 5: Update the two JSON schemas, the TS types and the golden fixture**
  - Both schemas: `dock` object with optional `left`/`right`/`bottom` of `{pose: string, inset: number 0..0.5 exclusive}`, `additionalProperties: false`; and menu `effect` enum.
  - Golden fixture: `"dock": {}`. Check how `view.rs` serializes `Dock` (`None` fields skipped with `skip_serializing_if`) so the fixture and the TS type agree.
- [ ] **Step 6: Run `cargo test -p u2ac-character-pack && npm test && npm run typecheck` and expect PASS.**
- [ ] **Step 7: Commit** — `feat(pack): optional dock poses and menu effects; Rose uses 92/92 poses`

---

### Task 2: Prefs, live size changes, "Kích cỡ" tray submenu

**Files:**
- Create: `apps/desktop/src-tauri/src/body.rs` (add `mod body;` in `main.rs`)
- Modify: `apps/desktop/src-tauri/src/prefs.rs`, `apps/desktop/src-tauri/src/main.rs` (setup tray, new `apply_scale`), `apps/desktop/src/ipc.ts`
- Test: unit tests in `body.rs` and `prefs.rs`

**Interfaces:**
- Produces:
  - `#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)] #[serde(rename_all = "lowercase")] pub enum DockSide { Left, Right, Bottom }` in `body.rs`
  - `pub struct Rect { pub x: i32, pub y: i32, pub w: u32, pub h: u32 }` (physical px)
  - `pub fn resized_position(old: Rect, new_w: u32, new_h: u32, work: Rect, docked: Option<DockSide>) -> (i32, i32)`
    - Keeps the bottom-centre point.
    - If docked, keeps that edge flush instead (left: `x = work.x`; right: `x = work.x + work.w - new_w`; bottom: `y = work.y + work.h - new_h`).
    - Clamps the result into `work`.
  - `Prefs { docked: Option<DockSide>, keyboard_mode: bool }` (serde default `None`/`false`)
  - TS: `interface Prefs { reduced_motion: boolean; scale: number; docked: DockSide | null; keyboard_mode: boolean }`
- Consumes: nothing from Task 1.

- [ ] **Step 1: Write failing tests**
  - In `body.rs`:
    - `resize_keeps_bottom_centre`: old (100,100,320,320) → new 160×160; expect (180,260).
    - `resize_keeps_dock_edge_flush`: for each side, the docked edge coordinate equals the work-area edge after resizing.
    - `resize_clamps_into_work_area`: growing near the right/bottom edge stays fully inside.
  - In `prefs.rs`: `old_prefs_without_new_fields_load` — JSON without `docked`/`keyboard_mode` loads with `None`/`false`.
- [ ] **Step 2: Run `cargo test -p u2ac-desktop body prefs` and expect FAIL.**
- [ ] **Step 3: Implement**
  - Implement `body.rs` and the prefs fields.
  - `fn apply_scale(app: &AppHandle, scale: f64)` in `main.rs`:
    - clamp to 0.5–2.0;
    - get the main window's outer rect and `current_monitor().work_area()`;
    - `set_size(LogicalSize(320*scale, 320*scale))`, then `set_position` from `resized_position`;
    - save prefs, emit `PREFS_EVENT`, call `sync_notices`.
  - Tray: a `Submenu "Kích cỡ"` with four `CheckMenuItem`s, ids `scale:0.5`, `scale:0.75`, `scale:1`, `scale:1.5`, labels `Mini`, `Nhỏ`, `Vừa`, `Lớn`. Exactly one is checked. Keep the four in `Shell` to update the checks.
  - Extend the TS `Prefs` type in `ipc.ts`.
- [ ] **Step 4: Run `cargo test -p u2ac-desktop && cargo clippy --workspace -- -D warnings && npm run typecheck` and expect PASS.**
- [ ] **Step 5: Commit** — `feat(desktop): live size changes with Mini/Nhỏ/Vừa/Lớn tray submenu`

---

### Task 3: Dock snapping in Rust

**Files:**
- Modify: `apps/desktop/src-tauri/src/body.rs`, `apps/desktop/src-tauri/src/main.rs` (`start_drag`, new command `dock_on_drop`, startup check)
- Test: unit tests in `body.rs`

**Interfaces:**
- Consumes: `Rect`, `DockSide`, `Prefs.docked` (Task 2); `PackView.interactions.dock` (Task 1).
- Produces:
  - `pub fn dock_target(win: Rect, work: Rect, others: &[Rect], available: &[DockSide], threshold: i32) -> Option<(DockSide, i32, i32)>`
    - Returns the side and the snapped top-left.
    - Considers only sides listed in `available` (the pack declared them) whose distance to `work`'s edge is ≤ `threshold` and **not** shared with another monitor.
    - An edge is shared when a rect in `others` touches it (≤ 1 px apart) and overlaps it along that edge.
    - Prefers the nearest side; on a tie, `bottom` wins.
  - `pub fn still_docked(win: Rect, work: Rect, side: DockSide) -> bool`: the edge is within 2 px.
  - Command `dock_on_drop() -> Option<DockSide>`, `main` only:
    - computes with threshold `24 * scale_factor`, `others` = other monitors' work areas;
    - if docked, `set_position` to the snapped point;
    - saves `prefs.docked` (Some or None) and emits `PREFS_EVENT`.
  - `start_drag` sets `prefs.docked = None` (emits `PREFS_EVENT`) before `start_dragging()`.
  - In setup: if `prefs.docked` is set and `!still_docked(...)`, clear it.

- [ ] **Step 1: Write failing tests in `body.rs`**
  - `dock_left_within_threshold`
  - `no_dock_beyond_threshold` (25 px)
  - `dock_only_declared_sides` (`available` = `[Bottom]`, window near the left edge → None)
  - `dock_ignores_edge_shared_with_other_monitor` (two monitors side by side, window at the shared edge → None)
  - `dock_prefers_nearest_then_bottom`, including a bottom-left corner where both edges are within 24 px
  - `dock_with_negative_monitor_coordinates` (a monitor at x = −1920)
  - `dock_window_larger_than_work_area` (no panic; result clamped)
  - `shared_edge_partial_overlap` (a second monitor only half as tall still makes the edge shared)
  - `still_docked_tolerates_2px`
  - `start_drag_clears_dock`: test a pure `fn on_drag_start(prefs: &mut Prefs) -> bool` that clears and reports a change; call it from `start_drag`.
- [ ] **Step 2: Run `cargo test -p u2ac-desktop body` and expect FAIL.**
- [ ] **Step 3: Implement the functions, the command (register it in `generate_handler!`) and the setup check.**
- [ ] **Step 4: Run `cargo test -p u2ac-desktop && cargo clippy --workspace -- -D warnings` and expect PASS.**
- [ ] **Step 5: Live smoke check on `:0`.**
  - Drop near each edge: it snaps.
  - Drop near the inner edge of a second monitor if one is attached; otherwise note "one monitor only".
  - Restart the app: it is still docked.
  - Change the screen layout so the saved edge is gone: it is no longer docked.
  - Write a short note in the validation file.
- [ ] **Step 6: Commit** — `feat(desktop): snap to outer screen edges the pack can peek from`

---

### Task 4: PoseDirector — dock pose and reaction results

**Files:**
- Modify: `packages/character-engine/src/types.ts`, `packages/character-engine/src/director.ts`, `packages/character-engine/src/index.ts`
- Test: `packages/character-engine/test/director.test.ts`

**Interfaces:**
- Consumes: `Dock`, `DockSide`, `Effect` (Task 1).
- Produces:
  - `type ReactionKind = 'zone' | 'busy' | 'burst' | 'menu'`
  - `interface Reaction { kind: ReactionKind; effect: Effect | null }`
  - `PoseDirector.click(nx, ny, now): Reaction | undefined` — `undefined` when no pose was shown.
  - `PoseDirector.menu(id, now): Reaction | undefined` — `effect` = the item's `effect ?? 'sparkle'`.
  - `PoseDirector.setDock(side: DockSide | null): void`
  - `Pose.reason` gains `'dock'`. `Pose` gains `inset: number` and `dock: DockSide | null`, both non-null only when reason is `'dock'`.
- Priority after the change:
  1. attention;
  2. drag;
  3. reaction;
  4. **dock**, when the state is restful and the pack declares that side;
  5. calendar / night / idle;
  6. variant.

- [ ] **Step 1: Write failing tests**
  - `dock_pose_when_restful`: idle + `setDock('left')` gives reason `dock` and `inset` from the pack.
  - `attention_beats_dock`: waiting + dock gives reason `state`.
  - `busy_state_ignores_dock`: working + dock gives `state` or `variant`.
  - `reaction_beats_dock`
  - `dock_beats_calendar_and_night`: dock + a 12-25 date at 23:30 gives `dock`.
  - `undeclared_side_falls_back`: `setDock('right')` when the pack declares only left → normal pick.
  - `click_reports_reaction_kind`: zone → `{kind:'zone', effect:null}`, busy → `busy`, third click → `burst`; a pack without interactions → `undefined`.
  - `menu_reports_effect`: the `feed` fixture with `effect: 'hearts'` → `hearts`; no effect → `sparkle`.
- [ ] **Step 2: Run `npm test` and expect FAIL.**
- [ ] **Step 3: Implement in `director.ts`. Keep `pick` free of side effects except the existing ones.**
- [ ] **Step 4: Run `npm test && npm run typecheck` and expect PASS.**
- [ ] **Step 5: Commit** — `feat(engine): dock pose priority and reaction results`

---

### Task 5: Particles, burst spin, tilt and hop

**Files:**
- Create: `packages/character-engine/src/effects.ts` (export from `index.ts`)
- Modify: `apps/desktop/src/overlay.ts`, `apps/desktop/overlay.html` (add `<div id="fx" aria-hidden="true"></div>` before `#mode`), `apps/desktop/src/style.css`, `packages/character-engine/src/animations.css` (add `spin-soft` 600 ms, `particle-rise` about 800 ms, `particle-burst`)
- Test: `packages/character-engine/test/effects.test.ts`, `apps/desktop/test/overlay.test.ts`

**Interfaces:**
- Consumes: `Reaction` (Task 4), `Prefs.reduced_motion`.
- Produces:
  - `type Shape = 'heart' | 'star' | 'note' | 'sparkle' | 'anger'`
  - `interface Particle { shape: Shape; dx: number; dy: number; delayMs: number; scale: number }` (`dx`/`dy` in fractions of window size)
  - `particleBurst(r: Reaction, rng: () => number): Particle[]`:
    - zone: 3–5 particles of heart/star/note, rising;
    - busy: 3 sparkles;
    - burst: 12 particles fanned 360°;
    - menu: 4 of `effect` (`hearts` → heart, `anger` → anger, `sparkle` → sparkle).
  - `tiltFor(vxPxPerS: number): number` = clamp(−vx × 0.02, −8, 8) degrees. The sign leans against the drag.
  - `const MAX_PARTICLES = 30`
- Overlay wiring:
  - Particles: inline SVG nodes appended to `#fx` at the click point (window fraction), using the existing CSS animation; each node removes itself on `animationend`. If over `MAX_PARTICLES`, drop the oldest. `#badge` gets `z-index` above `#fx`.
  - Burst adds class `anim-spin-soft` to the visible layer once.
  - Tilt: on `tauri://move` while dragging, compute vx from the last position and time, then set the CSS variable `--tilt` on the visible `img`. When dragging ends, set it back to 0 with a 200 ms transition.
  - Hop: when a drag that began with `start_drag` ends (true → false), add `anim-hop-soft` once, then call `invoke('dock_on_drop')` exactly once.
  - The drop is armed only by `start_drag`. `tauri://move` events while not dragging, such as dock snap, resize or `nudge_window`, never arm it.
  - Reduced motion: skip particles, spin, tilt and hop. `dock_on_drop` is still called.
  - `visibilitychange` to hidden: empty `#fx`.
  - Colours: heart `#e6798f`, star and sparkle `#e8b64c`, note `#c78aa0`, anger `#d9534f`. No emoji.

- [ ] **Step 1: Write failing tests**
  - In `effects.test.ts`:
    - `zone_burst_has_3_to_5_rising_particles`
    - `burst_has_12`
    - `menu_effect_maps_to_shape` (all three)
    - `busy_has_3_sparkles`
    - `tilt_is_clamped_to_8_degrees` (vx ±10000 → ±8; 0 → 0)
    - `tilt_leans_against_motion` (vx > 0 → negative)
  - In `overlay.test.ts`, with the existing stub style:
    - `reduced_motion_spawns_no_particles`
    - `particles_capped_at_30`
    - `hidden_window_clears_particles`
    - `drop_calls_dock_on_drop_once`
    - `own_moves_do_not_retrigger_drop`: `tauri://move` events after the drop, with no new `start_drag`, do not call `dock_on_drop` again
- [ ] **Step 2: Run `npm test` and expect FAIL.**
- [ ] **Step 3: Implement `effects.ts`, the overlay wiring, the HTML and the CSS.**
- [ ] **Step 4: Run `npm test && npm run typecheck && npm run build -w apps/desktop` and expect PASS.**
- [ ] **Step 5: Commit** — `feat(overlay): click particles, burst spin, drag tilt and drop hop`

---

### Task 6: Squash–swap–pop transition and dock image placement

**Files:**
- Create: `apps/desktop/src/swap.ts`
- Modify: `apps/desktop/src/overlay.ts` (`render`), `apps/desktop/src/style.css`, `packages/character-engine/src/animations.css` (`squash` about 90 ms, `pop` about 180 ms with overshoot)
- Test: `apps/desktop/test/swap.test.ts`, `apps/desktop/test/overlay.test.ts`

**Interfaces:**
- Consumes: `Pose` with `reason`, `dock`, `inset` (Task 4).
- Produces:
  - `createSwapper(opts: { squashMs: number; popMs: number; safetyMs: number; reduced: () => boolean; timers?: { set: typeof setTimeout; clear: typeof clearTimeout } })`
  - It returns `{ request(next: () => void, onSquash: () => void, onPop: () => void): void; cancel(): void }`.
  - Behaviour:
    - `request` starts squash, calls `next` (the actual layer swap) at the squash end, then pops.
    - A new `request` during a running swap replaces the pending `next`: latest wins, and there is no queue.
    - If the swap has not landed after `safetyMs`, `next` runs immediately.
    - When `reduced()` is true, `next` runs synchronously with no squash or pop.
- Dock placement in `render`:
  - When `pose.reason === 'dock'`, set `data-dock="<side>"` and `--inset` on `<html>`.
  - CSS shifts the visible `img` by `translateX(-inset*100%)` for left, `translateX(inset*100%)` for right, `translateY(inset*100%)` for bottom, so the cut line meets the window edge.
  - Linux: `.opaque-backdrop[data-dock=left] body { border-top-left-radius: 0; border-bottom-left-radius: 0; border-left: 0 }`, and the same for right and bottom.
  - Otherwise remove `data-dock`.

- [ ] **Step 1: Write failing tests in `swap.test.ts` (fake timers)**
  - `swap_runs_next_after_squash`
  - `swap_latest_request_wins`: two requests within 50 ms; only the second `next` runs, once.
  - `swap_safety_net_lands_after_1600ms`: timers that never fire squash; `next` runs at 1600 ms.
  - `reduced_motion_swaps_synchronously`

  In `overlay.test.ts`: `dock_pose_sets_data_dock_and_inset`, `non_dock_pose_clears_data_dock`.
- [ ] **Step 2: Run `npm test` and expect FAIL.**
- [ ] **Step 3: Implement**
  - Route `render()`'s layer swap through the swapper (90 ms / 180 ms / 1600 ms).
  - Keep the existing decode-before-swap and the generation check: decode first, then `request`.
  - The swapper must not start a second decode.
- [ ] **Step 4: Run `npm test && npm run typecheck` and expect PASS.**
- [ ] **Step 5: Commit** — `feat(overlay): squash-swap-pop pose transition and flush dock placement`

---

### Task 7: Busy glow and "Đang làm" label

**Files:**
- Modify: `apps/desktop/src/overlay.ts`, `apps/desktop/overlay.html` (add `<div id="glow" aria-hidden="true"></div>` as the first child of body), `apps/desktop/src/style.css`
- Test: `apps/desktop/test/overlay.test.ts`

**Interfaces:**
- Consumes: `UiSnapshot.state`, `UiSnapshot.source`, `Prefs.scale`.
- Produces: `export function modeLabel(source: UiSnapshot['source'], state: PresentationState, scale: number): string` in `overlay.ts`, or in a tiny `label.ts` if `overlay.ts` side effects block the import in tests.
  - preview → `Xem trước`; demo → `Kịch bản mẫu`; live + busy state + scale > 0.5 → `Đang làm`; else `''`.
  - The glow is shown for live busy states regardless of scale.
- Glow style: a static radial ellipse, `rgba(120,170,230,0.35)` fading to transparent, under the feet (bottom 4%, width 70%, height 14%), behind the images. No animation. On Linux it sits on the opaque backdrop.

- [ ] **Step 1: Write failing tests**
  - `label_preview_beats_busy`
  - `label_busy_live_shows_dang_lam`
  - `label_hidden_in_mini`
  - `label_empty_when_idle`
  - `glow_only_for_live_busy_states`: every one of the 9 busy states shows the glow; waiting, idle and completed do not.
- [ ] **Step 2: Run `npm test` and expect FAIL.**
- [ ] **Step 3: Implement.**
- [ ] **Step 4: Run `npm test && npm run typecheck` and expect PASS.**
- [ ] **Step 5: Commit** — `feat(overlay): busy glow and Đang làm label`

---

### Task 8: Keyboard mode

**Files:**
- Create: `apps/desktop/src-tauri/src/keyboard.rs`, `apps/desktop/src/keys.ts`
- Modify:
  - `apps/desktop/src-tauri/Cargo.toml` (add `tauri-plugin-global-shortcut = "2"`)
  - `apps/desktop/src-tauri/src/main.rs` (plugin init, tray item, commands `nudge_window`, `release_focus`)
  - `apps/desktop/src-tauri/src/body.rs` (`nudged_position`)
  - `apps/desktop/src/overlay.ts`, `apps/desktop/overlay.html` (add `<p id="live" aria-live="polite" class="sr-only"></p>`), `apps/desktop/src/style.css` (`.sr-only`, `:focus-visible` ring `2px solid #29252d` with 3px offset inside the window)
- Test: unit tests in `body.rs` and `keyboard.rs`; `apps/desktop/test/keys.test.ts`

**Interfaces:**
- Consumes: `Prefs.keyboard_mode` (Task 2), `Reaction` and `particleBurst` (Tasks 4–5), `show_pose_menu`.
- Produces:
  - Rust `pub fn nudged_position(win: Rect, work: Rect, dx: i32, dy: i32) -> (i32, i32)`: clamped fully inside `work`.
  - Command `nudge_window(dx: i32, dy: i32)`, `main` only:
    - `|dx|, |dy| ≤ 40` logical, else error;
    - converts with the scale factor, moves the window, and clears `docked` when it leaves the edge.
  - Command `release_focus()`, `main` only: on Linux `set_focusable(false)`; on macOS hide-then-show is **not** allowed. Instead, call `NSApp.deactivate` if Tauri exposes it; if not, do nothing, and document that Esc only blurs on macOS.
  - `keyboard.rs`:
    - `pub fn set_keyboard_mode(app: &AppHandle, on: bool) -> Result<(), ShortcutError>` registers or unregisters `CommandOrControl+Alt+R`. The handler shows the main window if hidden; on Linux it calls `set_focusable(true)` first, then `set_focus()`.
    - On Linux, focusable is turned back off in three cases, so a later click cannot take focus:
      - `WindowEvent::Focused(false)`;
      - `Focused(true)` has not arrived within 1 s of the shortcut (the window manager refused focus);
      - `release_focus` is called, unconditionally.
    - Pure helper `pub fn focus_should_revert(requested_at_ms: u64, now_ms: u64, focused: bool) -> bool` (true when `!focused && now - requested >= 1000`), driven by a one-shot timer thread.
    - Tray fallback: a second item `focus-rose`, label `"Chọn Rose"`, enabled only in keyboard mode. It runs the same handler as the shortcut, so the mode is still reachable when the shortcut is taken.
    - A failed registration is a soft error: log it and keep the tray path. Never fail startup.
    - Pure helper `pub fn tray_label(on: bool, failed: bool) -> &'static str`: `"Chế độ bàn phím"`, or `"Chế độ bàn phím (phím tắt bị trùng)"` when registration failed.
  - Tray: `CheckMenuItem` id `keyboard`, toggles `prefs.keyboard_mode`, calls `set_keyboard_mode`, and updates the label via `tray_label`. At startup, apply the saved mode.
  - TS `keyAction(e: { key: string; shiftKey: boolean }): { type: 'pat' } | { type: 'nudge'; dx: number; dy: number } | { type: 'menu' } | { type: 'release' } | null`:
    - Enter/Space → pat;
    - Arrow keys → nudge 8, or 40 with Shift;
    - `ContextMenu` or Shift+F10 → menu;
    - Escape → release.
  - Overlay:
    - when `keyboard_mode`, set `tabindex=0` on `body` and handle `keydown` through `keyAction`;
    - pat calls `director.click(0.5, 0.5, now)` and spawns particles from its `Reaction`;
    - on every live state change, write the Vietnamese state name into `#live`. Use the same names as the preview window; reuse its label map if one exists, otherwise add `stateLabel` in `packages/character-engine`.

- [ ] **Step 1: Write failing tests**
  - Rust:
    - `nudge_clamps_into_work_area`
    - `nudge_rejects_large_steps`: pure check `fn nudge_ok(dx, dy) -> bool`.
    - `shortcut_failure_keeps_mode_on_and_flags_tray`: pure `fn apply_mode_result(on: bool, register: Result<(), ()>) -> (bool /*mode*/, &'static str /*label*/)`. With `(true, Err)` expect `(true, "Chế độ bàn phím (phím tắt bị trùng)")`.
    - `focus_reverts_when_never_gained`: `focus_should_revert(0, 999, false)` is false; `(0, 1000, false)` is true; `(0, 5000, true)` is false.
  - TS `keys.test.ts`: every key in the table, plus `unrelated_key_returns_null`.
- [ ] **Step 2: Run `cargo test -p u2ac-desktop && npm test` and expect FAIL.**
- [ ] **Step 3: Implement**
  - Add the new commands to `generate_handler!`.
  - Capabilities: add the global-shortcut plugin permission only if the frontend uses it; it should not, since registration is Rust-side.
- [ ] **Step 4: Run `cargo test --workspace && cargo clippy --workspace -- -D warnings && npm test && npm run typecheck` and expect PASS.**
- [ ] **Step 5: Live smoke check on `:0`.**
  - Turn the mode on.
  - Ctrl+Alt+R: Rose has focus and the ring is visible.
  - Enter pats.
  - Arrows move Rose; Shift+arrows move it faster.
  - Esc gives the focus back.
  - A mouse click does not focus Rose.
  - The tray item "Chọn Rose" works.
  - Turn the mode off: the shortcut does nothing.
  - Write a short note in the validation file.
- [ ] **Step 6: Commit** — `feat(desktop): opt-in keyboard mode with Ctrl+Alt+R`

---

### Task 9: Live check, performance, docs

**Files:**
- Create: `docs/validation/ROSE_BODY_EFFECTS.md`
- Modify: `docs/validation/PERFORMANCE.md`, `README.md` ("Tương tác với nhân vật" section and the limits list)

- [ ] **Step 1: Full test run**

  ```sh
  cargo test --workspace && cargo clippy --workspace -- -D warnings && npm test && npm run typecheck
  ```

  Expected: all green.
- [ ] **Step 2: Build and install on Linux**
  - Build the `.deb` the way the release does.
  - Install it, then run `./tools/install-rose-chibi.sh <image dir>`; it now copies 92 images.
  - Restart the app on `:0`.
- [ ] **Step 3: Live check**
  - Click each zone; triple-click; use the three menu items; drag and drop.
  - Dock left, right and bottom (measure the gap ≤ 2 px from a screenshot). Drag away to undock. Pause near an edge mid-drag.
  - Switch to all four sizes, both docked and undocked.
  - Run a real Claude agent: glow and label appear, a waiting state shows the plain image and badge while docked.
  - Reduced motion on.
  - Keyboard mode: Ctrl+Alt+R, Enter, arrows, Shift+arrows, Shift+F10, Esc. A mouse click does not take focus.
  - Hide/show Rose. No ghosting.
  - Record each item as pass/fail with notes. Screenshots stay out of Git.
- [ ] **Step 4: Measure performance**
  - Measure PSS and CPU idle before (main) and after, 3 runs each, the same way as `PERFORMANCE.md`.
  - Ceiling: +15 MB idle PSS, idle CPU unchanged. If exceeded, stop and report to the owner.
- [ ] **Step 5: Update the README**
  - Sizes, docking, keyboard mode, 92/92 poses.
  - Limit: "thả" is detected after 600 ms without movement.
  - Note: Esc only blurs on macOS, if that turns out to be true.
- [ ] **Step 6: Commit** — `docs: Rose body and effects live check and performance`
