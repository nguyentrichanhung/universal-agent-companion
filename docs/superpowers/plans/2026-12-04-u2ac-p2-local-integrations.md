# U2AC P2 — Local integrations Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Install the U2AC hook at user scope for Claude Code and Codex as a plugin from a local marketplace, through `u2ac-setup install|uninstall|status`, fix the two P1 carry-over bugs, and collect G2 evidence.

**Architecture:**
- New crate `crates/setup` (package `u2ac-setup`, lib `u2ac_setup`, bin `u2ac-setup`) builds a local marketplace under the app data dir from the template in `integrations/plugin/`, then drives each provider's own `plugin` CLI with fixed argv (no shell).
- The hook binary ships inside the plugin; hook commands reference it through the provider's plugin-root variable so the command text never changes between versions.
- The companion answers a read-only `{"query":"status"}` line on its socket so `status` can tell whether each provider has actually delivered events.

**Tech Stack:** Rust stable 1.99, existing workspace crates, `dirs` 7 (already in the lockfile via Tauri), `sha2` 0.10, `serde_json`. No new npm dependencies.

**Spec:** `docs/superpowers/specs/2026-12-04-u2ac-p2-local-integrations-design.md` (approved 2026-12-04). Read it before any task.

## Global Constraints

- Branch `u2ac/p2`. The repo is PUBLIC: never commit `character-pack/`, `ket-qua-g0/`, `.pi/`, screenshots, raw hook payloads, or any content copied from a real user's `~/.claude` or `~/.codex`.
- Automated tests never touch the real user config: every test that runs `u2ac-setup` or a provider CLI sets `HOME` (and `CODEX_HOME`, `XDG_DATA_HOME`, `XDG_CONFIG_HOME`) to a fresh `mktemp -d`/`tempdir`. Only the controller touches real config (Task 1 and Task 7), with the owner present.
- Never copy credentials or the contents of `settings.json` / `config.toml`; only sha256 + mode fingerprints.
- Never use `--dangerously-bypass-hook-trust`, never write `[hooks.state]` in `config.toml`, never change approval, sandbox or network settings.
- Provider CLIs are run with fixed argv via `std::process::Command` (no shell), timeout 300 s each (raised from 60 s at G2: a cold `codex plugin list --json` took 105–114 s), killed on timeout.
- Code and identifiers English; every message a user sees (prompts, plan, status, errors, docs) Vietnamese; output never shows event/session IDs or hashes (fingerprint hashes stay internal).
- Unchanged from P1: event schema v1; default socket and its 0700/0600 + owner checks; hook fail-open, connect+write budget 100 ms, no retry, no stdout, exit 0; ingress max 16 connections, 5 s deadline, 64 KiB lines.
- Names: marketplace `u2ac-local`, plugin `u2ac`, plugin version = `CARGO_PKG_VERSION` of `u2ac-setup`. Marketplace dir: `dirs::data_dir()/io.u2ac.companion/integrations/marketplace` (dir 0700, `bin/u2ac-hook` 0755).
- Hook registrations = the G0 sets: Claude `SessionStart`(5 s), `SessionEnd`(2), `UserPromptSubmit`(5), `PreToolUse` `*`(5), `PostToolUse` `*`(5), `PostToolUseFailure` `*`(5), `PermissionRequest` `*`(5), `Stop`(5), `StopFailure`(5), `SubagentStart`(5), `SubagentStop`(5). Codex `SessionStart`(5), `SessionEnd`(2), `UserPromptSubmit`(5), `PreToolUse` `.*`(5), `PostToolUse` `.*`(5), `PermissionRequest` `.*`(5), `Stop`(5), `Interrupt`(2), `SubagentStart`(5), `SubagentStop`(5).
- Ordering hold: an event waits for earlier-accepted connections at most 250 ms.
- Status query reply shape: `{"providers":{"claude":{"last_event_ms_ago":<u64|null>,"events":<u64>},"codex":{…}}}`, no IDs.

## Review Focus

1. **A provider CLI hangs or exits non-zero halfway through `install`** (network stall, locked file). Expect: killed after 300 s, U2AC parts already installed for that provider are removed with the provider's uninstall command, the other provider is unaffected, exit ≠ 0, a Vietnamese reason, and a list of config files whose fingerprint changed. Test: Task 5 `install_rolls_back_provider_on_failure`, `provider_timeout_is_killed`.
2. **`install` run twice, or after an older plugin version.** Expect: second run changes nothing; version change updates through the provider command, never a duplicate registration. Test: Task 5 `install_is_idempotent`, `install_upgrades_older_version`.
3. **Only one CLI installed, or neither.** Expect: the missing one is reported and skipped; neither → exit ≠ 0 with a hint, nothing written. Test: Task 5 `install_skips_missing_cli`, `install_without_any_cli_writes_nothing`.
4. **Companion not running, socket with wrong mode, or a peer that never answers when `status` queries.** Expect: `status` reports "companion không chạy" / "cổng sự kiện sai quyền" within 1 s, never hangs, never connects to a socket failing the owner/mode check. Test: Task 5 `status_without_companion`, `status_refuses_insecure_socket`.
5. **A slow or stuck hook connection while other hooks send events.** Expect: other events wait at most 250 ms, then apply; order is otherwise accept order. Test: Task 3 `stuck_connection_delays_at_most_250ms`.

---

## Execution lanes

- Wave 1 (parallel): Task 1 (controller + owner), Task 2, Task 3.
- Wave 2: Task 4 → Task 5 (one lane, needs Task 1's template and command table).
- Wave 3: Task 6. Then Task 7 (controller).

### Task 1: Plugin spike and template (controller, owner present)

**Files:**
- Create: `integrations/plugin/.claude-plugin/marketplace.json`, `integrations/plugin/plugins/u2ac/.claude-plugin/plugin.json`, `integrations/plugin/plugins/u2ac/.codex-plugin/plugin.json`, `integrations/plugin/plugins/u2ac/hooks/claude.json`, `integrations/plugin/plugins/u2ac/hooks/codex.json`, plus whatever marketplace manifest Codex requires (recorded below).
- Modify: `docs/integration/PROVIDER_CAPABILITIES.md` (new section "Cài bằng plugin").

**Interfaces:**
- Produces: the template tree above with `@VERSION@` as the only placeholder; hook command text `"${<ROOT_VAR>}/bin/u2ac-hook" --provider <claude|codex>` where `<ROOT_VAR>` is the variable each provider actually expands; and a command table in PROVIDER_CAPABILITIES with the exact argv for: detect version, add marketplace, install, list installed, uninstall, remove marketplace — per provider.

- [ ] **Step 1:** In a temp `HOME`, build the template by hand with the release `u2ac-hook`; run each provider's marketplace add + install + list + uninstall + remove. Record exact argv, exit codes, which files each step creates/changes, and whether any step needs login or network.
- [ ] **Step 2:** Real config (owner present, Linux): fingerprint `~/.claude/settings.json`, `~/.codex/config.toml` (sha256 + mode) and save the plugin lists; install; owner approves the Codex hooks in `/hooks`; run `claude -p` and `codex exec` in a fresh `mktemp -d` dir with `u2ac-listen` on the default socket (companion stopped); confirm events arrive and the root variable expands; bump the template version only (hooks unchanged), reinstall, check whether Codex asks to re-approve; uninstall; compare fingerprints; list every difference.
- [ ] **Step 3:** Mac (only if the owner allows in that session): same as Step 2 with the CI artefact, plus Claude Desktop and Codex Desktop each — owner runs one prompt per app; record received events or `untested`.
- [ ] **Step 4:** Write the PROVIDER_CAPABILITIES section (Vietnamese, evidence labels). Apply the spec §6.1 disqualification rule; if any provider fails it, STOP and report to the owner before Task 4.
- [ ] **Step 5:** Commit `feat(integrations): plugin template and provider plugin evidence`.

### Task 2: Keep the end-of-turn transient when the session ends

**Files:**
- Modify: `crates/companion-core/src/sessions.rs`
- Modify: `crates/companion-core/tests/golden.rs` (new scenario), regenerate `fixtures/golden/*.jsonl`
- Test: `crates/companion-core/tests/` (unit test next to existing session tests)

**Interfaces:**
- Consumes/Produces: no public API change. `Core::apply`/`observe` behaviour changes only as below.

Rule: on `session.ended`, if the session has a `completed_at`/`failed_at`/`interrupted_at` whose transient (2 000 / 4 000 / 2 000 ms) is still running at `now_ms`, mark the session ended instead of removing it. An ended session is not counted in `active_sessions`, contributes only its transient to presentation, and is removed once the transient expires (on the next `apply` or `presentation` after the deadline). Any later event for the same key starts a fresh session.

- [ ] **Step 1: Write the failing tests**
  - `session_end_keeps_completed_transient`: `turn.started`, `turn.completed` at t, `session.ended` at t+10 → `observe(t+20).state == Completed`, `transient_until_ms == Some(t+2000)`, `active_sessions == 0`; `observe(t+2000).state == Idle`.
  - `session_end_keeps_error_transient`: same with `turn.failed` → `Error` until t+4000.
  - `session_end_without_turn_end_removes_immediately`: `turn.started`, `session.ended` → `Idle` at once.
  - Golden scenario `session-ends-after-completion` in `scenarios()` with those three shapes.
- [ ] **Step 2:** Run `cargo test -p u2ac-companion-core`. Expected: the three new tests FAIL.
- [ ] **Step 3:** Implement in `sessions.rs` (an `ended: bool` on the session, filtered in `active()` and in removal).
- [ ] **Step 4:** `UPDATE_GOLDEN=1 cargo test -p u2ac-companion-core --test golden`, then `cargo test --workspace` and `npm test`. Expected: PASS. In the report, list every changed golden line and explain it; the only allowed kind of change is a completed/error/interrupted pose that now survives a following `session.ended`. `real-codex-headless` must now show `completed` before the final `idle`.
- [ ] **Step 5:** Commit `fix(core): keep end-of-turn transient when the session ends`.

### Task 3: Ingress accept order and status query

**Files:**
- Modify: `apps/desktop/src-tauri/src/ingress.rs`, `apps/desktop/src-tauri/src/runtime.rs`
- Test: `apps/desktop/src-tauri/tests/ingress.rs`, runtime unit tests

**Interfaces:**
- Produces (in `ingress.rs`):
  - `EventInbox::open_connection(&self) -> u64` — called by the accept thread for every admitted peer, returns a strictly increasing sequence.
  - `EventInbox::push(&self, seq: u64, event: AgentEvent)` (replaces `push(event)`), `EventInbox::close_connection(&self, seq: u64)` — called when the worker ends, however it ends.
  - `EventInbox::drain(&self) -> Vec<ReceivedEvent>` returns events in `(seq, line order)` and holds back any event whose seq is above the oldest still-open connection opened less than 250 ms ago.
  - `EventInbox::provider_stats(&self) -> ProviderStats` with `pub struct ProviderStats { pub claude: Option<(u64 /*events*/, u64 /*last received_ms*/)>, pub codex: Option<(u64, u64)> }`.
  - Status query: a line exactly `{"query":"status"}` gets one reply line on the same stream with the shape in Global Constraints (`last_event_ms_ago = now_ms − last received_ms`), then the worker keeps reading. Always enabled (no `U2AC_TEST_CONTROL`), same peer-UID admission as events.

- [ ] **Step 1: Write the failing tests**
  - `accept_order_is_kept_across_ticks`: open conn A, open conn B; B sends event 2 and closes; drain → empty (A open < 250 ms); A sends event 1 and closes; drain → `[1, 2]`.
  - `stuck_connection_delays_at_most_250ms`: A opened and never sends; B sends; drain at +100 ms → empty; drain at +260 ms → `[B]`.
  - `replay_zero_delay_keeps_fixture_order`: run the built `u2ac-replay --delay-ms 0` with `fixtures/claude/headless-linux.jsonl` against `spawn` on a temp `U2AC_SOCKET`; collected `event` names equal the fixture order (3 runs).
  - `status_query_reports_provider_activity`: send one codex event, then `{"query":"status"}` on a new connection → reply parses, `codex.events == 1`, `claude.events == 0`, `claude.last_event_ms_ago == null`, no key named `session_id`/`event_id`.
- [ ] **Step 2:** `cargo test -p u2ac-desktop`. Expected: new tests FAIL.
- [ ] **Step 3:** Implement. Keep `ReceivedEvent { event, received_ms }`; the hold-back clock is `EventInbox::now_ms()`. `Runtime::on_event(ev)` keeps its signature (opens, pushes and closes its own sequence).
- [ ] **Step 4:** `cargo test -p u2ac-desktop` and `cargo clippy --workspace -- -D warnings`. Expected: PASS, all P1 ingress tests still pass.
- [ ] **Step 5:** Commit `fix(desktop): keep accept order across connections; read-only status query`.

### Task 4: `u2ac_setup` building blocks

**Files:**
- Create: `crates/setup/Cargo.toml`, `crates/setup/src/{lib.rs,paths.rs,marketplace.rs,fingerprint.rs,run.rs}`, `crates/setup/tests/blocks.rs`

**Interfaces:**
- Consumes: Task 1 template tree (`integrations/plugin/`), `u2ac_event_protocol::socket::{socket_path, private_socket_ok, private_dir_ok, parent_dir}`.
- Produces:
  - `paths::data_dir() -> Option<PathBuf>` (`dirs::data_dir()/io.u2ac.companion`), `paths::marketplace_dir() -> Option<PathBuf>`, `paths::codex_home() -> Option<PathBuf>` (`$CODEX_HOME` else `~/.codex`), `paths::claude_settings() -> Option<PathBuf>`.
  - `marketplace::build(template: &Path, hook_bin: &Path, dest: &Path, version: &str) -> io::Result<()>`: copy template to a sibling temp dir, replace `@VERSION@`, copy `hook_bin` to `plugins/u2ac/bin/u2ac-hook` (0755), set dirs 0700, then rename over `dest` (remove old `dest` only after the new tree is complete). Refuses if `dest` or any parent inside the data dir is a symlink.
  - `fingerprint::take(paths: &[PathBuf]) -> Vec<Fingerprint>`, `pub struct Fingerprint { pub path: PathBuf, pub state: Option<(String /*sha256 hex*/, u32 /*mode*/)> }`, `fingerprint::changed(before: &[Fingerprint], after: &[Fingerprint]) -> Vec<PathBuf>`.
  - `run::run(program: &str, args: &[&str], timeout: Duration) -> io::Result<run::Outcome>`, `pub struct Outcome { pub code: Option<i32>, pub stdout: String, pub stderr: String, pub timed_out: bool }`. No shell; child killed and reaped on timeout.

- [ ] **Step 1: Write the failing tests** (`tests/blocks.rs`, all under a `tempdir`):
  - `build_creates_complete_tree_with_modes`: files present, `@VERSION@` replaced everywhere, `bin/u2ac-hook` 0755, dirs 0700.
  - `build_replaces_existing_atomically`: an old tree with an extra file → after build the extra file is gone, no temp siblings left.
  - `build_refuses_symlinked_dest`.
  - `fingerprint_detects_content_and_mode_change_and_missing_file`.
  - `run_times_out_and_kills`: `sleep 5` with 200 ms timeout → `timed_out`, returns in < 1 s, child gone.
  - `run_captures_exit_code_and_output`.
- [ ] **Step 2:** `cargo test -p u2ac-setup`. Expected: FAIL (crate missing).
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p u2ac-setup`, clippy. Expected: PASS.
- [ ] **Step 5:** Commit `feat(setup): marketplace builder, fingerprints, bounded command runner`.

### Task 5: `u2ac-setup install | uninstall | status`

**Files:**
- Create: `crates/setup/src/{provider.rs,install.rs,status.rs,bin/u2ac-setup.rs}`, `crates/setup/tests/cli.rs`, `crates/setup/tests/fake-cli/{claude,codex}` (shell scripts: append argv to `$FAKE_LOG`, emulate success/failure/hang/version from `$FAKE_<PROVIDER>_MODE`), `crates/setup/tests/real_cli.rs` (`#[ignore]`).

**Interfaces:**
- Consumes: Task 4 API; Task 1 command table (encode it as `provider::Provider::{Claude, Codex}` with `fn program(&self) -> &'static str` and one fn per step returning `Vec<String>` argv).
- Produces: CLI `u2ac-setup install [--yes]`, `uninstall [--yes]`, `status [--json]`; exit 0 success, 1 partial/failed, 2 usage. Library entry points `install::install(opts) -> Report`, `install::uninstall(opts) -> Report`, `status::status() -> StatusReport` (serde-serialisable for `--json`; the P4 tray reuses these).

Behaviour (spec §6.2–6.5):
- `install`: detect each CLI (missing → skipped with reason); print the Vietnamese plan; ask `Tiếp tục? [y/N]` unless `--yes` (non-tty without `--yes` → treat as No); fingerprint config files; build the marketplace from `integrations/plugin/` located next to the binary (`<exe dir>/../share/u2ac/plugin` or the repo path when run via cargo — resolve in this order and fail with a message if neither exists) and the `u2ac-hook` next to the binary; per provider: if `list` shows `u2ac` at the same version → no-op; else add marketplace + install/update; on any failure for that provider run its uninstall + remove-marketplace and report fingerprint changes; finally print status and the Codex approval hint (`/hooks` trong CLI, hoặc Settings > Hooks trong app).
- `uninstall`: confirm; per provider uninstall + remove marketplace (missing plugin is not an error); delete the marketplace dir; never touch `[hooks.state]`.
- `status`: per provider CLI version, plugin installed/version, Codex approval (read-only parse of `config.toml` for `[hooks.state."u2ac@u2ac-local:…"]` keys), bundled hook matches installed (`sha256`, internal only), duplicate U2AC registrations in user config and in `./.claude/settings*.json`, `./.codex/hooks.json` (any hook command containing `u2ac-hook` outside the plugin); companion: socket ok/insecure/absent, then `{"query":"status"}` with a 1 s connect+read deadline, showing "đã nhận sự kiện … phút trước, kể từ khi app khởi động" or "chưa nhận sự kiện nào" plus the hints from spec §6.5. Never claims the plugin works.

- [ ] **Step 1: Write the failing tests** (`tests/cli.rs`; spawn `CARGO_BIN_EXE_u2ac-setup` with `PATH=<fake-cli dir>:/usr/bin:/bin`, temp `HOME`/`XDG_*`/`CODEX_HOME`):
  - `install_runs_provider_commands_in_order` (assert `$FAKE_LOG` argv sequence equals the Task 1 table).
  - `install_requires_confirmation` (stdin "n" → nothing run, exit 1; non-tty without `--yes` → same).
  - `install_is_idempotent`, `install_upgrades_older_version`.
  - `install_skips_missing_cli`, `install_without_any_cli_writes_nothing` (no marketplace dir created).
  - `install_rolls_back_provider_on_failure` (codex install fails → codex uninstall + remove-marketplace invoked, claude result kept, exit 1, output names changed files).
  - `provider_timeout_is_killed` (hang mode with the timeout overridden to 300 ms via `U2AC_SETUP_TIMEOUT_MS`, test-only).
  - `uninstall_removes_only_u2ac` (argv only targets `u2ac`/`u2ac-local`; marketplace dir gone).
  - `status_without_companion`, `status_refuses_insecure_socket` (socket dir 0755 → reported, no connect), `status_reports_activity` (stub listener answering the query), `status_warns_duplicate_registration` (a `.codex/hooks.json` in cwd with `u2ac-hook`).
  - `output_is_vietnamese_and_has_no_hashes` (no 64-hex strings in human output).
  - `real_cli.rs` `#[ignore]` `real_install_uninstall_in_temp_home`: real `claude`/`codex` in a temp HOME → install, status, install again (no change), uninstall, fingerprints equal or differences listed in the test output.
- [ ] **Step 2:** `cargo test -p u2ac-setup`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** `cargo test -p u2ac-setup`; `cargo test -p u2ac-setup --test real_cli -- --ignored` (controller re-runs it). Expected: PASS.
- [ ] **Step 5:** Commit `feat(setup): u2ac-setup install, uninstall and status`.

### Task 6: CI, docs, ADR

**Files:**
- Modify: `.github/workflows/ci.yml` (build `-p u2ac-setup`; macOS artefact adds `bin/u2ac-setup` and `share/u2ac/plugin/` = `integrations/plugin/`), `README.md`, `TASKS.md` (P2.1–P2.3 `done`, evidence `docs/validation/G2_REPORT.md`), `docs/adr/ADR-004-hook-installation.md` (status line: partly superseded by ADR-006).
- Create: `docs/integration/HOOK_INSTALLATION.md` (Vietnamese: requirements, install, approve Codex hooks, status, uninstall, troubleshooting incl. "chưa nhận sự kiện nào", known limits from Task 1), `docs/adr/ADR-006-plugin-user-scope.md` (decision, approaches from spec §4, consequences).

- [ ] **Step 1:** Write the docs and CI change; `python3 -c 'import yaml; yaml.safe_load(open(".github/workflows/ci.yml"))'`.
- [ ] **Step 2:** Run locally the CI command list: `cargo fmt --check`, `cargo clippy --workspace -- -D warnings`, `cargo test --workspace`, `npm ci`, `npm test`, `npm run typecheck`. Expected: PASS.
- [ ] **Step 3:** Commit `ci,docs: ship u2ac-setup; hook installation guide; ADR-006`. (Controller pushes and checks CI.)

### Task 7: G2 evidence (controller, owner present for real config)

- [ ] **Step 1:** Remove the G0 project hooks from `/tmp/u2ac-p0/scratch` (controller's own test dir).
- [ ] **Step 2:** Latency: run the installed hook command 200× per mode (socket absent, stale, listening) on Linux; p50/p95 vs G0 table.
- [ ] **Step 3:** No-impact: `claude -p` and `codex exec` with companion off, socket dir 0755, and a listener that accepts but never reads → exit 0; record wall times vs. no plugin.
- [ ] **Step 4:** Linux real config (owner present): `u2ac-setup install`, owner approves Codex hooks, companion running; headless and interactive runs of both CLIs with a tool, normal turn end, and an interrupt/failure where producible; `status` shows activity; `u2ac-setup uninstall`; compare fingerprints.
- [ ] **Step 5:** Mac (owner allows): same with the CI artefact; Claude Desktop and Codex Desktop one prompt each, or `untested` with reason.
- [ ] **Step 6:** Write `docs/validation/G2_REPORT.md` (labels verified/observed/untested); whole-branch review, one fix wave, scoped re-review; submit G2 and stop.
