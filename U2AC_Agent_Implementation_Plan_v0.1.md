# Universal 2D Agent Companion (U2AC)
## Multi-Agent Architecture & Implementation Plan — Execution Prompt

| Metadata | Value |
|---|---|
| Document version | v0.1 |
| Status | PROPOSED — Pending technical validation and architecture approval |
| Target | macOS Apple Silicon first; cross-platform extensibility |
| Reference project | https://github.com/Sutera-Diffusus/dsh-whale-musume |
| Primary integrations | Codex CLI/Desktop local, Claude Code CLI/Desktop local (subject to validation) |
| Primary language | Vietnamese for reports; English for code, API, schemas and identifiers |

---

## 1. Role and mission

You are a coordinated team of software engineering agents responsible for designing, validating, implementing and reviewing **Universal 2D Agent Companion (U2AC)**.

Build a lightweight, local-first desktop companion that displays a customizable 2D illustrated character and automatically changes its poses, expressions and animations according to the observable activity of AI coding agents, initially Codex and Claude Code.

Use `dsh-whale-musume` as an architectural and behavioral reference. Preserve the useful concepts of state-driven image selection, CSS animation, preloading and character interaction, while removing coupling to the original DeepSeek Harness host. Do not assume that every upstream module can be reused unchanged.

**This document is a proposed execution baseline, not an approved architecture.** Validate all important assumptions in Phase 0. Obtain explicit architecture approval before proceeding beyond validation prototypes into production implementation. Do not silently change the scope or promote an unverified proposal to an approved decision.

## 2. Product objectives and scope

### 2.1 MVP (mandatory)

- Independent desktop application, initially targeting macOS Apple Silicon.
- Transparent, frameless, always-on-top companion window with configurable position, size, visibility and interaction mode.
- Replaceable 2D Character Packs using transparent PNG/WebP images and manifest-driven pose mapping.
- Static image rendering plus CSS animation; support a clean interface for sprite/animated-image extensions.
- Automatic passive monitoring of supported **local** Codex and Claude Code sessions through documented lifecycle hooks or officially supported event interfaces.
- Unified event protocol, per-session state management, tool category mapping, and deterministic animation selection.
- Single-character mode (selected session or aggregate state) and basic multi-character mode (one per selected session/provider).
- Local settings, character import/validation, preview and switching; system tray/menu bar controls; reversible hook installation.
- Offline operation of the companion; no additional AI inference or API calls for ordinary animation/state transitions.
- Tests, reproducible builds, documentation, and an installer/uninstaller or documented local installation for the MVP platform.

### 2.2 Optional extensions (separate approval and milestones)

- Remote Linux agent event relay over an explicitly authorized private network or authenticated TLS transport.
- Companion MCP server for explicit visual actions.
- DeepSeek adapter, additional providers, richer sprites/animated WebP/APNG, and interaction features inspired by upstream.
- Windows/Linux desktop distribution.
- Cloud session integration only where official interfaces and network policy permit it.

### 2.3 Non-goals

- No 3D models, Three.js, Blender runtime, Unity, VRM, Live2D rigging or skeletal animation.
- No replacement of the Codex/Claude user interface, unofficial code injection, app patching, screen scraping, or private API dependence as a default integration mechanism.
- No automatic execution of coding tasks, approval of permissions, changes to agent security policy, or collection of prompts/source code/transcripts.
- No AI-generated animation at runtime. Character asset production is a separate workflow.
- Do not implement optional features at the expense of MVP stability.

## 3. Source investigation and evidence requirements

Before coding production modules:

1. Inspect the reference repository README, license, dependency manifests, source tree, state machine, asset mapping, CSS animation, build scripts and tests. Record the exact upstream commit SHA and version inspected.
2. Identify upstream code that is reusable, requires adaptation, or must be replaced. Confirm exact paths and symbols against the checked-out commit; earlier discussion is not proof that any filename exists.
3. Review official Codex, Claude Code, Tauri, and (if applicable) Electron documentation. Record document URLs, supported versions, access date, hook names, payload schemas, matcher restrictions, installation locations and supported environments.
4. Validate code license and asset license separately. Preserve required notices and attribution. Do not redistribute third-party art without permission.
5. Record evidence for all claims as `verified`, `proposed`, `unsupported`, or `unknown`. Never fabricate test results or source citations.

Suggested upstream investigation targets (confirm actual filenames): `whale-moe-core.js`, `dsh-whale-moe.js`, `dsh-whale-moe.css`, `lib/client.js`, `lib/index.js`, `assets/generated/`, asset build scripts, calibration data and tests.

Expected reuse strategy: extract pure behavior/state logic and reusable CSS animation; generalize character-specific mappings, anchors and asset preloading; replace host DOM observers and host-specific injection with supported Agent Adapters. Use a new repository with documented upstream provenance by default; obtain approval if a fork is preferable.

## 4. Proposed architecture

```mermaid
flowchart TB
    C[Codex local hooks / supported events] --> CA[Codex Adapter]
    A[Claude Code local hooks] --> AA[Claude Adapter]
    D[Future DeepSeek integration] -.-> DA[DeepSeek Adapter]
    CA --> B[Local Event Ingress / Unified Event Bus]
    AA --> B
    DA -.-> B
    R[Optional authenticated Remote Relay] -.-> B
    B --> S[Authoritative Session State Manager]
    S --> V[Typed UI state snapshots]
    V --> H[Character Behavior Controller]
    P[Character Registry / Asset Cache] --> H
    H --> E[2D Renderer / CSS Animation Scheduler]
    E --> W[Desktop Overlay]
    M[Optional Companion MCP] -.-> I[Visual Intent Validation]
    I -.-> H
    U[Settings / Character Preview / Tray] --> S
    U --> P
```

### 4.1 Architecture principles

- **Provider-agnostic:** provider-specific payloads never leak into the renderer.
- **Character-agnostic:** no hard-coded asset names or character-specific rules in the core engine.
- **Event-driven:** derive observable states from supported events; do not infer internal reasoning or task success from absent evidence.
- **Local-first:** no required internet service or telemetry; all normal functionality works locally.
- **Single source of truth:** session/turn/tool lifecycle state lives in the authoritative backend; frontend animation state is a derived presentation model.
- **Fail-open for the coding agent:** companion failure never blocks or changes normal agent operation.
- **Extensible:** independently version event protocol, character manifest and adapter capabilities.

### 4.2 Proposed stack and decision gate

| Layer | Proposed implementation |
|---|---|
| Desktop shell | Tauri 2 |
| Native backend | Rust, Tokio as needed |
| Frontend | Vanilla TypeScript + Vite + CSS |
| 2D rendering | HTML image elements, CSS transforms/opacity, optional Canvas 2D/sprite/animated image renderer |
| Authoritative lifecycle state | Rust reducer and session manager |
| Presentation behavior | TypeScript animation controller, adapted upstream pure logic where appropriate |
| Local IPC | User-owned Unix domain socket on macOS/Linux; typed Tauri IPC to UI |
| Serialization | JSON / Serde; versioned JSON Schema |
| Local storage | JSON for MVP preferences and manifests; SQLite only if justified |
| Remote extension | Authenticated TLS/WebSocket relay or authorized private network |
| Testing | Cargo test, Vitest; platform integration and visual smoke tests |

**ADR-001:** Tauri 2 is preferred but conditional on validation of transparency, non-focus-stealing overlay, click-through, input recovery, multi-display, Retina scale, Spaces/fullscreen behavior and application distribution. Verify applicable macOS private API restrictions and signing/distribution implications. If a hard requirement fails, compare Electron against Tauri and submit evidence and a recommendation. Swift/AppKit is an alternative if macOS-only scope is approved. Do not automatically switch stacks without recording an ADR and obtaining approval.

**ADR-002:** Resolve overlap between Rust Session Manager and TypeScript behavior logic: Rust is authoritative for lifecycle state and recovery; TypeScript is responsible only for pose/animation, transient UI interactions and presentation timing. Shared test fixtures prevent semantic drift. Do not implement two independent authoritative reducers.

## 5. Engineering contracts

### 5.1 Unified Agent Event Protocol

Create `schemas/agent-event.v1.schema.json` plus Rust/TypeScript representations and shared fixtures. Example proposed event:

```json
{
  "schema_version": "1.0",
  "event_id": "0196-example-event-id",
  "provider": "codex",
  "host_id": "local-mac",
  "session_id": "session-001",
  "turn_id": "turn-003",
  "tool_call_id": "tool-002",
  "event": "tool.started",
  "occurred_at": "2026-12-02T01:50:00Z",
  "payload": {
    "tool_category": "code_edit"
  }
}
```

Contract rules:

- `event_id` is an opaque stable identifier suitable for deduplication; `provider + host_id + session_id` is the session key.
- `turn_id`, `tool_call_id`, `parent_session_id`, and source sequence numbers are optional where the provider does not supply them. Never present synthesized correlations as provider-verified. Define deterministic fallback correlation and degradation behavior.
- Distinguish source timestamp from ingest time; use arrival order and provider sequence/correlation where available rather than relying solely on wall-clock time.
- Reject invalid schema versions, excessive payloads and unexpected fields; preserve backward-compatible handling of explicitly supported extensions.
- Default payload allowlist: provider identifiers, lifecycle state, tool category, timestamps, and bounded non-sensitive metadata. No raw tool arguments, output, prompt text, transcript, source code, tokens, or full filesystem paths.
- Keep local transport and UI contracts independent from remote transport. Define event retention, deduplication bounds, queue size, retry/backpressure and reconnect behavior in an ADR.

Canonical event vocabulary (proposed; adapters must not invent unsupported events):

| Event | Meaning |
|---|---|
| `session.started`, `session.ended` | Observable session lifecycle |
| `turn.started`, `turn.completed`, `turn.failed`, `turn.interrupted` | Observable turn lifecycle/outcome |
| `model.processing` | Processing indication when supported, not access to internal reasoning |
| `tool.started`, `tool.completed`, `tool.failed` | Correlated observable tool activity |
| `approval.requested`, `approval.resolved` | Observable approval lifecycle only |
| `subagent.started`, `subagent.ended` | Child session lifecycle if observable |
| `agent.disconnected`, `agent.reconnected` | Adapter transport/connectivity status |

For events absent from a provider version, advertise capability flags and degrade to a generic `processing`/`working`/`unknown` state. Never fake approvals, completion or success.

### 5.2 Agent Adapter contract

Each provider implements a common interface for installation status, version detection, capability discovery, payload normalization and diagnostics. Produce a capability matrix per actual provider version and environment.

- Codex: investigate documented hooks first; App Server may be evaluated only for a separately owned/officially supported session integration, not as an assumption that existing Codex Desktop sessions can be intercepted.
- Claude Code: investigate documented lifecycle hooks and local settings scope first; Agent SDK is optional for owned sessions, not a replacement for observing existing sessions.
- Example hook candidates: `SessionStart`, `UserPromptSubmit`, `PreToolUse`, `PostToolUse`, `PermissionRequest`, `Stop`, subagent events. These names and coverage are **candidates**, not a verified cross-provider API. Validate individually.
- Tool categories: `read`, `code_edit`, `search`, `shell`, `test`, `mcp`, `subagent`, `other`. Use documented tool names and conservative classification; if uncertain, return `other`. Do not run or evaluate shell input to classify it.
- Hooks must emit only the safe normalized event, preserve the provider's required exit/output semantics, have bounded resource use and timeouts, and fail open when the companion is unavailable.
- Install hooks only with user authorization; merge configuration without destroying existing hooks, avoid duplicate registration, preserve permissions, keep a backup and support uninstall/rollback. Never edit security approvals or network policy to make the integration work.

### 5.3 State and concurrency contract

Maintain separate state per provider/host/session, including active turn, active correlated tools, pending approvals, connection state and last observation time.

Proposed presentation states: `idle`, `greet`, `processing`, `planning`, `working`, `coding`, `reading`, `searching`, `terminal`, `testing`, `waiting`, `completed`, `error`, `sleeping`, `multi_agent`, `unknown`, `disconnected`.

Rules:

- `waiting` is derived only from an observed pending approval or equivalent supported signal. Resolving one approval does not clear another.
- Multiple in-flight tool calls and subagents remain active until individually resolved or reconciled. A tool completion must not return a busy turn to idle.
- `completed` means observed end of turn, not verified successful implementation. A short-lived completion animation is allowed only for an observed normal completion; failure/interruption use distinct feedback.
- Stale sessions and missing/contradictory events become `unknown` or `disconnected`, not `completed`. Reconcile on restart from supported evidence; do not invent state.
- Aggregate mode uses explicit priority and deterministic tie-breaking (selected session, then recent observation or stable ID). Proposed priority: pending approval > active error > active tool > processing > normal completion animation > idle/sleep. Treat disconnected/stale sessions separately so they do not mask live work.
- Multi-character mode binds one character instance to each selected session; cap concurrently rendered characters and virtualize or hide inactive ones as needed.
- Presentation overrides (hover, click, explicit MCP animation) have bounded duration and cannot hide persistent approval/error status.

Produce a transition table and fixture-driven tests covering duplicate/out-of-order events, missing IDs, parallel tools, interleaved sessions, nested subagents, approval, interruption, restart, stale timeout and reconnect.

### 5.4 Character Pack contract

Create `schemas/character-pack.v1.schema.json`, a validator, a loader and a preview tool.

```text
characters/custom-chibi/
├── manifest.json
├── preview.webp
├── poses/
│   ├── idle.webp
│   ├── processing.webp
│   ├── coding.webp
│   ├── reading.webp
│   └── completed.webp
└── animations/
    └── typing.webp
```

Example proposed manifest:

```json
{
  "schema_version": "1.0",
  "id": "custom-chibi",
  "name": "Custom Chibi",
  "version": "1.0.0",
  "canvas": { "width": 768, "height": 768 },
  "anchor": { "x": 0.5, "y": 1.0 },
  "states": {
    "idle": { "asset": "poses/idle.webp", "animation": "breathe" },
    "processing": { "asset": "poses/processing.webp", "animation": "sway" },
    "coding": { "asset": "poses/coding.webp", "animation": "typing" },
    "completed": { "asset": "poses/completed.webp", "animation": "bounce", "duration_ms": 2000 }
  },
  "fallback_state": "idle"
}
```

Requirements:

- Transparent PNG/WebP, consistent square canvas (768 or 1024 px recommended), fixed relative scale and bottom-center anchor. Allow calibrated per-pose offset/hitbox as optional bounded values.
- Required idle fallback. Optional states can fall back through an explicit mapping to a semantic parent or idle. Never crash when a pose is missing.
- Only allow supported image formats and built-in declarative animation names. No arbitrary scripts, executable content, external URLs or custom HTML in packs.
- Validate file paths, symlinks, traversal, dimensions, file/decode sizes and total pack limits. Imports must be atomic; invalid packs must not replace the active pack.
- Preload core poses, lazy-load optional assets and bound decoded image cache; avoid flashing, layout shift and uncontrolled timers when switching packs.
- Respect reduced-motion preferences; allow pause/hide and disable animation while hidden. Static CSS transforms cannot animate individual body parts without separately layered assets or frame sequences.
- Advanced sprite/animated-image support must be behind the same renderer abstraction; test format support on actual platform WebView before enabling.

Proposed MVP asset inventory: 21 poses (3 basic: idle/greet/sleep; 2 processing/planning; 5 working: coding/reading/search/terminal/testing; 4 feedback: completed/error/warning/waiting; 4 interaction: happy/surprised/confused/pat; 3 special: peek/multi-agent/disconnected). This is an art target, not a dependency for initial integration: begin with a small licensed placeholder pack and complete consistent assets before MVP release. Map canonical states to these poses and document any aliases.

### 5.5 Desktop and UI contract

- Overlay: transparent frameless window, optional always-on-top, drag/resize via explicit interaction mode, configurable opacity and scale; non-focus-stealing where supported.
- Click-through toggle must be recoverable via tray/menu bar even if the overlay cannot receive clicks. Do not intercept unrelated keyboard/mouse events.
- Settings: choose agent/session, aggregate or multi-character mode, pack preview/import/switch, size, location, animation speed/reduced motion, visibility, adapter health and installation status.
- Test monitor removal, scale/DPI change, sleep/wake, app restart, fullscreen/Spaces and settings recovery. Document unsupported behaviors clearly.
- Show visible distinction between processing, approval needed, normal completion, error and disconnected status. Visual status must not imply approval granted or code verified.

## 6. Security, privacy and reliability requirements

- No telemetry or external service by default. Process raw hook input locally only long enough to normalize approved fields; do not persist it in logs.
- Restrict local IPC to the current user using OS permissions and appropriate peer validation. Validate every message and bound memory, queues, request rate and parsing size. Treat provider and pack input as untrusted.
- Keep Tauri capabilities minimal, restrict CSP and asset protocols, and avoid arbitrary filesystem/shell access from the WebView.
- Any optional remote relay must authenticate host identity, authorize session sources, encrypt transport, limit event schema, support revocation and handle replay/reconnect. Do not expose an unauthenticated public listener.
- Do not bypass provider sandbox/network restrictions or change approvals. If cloud connectivity is unavailable under the user's authorized policy, mark the feature unsupported.
- Optional MCP visual actions must not invoke shell, grant approval, read source files or change provider settings. Validate arguments, bound message lengths and render text safely. A companion shutdown/crash cannot terminate or block a coding agent.
- Dependency/license review, pinned dependencies and lockfiles, reproducible build instructions, safe configuration backup and rollback required.

## 7. Proposed repository layout

```text
universal-agent-companion/
├── apps/desktop/
│   ├── src-tauri/src/           # native window, ingress, IPC, commands
│   └── src/                    # renderer, animation, settings, preview
├── crates/
│   ├── companion-core/         # authoritative state reducer
│   ├── event-protocol/         # typed event contracts
│   ├── character-pack/         # validation and safe asset loading
│   └── hook-bridge/            # lightweight fail-open event sender
├── packages/
│   ├── event-types/            # TS protocol types/generated bindings
│   └── character-engine/       # pure presentation logic and CSS animation
├── integrations/
│   ├── codex-hooks/
│   ├── claude-hooks/
│   ├── deepseek/               # optional
│   ├── remote-relay/           # optional
│   └── companion-mcp/          # optional
├── characters/default/
├── schemas/
├── fixtures/                   # sanitized, synthetic/recorded-with-consent fixtures
├── tools/                      # asset validator and preview tooling
├── tests/integration/
├── docs/
│   ├── architecture/
│   ├── adr/
│   ├── validation/
│   └── integration/
├── LICENSE
└── THIRD_PARTY_NOTICES.md
```

Layout is illustrative. The architecture lead may refine it through an ADR, maintaining module boundaries and avoiding unnecessary duplication between Rust and TypeScript.

## 8. Agent organization and work allocation

| Agent | Responsibility | Deliverable | Dependencies |
|---|---|---|---|
| A0 — Architecture Lead / Orchestrator | Source review, ADRs, contracts, dependency graph, scope and merge coordination | Architecture baseline candidate, decision register, issue backlog | Phase 0 evidence from A1/A2/A3 |
| A1 — Platform / Rust | Tauri spike, window behavior, IPC, backend session integration, packaging | Desktop runtime, platform validation report | A0 contracts |
| A2 — Provider Integration | Codex/Claude hook verification, normalized adapters, installer/uninstaller | Capability matrix, hook bridges, fixtures and smoke tests | A0 event contract; A1 IPC interface |
| A3 — Character & Frontend | Upstream behavior/CSS audit, renderer, packs, preview/settings | Character engine, loader UI, sample pack | A0 manifest and UI-state contracts |
| A4 — State & Reliability | Authoritative reducer, deduplication, concurrency, stale/reconnect | Rust core and transition tests | A0 protocol; A2 fixtures |
| A5 — Art & Asset Pipeline | Character reference, consistent poses, optimization and licensing | Validated 21-pose pack and visual QA report | A3 manifest; approved character art direction |
| A6 — QA / Performance / Security | Test harness, security review, performance measurements and regression checks | Independent verification and release report | All MVP workstreams |
| A7 — Optional Integrations | Remote relay/MCP and associated privacy/transport controls | Separate extension PRs and tests | MVP acceptance and explicit extension approval |
| R1 — Independent Architecture Reviewer | Review evidence, boundaries, failure modes and alternatives (Claude or another independent agent) | APPROVE / REQUEST_CHANGES / BLOCK verdict with findings | A0 candidate, Phase 0 evidence |

A0 can run independent investigation tasks in parallel during Phase 0. After architecture approval, A1, A2, A3 and A4 may develop against frozen versioned contracts using mocks and shared fixtures. A5 can prepare placeholder assets early; final art requires approved reference/design. A6 begins test planning in Phase 0 and verifies each merge. Do not assign overlapping source ownership without coordination.

Execution rules:

- Each workstream uses a separate branch/worktree or an equivalent isolated workflow where available; no competing edits to shared files.
- A0 owns protocol/schema changes and coordinates cross-agent updates. Do not merge breaking changes without synchronized tests and migration decisions.
- Every agent reports assumptions, touched files, exact commands run, actual test outcomes, unresolved risks, and next dependency. A claim of completion requires evidence.
- Independent reviewer must not approve their own implementation. Resolve blocking/major findings before promoting the architecture or release status.
- Agents do not need to be specific commercial models; use available tools and report actual capabilities. Do not claim a review by Claude or Codex unless it occurred.

## 9. Implementation schedule and gates

Estimates are engineering effort ranges, not elapsed-time promises; parallelism, environment access and asset revisions may change them.

| Phase | Effort | Work | Exit gate |
|---|---:|---|---|
| P0 — Technical validation | 1–2 person-days | Upstream/license audit; Tauri overlay spike; supported Codex/Claude local events, fixtures, fail-open test | G0: evidence and independent review; user approval of baseline |
| P1 — Core & renderer | 2–3 person-days | Schemas, reducer, IPC, renderer, placeholder pack, preview | G1: contract tests pass; rendering without agent works |
| P2 — Local integrations | 2–3 person-days | Hook adapters, safe installer/uninstaller, provider capability matrix, live local verification | G2: both supported local providers drive actual character states |
| P3 — Custom character pack | 2–4 person-days | Approved asset reference, poses, CSS effects, import/switch and optimization | G3: visual QA and pack validation pass |
| P4 — Multi-agent, QA & packaging | 2–3 person-days | Concurrent session UX, recovery, security/performance tests and macOS packaging | G4: MVP release acceptance |
| P5 — Optional remote & MCP | 2–4 person-days | Authorized remote relay and visual-only MCP; separate tests and review | G5: extension acceptance |

Total proposed MVP: **9–15 person-days**. With optional P5: **11–19 person-days**. Re-estimate after P0; report blockers rather than forcing estimates.

### G0 — Mandatory technical validation

Produce a runnable minimal proof of concept (not production feature code):

1. One transparent 2D image overlay with drag/click-through and a reliable recovery mechanism on actual target macOS; record platform version, hardware, Tauri version and observed limitations.
2. Capture sanitized lifecycle fixtures from a real local Codex session and a real Claude Code session with permission. Verify which events are available in CLI and Desktop separately; mark unavailable environments as untested/unsupported.
3. Replay fixtures through a minimal event bridge and display at least idle, processing, working and end-of-turn states. Approval/error states must be proven separately or explicitly listed as unsupported.
4. Confirm the agent continues normally when the companion is closed and when the socket is absent. Record hook latency and output/exit behavior.
5. Submit ADRs for framework, event interfaces, authoritative reducer, hook installation, and character format; include alternatives and unresolved risks.
6. Submit to R1 and user for review. Stop at G0 if hard requirements are unverified or approval has not been granted. Do not treat a mock replay as real provider integration.

### G1–G4 — MVP acceptance evidence

- Validated schemas, cross-language fixture compatibility and deterministic reducer tests.
- Real end-to-end traces from both supported local providers, including tool execution, normal turn completion and failure/interruption where observable.
- Safe hook configuration installation, idempotence, uninstall and preservation of existing unrelated settings.
- Character pack import/switch, fallback pose, malformed pack rejection, stable anchors and reduced-motion option.
- Multiple concurrent sessions from both providers; no cross-session state leakage, premature idle or stale success indication.
- Overlay behavior on target platform, recovery from click-through, renderer restart and disconnected state handling.
- Build/test instructions reproduced from clean checkout and packaging smoke test; documented compatibility matrix and known limitations.
- No secrets/raw prompts in telemetry, persisted logs, event protocol or sample fixtures. All critical/high security issues resolved or feature disabled; document lower-severity findings.

## 10. Testing and performance targets

| Test area | Required evidence |
|---|---|
| Unit | Protocol validation, mapping, reducer, dedup, timing, pack fallback and validation |
| Contract | Same event/manifest fixtures accepted or rejected consistently across Rust and TypeScript |
| Integration | Hook bridge → socket → state manager → renderer; missing socket, restart and malformed input |
| Live provider | Local Codex and Claude Code tested separately on actual versions; record coverage gaps |
| Concurrency | At least 10 tracked synthetic sessions; parallel and out-of-order tool events; measure display limit separately |
| Visual | Asset consistency, pose transitions, no flashing, Retina, multiple displays, interaction/reduced motion |
| Security | Path traversal, symlinks, oversized images/events, malformed input, unauthorized IPC, config preservation |
| Distribution | Clean install, start, quit, uninstall/rollback and signed/notarized status if applicable |

Proposed performance targets (not measured or guaranteed):

| Metric | Target |
|---|---:|
| Total companion memory, one character | < 150 MB |
| CPU, idle | < 1% |
| CPU, normal animation | < 5% |
| Local event-to-visible-animation p95 | < 100 ms |
| Cached Character Pack switch | < 1 s |
| Tracked concurrent sessions | >= 10 |
| Additional LLM inference/API calls | 0 |
| External network in local-only mode | 0 required |

Define measurement methodology before benchmarking: machine/OS/build versions, sample duration, image dimensions, visible character count, process-tree memory including WebView, CPU convention, warm/cold cache, event-ingress timestamp and rendered-frame timestamp. Report actual values, variance and missed targets. If a target is infeasible, submit evidence and revised ADR rather than manipulating metrics.

## 11. Optional extensions (after MVP)

### Remote relay

Remote adapters run where the agent executes and forward normalized metadata to an authorized local companion endpoint or approved relay. Implement authenticated host enrollment, reconnect, dedup, bounded offline buffering, expiry and revocation. Explicitly validate connectivity and provider policy. Cloud sessions are not equivalent to self-managed remote Linux; do not claim support without official evidence.

### Companion MCP

Proposed visual-only tools: `get_character_status`, `list_sessions`, `list_characters`, `play_animation`, `set_expression`, `show_message`, `switch_character`. MCP calls are optional explicit actions, not a lifecycle monitoring mechanism. Separate observed agent lifecycle from temporary presentation intents. Expose only sanitized metadata, validate scope and arguments, and never let an MCP override a required approval or error indicator.

## 12. Documentation and reporting deliverables

Maintain these artifacts in the project (adapt paths with A0 approval):

- `docs/architecture/ARCHITECTURE.md` — verified architecture and diagrams; explicit proposed/approved status.
- `docs/adr/` — decisions, alternatives, evidence, reviewers and approval status.
- `docs/validation/UPSTREAM_AUDIT.md` — SHA, module reuse matrix, licensing.
- `docs/validation/TECHNICAL_VALIDATION.md` — actual P0 evidence and blockers.
- `docs/integration/PROVIDER_CAPABILITIES.md` — version/environment/event matrix and unsupported cases.
- `docs/integration/HOOK_INSTALLATION.md` — safe install/uninstall and troubleshooting.
- `docs/CHARACTER_PACK_SPEC.md` — schema, asset production, fallback, security and preview.
- `docs/validation/TEST_REPORT.md`, `PERFORMANCE_REPORT.md`, `SECURITY_REVIEW.md` — reproducible evidence.
- `README.md` — installation, usage, configuration, limitations and license notices.
- `TASKS.md` — ordered issue backlog with dependencies, agent owner, acceptance criteria and state.

Every workstream report must use this structure:

```markdown
## Agent / Task ID
- Status: NOT_STARTED | IN_PROGRESS | BLOCKED | READY_FOR_REVIEW | DONE
- Objective:
- Decisions / assumptions:
- Files changed:
- Commands and actual results:
- Acceptance criteria and evidence:
- Known limitations / risks:
- Dependencies / next action:
- Review required from:
```

## 13. First execution instruction to A0

Start with Phase 0, not a full implementation. Read the reference repository and current official documentation, then delegate independent investigations to A1 (platform), A2 (provider hooks), A3 (upstream character engine) and A6 (test/security criteria). If local or remote environment access is unavailable, complete all source-level analysis possible and identify the exact missing access or evidence; do not simulate a successful test.

Return the first planning package in Vietnamese:

1. Upstream architecture and reuse matrix with commit-level evidence.
2. Verified/unknown provider capability matrix (CLI vs Desktop; local vs remote/cloud).
3. Platform prototype results and framework ADR recommendation.
4. Versioned event, lifecycle and Character Pack contract drafts, with clear ownership.
5. Work breakdown structure and task dependency graph; prioritize blocking validation tasks.
6. Risk register and proposed mitigations, including macOS transparency, hook coverage, correlation gaps, asset rights, privacy and configuration safety.
7. Independent architecture review verdict (if reviewer actually available), proposed revisions, and explicit questions/decisions requiring user approval.

**Approval checkpoint:** Do not commit production architecture implementation until G0 is approved. Do not silently substitute a different provider interface, enable remote connectivity, or alter security permissions. If an approved decision changes later, record a new ADR, explain impact and request approval where scope or risk changes.

The expected end result is a lightweight, extensible 2D desktop companion with verified supported Codex/Claude integrations and fully replaceable character illustrations—not a hard-coded pet, not a 3D application, and not a new AI coding client.
