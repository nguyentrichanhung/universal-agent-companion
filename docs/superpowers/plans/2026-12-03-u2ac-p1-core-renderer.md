# U2AC P1 — Core & renderer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Turn the G0 spike into the real core: event contract, authoritative reducer, pack loader, Tauri overlay with tray and a preview window, and a TypeScript presentation engine, all checked against one shared fixture set (gate G1).

**Architecture:**
- Rust owns all lifecycle state. `companion-core` reduces `AgentEvent`s into a provider-free `UiSnapshot`.
- `character-pack` validates a pack directory and resolves every presentation state to an asset (`PackView`).
- The desktop app wires ingress → core → Tauri IPC.
- The TypeScript `character-engine` maps `UiSnapshot` + `PackView` → pose/animation/badge. It is tested on golden files that Rust generates.

**Tech Stack:**
- Rust stable (1.99) and Tauri 2.13.
- serde/serde_json, `imagesize`, `jsonschema` (dev only), `libc`.
- TypeScript, Vite, Vitest, ajv. npm workspaces with the current latest versions, pinned by lockfile.

**Spec:** `docs/superpowers/specs/2026-12-03-u2ac-p1-core-renderer-design.md` (approved 2026-12-03). Read it before any task.

## Global Constraints

- Branch `u2ac/p1`. The repo is PUBLIC. Never commit `character-pack/`, `ket-qua-g0/`, `.pi/`, screenshots, or raw hook payloads.
- Code, identifiers and schema keys are English. User-facing text (tray, preview, validator messages, README, docs) is Vietnamese. The UI never shows IDs or hashes.
- The event v1 schema is unchanged: `host_id` = `"local"`, hashed IDs `^[0-9a-f]{16}$`, payload allowlist `tool_category` only.
- Default socket: Linux `$XDG_RUNTIME_DIR/u2ac/ingress.sock`, macOS `<confstr user temp>/u2ac/ingress.sock`. `U2AC_SOCKET` is for tests only. Directory 0700, socket 0600.
- Tauri app identifier `io.u2ac.companion`, main binary `u2ac-companion`. Window options: `transparent`, `decorations:false`, `alwaysOnTop`, `skipTaskbar`, `shadow:false`, `focus:false`, `acceptFirstMouse:true`. `macOSPrivateApi` is on.
- The WebView gets no fs/shell/http capability. CSP is `default-src 'self'; img-src 'self' asset: http://asset.localhost`. The asset protocol is allowed per asset file of the active pack only.
- Constants (from the spec):
  - Reducer: dedup window 1 024 `event_id`s; queue 256 (drop oldest); stale 600 000 ms; sleep 600 000 ms; completed 2 000 ms, error 4 000 ms, interrupted 2 000 ms.
  - Ingress: max 16 connections; per-connection deadline 5 s; line ≤ 64 KiB; bind retry every 5 s.
  - Preview override ≤ 10 000 ms.
  - Pack: file ≤ 4 MiB, total ≤ 64 MiB, image side ≤ 2 048 px, PNG/WebP only by signature.
  - Renderer: image cache 24; drag threshold 4 px; scale 0.5–2.0.
- Pack animation names are exactly `none`, `breathe-soft`, `sway-soft`, `hop-soft`, `react-soft`.
- No telemetry, no network, no raw payload persisted. The hook must stay fail-open with exactly the G0 behaviour.
- Port, don't rewrite: G0 tests move with their code and must keep passing.

## Review Focus

1. **A pack with a symlinked asset, a `..` path, an HTML file or a 5 MiB image is installed as the active pack.** Expect: the validator lists the reasons; the app logs them, falls back to the next pack, and never crashes. Tests: Task 4 `rejects_*`; Task 6 `select_pack_falls_back_on_invalid`.
2. **The socket directory exists with mode 0755, or another user's process connects.** Expect: no panic; `connection: error` with a short Vietnamese reason in the tray; the preview still works; bind is retried every 5 s; a foreign uid is dropped. Tests: Task 6 `ingress_reports_error_and_retries`, `peer_uid_*`.
3. **Prefs are truncated, garbage, or were saved with `click_through: true`.** Expect: defaults are used, the bad file is renamed `.bak`, and click-through is always off at start. Test: Task 6 `prefs_*`.
4. **Event storm or hostile peers: 1 000 events in a burst, a peer trickling bytes for a minute, 17 simultaneous connections.** Expect: memory stays bounded, the oldest events are dropped and counted, and other peers are still served. Tests: Task 2 `queue_drops_oldest`; Task 6 `ingress_bounds_*`.
5. **A real approval or error arrives while preview/demo is showing `completed`.** Expect: the live `waiting`/`error` shows on the next snapshot and the override ends. Test: Task 2 `live_waiting_beats_override`.

---

### Task 1: Repo layout B, contract crates moved out of `spikes/`

**Files:**
- Move (`git mv`) into `legacy/`: `assets/ lib/ scripts/ test/ tools/ package.json README.md README.en.md CHANGELOG.md cordis.patch.yml`.
- Delete: `.github/workflows/{publish-npm.yml,refresh-badges.yml,test.yml}`.
- Create: `Cargo.toml` (workspace: `crates/*`, `apps/desktop/src-tauri`; `exclude = ["spikes"]`), `rust-toolchain.toml` (stable), `.github/workflows/ci.yml` (cargo jobs only for now), `README.md` (Vietnamese, short; points to `legacy/` for the upstream package), `THIRD_PARTY_NOTICES.md` (upstream MIT notice and copyright line from `LICENSE`).
- Create `crates/event-protocol` (package `u2ac-event-protocol`) from `spikes/protocol/src/{event,normalize,socket}.rs` and tests `normalize.rs`, `schema.rs`, plus `tests/data/`.
- Create `crates/hook-bridge` (package `u2ac-hook-bridge`) from `spikes/hook-bridge` (bins `u2ac-hook`, `u2ac-listen`, `u2ac-replay`, test `fail_open.rs`).
- Keep `spikes/` building on its own until Task 8 deletes it.

**Interfaces:**
- Produces `u2ac_event_protocol::{event::{AgentEvent, EventKind, Provider, ToolCategory, Payload, validate}, normalize::{normalize, hash_id, tool_category, MAX_INPUT_BYTES}, socket::{socket_path, parent_dir, private_dir_ok, private_socket_ok, bind, read_lines, MAX_LINE}}`. Signatures are unchanged from the spike.
- Produces new items in `u2ac_event_protocol::socket`:
  - `pub struct DeadlineReader { pub stream: UnixStream, pub until: Instant }`, implementing `Read`. Move it from `u2ac-listen.rs` and switch the listener to use it.
  - `pub fn peer_uid(stream: &UnixStream) -> io::Result<u32>`: `SO_PEERCRED` on Linux, `getpeereid` on macOS.
- Produces `u2ac_event_protocol::presentation::PresentationState`: the 18 snake_case variants moved from `spikes/protocol/src/reduce.rs`, plus `pub const ALL: [PresentationState; 18]` and `pub fn as_str(self) -> &'static str`.

- [ ] **Step 1:** Write `peer_uid_matches_own_uid` in `crates/event-protocol/src/socket.rs` tests. Make a `UnixStream::pair()` and assert `peer_uid(&a)? == unsafe { libc::geteuid() }`.
- [ ] **Step 2:** Write `presentation_round_trips_all_states`: for each of `ALL`, assert that `serde_json::to_string` equals `format!("\"{}\"", s.as_str())` and that it deserializes back.
- [ ] **Step 3:** Run `cargo test -p u2ac-event-protocol`. Expected: FAIL, because the crate and the items do not exist yet.
- [ ] **Step 4:** Do the moves and create the crates above. Fix the include paths to `fixtures/` in moved tests (`../../fixtures/...`). Implement `peer_uid` and `presentation`.
- [ ] **Step 5:** Run `cargo test --workspace && cargo fmt --check && cargo clippy --workspace -- -D warnings`. Expected: PASS. The test count must be ≥ the spike's protocol (except reduce/pack) plus hook-bridge counts.
- [ ] **Step 6:** Run `git ls-files | grep -E '^(character-pack|ket-qua-g0|\.pi)/'`. Expected: empty.
- [ ] **Step 7:** Commit `refactor: layout B — upstream to legacy/, event-protocol and hook-bridge crates`.

### Task 2: `companion-core` — authoritative reducer and snapshot

**Files:**
- Create: `crates/companion-core/src/{lib.rs,sessions.rs,snapshot.rs,queue.rs,present.rs,demo.rs}`, and `tests/reduce.rs` (ported from `spikes/protocol/tests/reduce.rs`, then extended).

**Interfaces:**
- Consumes `AgentEvent`, `PresentationState` (Task 1).
- Produces:
  - `pub enum Connection { Listening, Disconnected, Error }` and `pub enum Source { Live, Preview, Demo }`, both serde snake_case.
  - `pub struct UiSnapshot { pub schema_version: String /* "1.0" */, pub state: PresentationState, pub active_sessions: u32, pub pending_approvals: u32, pub connection: Connection, pub source: Source, pub transient_until_ms: Option<u64>, pub seq: u64 }`. Serde with `deny_unknown_fields`.
  - `pub struct Core`:
    - `Core::new(start_ms: u64) -> Core`
    - `apply(&mut self, ev: &AgentEvent, now_ms: u64) -> bool`: returns false if the event was a duplicate or was ignored.
    - `set_connection(&mut self, c: Connection)`
    - `observe(&mut self, now_ms: u64) -> UiSnapshot`: `seq` increments only when any field other than `seq` changed since the last `observe`.
  - `pub struct EventQueue`:
    - `EventQueue::new(cap: usize)`
    - `push(&mut self, ev: AgentEvent)`
    - `pop(&mut self) -> Option<AgentEvent>`
    - `dropped(&self) -> u64`
  - `pub struct Override { pub state: PresentationState, pub source: Source, pub until_ms: u64 }`
  - `pub fn present(live: &UiSnapshot, ov: Option<&Override>, now_ms: u64) -> (UiSnapshot, bool /* keep override */)`
  - `pub fn demo_script() -> Vec<(u64, AgentEvent)>`: offsets in ms, built from `fixtures/synthetic/lifecycle.jsonl` (via `include_str!`) at 1 500 ms spacing.
  - Constants `DEDUP_WINDOW = 1024`, `QUEUE_CAP = 256`, `STALE_MS = 600_000`, `SLEEP_MS = 600_000`, `COMPLETED_MS = 2_000`, `ERROR_MS = 4_000`, `INTERRUPTED_MS = 2_000`.

**Rules beyond the spike:** see spec §6.2.
- Error transient is 4 000 ms (the spike used 3 000).
- `turn.*` with a `turn_id` different from the open turn is ignored; without a `turn_id` it closes the open turn.
- `turn.started` records `turn_id`.
- `subagent.*` changes only a saturating child counter. Counter > 0 with no tool means `Working`.
- Stale: an active session with no event for `STALE_MS` becomes `Unknown`; an idle stale session is dropped.
- `Sleeping`: no active session, and the latest observation (or `start_ms`) is ≥ `SLEEP_MS` ago.
- `connection != Listening` → state `Disconnected`.
- `active_sessions` counts sessions with an open turn, a tool or an approval.
- Aggregate priority and tie-break are as in the spike, with the session key as the final tie-break.

- [ ] **Step 1:** Port the spike reduce tests against `Core` (replace `Sessions::presentation` with `observe(..).state`). Add these tests:
  - `duplicate_event_id_ignored`: the same `tool.started` twice, then one `tool.completed`, gives `Processing`, not stuck in a tool state. `apply` returns false the second time.
  - `stale_turn_id_does_not_close_new_turn`: turn A started, turn B started, `turn.completed{A}` gives `Processing`.
  - `turn_end_without_id_closes_open_turn`.
  - `subagent_end_never_ends_turn`: `subagent.ended` ×2 with no start leaves the counter at 0 and a turn still `Processing`.
  - `stale_active_session_becomes_unknown` at `STALE_MS`, and `stale_idle_session_dropped`.
  - `sleeping_after_quiet_period`: no sessions and `now = start + SLEEP_MS` gives `Sleeping`.
  - `disconnected_overrides_state`.
  - `error_transient_4s`: `Error` at +3 999 ms, `Idle` at +4 000 ms.
  - `seq_increments_only_on_change`.
  - `queue_drops_oldest`: push 300, pop count 256, `dropped() == 44`, and the first popped is event #45.
  - `live_waiting_beats_override`: an override `Completed`/`Preview` with live `Waiting` gives the live snapshot and keep=false.
  - `override_expires`.
  - `override_shown_when_live_is_working`: source `Preview`.
  - `demo_script_drives_core_through_working_and_completed`.
- [ ] **Step 2:** Run `cargo test -p u2ac-companion-core`. Expected: FAIL to compile.
- [ ] **Step 3:** Implement. Port `sessions.rs` from the spike's `SessionState`/`Sessions`, keyed by `(Provider, host_id, session_id)`, and add the dedup ring (`VecDeque` + `HashSet`).
- [ ] **Step 4:** Run `cargo test -p u2ac-companion-core`. Expected: PASS.
- [ ] **Step 5:** Commit `feat(core): authoritative reducer, UiSnapshot, queue, preview override, demo script`.

### Task 3: Golden fixtures and the `UiSnapshot` schema (Rust side of the contract)

**Files:**
- Create: `schemas/ui-snapshot.v1.schema.json`, `crates/companion-core/tests/golden.rs`, `fixtures/golden/*.jsonl` (generated), `fixtures/golden/README.md` (Vietnamese: what the files are, and that they are regenerated with `UPDATE_GOLDEN=1 cargo test -p u2ac-companion-core --test golden`).

**Interfaces:**
- Consumes `Core`, `UiSnapshot` (Task 2).
- Produces the golden line format. Each line is `{"at_ms": u64, "event": AgentEvent | null, "expect": UiSnapshot}`; `event: null` is a pure tick. Files:
  - `real-claude-headless`, `real-claude-interactive`, `real-codex-headless`, `real-codex-interactive`: events from `fixtures/{claude,codex}/*.jsonl` at 1 000 ms spacing, plus a final tick at +5 000 ms.
  - Synthetic: `parallel-tools`, `nested-subagent`, `duplicate-and-out-of-order`, `missing-ids`, `approval-attached-and-unattributed`, `interrupt`, `stale`, `sleep`, `two-providers-aggregate`, `disconnect`.
  - Synthetic inputs are built in `golden.rs` by `fn scenarios() -> Vec<(&'static str, Vec<(u64, Option<AgentEvent>)>)>`, using valid hashed IDs.

- [ ] **Step 1:** Write `schema` with `required` for all 8 fields, `additionalProperties: false`, `state` enum = the 18 names, `connection` and `source` enums, and `seq` integer ≥ 0.
- [ ] **Step 2:** Write `golden.rs`:
  - `golden_files_match`: replay every scenario through a fresh `Core::new(0)`. Each `expect` must equal `observe` after the line, and every `expect` must validate against the schema (`jsonschema` dev-dependency).
  - With `UPDATE_GOLDEN=1`, rewrite the files instead of comparing.
  - `golden_has_no_identifiers`: no `expect` contains the keys `session_id`, `event_id` or `provider`.
- [ ] **Step 3:** Run `UPDATE_GOLDEN=1 cargo test -p u2ac-companion-core --test golden`, then run the test again without the variable. Expected: PASS.
- [ ] **Step 4:** Read the generated `real-*` and `approval-*` files. The state sequences must match the G0 report (`docs/validation/TECHNICAL_VALIDATION.md`, Linux section) for the real fixtures. Any difference means the reducer is wrong, not the file.
- [ ] **Step 5:** Commit `test(core): golden snapshot fixtures and ui-snapshot schema`.

### Task 4: `character-pack` crate, `u2ac-pack` CLI, test pack, Rose Chibi installer

**Files:**
- Create: `crates/character-pack/src/{lib.rs,manifest.rs,validate.rs,view.rs,bin/u2ac-pack.rs}`, `tests/pack.rs` (port of `spikes/protocol/tests/pack.rs` plus new tests).
- Modify: `schemas/character-pack.v1.schema.json` to add optional `parents: { <state>: <state> }`, which is backward compatible.
- Create: `schemas/pack-view.v1.schema.json`.
- Create: `characters/test-pack/{manifest.json,poses/*.png,LICENSE,make.sh}`.
- Create: `fixtures/golden/pack-view.test-pack.json` (generated).
- Create: `tools/install-rose-chibi.sh`.

**Interfaces:**
- Consumes `PresentationState` (Task 1).
- Produces:
  - `pub struct ValidPack { pub dir: PathBuf, pub manifest: PackManifest, pub files: Vec<PathBuf> }`, where `files` are canonical paths of the referenced assets.
  - `pub fn validate_dir(dir: &Path) -> Result<ValidPack, Vec<PackError>>`.
  - `pub enum PackError`, with a Vietnamese `Display` (e.g. `Tệp {path}: là liên kết tượng trưng, không được phép`).
  - `pub fn default_parent(s: PresentationState) -> Option<PresentationState>`. Tree:
    - `coding|reading|searching|terminal|testing|multi_agent → working`
    - `working|planning → processing`
    - `processing|greet|sleeping|completed|error|interrupted|waiting|unknown|disconnected → idle`
  - `pub struct PackView { pub schema_version: String, pub id: String, pub name: String, pub version: String, pub canvas: Canvas, pub anchor: Anchor, pub states: BTreeMap<PresentationState, ResolvedState>, pub warnings: Vec<String> }`.
  - `pub struct ResolvedState { pub asset_url: String, pub animation: String, pub duration_ms: Option<u32>, pub from_state: PresentationState }`. `from_state` is the state whose pose is actually used.
  - `pub fn pack_view(p: &ValidPack, url_for: impl Fn(&Path) -> String) -> PackView`: all 18 states resolved via the manifest `parents`, else `default_parent`, ending at `idle`.
  - CLI:
    - `u2ac-pack validate <dir>`: prints `Hợp lệ: <name> <version>, <n> trạng thái có pose riêng`, exit 0; or one line per error, exit 1.
    - `u2ac-pack view <dir>`: prints the `PackView` JSON with `asset_url` = path relative to the pack.
- Limits: `MAX_FILE_BYTES = 4 << 20`, `MAX_TOTAL_BYTES = 64 << 20`, `MAX_SIDE = 2048`.
  - Read dimensions from the header with `imagesize`. Each image must be square and ≤ `MAX_SIDE`; canvas width must equal height.
  - Reject files whose magic is not PNG (`\x89PNG`) or WebP (`RIFF....WEBP`).
  - Reject any `.html/.js/.css/.svg` in the pack tree, hidden files and symlinks (checked with `symlink_metadata` on every path component).
  - Reject a `parents` cycle or a parent outside the 18 states.

- [ ] **Step 1:** Port the spike pack tests and add:
  - `rejects_symlink_asset`, `rejects_parent_traversal`, `rejects_html_file_in_pack`, `rejects_oversized_file` (4 MiB + 1 sparse file).
  - `rejects_non_png_magic` (a `.png` containing text).
  - `rejects_parents_cycle`.
  - `view_resolves_every_state`: the test-pack view has 18 states; `waiting.from_state == idle`; `coding.from_state == coding`; `reading.from_state == working` if test-pack lacks reading.
  - `cli_validate_exit_codes`.
  - `pack_view_schema`: `u2ac-pack view` output validates against `pack-view.v1.schema.json`.
  - `rose_manifest_example_still_valid`: `schemas/examples/rose-chibi.manifest.v1.json` passes the manifest schema unchanged.
- [ ] **Step 2:** Create `characters/test-pack`. `make.sh` uses ImageMagick `convert` to draw 256×256 PNGs: a coloured rounded body plus a Vietnamese state label, transparent background. Draw only `idle`, `processing`, `working`, `coding`, `completed`; nothing else, so the badge path is exercised. Commit the PNGs; CI must not need `convert`. `LICENSE` is CC0-1.0 ("tự tạo cho dự án").
- [ ] **Step 3:** Run `cargo test -p u2ac-character-pack`. Expected: FAIL.
- [ ] **Step 4:** Implement. Port `manifest.rs` from `spikes/protocol/src/pack.rs` (`load_manifest`).
- [ ] **Step 5:** Run `cargo test -p u2ac-character-pack`. Expected: PASS. Then run `cargo run -q -p u2ac-character-pack --bin u2ac-pack -- view characters/test-pack > fixtures/golden/pack-view.test-pack.json`.
- [ ] **Step 6:** Write `tools/install-rose-chibi.sh [src=character-pack]`:
  - Data dir: Linux `${XDG_DATA_HOME:-$HOME/.local/share}/io.u2ac.companion`; macOS `$HOME/Library/Application Support/io.u2ac.companion`. Config dir: Linux `${XDG_CONFIG_HOME:-$HOME/.config}/io.u2ac.companion`; macOS the same as data.
  - Build a temp dir (`mktemp -d` under the data dir) containing `manifest.json` = `schemas/examples/rose-chibi.manifest.v1.json` and only the referenced assets, copied with `cp` (no symlinks).
  - Run `u2ac-pack validate` on it. On success, swap it into `characters/rose-chibi` with `mv` (keep the old one as `rose-chibi.old` until the swap succeeds, then delete it).
  - Set `"active_pack": "rose-chibi"` in `prefs.json` via `python3`, writing a temp file and renaming it, and preserving the other keys.
  - Print where it installed. The script never touches `.git`.
  - Run it locally. Expected: `Hợp lệ: U2AC Rose Chibi ...`.
- [ ] **Step 7:** Commit `feat(pack): validator, PackView, u2ac-pack CLI, CC0 test pack, Rose Chibi installer`.

### Task 5: `@u2ac/character-engine` (TypeScript) and the TS side of the contract

**Files:**
- Create: root `package.json` (`private`, `workspaces: ["packages/*", "apps/desktop"]`, scripts `test`, `typecheck`), `package-lock.json`, `tsconfig.base.json`.
- Create: `packages/character-engine/{package.json,tsconfig.json,vitest.config.ts,src/{types.ts,resolve.ts,gate.ts,cache.ts,animations.css,index.ts},test/{golden.test.ts,resolve.test.ts,cache.test.ts}}`.

**Interfaces:**
- Consumes the golden files and `pack-view.test-pack.json` (Tasks 3–4), and the schemas `ui-snapshot.v1` and `pack-view.v1`.
- Produces:
  - `types.ts`: `PresentationState` union (18), `UiSnapshot`, `PackView`, `ResolvedState`, mirroring the Rust field names exactly.
  - `resolvePose(snap: UiSnapshot, view: PackView, opts: { reducedMotion: boolean }): { state: PresentationState; asset: string; animation: string; badge: 'waiting' | 'error' | 'disconnected' | null; label: 'preview' | 'demo' | null }`.
    - Use `multi_agent` instead of the snapshot state only when `active_sessions >= 2`, the state is one of the working family (`working|coding|reading|searching|terminal|testing|processing`) and `view.states.multi_agent.from_state === 'multi_agent'`.
    - `badge` is set when the state is `waiting|error|disconnected` and `view.states[state].from_state !== state`.
    - `animation` is `'none'` when `reducedMotion`.
    - `label` comes from `source` (`live` gives null).
  - `class SnapshotGate { accept(s: UiSnapshot): boolean }`: rejects `seq <=` the last accepted.
  - `const CORE_STATES = ['idle','processing','working','waiting','completed','error'] as const`.
  - `class LruCache<T> { constructor(capacity: number); get(k: string): T | undefined; set(k: string, v: T): void; size: number }`, with capacity 24 used by the app.
  - `animations.css`: the classes `.anim-breathe-soft`, `.anim-sway-soft`, `.anim-hop-soft`, `.anim-react-soft`, keyframes as in `spikes/overlay/ui/style.css`, `@media (prefers-reduced-motion: reduce)` disabling them, and a header comment with the upstream MIT attribution (`legacy/assets/dsh-whale-moe.css`, `wm-breathe`).

- [ ] **Step 1:** Write the tests.
  - `golden.test.ts`, for every `fixtures/golden/*.jsonl` line:
    - `expect` validates with ajv against `ui-snapshot.v1`;
    - `resolvePose(expect, testPackView, {reducedMotion:false})` returns an `asset` that is one of the view's `asset_url`s;
    - `badge` is non-null exactly when the state is waiting/error/disconnected (the test pack lacks those poses).
  - Also validate `pack-view.test-pack.json` with ajv against `pack-view.v1`.
  - `resolve.test.ts`:
    - `multi_agent` is used only when allowed and never for `waiting`/`error`;
    - reduced motion gives `'none'`;
    - preview source gives label `'preview'`;
    - `SnapshotGate` drops older and equal `seq`.
  - `cache.test.ts`: LRU eviction at capacity 24.
- [ ] **Step 2:** Run `npm install && npm test`. Expected: FAIL (missing modules).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run `npm test && npm run typecheck`. Expected: PASS.
- [ ] **Step 5:** Commit `feat(engine): TS presentation engine with shared golden contract tests`.

### Task 6: Desktop runtime (Rust, no UI): ingress, event loop, prefs, pack selection

**Files:**
- Create: `apps/desktop/src-tauri/Cargo.toml` (package `u2ac-desktop`; lib `u2ac_desktop` plus bin `u2ac-companion`), `src/{lib.rs,ingress.rs,runtime.rs,prefs.rs,packs.rs}`, `tests/{ingress.rs,prefs.rs,packs.rs}`.
- Tauri wiring is Task 7. This task must be testable with `cargo test -p u2ac-desktop` without a display.

**Interfaces:**
- Consumes `socket::{bind, socket_path, peer_uid, DeadlineReader, read_lines, MAX_LINE}`, `validate`, `Core`, `EventQueue`, `present`, `Override`, `demo_script`, `validate_dir`, `pack_view`.
- Produces:
  - `ingress::spawn(path: PathBuf, events: mpsc::Sender<AgentEvent>, status: mpsc::Sender<IngressStatus>) -> JoinHandle<()>`.
    - `pub enum IngressStatus { Listening, Error(String /* Vietnamese reason */) }`.
    - On bind failure: send `Error`, sleep 5 s, retry.
    - Per connection: drop it if `peer_uid != geteuid`; refuse beyond 16 live connections (close immediately); `DeadlineReader` 5 s; lines via `read_lines`; JSON → `AgentEvent` → `validate` → send.
    - When `U2AC_TEST_CONTROL=1`, a line `{"control":"click_through","value":bool}` or `{"control":"play_demo"}` is forwarded as `ControlMsg` on a third optional sender. Without the variable such lines are ignored.
  - `runtime::Runtime`:
    - `Runtime::new(start_ms: u64) -> Runtime`
    - `on_event(&mut self, ev)` (into `EventQueue`)
    - `on_status(&mut self, s: IngressStatus)`
    - `preview(&mut self, state: PresentationState, ms: u64, now_ms: u64)` (ms clamped to 10 000)
    - `start_demo(&mut self, now_ms: u64)`: a separate `Core` fed from `demo_script`, giving an override with `Source::Demo` while it runs.
    - `tick(&mut self, now_ms: u64) -> Option<UiSnapshot>`: drain queue → core, advance demo, `present`. Returns `Some` only when `seq` changed.
    - `last_error(&self) -> Option<&str>`.
  - `prefs::Prefs { x: Option<i32>, y: Option<i32>, click_through: bool, reduced_motion: bool, scale: f64, active_pack: Option<String> }`, serde with defaults.
    - `prefs::load(path: &Path) -> Prefs`: on a corrupt file, rename it to `<name>.bak` and return defaults. Always force `click_through = false`; clamp `scale` to 0.5–2.0.
    - `prefs::save(path: &Path, p: &Prefs) -> io::Result<()>`: temp file in the same dir, `fsync`, then `rename`.
  - `packs::select_pack(env_dir: Option<&Path>, data_dir: &Path, active: Option<&str>, bundled: &Path) -> (ValidPack, Vec<String> /* Vietnamese warnings */)`. Order per spec §6.3; an invalid candidate adds a warning and moves on. `active` must match `^[a-z0-9-]{1,64}$`, otherwise it is ignored with a warning.

- [ ] **Step 1:** Write the tests.
  - `ingress.rs`:
    - `delivers_valid_event`;
    - `drops_invalid_and_oversized_lines`;
    - `ingress_reports_error_and_retries`: a pre-made dir with mode 0755 gives `Error`; chmod 0700 then wait ≤ 6 s gives `Listening`;
    - `ingress_bounds_connections`: 17 idle connections leave the 17th closed, and a fresh valid event is still delivered after the idle ones are dropped;
    - `ingress_bounds_slow_peer`: a trickling peer is cut by 5 s while another peer's event arrives;
    - `control_lines_ignored_without_env`.
  - `prefs.rs`:
    - `prefs_corrupt_file_backed_up`;
    - `prefs_click_through_reset_on_load`;
    - `prefs_scale_clamped`;
    - `prefs_save_is_atomic`: the temp file is gone and the content round-trips.
  - `packs.rs`:
    - `select_pack_env_first`;
    - `select_pack_falls_back_on_invalid`: an active pack with a symlinked asset gives the bundled pack plus a warning;
    - `select_pack_rejects_bad_active_name` (`../x`).
  - `runtime` unit tests:
    - `tick_emits_only_on_change`;
    - `demo_runs_through_working_then_ends`;
    - `queue_overflow_counts_drops`.
- [ ] **Step 2:** Run `cargo test -p u2ac-desktop`. Expected: FAIL.
- [ ] **Step 3:** Implement. Use a thread per connection with a shared `AtomicUsize` live counter.
- [ ] **Step 4:** Run `cargo test -p u2ac-desktop`. Expected: PASS. Then run `cargo clippy -p u2ac-desktop -- -D warnings`.
- [ ] **Step 5:** Commit `feat(desktop): ingress with peer/size/deadline bounds, runtime loop, prefs, pack selection`.

### Task 7: Desktop shell: Tauri windows, tray, IPC, overlay and preview UI

**Files:**
- Create: `apps/desktop/src-tauri/{tauri.conf.json,build.rs,capabilities/default.json,icons/*}` (icons copied from the spike) and `src/main.rs`.
- Create: `apps/desktop/{package.json,vite.config.ts,tsconfig.json,overlay.html,preview.html,src/{overlay.ts,preview.ts,style.css}}`.
- Create: `tools/g1/linux-check.sh`, ported from `spikes/overlay/linux-check.sh`.

**Interfaces:**
- Consumes `Runtime`, `prefs`, `packs`, `ingress` (Task 6), `pack_view` (Task 4), and `resolvePose`, `SnapshotGate`, `LruCache`, `CORE_STATES`, `animations.css` (Task 5).
- Produces Tauri commands:
  - `get_snapshot() -> UiSnapshot`
  - `get_pack_view() -> PackView` (`asset_url` = `convertFileSrc`-compatible `asset://` URL)
  - `get_prefs() -> Prefs`
  - `preview_pose(state: PresentationState, ms: u64)`
  - `play_demo()`
  - `set_reduced_motion(on: bool)`
  - `start_drag()`
- Produces event `u2ac://snapshot` (payload `UiSnapshot`) and event `u2ac://prefs`.
- Produces stderr log lines (test hooks, no IDs): `STATE <state> source=<source>`, `CLICK <n>`, `DRAG result=<ok|err>`.

**Behaviour:**
- Main thread setup:
  - Load prefs from `app_config_dir()/prefs.json`.
  - Select the pack: env `U2AC_PACK_DIR`, `app_data_dir()/characters`, bundled `resources/test-pack` (bundle `characters/test-pack` as a Tauri resource).
  - Allow the asset scope per file in `ValidPack.files`.
  - Spawn ingress.
  - Run a runtime thread that ticks every 250 ms and emits `u2ac://snapshot`.
- Overlay window `main` (320×320 × scale, at the prefs position or centred):
  - `overlay.ts` uses two stacked `<img>` elements. It swaps only after the new image `decode()`s.
  - It preloads `CORE_STATES`, caches via `LruCache(24)`, and applies the `anim-*` class.
  - It shows the badge element and the `Xem trước`/`Kịch bản mẫu` label when `resolvePose` returns them.
  - On `visibilitychange` to hidden it stops animations.
  - Drag uses the 4 px threshold, then `start_drag`. The window position is saved to prefs on move, debounced 500 ms.
- Tray/menu bar items (Vietnamese): `Ẩn/hiện`, `Bật/tắt click-through`, `Xem trước nhân vật`, `Giảm chuyển động` (check item), `Thoát`, plus a disabled status line `Đang nghe sự kiện` / `Không mở được cổng sự kiện: <lý do>`.
- Preview window `preview` (normal, 560×640, created on demand):
  - A grid of 18 cells: thumbnail, state name, and `dùng pose của <from_state>` when it falls back.
  - Click a cell → `preview_pose(state, 5000)`.
  - Button `Phát kịch bản mẫu` → `play_demo`.
  - Reduced-motion switch.
  - Pack name, version and warnings.
- `U2AC_TEST_CONTROL=1` control messages map to click-through and the demo.

- [ ] **Step 1:** Port `linux-check.sh` to `tools/g1/linux-check.sh`. It drives `u2ac-companion` with `U2AC_SOCKET` and `U2AC_TEST_CONTROL=1`, using a per-run `mktemp -d /tmp/u2ac-g1.XXXXXXXX` (assignment separate from `export`). Checks, each printing PASS/FAIL:
  - transparency;
  - demo state sequence = idle, processing, reading, processing, coding, terminal, processing, waiting, processing, working, completed, idle with `source=demo` (via the `play_demo` control);
  - live replay of `fixtures/codex/headless-linux.jsonl` with `source=live`;
  - focus unchanged;
  - click, click-through to an under-window, recovery via the tray, drag;
  - badge present for `waiting` with the test pack (crop pixel check: a yellow pixel in the badge area);
  - prefs position kept after restart;
  - HiDPI geometry.
  Run it now. Expected: FAIL (no app).
- [ ] **Step 2:** Implement the shell and the frontends. Run `npm run build -w apps/desktop && cargo build -p u2ac-desktop`.
- [ ] **Step 3:** On `DISPLAY=:0`, run `bash tools/g1/linux-check.sh` with the test pack, then with `U2AC_PACK_DIR=<rose-chibi install dir>`. Expected: all PASS, except that the badge check is skipped for Rose Chibi (it has `waiting`).
- [ ] **Step 4:** Manually open the preview window once (tray → `Xem trước nhân vật`), click three cells and `Phát kịch bản mẫu`, and confirm via the `STATE` log lines. Kill every process started.
- [ ] **Step 5:** Commit `feat(desktop): Tauri overlay, tray, preview window and G1 Linux check`.

### Task 8: CI, cleanup, docs

**Files:**
- Modify: `.github/workflows/ci.yml`. Jobs `linux` (ubuntu-latest: apt `libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev`) and `macos` (macos-latest). Both run `cargo fmt --check`, `cargo clippy --workspace -D warnings`, `cargo test --workspace`, `npm ci`, `npm test`, `npm run typecheck`, then `npx tauri build --bundles app` (macOS) or `--no-bundle` (Linux). The macOS job uploads `u2ac-companion-macos-arm64` (the `.app` zip plus `crates/hook-bridge` release bins). Triggers: push `u2ac/**`, `pull_request`.
- Delete: `spikes/`, `.github/workflows/spike-macos.yml`.
- Modify:
  - `docs/architecture/ARCHITECTURE.md`: the real module map, replacing spike paths.
  - `docs/validation/MAC_CHECKLIST.md`: point to the new artefact and binary names.
  - `README.md`: build/run, `tools/install-rose-chibi.sh`, current limits.
  - `TASKS.md`: P1.1–P1.5 rows set to `done`, with the evidence filled in by Task 9.

- [ ] **Step 1:** Run `grep -rn 'spikes/' --include='*.rs' --include='*.ts' --include='*.sh' --include='*.yml' --include='*.json' . | grep -v legacy/`. Expected: only matches in docs that describe G0 history.
- [ ] **Step 2:** Delete, update, push. Expected: CI is green on both jobs and the artefact is present.
- [ ] **Step 3:** Commit `ci: Linux+macOS build/test; remove spikes; docs for P1 layout`.

### Task 9 (controller): G1 evidence and review

- [ ] **Step 1:** Run `bash tools/g1/linux-check.sh` ×3 consecutive runs on `:0`, with the test pack and with Rose Chibi. Record every run (no picking).
- [ ] **Step 2:** Mac over SSH with the probe app (user-granted Accessibility):
  - install the CI artefact in `~/u2ac-p1`;
  - run `tools/install-rose-chibi.sh` against `~/u2ac-spike/character-pack`;
  - start the app: Rose Chibi visible (window list);
  - drag 3/3 with the overlay inactive;
  - click-through via the test control;
  - demo `STATE` sequence.
  Ask the user to eyeball the preview window and reduced motion.
- [ ] **Step 3:** Linux live smoke: copy the new `u2ac-hook` over `/tmp/u2ac-p0/bin/u2ac-hook` (verify with `cmp`). With the app running on the default socket, run one `claude -p` and one `codex exec` in `/tmp/u2ac-p0/scratch`. Record the `STATE … source=live` lines.
- [ ] **Step 4:** Write `docs/validation/G1_REPORT.md` (Vietnamese, evidence labels as in G0). Dispatch R1 (a different model from the implementers) on `e715862..HEAD`. Fix findings in one wave, then do one scoped re-review. Submit G1 to the user and stop.
