# Rose Dialogue and Speech Bubble (Group 2) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give Rose contextual Vietnamese speech in an independent, unobtrusive bubble, with quiet modes, local care reminders and a pack-author preview.

**Architecture:** A pack supplies validated dialogue and Rust supplies the same presentation state plus minimal tool/activity metadata; the deterministic `SpeechDirector` chooses lines without reading prompts. Rust owns idle probing and the lifetime/geometry of a local Tauri bubble, while the existing overlay dispatches interactions and the bubble WebView renders plain text.

**Tech Stack:** Rust, serde, Tauri 2.13, GTK/WebKitGTK, XScreenSaver/CoreGraphics, TypeScript, Vitest, JSON Schema, Python 3 (stdlib only).

**Spec:** `docs/superpowers/specs/2026-12-07-rose-dialogue-design.md` (§ references below). Prerequisite: the Interfaces in `docs/superpowers/plans/2026-12-07-rose-body-effects.md` (Group 1).

## Global Constraints

- ADR-003: Rust tính trạng thái agent. ADR-005: pack độc lập với nhân vật. Schema manifest giữ `1.0`; `dialogue` là mục tùy chọn.
- Pack không có thoại thì không có bong bóng. App chạy y như sau Nhóm 1.
- An toàn pack: file thoại tối đa 512 KiB, UTF-8 hợp lệ, mỗi câu tối đa 140 ký tự, tối đa 2000 câu. Không có ký tự điều khiển hay ký tự đảo chiều chữ; dùng lại `label_char_ok`. Câu được hiển thị bằng `textContent`, không bao giờ dưới dạng HTML.
- Linux: bong bóng phải có nền đặc, giống cửa sổ dòng tin, để tránh lỗi bóng của WebKitGTK.
- Cửa sổ mới `bubble` phải được thêm vào `apps/desktop/src-tauri/capabilities/default.json`, chỉ với quyền nhận sự kiện hiển thị, không gọi lệnh nào.
- Trạng thái `waiting`, `error`, `disconnected`: không nói. Nếu đang hiện bong bóng thì ẩn ngay.
- Có mạng mới, hoặc đọc nội dung prompt: **không làm**. No recording or logging user idle samples. No TTS, prompt topics, mood/bond or weather in Group 2.
- Giọng Rose: Rose xưng **"em"**, gọi người dùng là **"anh"** hoặc **"chị"** (người dùng chọn). Rose dễ thương, hơi nghịch, có meme công sở vừa phải. User-facing UI copy is Vietnamese; code and commits are English.
- Hiệu năng: đo PSS khi bong bóng đang hiện. Trần: tăng ≤ 40 MB so với sau Nhóm 1. CPU lúc rảnh không tăng.

## Review Focus

1. **An old bubble expiry fires after a rapid replacement or attention transition.** It cannot hide a newer sentence or bring back an old one (`latest_bubble_wins`, Task 8).
2. **A DPI change moves Rose to a monitor with a negative origin while the notice needs the only side slot.** Keep both on-screen and prefer the notice, even if that means no bubble (`negative_origin_and_notice_wins`, Task 8).
3. **The idle probe works, stops returning data and then works again.** Do not infer a comeback or continuous sitting across the missing sample (`unknown_idle_breaks_continuity`, Task 7).
4. **Dialogue points through a symlink or an invalid update is installed over a good pack.** Do not read through the link or replace the working version (`dialogue_install_rejects_unsafe_or_bad_replacement`, Task 1).
5. **MCP is replaced by another tool in the same `working` state, or another accepted event leaves the pose unchanged.** Use Rust's actual tool category and reset the no-new-event clock (`working_keeps_category_and_activity`, Task 3; `same_state_activity_delays_stuck`, Task 7).

## Execution waves

Start each task on its own worktree from the latest merged prerequisites. The owner merges in task order within a lane and verifies merged results before starting dependents. Use Node 22 and `npm ci` per CI; build `npm run build -w apps/desktop` before desktop Cargo tests on a fresh worktree (Tauri needs `dist`). Wave C's implementation and content lanes do not wait for each other. `G1` means the relevant Group 1 implementation is in the task base; spec and plan are already approved for planning purposes. Task file lists are exhaustive; no same-wave file overlaps.

| Wave | Concurrent tasks and owned files (directories abbreviated only as defined below) | Start condition |
|---|---|---|
| A | **1** `CP/src/{dialogue,manifest,validate,view,lib,install}.rs`, `CP/src/bin/u2ac-pack.rs`, `CP/tests/dialogue.rs`, `EP/src/event.rs`; **2** `schemas/{character-pack,pack-view}.v1.schema.json`, `E/src/types.ts`, `E/test/dialogue-schema.test.ts`; **3** `CC/src/{lib,sessions,snapshot,present}.rs`, `CC/tests/reduce.rs`, `R/tests/ingress.rs`, `schemas/ui-snapshot.v1.schema.json`, `fixtures/golden/*.jsonl`; **4** `R/src/{lib,user_idle}.rs`; **5** `D/bubble.html`, `D/vite.config.ts`, `D/src/bubble.{ts,css}`, `D/test/bubble.test.ts` | 1–5 independent; base Group 1 changes to `manifest.rs` and `types.ts` before 1/2 merge. Task 12 baseline can already be captured once G1 runs. |
| B | **6** `tools/{install-rose-chibi.sh,check-rose-dialogue.py,test_check_rose_dialogue.py,rose-dialogue-blocklist.txt}`, `CP/tests/installer.rs`, `.github/workflows/ci.yml`; **7** `E/src/{speech,director,index}.ts`, `E/test/{speech,director}.test.ts`; **8** `R/src/{bubble,notice,main,prefs}.rs`, `R/capabilities/default.json`; **9** `characters/test-pack/dialogue.vi.json`, `CP/tests/view.rs` | 6 after 1; 7 after 2/3 + G1 director; 8 after 1/3/4/5 + G1 shell/body; 9 after 1/2 + G1 pack contract. |
| C | **10** `D/src/{ipc,overlay,preview}.ts`, `D/preview.html`, `D/test/{overlay,preview}.test.ts`; **11** `characters/rose-chibi/dialogue.vi.json`, `schemas/examples/rose-chibi.manifest.v1.json`, `.github/workflows/ci.yml` | 10 after 7/8/9 + G1 overlay. **Owner voice gate applies only to 11**; 11 can start as soon as 6 + G1 Rose manifest are merged and the owner approves the 40 samples. |
| D | **12** `docs/validation/ROSE_DIALOGUE.md` | Synthetic/test-pack checks after 10, before the voice gate if needed; final Rose release run after 11 with Linux desktop/art/Claude access (owner provision only if unavailable). |

---

## File Structure

Path abbreviations in the wave table only: `D=apps/desktop`, `R=apps/desktop/src-tauri`, `E=packages/character-engine`, `CP=crates/character-pack`, `CC=crates/companion-core`, `EP=crates/event-protocol`.

| Area | Responsibility |
|---|---|
| `crates/character-pack/src/dialogue.rs` (new), existing `manifest.rs`, `validate.rs`, `view.rs`, `install.rs` | Parse optional references/data, bound and validate reads, propagate warnings and parsed content, copy into validated staging and private snapshots. |
| `schemas/character-pack.v1.schema.json`, `schemas/pack-view.v1.schema.json`, `packages/character-engine/src/types.ts` | Different manifest reference and parsed view contracts, plus frontend presentation types. |
| `crates/companion-core/src/{sessions,lib,snapshot,present}.rs`, `schemas/ui-snapshot.v1.schema.json` | Add only the selected tool category and accepted-event sequence to live snapshots. |
| `apps/desktop/src-tauri/src/user_idle.rs`, `apps/desktop/src-tauri/src/lib.rs` | Local platform idle provider and probe throttle. |
| `apps/desktop/src-tauri/src/{bubble,notice,main,prefs}.rs`, `apps/desktop/src-tauri/capabilities/default.json` | Native geometry, window lifecycle, caller validation, preview, settings, and receive-only event permissions. |
| `apps/desktop/bubble.html`, `apps/desktop/src/bubble.{ts,css}`, `apps/desktop/vite.config.ts` | Bubble entry point, direction, accessible plain text and motion. |
| `packages/character-engine/src/{speech,director,index}.ts` | Time/context policy, rendering templates, timed speech pose at Group 1 reaction priority. |
| `apps/desktop/src/{ipc,overlay,preview}.ts`, `apps/desktop/preview.html` | Existing overlay events and IPC; preview key selector and action. |
| `characters/test-pack/dialogue.vi.json`, `crates/character-pack/tests/view.rs` | Tiny staged dialogue variant; preserve the shipped no-dialogue manifest and golden. |
| `tools/install-rose-chibi.sh`, `tools/{check-rose-dialogue.py,test_check_rose_dialogue.py,rose-dialogue-blocklist.txt}`, `.github/workflows/ci.yml` | Two-source install and offline authored-content checks; CI adds enforcement when content lands. |
| `characters/rose-chibi/dialogue.vi.json`, `schemas/examples/rose-chibi.manifest.v1.json`, `docs/validation/ROSE_DIALOGUE.md` | Voice-approved corpus, declaration, actual validation evidence. |

### Task 1: Validate and atomically install optional dialogue in Rust

**Files:** Create `crates/character-pack/src/dialogue.rs`, `crates/character-pack/tests/dialogue.rs`. Modify `crates/character-pack/src/{manifest,validate,view,lib,install}.rs` (`PackManifest`, `validate_dir`, `pack_view`, copy paths), `crates/character-pack/src/bin/u2ac-pack.rs` (validate CLI warning output), `crates/event-protocol/src/event.rs` (`label_char_ok` visibility).

**Interfaces:**
- Consumes `validate_dir(&Path) -> Result<ValidPack, Vec<PackError>>`, `pack_view(&ValidPack, impl Fn(&Path) -> String) -> PackView`, manifest `poses`/`interactions`.
- Produces `PackManifest.dialogue: Option<DialogueRef>`, `DialogueRef { file: String, lang: String }`; `ValidPack.dialogue` and `PackView.dialogue: Option<Dialogue>` (`PackView` omits `None`), `ValidPack.warnings: Vec<String>` forwarded to existing `PackView.warnings`.
- `Dialogue { schema_version: String, address: DialogueAddress, lines: BTreeMap<String, Vec<DialogueLine>> }`; `DialogueAddress { default: String, choices: Vec<String> }`; `DialogueLine { text: String, pose: Option<String>, when: Option<DialogueWhen> }`; `DialogueWhen { night: bool }`. Public fields, serde snake case, cloneable; omit absent optional fields. A validated `Dialogue` always has `schema_version == "1.0"`. Export `dialogue::{dialogue_text_ok(text: &str) -> bool, render_dialogue_text(text: &str, address: &str) -> String, dialogue_duration_ms(text: &str) -> u64}`; `label_char_ok(c: char) -> bool` becomes public without changing event validation.

- [ ] **Step 1: Add Rust regression tests.** Copy `characters/test-pack` into a temp dir, explicitly strip its dialogue reference for the legacy case. Set a new reference and write raw bytes for malformed cases. Assertions:
  ```rust
  // legacy_and_parsed_view
  assert!(legacy.manifest.dialogue.is_none());
  assert!(legacy_view_json.get("dialogue").is_none());
  assert_eq!(parsed_view.dialogue.unwrap().lines["click.head"][0].text, "Em chào {goi}!");
  // unknown_key_is_warning (topic.demo), not a fatal error or a dropped key
  assert_eq!(view.warnings.len(), 1);
  assert!(view.dialogue.unwrap().lines.contains_key("topic.demo"));
  // dialogue_text_bounds
  assert!(dialogue_text_ok(&"ế".repeat(140)));
  assert!(!dialogue_text_ok(&"ế".repeat(141)));
  assert!(!dialogue_text_ok("abc\u{202e}def"));
  assert_eq!(render_dialogue_text("{Goi} ơi, em thấy {ten} rồi", "chị"), "Chị ơi, em thấy chị rồi");
  assert_eq!(dialogue_duration_ms(&"ế".repeat(100)), 8000);
  // validated_address_expansion_is_valid_bubble_text
  let template = "{Goi} ơi, em thấy {ten} và {goi}!";
  assert!(dialogue_text_ok(&render_dialogue_text(template, "anh")));
  assert!(dialogue_text_ok(&render_dialogue_text(template, "chị")));
  ```
  Assert `u2ac-pack validate` exits 0 and emits a warning to stderr for `topic.demo`. Table-driven `dialogue_invalid_files` asserts `validate_dir(...).is_err()` for 524289 bytes, invalid UTF-8, 2001 total lines across keys, empty/overlong text, newline or bidi text, `{wat}`, unmatched brace, missing pose, non-bool `night`, extra `when` field, or missing/invalid address default. Also reject dialogue `schema_version` of `"2.0"`, `"1.1"`, or missing; `"1.0"` passes. `invalid_address_cannot_escape_template_validation`: each of `"a\u{061c}nh"`, `"a\u{2028}nh"`, `"a\u{2029}nh"` fails as a choice (even for a file without placeholders) and as the default; each also fails `dialogue_text_ok` after expansion into the template above. A 139-scalar template containing `{goi}` with a valid 48-scalar address must fail if expansion exceeds 140. Assert 524288 bytes (pad valid file with spaces) and 2000 lines pass. `dialogue_install_rejects_unsafe_or_bad_replacement` rejects absolute/parent paths, linked file and linked directory (Unix), and asserts bytes of a previous good installation remain intact after each failed replacement. `copy_snapshot_keeps_dialogue_off_asset_scope` asserts copied and parsed JSON exists and the only `ValidPack.files` paths are images.
- [ ] **Step 2: Run `cargo test -p u2ac-character-pack --test dialogue`.** Expect missing API errors or validator accepting invalid input.
- [ ] **Step 3: Implement the contract.** Share directory component/canonical containment checks with referenced images; require safe relative `.json` with no hidden, traversal or symlink components, not `manifest.json`; reject empty/whitespace-only lines. Read with `take(512 * 1024 + 1)` and parse only after byte/UTF-8 checks; reject any dialogue `schema_version` other than `"1.0"`. Use one character predicate (`label_char_ok` plus exclusion of U+061C, U+2028 and U+2029) for source dialogue, address default/choices and `dialogue_text_ok` at the IPC boundary. Address choices are distinct nonblank strings, 1–48 Unicode scalars; default must pass the same check and occur in choices. Run the complete `dialogue_text_ok` check on each source line and on its expansion for every choice (including uppercase substitutions); language tag is nonempty safe ASCII alphanumerics/hyphens. Reject unrecognized braces and fields; allow extensible keys, warning once per unknown key (use escaped/bounded diagnostic text). Know §5.3 static keys, actual menu/zone IDs and calendar pose IDs from `interactions`. Forward warnings through PackView and print them to stderr in `u2ac-pack validate` without changing its exit status (keep `view` stdout clean JSON). Plain `click.head/belly/tail` are recognized only when declared; `topic.*`/`weather.*` are not active. Include the JSON in `install_pack`'s existing staging copy and `copy_pack_snapshot` via the secure copy helper with a caller-provided byte cap; keep `ValidPack.files` images-only for `register_snapshot_view` and asset protocol scope. Existing atomic validate/rename and rollback stay unchanged.
- [ ] **Step 4: Run `cargo test -p u2ac-character-pack -p u2ac-event-protocol`.** Expect PASS, including legacy packs and the new failure cases.
- [ ] **Step 5: Commit** the listed files as `feat(pack): validate and install optional dialogue`.

### Task 2: Schema and renderer types

**Files:** Modify `schemas/character-pack.v1.schema.json`, `schemas/pack-view.v1.schema.json`, `packages/character-engine/src/types.ts`. Create `packages/character-engine/test/dialogue-schema.test.ts`.

**Interfaces:**
- Consumes Task 1 manifest/view JSON shape and Task 3 live metadata wire names. Produces `PackView.dialogue?: Dialogue`; `Dialogue { schema_version: '1.0'; address: { default: string; choices: string[] }; lines: Record<string, DialogueLine[]> }`; `DialogueLine { text: string; pose?: string; when?: { night: boolean } }`; `SpeechMode = 'chatty' | 'quiet' | 'silent'`; `ToolCategory = 'read' | 'code_edit' | 'search' | 'shell' | 'test' | 'mcp' | 'subagent' | 'other'`; `UiSnapshot.tool_category?: ToolCategory`, `UiSnapshot.activity_seq?: number`. Existing `index.ts` re-exports `types.ts`.

- [ ] **Step 1: Write Ajv2020 tests** loading each real schema and cloning the Rose example and test-pack golden respectively (delete `dialogue` from each clone first):
  ```ts
  expect(manifestOk({ ...manifest, dialogue: { file: 'dialogue.vi.json', lang: 'vi' } })).toBe(true);
  expect(manifestOk({ ...manifest, dialogue: { file: '../a.json', lang: 'vi' } })).toBe(false);
  expect(viewOk({ ...view, dialogue: parsed })).toBe(true); // 'click.head': [{text:'Em đây!',when:{night:false}}]
  expect(viewOk({ ...view, dialogue: { ...parsed, lines: { 'future.key': [{ text: 'Em đây!' }] } } })).toBe(true);
  ```
  `legacy_omits_dialogue` passes both old shapes; `parsed_shape_is_strict` rejects a manifest reference in `PackView`, a 141-code-point text, missing `when.night`, extra `when` members, `night: 'yes'`, and dialogue `schema_version: '2.0'`.
- [ ] **Step 2: Run `npm test -- dialogue-schema`.** Expect both valid dialogue shapes to fail on `additionalProperties`.
- [ ] **Step 3: Add optional properties using direct properties in the manifest schema and `$defs` in the view schema.** Keep manifests and views at `1.0`; mirror per-property checks, not filesystem/byte/global count/placeholder/pose/default-membership invariants (Rust owns those). Add the exported TS shapes; do not add placeholder mood or audio fields yet.
- [ ] **Step 4: Run `npm test && npm run typecheck`.** Expect PASS.
- [ ] **Step 5: Commit** the listed files as `feat(schema): describe optional dialogue reference and view`.

### Task 3: Expose tool category and activity from the Rust reducer

**Files:** Modify `crates/companion-core/src/{sessions,lib,snapshot,present}.rs`, `crates/companion-core/tests/reduce.rs`, `apps/desktop/src-tauri/tests/ingress.rs`, `schemas/ui-snapshot.v1.schema.json`, `fixtures/golden/*.jsonl` (generated tracked scenarios only).

**Interfaces:**
- Consumes existing `ToolCategory`, `Core::apply(&AgentEvent, u64) -> bool`, `Core::observe(u64) -> UiSnapshot`, `present(&UiSnapshot, Option<&Override>, u64) -> (UiSnapshot, bool)`.
- Produces `UiSnapshot.tool_category: Option<ToolCategory>` and `activity_seq: Option<u64>` (serde default + skip `None`). Category comes from the winning session's active tool, not from reverse mapping state. Activity counts accepted events only. No event identifiers or payloads on the wire. Existing `Runtime::tick` compares snapshots structurally and calls `present`; no change needed in runtime.

- [ ] **Step 1: Write reducer tests** with existing event constructors and fixed milliseconds:
  ```rust
  // working_keeps_category_and_activity; switch from MCP to Other with both active
  assert_eq!(mcp.state, P::Working);
  assert_eq!(other.state, P::Working);
  assert_eq!(mcp.tool_category, Some(T::Mcp));
  assert_eq!(other.tool_category, Some(T::Other));
  assert_eq!(other.activity_seq, mcp.activity_seq.map(|n| n + 1));
  // duplicate and preview tests
  assert_eq!(core.observe(then).activity_seq, other.activity_seq); // duplicate event
  assert_eq!((preview.tool_category, preview.activity_seq), (None, None));
  ```
  Also assert an accepted same-category event changes only presentation/accepted sequence if counts and state are unchanged, an attention snapshot has no category, and nonwinning sessions cannot supply the category. In `twelve_sessions_two_providers_over_socket`, the same-state accepted Codex tool end now emits a snapshot: assert state/category remain `Terminal`/`Shell`, active count remains 12 and activity advances by one; preserve the assertion that Claude’s shell remains shown.
- [ ] **Step 2: Run `cargo test -p u2ac-companion-core --test reduce`**; expect missing fields.
- [ ] **Step 3: Attach the category to the existing session ranking result.** Preserve tie-breakers, priority, counts and transient timing. Increment a saturating counter only after `Sessions::apply` accepts; keep absent at zero; clear category on non-listening and both metadata fields on non-live overrides. Add optional schema properties. Regenerate via `UPDATE_GOLDEN=1 cargo test -p u2ac-companion-core --test golden golden_files_match`; inspect diff for only metadata and corresponding `seq` increments.
- [ ] **Step 4: Run `cargo test -p u2ac-companion-core -p u2ac-desktop && npm test`.** Expect PASS; no source/pose regressions.
- [ ] **Step 5: Commit** the listed files as `feat(core): provide local speech context in live snapshots`.

### Task 4: On-demand platform idle probe

**Files:** Create `apps/desktop/src-tauri/src/user_idle.rs` (unit tests inline); modify `apps/desktop/src-tauri/src/lib.rs` (export module); no new dependency.

**Interfaces:** Produces `#[derive(Default)] pub struct IdleProbe { /* last probe timestamp only */ }`, `IdleProbe::sample(&mut self, now_ms: u64, visible: bool, query: impl FnOnce() -> Option<u64>) -> Option<u64>`, `pub fn platform_idle_ms(main: &tauri::WebviewWindow) -> Option<u64>`. Task 8 owns the command guard and passes monotonic `Shell::now()`.

- [ ] **Step 1: Write `probe_limits_calls_and_keeps_no_result` and `unsupported_or_nonfinite_is_none`.**
  ```rust
  assert_eq!(probe.sample(0, false, || panic!("hidden")), None);
  assert_eq!(probe.sample(0, true, || Some(180_000)), Some(180_000));
  assert_eq!(probe.sample(9_999, true, || panic!("too soon")), None);
  assert_eq!(probe.sample(10_000, true, || None), None);
  assert_eq!(probe.sample(10_001, true, || panic!("failed probes also throttle")), None);
  ```
  Test `seconds_to_ms(-1.0)`, `NaN`, infinity return `None`, `1.25` returns `Some(1250)` (compile helper on macOS and in tests); Linux backend rejection test must not require `$DISPLAY`.
- [ ] **Step 2: Run `cargo test -p u2ac-desktop user_idle`.** Expect missing `IdleProbe` or failed timing assertions.
- [ ] **Step 3: Implement.** Linux: check the GTK display is X11, not merely that `DISPLAY` is set under Wayland; small FFI loaded via existing `libc` (`libX11.so.6`, `libXss.so.1`; return `None` when missing). Use XOpenDisplay, XDefaultRootWindow, XScreenSaverQueryExtension/AllocInfo/QueryInfo, XFree/XCloseDisplay; ABI per `X11/extensions/scrnsaver.h`, copy out only `idle` milliseconds, free on every exit. Query on the native UI thread. macOS: link `CoreGraphics` framework, call `CGEventSourceSecondsSinceLastEventType` for combined session (`0`) and any input (`u32::MAX`); convert finite nonnegative seconds. Other platforms return `None`. No background service, file, log, or cache of the returned sample.
- [ ] **Step 4: Run `cargo test -p u2ac-desktop user_idle && cargo clippy -p u2ac-desktop --all-targets -- -D warnings`.** Expect PASS; macOS build is covered by existing CI.
- [ ] **Step 5: Commit** the two files as `feat(desktop): query idle time locally on X11 and macOS`.

### Task 5: Opaque, receive-only bubble page

**Files:** Create `apps/desktop/bubble.html`, `apps/desktop/src/bubble.ts`, `apps/desktop/src/bubble.css`, `apps/desktop/test/bubble.test.ts`; modify `apps/desktop/vite.config.ts` (`rolldownOptions.input`).

**Interfaces:** Task 8 sends a targeted `u2ac://bubble` event to `bubble` only, payload `{ text: string; tail: 'left' | 'right' | 'down'; mini: boolean; reduced_motion: boolean; visible: boolean }`; `visible:false` fades out (text clears after transition or on replacement); Rust hides the native window after 120 ms for normal expiry and immediately for hard suppression. Produces `bindBubble(node: HTMLElement): Promise<void>` in `bubble.ts` (entry binds `#bubble`); after the event listener registers, set `document.title = 'u2ac-bubble-ready'` for native readiness. No `invoke` or JS emit in this page.

- [ ] **Step 1: Add `bubble_only_renders_text_and_latest_payload`** with DOM and `listen` stubs like `apps/desktop/test/notice.test.ts`:
  ```ts
  expect(text.textContent).toBe('<img src=x> Em đây!');
  expect(text.querySelector('img')).toBeNull();
  expect(pane.dataset.tail).toBe('left');
  expect(pane.dataset.mini).toBe('true');
  expect(pane.dataset.reducedMotion).toBe('true');
  expect(titleWhenListenResolved).toBe('u2ac-bubble-ready');
  ```
  Deliver hide, then a newer show before 120 ms, advance fake timers and assert text still equals the newer show. Test reduced hide clears synchronously.
- [ ] **Step 2: Run `npm test -- apps/desktop/test/bubble.test.ts`.** Expect missing entry/binder.
- [ ] **Step 3: Implement page and Vite entry.** Only assign `textContent` to the text node; `role="status"`, no tabbable controls. Opaque native matte and solid contrasting rounded panel with a tail drawn within the reserved edge strip (no window transparency); max logical width 260 px, 4-line clamp with long-word wrapping; 14 px/18 px line height, Mini 12 px/16 px. Fade panel content over 120 ms, not the native surface; CSS honors reduced flag or system media query. Native outer size from Task 8 is 260×96 (Mini 260×88) logic; reserve room for 4 lines plus padding and tail. Normal fade-in maps with content initially at opacity 0; ensure the first paint can transition.
- [ ] **Step 4: Run `npm test && npm run build -w apps/desktop`.** Expect PASS and `apps/desktop/dist/bubble.html` in output.
- [ ] **Step 5: Commit** the listed files as `feat(ui): render the speech bubble as an opaque local page`.

### Task 6: Two-source installer and content checks (before voice approval)

**Files:** Modify `tools/install-rose-chibi.sh`, `crates/character-pack/tests/installer.rs`, `.github/workflows/ci.yml`. Create `tools/check-rose-dialogue.py`, `tools/test_check_rose_dialogue.py`, `tools/rose-dialogue-blocklist.txt`.

**Interfaces:** Consumes Task 1 CLI `u2ac-pack validate|view DIR` / `install DIR STORE`. Produces `python3 tools/check-rose-dialogue.py --pack-cli PATH MANIFEST DIALOGUE`; exits nonzero with key/line diagnostics. Python `required_counts(manifest: dict) -> dict[str, int]` and `check_content(manifest: dict, dialogue: dict, blocked: list[str]) -> list[str]`; required keys/minima are §5.3 expanded from manifest zones, menu IDs and **distinct** calendar poses. Installer keeps its one optional image-source argument and never reads dialogue from it.

- [ ] **Step 1: Add failing tests.** `test_required_counts` asserts with the checked-in Rose manifest `counts['greet.noon'] == 8`, `counts['idle.chat'] == 80`, `counts['menu.feed'] == 12`, `counts['festival.festival-spring'] == 5`, `len(counts) == 41`, `sum(counts.values()) == 492`; duplicates and repeated festival dates must not inflate counts. `test_content_errors` asserts sparse counts, an NFC/case/whitespace-equivalent duplicate across keys, a prohibited whole word/phrase, and obvious wrong first-person address each fail; an implicit subject passes without false positives on word substrings. In `installer.rs`, build a repo-shaped temp copy of installer + manifest with a tiny valid dialogue file, independent of the actual corpus. Reuse that repo-copy fixture for the failure variants; keep the existing installer tests running against the real repo path. Assert installed dialogue equals repo bytes even when image-source file contains a different string; nonexistent repo dialogue and pose-aware/dialogue-unaware CLI probe both fail without writing an install or prefs. Update the existing mocked probe outputs to include parsed dialogue when they simulate a current CLI. In `test_synthetic_corpus_end_to_end`, pass the absolute `U2AC_PACK_CLI` env path to the checker; assert a generated full-count corpus passes, then make a pose reference invalid and assert the real Rust validator makes the checker fail. Treat a missing or non-executable CLI env path as a setup error, not a skipped test.
- [ ] **Step 2: Run the red checks from the repo root.** Run the Rust installer tests separately so a red Python run does not skip them. Expect the build to succeed and the tests to fail on missing checker implementation or unsupported installer behavior, not a missing binary.
  ```bash
  cargo build --locked -p u2ac-character-pack --bin u2ac-pack && \
    U2AC_PACK_CLI="$PWD/target/debug/u2ac-pack" python3 -m unittest discover -s tools -p test_check_rose_dialogue.py
  cargo test -p u2ac-character-pack --test installer
  ```
- [ ] **Step 3: Implement installer and checker.** If example manifest declares `dialogue`, stage the named file from `characters/rose-chibi`, not the external art directory. Extend the existing probe with its own tiny dialogue and check the parsed field (and pose); even an already installed pose-aware CLI that ignores dialogue must stop before the real install. Preserve the lock, atomic install, prefs update and offline fallback. Checker stages a tempfile pack from the supplied manifest and dialogue plus a synthetic 2×2 valid PNG/WebP for each referenced asset (reuse `characters/test-pack/poses/idle.png` and a tiny embedded static lossless WebP byte string generated once and verified through Rust; the checked-in two-frame WebP is intentionally invalid for this use). Call real `u2ac-pack validate` on staging, never require proprietary art. Independently enforce schema-independent content policy: declared Rose address exactly `default: anh`, choices `[anh, chị]`, counts, NFC/case-fold/whitespace-normalized uniqueness and word/phrase blocklist. Flag overt wrong first-person pronouns; implicit subject and tone are semantic and require a human read, not a regex pretending to parse Vietnamese. In Linux CI after `cargo test --workspace`, explicitly build the CLI and run the Python suite with `U2AC_PACK_CLI` exactly as in Step 2. Task 11 adds the mandatory checked-in corpus command after this build on the same job.
- [ ] **Step 4: Rerun both Step 2 commands in order.** Expect build and both suites to PASS, including the end-to-end checker test with the freshly built CLI.
- [ ] **Step 5: Commit** the listed files as `feat(rose): stage repo dialogue and check authored coverage`.

### Task 7: Deterministic speech selection and pose reaction

**Files:** Create `packages/character-engine/src/speech.ts`, `packages/character-engine/test/speech.test.ts`; modify `packages/character-engine/src/{director,index}.ts`, `packages/character-engine/test/director.test.ts`.

**Interfaces:**
- Consumes Task 2 types and Task 3 live metadata; Group 1 `Reaction { kind: 'zone' | 'busy' | 'burst' | 'menu'; effect: Effect | null }`, `PoseDirector.setDock(DockSide | null)` and attention > drag > reaction > dock > rest/variant priority.
- Produces `SpeechPrefs { mode: SpeechMode; address: string | null }`; `SpeechEvent = { type: 'click'; zone?: string; reaction?: Reaction } | { type: 'menu'; id: string } | { type: 'drag.start' | 'drag.drop' | 'dock.enter' }`; `SpeechLine { key: string; text: string; pose?: string; durationMs: number }`; `SpeechOffer = SpeechLine & { offerId: number }`.
- `new SpeechDirector(rng: () => number)`; `setView(view: PackView | undefined): void`; `pause(): void` invalidates the pending offer, drops transient interactions/idle continuity and re-arms timers on resume (preserve committed history, greeting/overnight ledger and cooldown); `pick(input: { snapshot: UiSnapshot; prefs: SpeechPrefs; nowMs: number; localTime: Date; event?: SpeechEvent; idleSampleMs?: number | null }): SpeechOffer | null`; `settle(offerId: number, displayedAtMs: number | null): boolean` (returns true only for a newly committed display; `null` rejects). `nowMs` and `displayedAtMs` share a monotonic clock; `localTime` is local civil time; absent idle property = no new sample, `null` = unknown. Export `speechBlocked(snap: UiSnapshot): boolean` for the three attention states; `PoseDirector.reactToSpeech(pose: string, now: number): void` and `clearSpeechReaction(): void` (do not clear Group 1 interaction reaction). `index.ts` re-exports speech.

- [ ] **Step 1: Write failing tests** with injected RNG and dated inputs. Use complete/minimal fixture pools per test, and a view without dialogue when testing legacy. Unless testing acknowledgement, settle each non-null offer as displayed from the harness at its fake `nowMs`:
  ```ts
  expect(pickAt(5_999, preparedClickThenTick)).toBeNull();
  expect(pickAt(6_000, preparedClickThenTick)?.key).toBe('work.thinking');
  expect(clickAt(1, 'head')?.key).toBe('click.head'); // immediately replaces current sentence
  expect(atNight(23, 0)?.key).toBeUndefined(); // no automatic greeting/chat
  expect(nightClickAt(5, 59)?.key).toBe('idle.night');
  expect(firstAfterGuard(6, 0)?.key).toBe('greet.morning');
  expect(viText('chị', '{Goi} ơi, em thấy {ten} và {goi}!')).toBe('Chị ơi, em thấy chị và chị!');
  expect(durationFor(1)).toBe(3000);
  expect(durationFor(40)).toBe(4900);
  expect(durationFor(100)).toBe(8000);
  ```
  `night_condition_truth_table`: on a night-eligible `idle.night` key, absent and `true` lines are eligible and `false` is not; on daytime `click.head`, absent and `false` are eligible and `true` is not. Use a one-line pool for each row and assert its text or `null`; an unconditioned `greet.morning` line still cannot speak at night.
  `offer_rejection_does_not_spend_eligibility`: for a greeting, care reminder and open work window, `settle(first.offerId, null) === false` and a next-tick `pick()` in the same valid context returns the same key and text with fixed RNG (no history, cooldown or one-shot spent). Accept the retry with `settle(retry.offerId, nowMs) === true`; assert an immediate automatic pick is suppressed and later picks honor the committed one-shot/window. In a two-line click pool, reject the first offer then expect the same text on retry; once accepted, expect the other text next. `stale_offer_cannot_commit_or_clear_new_offer`: offer A, pause or switch pack, offer B, settle A with a display timestamp and assert false; settle B and assert true, then settle B again and assert false. Verify no history/care/schedule changes from stale A.
  Pin the 6 s boundary with a pre-opened work window (e.g. busy ≥15 s before the click). `recent_ten_and_small_pools`: with 11 eligible lines RNG 0 yields 11 distinct before reuse; with 2 alternate; singleton still speaks; `when.night` filters before history. `idle_and_work_windows`: injected RNG 0/near-1 hits 5/8 and 12/20 min idle bounds, 15/40 and 90/240 s work bounds (assert floor-based millisecond upper endpoint), no second line in one shared window across thinking/tools/success/interrupted/multi. `silent_and_nonlive`: all auto/drag null in silent; click/menu respond; demo/preview, attention, and missing dialogue always return null. `interaction_calendar_and_work_keys` pins zone/menu IDs, third click, drag edges, dock, first idle→busy, MCP vs Other and Subagent, completion vs interruption, calendar dates, and all five greeting boundaries with no return greeting twice in the same segment. `care_guards` pins long at 25 min once per busy streak, stuck at 8 min, sit at 60 min with samples, ≥180000→≤10000 ms comeback, 15 min between care, completion/click at 23:00 and no second late-night reminder on the next calendar day at 05:59. `unknown_idle_breaks_continuity`: samples known→null→0 yield no comeback and restart sitting clock. `same_state_activity_delays_stuck`: activity sequence advances at minute 7 in the same state; no line at minute 8; eligible at minute 15 (keep long out of the fixture). In `director.test.ts`, assert speech pose wins ordinary reaction/dock but not drag or attention, expires exactly at 2600 ms, and `clearSpeechReaction()` preserves ordinary reaction.
- [ ] **Step 2: Run `npm test -- speech director`.** Expect missing speech API or failed timing/priority assertions.
- [ ] **Step 3: Implement selection policy.** Do not queue stale sentences. Use §5.2/5.3 and these boundary decisions:
  - Guard no dialogue/non-live/attention first and invalidate pending offers. Record the last 10 **committed** normalized source texts per key across mode changes; reset pack-specific ledgers on pack change. Filter candidates before history: absent `when` → eligible both day and night; `when: {night:true}` → night only; `when: {night:false}` → day only. `when` never makes a contextually disallowed key eligible. Preview auditions all entries regardless of `when`. With ≤10 eligible distinct texts exclude only the immediately previous line if possible; for conditional subsets with no recent-free candidate fall back to that same rule. Count rendered Unicode scalar values (`Array.from(text).length`). Expand recognized placeholders in one pass using supported preference or pack default, `{ten}` → address, `{Goi}` → uppercase first scalar.
  - Schedule from entering eligible idle or busy, on a mode change and after a line from that schedule; integer uniform intervals inclusive of minima and maxima. No work start merely on startup already busy, but start the window; `work.start` on an observed restful→busy edge is outside the shared window and still respects 6 s. `interrupted` is the only failure line; `error` is silent. On an open work window, prefer `work.tool.<category>` for the active category (including Subagent), then `work.multi` for `multi_agent` without a matching tool line, then thinking for processing/planning. Completion/interruption are edge candidates in the same window: only while their state is current, never replay on return to idle. Use exactly these busy states: `processing`, `planning`, `working`, `coding`, `reading`, `searching`, `terminal`, `testing`, `multi_agent`. Restful states are `idle`, `greet`, `sleeping`; all non-busy states end busy and stuck timing. Keep continuous busy time through busy-state changes and use `(state, activity_seq)` for stuck. One stuck reminder per unchanged run, one sit reminder per uninterrupted presence interval, and one `work.long` per busy streak. A normal completion after 23:00 can trigger **only** §5.5 late-night care, the explicit exception to night click-only speech; otherwise night has no autonomous line. A night click/menu may use `care.late-night` in non-silent if eligible, otherwise `idle.night`. Night ID is the starting local calendar date (use date arithmetic, not subtraction of 24 h across DST).
  - Rank explicit click/menu (immediate, including keyboard pat/selection) > drag/dock (normal 6 s gate, muted in silent) > care (late-night, long, stuck, sit) > comeback > matched calendar pose key > first period greeting > idle chat, with work start and window candidates on their own state branches. Festive speech once per calendar day, day/restful only; first greeting only for the current period on local date, with OS presence when known. Periods use half-open local-hour ranges [6,9), [9,11), [11,13), [13,18), [18,23); night is [23,24) ∪ [0,6). A comeback can wait only for the current 10 s fresh sample interval if blocked by cooldown or a higher-priority sentence; require adjacent known samples; `null`/pause breaks continuity. Near-zero presence threshold is ≤10 s for comeback; sitting treats ≥3 min as away and measures 60 min of continuously observed presence from first known present sample. Cooldown for all non-click/menu output 6000 ms; care also needs a shared 900000 ms gap including `work.long`. Local silence suppresses all auto and drag speech, not voluntary clicks/menu. Group 1 pose results inform busy/burst; if no reaction pose, detect a three-tap burst within 1200 ms using speech's bounded click history, and resolve zone IDs independently of whether that zone has a pose. On sparse packs a missing `click.burst` can fall back to busy/zone; do not invent lines or unrecognized keys.
  - Reserve one offer at a time with a monotonically increasing `offerId` (never reset IDs). Keep updating snapshot/clock/idle observations even while an offer is outstanding, but `pick` cannot produce another until settlement or invalidation. Store the selected text and its eligibility scope with the offer (e.g. greeting period, busy/stuck run, idle presence interval or work-window instance). `settle` ignores stale or already settled IDs without affecting the current offer. Rejection releases only the reservation; no new cooldown, history, ledger or next-window schedule. On accepted current offer, use `displayedAtMs` for global and care cooldown, record history, and consume only the original eligibility scope; never stamp a newer scope or overwrite a newer window deadline. Retry by selecting again from fresh observations: a rejected work-window line leaves its window open, and an unconsumed greeting/reminder can be reoffered while still eligible. Do not replay a click/menu or an expired state edge just because its display failed. Pause, pack replacement, leaving live/entering attention or speech-mode/address changes invalidate the reservation before accepting any later acknowledgement.
  - `reactToSpeech` sets a separate 2600 ms reaction slot; drag/attention stay above it. Clear on attention/non-live/pack changes; `clearSpeechReaction` is also called from the overlay on hard suppression. Group 1 particles still consume only `Reaction`.
- [ ] **Step 4: Run `npm test && npm run typecheck`.** Expect PASS.
- [ ] **Step 5: Commit** the listed files as `feat(engine): select dialogue with context and speech pacing`.

### Task 8: Native bubble, IPC, and tray

**Files:** Create `apps/desktop/src-tauri/src/bubble.rs` (bin module and unit tests). Modify `apps/desktop/src-tauri/src/{main,notice,prefs}.rs` (`Shell`, `setup`, `finish_pack_action`, visibility, motion and notice hooks, command handler; notice geometry; persisted prefs), `apps/desktop/src-tauri/capabilities/default.json`.

**Interfaces:**
- Consumes Group 1 `crate::body::{Rect, DockSide}` (physical geometry), `Prefs.{scale,docked,reduced_motion}`, `apply_scale`, `dock_on_drop`, the main resize/move paths; Tasks 1 `PackView.dialogue` and `dialogue_*` helpers, 4 `IdleProbe`, 5 bubble protocol.
- `prefs::SpeechMode { Chatty, Quiet, Silent }` (`serde(rename_all = "snake_case")`, `Chatty` default); `Prefs.speech_mode: SpeechMode`, `Prefs.speech_address: Option<String>` (unset = pack default). Existing `Prefs.click_through` is part of the IPC contract.
- `bubble::Tail { Left, Right, Down }` (snake case on wire), `bubble::place_bubble(avatar: Rect, work: Rect, notice: Option<Rect>, size: (u32, u32), gap: i32, docked: Option<DockSide>) -> Option<(Rect, Tail)>`, `notice::notice_rect(main: &WebviewWindow, list: &NoticeList, avatar_visible: bool) -> Option<(PhysicalPosition<i32>, PhysicalSize<u32>)>` uses the **same** physical target as native notice placement. Convert that tuple to `body::Rect` in the bin; `notice.rs` is a library module and does not depend on G1 bin `body.rs`.
- Main-only Tauri commands `show_bubble(window: WebviewWindow, shell: State<'_, Shell>, text: String, duration_ms: u64) -> Result<bool, &'static str>`, `hide_bubble(window, shell) -> Result<(), &'static str>`, `get_user_idle_ms(window, shell) -> Result<Option<u64>, &'static str>`, `set_bubble_system_motion(window, shell, on: bool) -> Result<(), &'static str>` (ephemeral system preference; does not modify prefs). Use `#[tauri::command(rename_all = "snake_case")]` on `show_bubble`: invoke args `{ text, duration_ms }`. `true` acknowledges a ready WebView whose show and targeted content dispatch both succeeded on the UI thread (not proof of painted pixels); `false` means suppressed, including not ready or no placement. Native errors return `Err`. `hide_bubble` is a hard immediate hide.
- Preview-only `try_dialogue(window, shell, key: String, roll: f64) -> Result<bool, &'static str>`; choose `floor(roll * len)` for `0 <= roll < 1` from current pack key, all conditions eligible for audition, then render address, compute duration, and call the common native mechanism. No generic text IPC from preview. Native guards still apply. `u2ac://avatar-visible` to `main` only (boolean), emitted on native visibility changes; `get_avatar_visible(window: WebviewWindow) -> Result<bool, &'static str>` is `main`-only initial read for Task 10's existing `watchValue`.

- [ ] **Step 1: Add bin/prefs unit tests** using pure helpers or mock caller labels (`require_label` already tested this way):
  ```rust
  // reject show/hide/idle/visibility/motion from preview, notice and bubble; allow main
  assert!(check_show("main", &"ế".repeat(140), 8000).is_ok());
  assert!(check_show("main", &"ế".repeat(141), 8000).is_err());
  assert!(check_show("main", "x\u{202e}y", 8000).is_err());
  assert!(check_show("main", "Em đây!", 8001).is_err());
  assert!(check_show("bubble", "Em đây!", 3000).is_err());
  // geometry, logic coords at a 1x monitor
  assert_eq!(candidate((500, 300), None, None), Some(((530, 196), Tail::Down))); // 320×320 avatar, 260×96 bubble, 8px gap
  ```
  `negative_origin_and_notice_wins`: avatar `(-660, 40, 320, 320)`, work `(-980, 30, 980, 650)`, physical bubble `(520,192)` and gap 16 (2×): no side fits, expect `None`. Repeat with work `(-1900,30,1900,650)`, notice `(-1222,40,520,88)` in left slot, right slot unavailable → `None`; without notice left slot gives `Tail::Right` and bounds inside work. Assert left/right-docked use only the inside side and bottom-docked uses above. `latest_bubble_wins`: replace generation A with B then deliver A's timeout and fade completion, B remains; hard-hide B and deliver both delayed callbacks, no active item. Also assert a notice appearing causes active bubble to relocate or disappear before overlap, and `show_without_ready_or_placement_is_not_acknowledged`: false, no payload retained or expiry armed; the title notification alone does not show a bubble later. `old_speech_prefs_defaults_and_round_trip`: old JSON defaults `Chatty`/`None`; `Quiet`/`chị` round-trips with Group 1 settings. `speech_tray_uses_pack_default_and_valid_choices`: stale `anh` against choices `["bạn"]` checks default `bạn`; no dialogue disables both lists. `try_dialogue_selects_current_pack_only`: caller `preview` + index from roll selects known line/address; unknown key, other caller, nonfinite or out-of-range roll never displays.
- [ ] **Step 2: Run `cargo test -p u2ac-desktop --bin u2ac-companion`.** Expect missing functions/API or failure of geometry/lifecycle assertions.
- [ ] **Step 3: Implement native lifecycle.** Use `WebviewWindowBuilder(App("bubble.html"))` and `notice.rs`'s Linux related view, GTK empty input shape plus `set_ignore_cursor_events(true)`, no focus/decorations/shadow/taskbar, always on top, opaque background. In `setup`/successful pack switch create only for parsed dialogue (after app state is managed), reuse across utterances, destroy on a switch to no dialogue. Keep an active payload/deadline and generation in memory. Use title readiness from Task 5 to mark the current bubble instance ready for new shows; reject requests before readiness without queuing or replaying them. Return true and start expiry only after show and targeted content dispatch succeed (hide on a partial native failure, do not leave an active line); no generic event emit permission. Use normal visual fade-in/out 120 ms; timers for expiry/hide check generation on the UI thread. On move/resize/scale-factor and dock updates, reposition without restarting deadline. Center above first, physically contain in avatar monitor work area; otherwise left then right with side tail toward avatar; Left/Right dock use inside side, Bottom use above first. Use monitor scale for 8 logical px gap and dimensions, and physical coordinates for collision and final position. Reject placements overlapping avatar or notice; if no fit, hide rather than cover them. `sync_notices` must also sync an active bubble against the new planned notice rect, before the notice maps. No per-sentence WebView recreation or layout polling.
- [ ] **Step 4: Wire security, commands, tray and suppression.** Register commands in `generate_handler!`; retain runtime caller-label checks because app commands are registered globally. Add `bubble` to `default.json` windows with only event listen/unlisten (no new permissions or wildcard). Validate text and `[3000,8000]` at IPC. In `main.rs` guard current active dialogue, native avatar visibility, click-through and current attention before displaying; hard-hide on attention (Rust snapshot tick, before/alongside event, not after an image decode; keep `STATE` logs for presentation changes only, not metadata-only ticks), native Hide/CloseRequested, click-through, speech prefs changes and successful switch. Listen to system-motion flag plus stored reduced motion (both hide/fade timing paths). Do not hold settings/pack/runtime locks during GTK or menu operations. Poll idle only for visible avatar, caller main and dialogue pack, use `IdleProbe`, log nothing. Use Group 1 `CheckMenuItem` patterns and `Settings.changed()`/existing `PREFS_EVENT` as authoritative prefs. Add `Lời thoại` with ids `speech:chatty|quiet|silent` (`Nói nhiều` / `Ít nói` / `Im lặng`) and nested `Gọi bạn là` (`address:<index>`, labels from current pack, use safe `tray_label` treatment); rebuild on pack switch, validate index against displayed/current choices and keep checks mutually exclusive. Disable speech controls without dialogue. Set the motion state before the overlay requests a bubble.
- [ ] **Step 5: Run `npm run build -w apps/desktop && cargo test -p u2ac-desktop && cargo clippy -p u2ac-desktop --all-targets -- -D warnings`.** Expect PASS including no pack/preview/native regressions.
- [ ] **Step 6: Commit** the listed files as `feat(desktop): manage contextual speech in a native bubble`.

### Task 9: Small test-pack dialogue fixture without changing the legacy default

**Files:** Create `characters/test-pack/dialogue.vi.json`; modify `crates/character-pack/tests/view.rs`.

**Interfaces:** Consumes Task 1 `validate_dir`, `pack_view` and Task 2 PackView schema. The reference file is under `characters/test-pack` and ships with the resource directory. The existing bundled `manifest.json` stays a no-dialogue regression case. For dialogue tests/smoke, copy `test-pack` and add `dialogue: { file: 'dialogue.vi.json', lang: 'vi' }`, three inert zones (`head`, `belly`, `tail`: x=[0,1], y=[0,0.3], [0.35,0.65], [0.7,1] respectively, empty pose lists), one menu `sample` and one calendar pose `sample` using the existing idle image (`12-25`). For the menu use `poses: ['sample']`. Name the temp pack `test-dialogue` if installing it beside the bundled pack.

- [ ] **Step 1: Write `test_pack_dialogue_variant_serializes`** using the existing `copy_pack()` helper for the manifest and images. In this test only, run `std::fs::copy("../../characters/test-pack/dialogue.vi.json", d.join("dialogue.vi.json")).unwrap()` before attaching the variant manifest; do not alter the helper used in legacy tests. Assert the legacy view omits `dialogue`, parsed choices are `["anh", "chị"]`, the view validates under `schemas/pack-view.v1.schema.json`, warnings empty, one entry per expected key, and representative cases:
  ```rust
  assert_eq!(lines["click.head"].len(), 1);
  assert_eq!(lines["menu.sample"].len(), 1);
  assert_eq!(lines["festival.sample"].len(), 1);
  assert_eq!(lines["work.tool.mcp"].len(), 1);
  ```
- [ ] **Step 2: Run `cargo test -p u2ac-character-pack --test view test_pack_dialogue_variant_serializes`.** Expect missing fixture (copy fails).
- [ ] **Step 3: Add the fixture.** Include one short non-Rose product test line per §5.3 key with `menu.sample`/`festival.sample` in place of Rose-specific IDs (35 keys total). Include `{Goi}`, at least one `when: {"night":true}`, and one reference to `sample` pose. This is not the Rose corpus or owner voice material; all no-dialogue goldens remain valid.
- [ ] **Step 4: Run `cargo test -p u2ac-character-pack -p u2ac-desktop && npm test`.** Expect PASS and old/new fixture compatibility.
- [ ] **Step 5: Commit** the two files as `test(pack): add a small installed dialogue fixture`.

### Task 10: Connect speech to live overlay and character preview

**Files:** Modify `apps/desktop/src/{ipc,overlay,preview}.ts`, `apps/desktop/preview.html`, `apps/desktop/test/{overlay,preview}.test.ts`.

**Interfaces:** Consumes Task 7 speech/pose APIs, Task 8 IPC and visibility event, Group 1 `Reaction`/`zoneAt`, existing `watchPrefs`, `watchPack`, `watchValue`, `SnapshotGate`, `setDragging`, `dock_on_drop` and keyboard pat. Extend `ipc.ts` `Prefs` with `speech_mode: SpeechMode`, `speech_address: string | null`, `click_through: boolean`; preserve Group 1 fields. Produces no new public engine APIs. Preview selectors `#dialogue-key` (label `Khóa thoại`), `#try-dialogue` (button `Thử câu`), wrap in `#dialogue-preview`.

- [ ] **Step 1: Write failing desktop tests** in existing stub style (fake timers and mocked invoke/listen, test incremental callbacks and flush microtasks):
  ```ts
  expect(invoke).toHaveBeenCalledWith('show_bubble', { text: 'Em đây, chị!', duration_ms: 3220 });
  expect(invoke).toHaveBeenCalledWith('hide_bubble'); // attention wins before any unresolved image decode
  expect(invoke).toHaveBeenCalledWith('try_dialogue', { key: 'click.head', roll: 0.25 });
  ```
  `no_pack_does_not_poll_or_show`: 30 s yields no user-idle IPC or show. `poll_visible_at_10s_and_ignore_stale_result`: after visible startup, query at most once every 10 s; hidden/pack replacement invalidates pending sample; sample error is equivalent to `null`. `live_overlay_interaction_routes`: pointer and keyboard pat share handler, third pat can burst, menu uses exact ID; one drag start and one drop after successful native start, dock result dispatch at most once, resize/dock-generated moves do not re-arm. `rejected_show_leaves_greeting_available`: mock `false` (and separately IPC rejection) then `true` on the next tick; both asks are the same eligible greeting, only the second can set speech pose, and no further greeting follows in the same period. `attention_hide_cancels_inflight_pose`: an unresolved morning greeting receives attention or click-through, then resolves `true`; hide is sent immediately, no pose or stale second show, and after suppression ends in the same period the greeting remains eligible. Assert a previously committed greeting does not reappear simply from entering/leaving suppression. `preview_has_no_auto_speech`: demo/preview update produces no `show_bubble`, different from explicit Try. `preview_updates_keys_and_hides_without_dialogue`: rebuild options and reject stale key on pack change, disable/hide for legacy pack. Verify `set_bubble_system_motion` reflects matching media then media change without relaying prefs as a write.
- [ ] **Step 2: Run `npm test -- apps/desktop/test/overlay.test.ts apps/desktop/test/preview.test.ts`.** Expect missing calls/controls or incorrect scheduling.
- [ ] **Step 3: Wire live overlay.** On accepted snapshot/state change, existing visible 1 s tick, or interaction, pass `performance.now()` and `new Date()` separately. Use current pack only; `setView(undefined)` on failed view, invalidate outstanding speech/idle when pack or effective visibility changes. Gate speech by `document.hidden` and Rust `watchValue('u2ac://avatar-visible', 'get_avatar_visible', ...)` and `!click_through`. Use the existing visible timer; skip idle IPC until active dialogue & visible, retain the next 10 s probe timestamp across hide/show; pass `undefined` except for a genuinely new result; single-flight request and apply only to current visibility/pack generation. No independently ticking renderer in the bubble. Activity-only snapshots feed speech but do not restart pose animations or decode work. For click and keyboard pat, pass `zoneAt` plus Group 1 `Reaction`; menu listener forwards ID, particle code stays untouched. Wire drag events on the armed drag lifecycle, not `tauri://move`; use returned `dock_on_drop` `DockSide | null` once; `drag.drop` and `dock.enter` are distinct offers but share cooldown. Send one `show_bubble` IPC at a time for the returned `SpeechOffer`, passing only text and duration. While awaiting a reply, keep observations current and coalesce waiting interaction input to the latest event; evaluate it against the latest snapshot *after* settlement, never queue prepared text. If the request is still in the current context generation, settle it with `performance.now()` only on `true`, otherwise `null` on `false` or IPC error. Apply the speech pose only if settlement returns true. Pack/visibility changes, non-live/attention snapshots, click-through, and speech-mode/address changes invalidate the context and discard queued input; late responses must not commit or apply a pose. If speech resumes before the invalidated IPC settles, defer new offers until that IPC finishes, then evaluate the latest snapshot/input. On hard suppression immediately call `clearSpeechReaction()`, pause speech observation and request hide without waiting for image swaps or old responses. Avoid hide IPC spam on repeated ticks or absent dialogue. Send `matchMedia` system motion initially when needed and on change, await its initial value before showing; Rust also observes saved motion on its own. Continue using current Group 1 reaction and swap priorities.
- [ ] **Step 4: Wire character preview.** Rebuild sorted option keys (nonempty pools only) in existing `renderPack` and preserve selection only when its key still exists. Gate stale control on current `PackOutput`, send `{ key, roll: Math.random() }` to `try_dialogue` only on click, use existing failure status and a Vietnamese message if native checks prevent display. Don't drive the live director or pass arbitrary text from preview.
- [ ] **Step 5: Run `npm test && npm run typecheck && npm run build -w apps/desktop`.** Expect PASS and generated overlay/preview/bubble HTML.
- [ ] **Step 6: Commit** the listed files as `feat(ui): connect Rose speech to overlay interactions and preview`.

### Task 11: Author the complete Rose corpus — OWNER VOICE GATE

**Files:** Create `characters/rose-chibi/dialogue.vi.json`; modify `schemas/examples/rose-chibi.manifest.v1.json`, `.github/workflows/ci.yml`.

**Interfaces:** Consumes Task 6 checker and installer, Task 1 data contract, Group 1 Rose manifest, and **explicit owner approval** of `docs/superpowers/plans/2026-12-07-rose-dialogue-samples.md`. Produces the tracked Rose pack dialogue referenced by `{ "file": "dialogue.vi.json", "lang": "vi" }`.

- [ ] **Step 1: Confirm the owner approved the 40 samples.** Do not draft the full corpus before this gate. If voice revisions are requested, revise the samples and obtain approval; do not hold Tasks 1–10, synthetic validation, or the G1 baseline.
- [ ] **Step 2: Add the mandatory checker line to Linux CI** after Task 6’s explicit CLI build and synthetic suite. For local red/green, run both commands from the repo root:
  ```bash
  cargo build --locked -p u2ac-character-pack --bin u2ac-pack
  python3 tools/check-rose-dialogue.py --pack-cli target/debug/u2ac-pack schemas/examples/rose-chibi.manifest.v1.json characters/rose-chibi/dialogue.vi.json
  ```
- [ ] **Step 3: Run that acceptance check.** Expect nonzero for the absent corpus (the build itself must succeed).
- [ ] **Step 4: Author approximately 520 original Vietnamese lines.** Each of 41 §5.3 keys meets its minimum (492 total mandated with the current manifest; add 28 distinct lines, e.g. spread across `idle.chat`, work and care to reach 520). Preserve approved voice ("em", `{goi}`/`{Goi}` as appropriate, subject may be implicit), no translated Chinese copy, no insulting/political/religious or sensitive gender content, no obscure or repetitive office memes. Use bounded optional `pose` only for existing pose IDs; store genuine night-specific lines as `when: {"night":true}` when helpful. Enter the optional reference in the Rose example; image assets stay out of Git. Read each group aloud for Vietnamese rhythm, especially the silent-subject and long-line cases; the script cannot certify tone.
- [ ] **Step 5: Rerun the CI acceptance command and `cargo test -p u2ac-character-pack --test installer`.** Expect all 41 keys meeting minima, no duplicate/blocked/validation errors, and the two-source install tests PASS.
- [ ] **Step 6: Commit** the listed files as `feat(rose): ship the approved Vietnamese dialogue corpus`.

### Task 12: Evidence, platform smoke, and performance

**Files:** Create `docs/validation/ROSE_DIALOGUE.md` (real results only).

**Interfaces:** Consumes merged Tasks 1–10 for synthetic checks and 11 for release Rose checks; Group 1 release result as baseline. Follow `docs/validation/PERFORMANCE.md` for PSS/CPU scope and procedure; no new product code.

- [ ] **Step 1: Capture the Group 1 baseline early.** On real Linux X11, record G1 revision, host, WebKit version, monitor scaling, same pack/art/settings, clean temporary HOME/XDG/socket, startup wait and three runs. Record full process tree PSS including WebKit from `/proc/*/smaps_rollup` and idle CPU using `python3 tools/perf/perf.py tree PID --workload idle --duration 60 --interval 1`. If the owner must grant logged-in desktop, private art, or permission/account for real Claude, request only the missing input; continue automated/synthetic checks immediately. Never treat Xvfb as release PSS evidence.
- [ ] **Step 2: Run merged automated gates** (does not require Rose content): `npm run build -w apps/desktop && cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace && npm test && npm run typecheck`. Expect PASS. Smoke Task 9's test variant and a no-dialogue pack on a disposable profile: preview, hold when attention/disconnect arises, show/hide and click-through, rapid replace then expiry, no bubble window on legacy; note results. Pure Wayland must return unknown if an environment is available; macOS build does not constitute a live check.
- [ ] **Step 3: Run release Rose checks after Task 11.** Use `tools/install-rose-chibi.sh /path/to/private/image-root` in the disposable profile with the app stopped and a freshly built `u2ac-pack` on PATH. Click head/belly/tail and burst, menu, drag/drop/dock; switch all 3 modes and `anh`/`chị`, test restart and preview. Run a real Claude turn with normal tool use, an approval and completion in an already configured account (no product network changes; no prompt/log contents in report). Confirm interruption vs error suppression where reproducible. Move near top/left/right, resize Mini and normal and move between monitors/DPI when available; no notice or badge overlap. Confirm focus remains in another app, clicks pass the bubble, no WebKitGTK ghosting or stray pixels, reduced motion instant. Leave real X11 idle ≥3 min then return and observe the polling-triggered comeback. Record supported/not run and exact observations, not promises.
- [ ] **Step 4: Measure against baseline.** Same hardware, Rose art, scale, runtime and scope. Compare G1 to G2 PSS while the bubble is actually visible: in daylight with reduced motion, alternate real zone clicks every 2 s for a controlled repeatable show workload and sample at matching offsets, after verifying the bubble is mapped for every G2 sample (note cadence and comparable input on G1); three runs, account for worker tree. Compare fully resting CPU (no speech, normal 10 s idle sampling enabled) with the same 60 s runs; report average and measurement spread and don't call an increase a pass. Assert ≤40,000,000 bytes PSS delta and no detectable idle CPU increase; record missing access/unavailable results and stop release sign-off if unverified or over budget.
- [ ] **Step 5: Commit** the report as `docs: record Rose dialogue validation`.
