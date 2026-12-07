# Rose Growth, Notebook and Mini-games Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give Rose persistent growth, a keyboard-accessible notebook, and three offline mini-games without interfering with agent status.

**Architecture:** `companion-core` owns growth rules; desktop Rust owns the local clock, accepted-event adapter, save file and IPC. The notebook is a disposable Tauri webview; it renders Rust projections and runs only the interactive game simulation. Pack and dialogue contracts drive avatar presentation, without Rose-specific IDs in the app except the spec’s zone scoring and app-owned achievement catalog.

**Tech Stack:** Rust/Serde, Tauri 2, vanilla TypeScript/Vite, Vitest, JSON Schema and SVG.

**Spec:** `docs/superpowers/specs/2026-12-07-rose-growth-games-design.md` (owner-approved); prerequisites: `docs/superpowers/plans/2026-12-07-rose-body-effects.md` Interfaces and `docs/superpowers/specs/2026-12-07-rose-dialogue-design.md` only. Group 4 behavior is out of scope (`2026-12-07-rose-extended-features-design.md`).

## Global Constraints

- ADR-003: “Rust giữ dữ liệu và tính toán; giao diện chỉ hiển thị và gửi sự kiện tương tác.” Game simulations run in the notebook as specified; Rust alone validates results, grades and rewards.
- ADR-005: “pack không ghi cứng trong app.” Manifest and PackView remain `1.0`; additions are optional. No pack assets in Git; Rose dialogue is in Git. No new network access, cloud, leaderboard, commerce, prompt inspection or prompt/tool content in growth storage, IPC or logs.
- “File có quyền 0600, thư mục 0700”; growth `schema_version: 1`; “Gom ghi tối đa 1 lần mỗi 10 s, và ghi khi thoát.” A crash can lose the unflushed interval, never invalidate the last durable snapshot. Backups must be private too.
- “hiện 12 mục mới nhất” out of at most 50 journal entries. `display_name` and `nickname`: “tối đa 24 ký tự”; display name defaults to `name`.
- Save code `U2AC1-`, “≤ 64 KiB”, base64url JSON plus truncated SHA-256; no prefs, position, paths or event identifiers in exported growth data.
- Notebook label `notebook`, “760×560 logic”, solid, decorated Linux window; destroy on close; grant only needed commands. Vietnamese text, WCAG AA, Tab/Enter/arrows; “không tím, không gradient”; SVG, no emoji achievement icons.
- `waiting` / `error` / `disconnected` outrank all growth presentation; never open a window or send an OS notification to ask for care. Preserve Groups 1–2 interaction and accessibility behavior, including `DockSide`, `Reaction`, `Effect` and reduced motion.
- “3 lượt có thưởng mỗi ngày”; blur pauses all games, reduced motion slows Bubble/Catch by 30% and disables particles; Memory unchanged.
- Idle PSS delta closed “≤ 5 MB”, open “≤ 80 MB”, closed again “≤ 10 MB sau 30 s”. No new long-lived webview, polling UI or runtime service when the notebook is closed (reuse the existing Rust maintenance loop).

## Review Focus

1. A full or read-only disk leaves the last good save intact and retains newer RAM state for retry; do not report an import succeeded. (Task 4)
2. Midnight/DST and a stale quest button cannot claim yesterday’s work or double-award weekly credit; the first valid click on the new day still signs in during a scoring cooldown. (Tasks 1, 8)
3. Losing focus mid-flip or on the finishing frame cannot eat time, submit twice, or consume a reward on close. (Task 5)
4. Replay or wrong-window IPC cannot award points or expose the notebook’s private data. (Task 8)
5. Unlocks during `waiting`, `error`, or `disconnected` wait for a live, safe snapshot; initial loads, pack changes and preview cannot replay old celebrations. (Task 10)

## Execution waves

| Wave | Parallel tasks and exclusive file ownership | Start condition |
|---|---|---|
| 1 | **1:** `crates/companion-core/{Cargo.toml,src/lib.rs,src/growth.rs,src/growth/achievements.rs,tests/growth.rs}`, `Cargo.lock`; **2:** `crates/character-pack/{src/manifest.rs,src/view.rs,tests/growth_manifest.rs}`, `schemas/{character-pack.v1.schema.json,pack-view.v1.schema.json}`, `packages/character-engine/{src/types.ts,test/growth-pack.test.ts}`; **3:** `apps/desktop/src/games/{rules.ts,bubble.ts,catch.ts,memory.ts}`, `apps/desktop/test/games-rules.test.ts` | Plan approved; T1/3 may start immediately; T2 uses Group 1 pack interfaces. |
| 2 | **4:** `apps/desktop/src-tauri/{Cargo.toml,src/lib.rs,src/growth/{mod.rs,store.rs,portable.rs},tests/growth_store.rs}`, `Cargo.lock`; **5:** `apps/desktop/src/games/{panel.ts,panel.css}`, `apps/desktop/test/games-panel.test.ts`; **6:** `apps/desktop/{notebook.html,vite.config.ts,src/{notebook.ts,notebook.css,growth-ipc.ts},test/notebook.test.ts}`; **7:** `packages/character-engine/{src/{speech.ts,director.ts,index.ts,types.ts},test/growth-presentation.test.ts}`, the landed Group 2 Rust `when` validator/type and its checked-in schema/test if any | T4 after T1; T5 after T3; T6 after T2/3 (mocks IPC and mounts a stub game); T7 after T2, **Group 1 Task 4** (`PoseDirector` reactions, `setDock`, and precedence) and the Group 2 speech contract land. Do not hold T4–6 for T7. |
| 3 | **8:** `apps/desktop/src-tauri/{build.rs,tauri.conf.json,capabilities/{default.json,avatar-commands.json,preview-commands.json,notice-commands.json,notebook-commands.json},src/{main.rs,runtime.rs,notebook.rs,growth/{mod.rs,service.rs,commands.rs}},tests/growth_ipc.rs}`, and the landed G2 idle command if outside `main.rs`; **9:** `schemas/examples/rose-chibi.manifest.v1.json`, `characters/rose-chibi/dialogue.vi.json`, `crates/character-pack/tests/rose_growth_content.rs`; **10:** `apps/desktop/{src/{overlay.ts,notebook.ts},test/overlay-growth.test.ts}` | T8 after T4/6 and Groups 1–2 desktop contracts; T9 after T2/7 and existing Rose dialogue; T10 after T5/6/7 and Groups 1–2 overlay contracts. T8/T10 use declared wire interfaces, not each other’s worktree. |
| 4 | **11:** `docs/validation/ROSE_GROWTH.md` | Merge T1–10; automated checks and report setup first, owner-controlled desktop checks last. |

Each lane branches from its stated prerequisites; merge earlier owners before editing shared files in later waves. There are no same-wave file overlaps. After Groups 1–2 merge, replay T2’s additions as additive fields/rules if their pack/schema changes landed separately; T7 owns only the Group 3 extension to the existing Group 2 types/validator (locate it by the `when.night` field, not an assumed Group 2 Rust path). Use the Group 2 shipped install path for T9; do not recopy or fork its installer. **Owner gates:** approve this plan before implementation; authorize the real Linux session/install and provide the out-of-Git Rose art for T11, using a disposable profile; sign off on real validation and any budget miss before release. Group 2 voice approval is its prerequisite, not a second gate on independent work here.

---

## File Structure

| Area | Paths and responsibilities |
|---|---|
| Pure domain | `crates/companion-core/src/growth.rs`: data, time inputs, accounting, rules, validation; `growth/achievements.rs`: native catalog and unlock evaluation. |
| Pack contract | `crates/character-pack/src/{manifest,view}.rs`, `schemas/{character-pack.v1.schema.json,pack-view.v1.schema.json}` and `packages/character-engine/src/types.ts`: optional pack metadata, pose references and projection; Rose example + dialogue contain the actual artwork IDs and copy. |
| Desktop backend | `apps/desktop/src-tauri/src/growth/{mod,store,portable,service,commands}.rs`: private persistence, portable codes, service, command boundaries. `runtime.rs` taps accepted live events; `notebook.rs` builds the single child window; `main.rs` owns lifecycle, native menus and projections. Capabilities and `build.rs` pin IPC. |
| Desktop frontend | `apps/desktop/src/games/{rules,bubble,catch,memory,panel}.ts`: simulation, pausing, game controls. `notebook.html` and `src/{notebook.ts,notebook.css,growth-ipc.ts}`: entry, tabs and IPC. `overlay.ts`, engine `director.ts` and Group 2’s spec-defined `SpeechDirector`: normal avatar integration only. |
| Evidence | Tests under `crates/*/tests`, `apps/desktop/{test,src-tauri/tests}` and `packages/character-engine/test`; Linux measurements in `docs/validation/ROSE_GROWTH.md`. |

**Parity precedence:** use the approved design where it differs from legacy behavior; otherwise port the actual core, not shorthand copy. In particular: Quest rewards are +2/+8 for **all** claims (legacy host uses `computeGrowth('quest')`, not `QUEST_POOL`’s displayed rewards); each 1/3/7 milestone pays +5/+30 (legacy host paid only at 7); exactly three rewarded games (legacy host’s increment-before-check only paid two); “×10” means the legacy capped **combo bonus** rather than multiplying the base score; Bubble bombs report −20 feedback but do not deduct from score (Catch bombs really deduct). Cite legacy references as `core:<line>` = `legacy/assets/whale-moe-core.js`, `host:<line>` = `legacy/assets/dsh-whale-moe.js`. No legacy JS is bundled/imported at runtime.

### Task 1: Growth state, rules and all achievements

**Files:** Create `crates/companion-core/src/growth.rs`, `crates/companion-core/src/growth/achievements.rs`, `crates/companion-core/tests/growth.rs`; modify `crates/companion-core/{src/lib.rs,Cargo.toml}` and `Cargo.lock` (use already-locked `chrono 0.4` with `serde` and `std`, default features off here).

**Interfaces:**
- Consumes `u2ac_event_protocol::event::ToolCategory` (current eight serde snake_case variants). Inputs contain categories and counts, never arbitrary agent text.
- Produces `pub mod growth`; `GrowthData::new(now: GrowthTime, rng: &mut impl FnMut() -> f64) -> Self`; `GrowthData::validate(&self) -> Result<(), &'static str>`; `GrowthData::apply(&mut self, action: GrowthAction, now: GrowthTime, rng: &mut impl FnMut() -> f64) -> Result<GrowthChange, &'static str>`; `GrowthData::set_nickname(&mut self, nickname: &str) -> Result<(), &'static str>`; `GrowthData::record_recovery(&mut self, unix_ms: u64)`; `mood_tier(mood: u8) -> MoodTier`; `quest_target(id: QuestId) -> u8`; `grade_result(result: &GameResult) -> Result<Grade, &'static str>`.
- `GrowthTime { unix_ms: u64, day: chrono::NaiveDate, hour: u8 }`; runtime chooses local calendar/date and separately measured elapsed ms. `MoodTier { Low, Mid, High }`, `Game { Bubble, Catch, Memory }`, `Grade { Win, Draw, Lose }` (lowercase on wire). `GameResult` serde-tagged by `game`: Bubble `{ score:u16, combo_max:u8 }`; Catch same plus `{ caught:u8, missed:u8 }`; Memory same plus `{ matched:u8, moves:u8, remaining_ms:u32 }`. `QuestId` serializes as legacy kebab IDs in the step below.
- `GrowthAction`: `Pat(PatZone)` (`Head|Belly|Tail`), `Feed`, `Poke`, `Praise`, `Burst { has_egg: bool }`, `Drag`, `Dock`, `Prompt`, `Tool(ToolCategory)`, `Success`, `Failure`, `Signin`, `Claim { day: NaiveDate, id: QuestId }`, `GameResult(GameResult)`, `Tick { running_ms: u64, visible_ms: u64 }`, `Comeback`. Rust adapter owns rate limiting, trust and routing, not this reducer. `GrowthChange { newly_unlocked: Vec<AchievementId>, cues: Vec<GrowthCue> }`; snake-case `GrowthCue { Levelup, Achievement, Signin, Quest, Egg, GameStart, GameWin, GameDraw, GameLose }` (`GameStart` is emitted by desktop command, not reducer). `AchievementId` is a closed serde enum with exact table IDs; expose `pub const ACHIEVEMENTS: &[AchievementDef]` in that order plus `achievement_eligible(id: AchievementId, data: &GrowthData, now: GrowthTime, trigger: AchievementTrigger) -> bool` (`AchievementTrigger { None, Burst, NightInteraction, Comeback, Dock, ArcadeRecord }`; reserved IDs always false in G3).
- `GrowthData` is cloneable/serde/`PartialEq`. Persist §5.1 field names, using integer mood (`u8`), affinity/level (`u16`), fractional satiety (`f64`); dates are ISO `YYYY-MM-DD`, timestamps/elapsed are Unix milliseconds/monotonic duration respectively (`u64`). `week.days` sorted unique dates in its Monday-start week; `last_signin`, `last_egg_day` optional dates (`last_egg_day` is the daily egg guard). `quests.slots` fixed array with `{id, progress:u8, claimed:bool}`. Use a closed `JournalKind { Achievement, Levelup, Signin, Quest, Weekly, Recovery }` and entries `{ at_ms, kind, achievement_id?, level?, quest_id?, milestone? }`, no free text. `achievements` entries `{id,at_ms}` unique; `games_played`, `games_won`, `games_combo_max`, `best_scores` are maps keyed by `Game`, plus `games_memory_perfect:u64`; counters are nonnegative integers with saturating increments. `rewarded_rounds { day, count:u8 }`. `tools_by_category` is a typed eight-field record (same keys as `ToolCategory` serde); counts default to zero. `AchievementDef { id: AchievementId, title: &'static str, description: &'static str }`. Event-only unlocks are evaluated on their triggering transition (do not add keylog data or extra counters just for them). UI never gets raw counters except its projected reward count.

- [ ] **Step 1: Write failing tests** in `tests/growth.rs`: drive isolated data through action/clock transitions. For the achievement table, use a below/at test for each threshold (including just before each elapsed age); for event-only conditions use a wrong event/hour/grade and then the triggering transition. For reserved IDs, assert they exist in the catalog, even at `u64::MAX` no G3 action unlocks them; assert table IDs in order, count 45, journal and timestamp once, repeat yields no duplicate.

```rust
assert_eq!((g.mood, g.affinity, g.satiety, g.level), (70, 0, 80.0, 1));
assert_eq!([39, 40, 69, 70].map(mood_tier), [Low, Mid, Mid, High]);
// Per action, assert the exact (mood, affinity, satiety) delta table below without hitting clamps.
assert_eq!(levels_at([0, 499, 500, 10_000]), [1, 1, 2, 21]); // test-local fixture
assert!((after_running_minute.satiety - 79.85).abs() < 1e-9);
assert_eq!(after_hidden_minute.companion_ms, 0);
assert_eq!(four_rounds_rewarded, [true, true, true, false]); // mix Bubble, Catch, Memory, Bubble
assert_eq!(after_next_day.rewarded_rounds.count, 1);
assert_eq!(milestone_days, [1, 3, 7]);
assert!(stale_sunday_claim.is_err()); // Monday refresh, even for same ID with new progress
assert_eq!(streak_after_23_hour_sunday, 2); // two consecutive local dates separated by 23 h
assert_eq!(night_hours([5, 6, 21, 22]), [true, false, false, true]); // test fixture with Tool action
assert!(!second_egg_same_day);
assert_eq!(arcade_record_flags_for_bubble_300_then_catch_200, [true, false]);
assert_eq!(journal_after_51_entries.len(), 50);
assert!(grade_result(&bubble(3001, 10)).is_err()); // test-local constructors
assert!(grade_result(&catch(1651, 1, 1, 0)).is_err());
assert!(grade_result(&memory(1621, 8, 8, 8, 60_000)).is_err());
assert_eq!([149, 150, 299, 300].map(|s| grade_result(&bubble(s, 1)).unwrap()), [Lose, Draw, Draw, Win]);
```
- [ ] **Step 2: Run red.** `cargo test -p u2ac-companion-core --test growth`; expect missing `growth` API, not a fixture/setup failure.
- [ ] **Step 3: Implement the declared API** with these rules:
  - `core:640–648,704–746,1223–1228`: clamp mood/satiety 0–100 and affinity 0–10000 after each delta; level `floor(affinity / 500) + 1`. Deltas `(mood, affinity, satiety)`: head `(4,2,0)`, belly `(3,2,0)`, tail `(2,3,0)`, poke `(-6,0,0)`, feed `(3,5,30)`, praise `(5,8,0)`, burst `(10,10,0)`, success `(3,0,0)`, failure `(-5,0,0)`, signin `(5,0,0)`, quest `(2,8,0)`, all quests `(5,20,0)`, weekly `(5,30,0)`, win `(8,12,0)`, draw `(2,3,0)`, lose `(-3,0,0)`, record `(0,5,0)`, tick subtracts `running_ms / 60000 × 0.15` satiety and adds `visible_ms` to companionship. All other actions have no stat delta. Legacy `thanks` `(6,20,0)` (`core:719`) is noted for G4 only, not callable. `night` is local hour ≥22 or <6, not the separate G2 quiet hours. Pat counter/quest are head-like pats (legacy host counts the head path, not belly/tail). `Pat` scores only; Task 8 calls `GrowthAction::Signin` separately on a valid click, before its scoring cooldown check. The same idempotent `Signin` action backs the notebook button. The first credited Lv≥7 burst each day with a declared egg emits `Egg`; normal bursts remain available.
  - `core:1104–1185`, `host:1834–1841`: keep IDs/targets `signin-1:1`, `messages-5:5` (prompts), `success-1:1`, `pat-3:3`, `tool-3:3`, `feed-1:1`. Always select signin first, then draw two distinct via `floor(r × candidates.length)` without replacement; exclude yesterday’s selected IDs when ≥2 choices remain. Refresh before actions/read maintenance; cap progress to target; only claim same day once when ready. Third claim pays both rewards once (derive all-claimed from slots). `core:724–732,1188–1221`: sign-in uses calendar yesterday (`pred_opt`, not elapsed 24h); Monday key via local date weekday; mark today once and pay thresholds 1/3/7 once per week. On a backward civil date correction do not refresh dates backwards; pause signin/claims/day quota credit until local date catches up but keep lifetime counters and monotonic decay/visible time. Do not count older-day events against a future quest. Inject `rng` in `[0,1)`; desktop can use the first six random bytes of `Uuid::new_v4()` divided by `2^48`, no extra RNG dependency. New later day resets progress/quota; new Monday resets board. Journal only real transitions; 50 newest. Timestamps for age use saturated wall-clock difference from `first_seen`, not `companion_ms` (`host:1723–1732`).
  - Game results: refuse invalid shapes; compute grades server-side (`core:344–348,463–470,613–624`). Bubble score ≤ `60×50=3000`, combo ≤60; Catch ≤ `33×50=1650`, caught+missed ≤33, combo ≤caught, score ≤50×caught. Memory: matched ≤8, moves ≥matched and ≤75 (900 ms mismatch lockout), combo ≤matched, remaining ≤60,000 and zero unless matched=8; score at most `100×matched + 20×Σ_{i=1..matched} min(i,4) + win_time_bonus`, win time bonus `5×ceil(remaining_ms/1000)`, require combo≤matches and a perfect round (`moves=matched=8`) has combo 8. Result validation is a sanity check, not proof of play. Count every accepted finished round for records/achievements; strict positive new record against the previous shared Bubble/Catch best or separate Memory best (keep per-game bests in storage and derive the shared best as their pre-round maximum; ties do not count), stat rewards only for first three combined finishes that local day; test first/third/fourth explicitly (`core:350–374,627–635`; `host:1164–1187,1629–1666`).
  - Validate file/import before accepting: version 1; all ranges above including finite satiety and level derived from affinity; closed enums/maps; 3 unique legal quest slots with signin first; progress/claimed consistency; valid dates/Monday/unique in-week days and milestone flag/count consistency; 0–3 reward count, counters cannot wrap, wins≤plays, perfect≤memory wins, best/combo bounds; first_seen/entry timestamps in representable Unix ms; max journal 50 with only matching typed payloads; nickname trimmed ≤24 Unicode scalars and no control/bidi markers. Use strict serde structs (`deny_unknown_fields`) for portable and on-disk data; reject rather than truncate remote/imported data. No preference or position fields.

**Achievement acceptance matrix (45, legacy order, id unchanged).** `core:651–697` supplies IDs/meaning. Conditions below are exact predicates after applying the current action, and unlock only once. For titles/descriptions use Vietnamese text in the Rust catalog with `{pack}` replaced from display name in Task 8; don't use the legacy emoji. Event-only conditions are marked `on`.

| # | ID | Condition / source |
|---:|---|---|
| 1 | `first-pat` | `pats >= 1` (`core:754`) |
| 2 | `ten-pats` | `pats >= 10` (`core:755`) |
| 3 | `hundred-pats` | `pats >= 100` (`core:756`) |
| 4 | `first-feed` | `feeds >= 1` (`core:757`) |
| 5 | `first-triple` | on first credited `Burst`, any level (`core:758`) |
| 6 | `thanks` | Reserved, hidden in G3; G4: on first enabled `thanks` keyword interaction (`core:759`) |
| 7 | `lv5` | `level >= 5` (`core:769`) |
| 8 | `lv10` | `level >= 10` (`core:770`) |
| 9 | `signin3` | `signin_streak >= 3` (`core:771`) |
| 10 | `signin7` | `signin_streak >= 7` (`core:772`) |
| 11 | `night-owl` | on credited zone click/menu/burst/drag/dock at 22:00–05:59 local (`core:662`, catalog condition) |
| 12 | `comeback` | on first observed return after user idle ≥7,200,000 ms, not a mere timer tick (`core:663`, catalog condition) |
| 13 | `day1` | `max(now-first_seen,0) >= 1×86_400_000 ms` (`host:1723–1727`) |
| 14 | `day7` | same age `>= 7×86_400_000 ms` |
| 15 | `day30` | same age `>= 30×86_400_000 ms` |
| 16 | `day100` | same age `>= 100×86_400_000 ms` |
| 17 | `day365` | same age `>= 365×86_400_000 ms` |
| 18 | `first-tool` | total `ToolStarted` across categories ≥1 (`host:1737`) |
| 19 | `tools-10` | total tools ≥10 (`host:1738`) |
| 20 | `tools-50` | total tools ≥50 (`host:1739`) |
| 21 | `tools-100` | total tools ≥100 (`host:1740`) |
| 22 | `first-code` | `code_edits` (sum `CodeEdit` + `Shell` starts) ≥1 (`host:1741`, spec §5.5) |
| 23 | `code-20` | same counter ≥20 (`host:1742`, spec §5.5) |
| 24 | `first-success` | `successes >= 1` (`host:1743`) |
| 25 | `success-10` | `successes >= 10` (`host:1744`) |
| 26 | `first-failure` | `failures >= 1` (`host:1745`) |
| 27 | `fail-10` | `failures >= 10` (`host:1746`) |
| 28 | `messages-100` | `prompts >= 100` (`host:1747`, spec §5.5) |
| 29 | `messages-500` | `prompts >= 500` (`host:1748`, spec §5.5) |
| 30 | `keyword-master` | Reserved, hidden in G3; G4: at least 10 enabled keyword interactions (`host:1749`) |
| 31 | `night-work` | `night_tools >= 1`: a counted tool starts at 22:00–05:59 local (`core:682`, `host:2351–2354`, spec §5.3) |
| 32 | `balance-low` | on first successful new dock (title **Nấp cạnh lần đầu**), not persisted dock on restore (`core:683`, spec replacement; no balance work) |
| 33 | `game-first` | total accepted game finishes ≥1, including unrewarded (`core:370`, `host:1166,1636`) |
| 34 | `game-win` | total wins ≥1: Bubble/Catch ≥300 or Memory 8 pairs (`core:371`, actual shared win counter `host:1170,1639`; use evaluator, not bubble-only catalog copy) |
| 35 | `game-combo10` | any finished round’s peak combo ≥10 (`core:372`) |
| 36 | `game-highscore` | on a strict new best `score > max(previous_bubble_best, previous_catch_best)` (initial bests 0) in Bubble/Catch (legacy shared non-memory highscore flag, `core:373`, `host:1173–1175,1647–1650`); all three can still receive the +5 record reward |
| 37 | `memory-first` | Memory finishes ≥1 (`core:631`) |
| 38 | `memory-clear` | Memory wins ≥1 (`core:632`) |
| 39 | `memory-perfect` | Memory wins with `moves == 8` ≥1 (`core:633`, `host:1644`) |
| 40 | `memory-combo6` | Memory max combo ≥6 (`core:634`) |
| 41 | `quest-first` | at least one slot claimed, not just completed (`core:1233`) |
| 42 | `quest-all` | all 3 slots claimed on one day (`core:1234`) |
| 43 | `week-signin7` | current week has 7 distinct signed days (`core:1235`) |
| 44 | `bond-action` | `level >= 3` (`core:1236`) |
| 45 | `bond-badge` | `level >= 5` (`core:1237`) |

- [ ] **Step 4: Run green.** `cargo test -p u2ac-companion-core`; expect all green, including every table row and existing reducer fixtures.
- [ ] **Step 5: Commit.** `git add Cargo.lock crates/companion-core && git commit -m 'feat: add Rose growth rules and achievement catalog'`.

### Task 2: Optional growth metadata in manifest and PackView

**Files:** Modify `crates/character-pack/src/{manifest,view}.rs`, `schemas/{character-pack.v1.schema.json,pack-view.v1.schema.json}`, `packages/character-engine/src/types.ts`; create `crates/character-pack/tests/growth_manifest.rs`, `packages/character-engine/test/growth-pack.test.ts`.

**Interfaces:**
- Consumes `load_manifest(&str) -> Result<PackManifest,String>`, `check_interactions`, `pack_view(&ValidPack, impl Fn(&Path) -> String) -> PackView`; preserve Group 1 `dock` and `menu.effect`.
- Produces Rust `PackManifest.display_name: Option<String>`, `PackView.display_name: Option<String>` (omit absent on wire), `MenuItem.growth: Option<MenuGrowth>` (`Feed|Poke|Praise`, lowercase serde), `Interactions.bond: Bond`, `.growth_poses: GrowthPoses`, `.games: Games`. `Bond` has `lv3: Option<BondIdle>` serialized as `"3"` with `idle: Vec<String>`, `lv5: Option<BondTitle>` as `"5"` with `title:String`, `lv7: Option<BondEgg>` as `"7"` with `egg:String`; `GrowthPoses` optional strings `levelup,achievement,hungry,game_win,game_lose`; `Games.memory_faces: Vec<String>`. Default missing nested fields; omit empty growth objects in view. Both consumers compute effective name as `display_name ?? name` (Rust equivalent).
- Produces TS `type MenuGrowth = 'feed'|'poke'|'praise'`, `PackView.display_name?: string`, menu `growth?: MenuGrowth`, `Interactions.bond?: { '3'?: { idle:string[] }; '5'?: { title:string }; '7'?: { egg:string } }`, `Interactions.growth_poses?: Partial<Record<'levelup'|'achievement'|'hungry'|'game_win'|'game_lose',string>>`, `Interactions.games?: {memory_faces?:string[]}`.

- [ ] **Step 1: Write failing tests.** Mutate the tracked `characters/test-pack/manifest.json` JSON in Rust memory and the golden PackView JSON in Vitest (no snapshot rewrite). Use a valid declared pose fixture for the positive examples and run the existing JSONSchema/Ajv style.

```rust
assert_eq!(parsed.display_name.as_deref(), Some("Rose"));
assert_eq!(parsed.interactions.menu[0].growth, Some(MenuGrowth::Feed));
assert!(load_manifest(&invalid_growth).unwrap_err().contains("growth"));
assert!(load_manifest(&unknown_egg_pose).unwrap_err().contains("bond.7.egg"));
assert!(load_manifest(&unknown_face_pose).unwrap_err().contains("games.memory_faces"));
assert!(load_manifest(&overlong_25_scalar_display_name).is_err());
assert!(load_manifest(&old_pack).is_ok());
// A previously valid legacy menu label is accepted unchanged, but not as a new display name.
for label in ["A\u{001b}B", "A\u{202e}B"] {
    let legacy = manifest_with_menu_label(label); // test helper: legal item with an existing pose, no growth fields
    assert_eq!(load_manifest(&legacy).unwrap().interactions.menu[0].label, label);
    assert!(load_manifest(&manifest_with_display_name(label)).is_err());
}
```

```ts
expect(validateManifest(manifestWithGrowth)).toBe(true);
expect(validateView(viewWithSevenDistinctFaces)).toBe(true); // valid but game hidden
expect(validateView(viewWithDuplicateFaces)).toBe(false);
expect(validateView(viewWithGrowthValue('offer'))).toBe(false);
expect(validateView(oldView)).toBe(true);
for (const label of ['A\u001bB', 'A\u202eB']) {
  expect(validateManifest(manifestWithLegacyMenuLabel(label))).toBe(true);
  expect(validateView(viewWithLegacyMenuLabel(label))).toBe(true);
}
```

- [ ] **Step 2: Run red.** `cargo test -p u2ac-character-pack --test growth_manifest` and `npm test -- packages/character-engine/test/growth-pack.test.ts`; expect missing fields / schema acceptance of illegal values.
- [ ] **Step 3: Implement fields, validation and passthrough.** Match existing Vietnamese path errors; validate the new bond title and `display_name` as 1–24 Unicode scalars with no controls or bidi overrides. Keep the existing 1–24 scalar length-only rule for `menu[].label` (both Rust and schemas): do not reject or rewrite old labels. Validate every pose reference against `poses`, use existing pose-list bounds for Lv3, cap memory pool at 16 distinct poses, allow 0–7 (disable only Memory, not the whole pack, in UI and Rust). Reject unsupported bond level keys and unknown nested fields; align JSON Schema enums, maxLengths and uniqueItems; old packs unchanged.
- [ ] **Step 4: Run green.** `cargo test -p u2ac-character-pack && npm test -- packages/character-engine/test/growth-pack.test.ts && npm run typecheck`; expect all pass.
- [ ] **Step 5: Commit.** `git add crates/character-pack/src/{manifest,view}.rs crates/character-pack/tests/growth_manifest.rs schemas/{character-pack.v1,pack-view.v1}.schema.json packages/character-engine/{src/types.ts,test/growth-pack.test.ts} && git commit -m 'feat: declare optional growth metadata in character packs'`.

### Task 3: Legacy game reducers (no DOM or Tauri)

**Files:** Create `apps/desktop/src/games/{rules.ts,bubble.ts,catch.ts,memory.ts}`, `apps/desktop/test/games-rules.test.ts`.

**Interfaces:**
- Produces in `rules.ts` `type Game = 'bubble'|'catch'|'memory'`, `type Grade = 'win'|'draw'|'lose'`, and discriminated `GameResult` with `game`, `score:number`, `combo_max:number`, Catch `caught,missed`, Memory `matched,moves,remaining_ms` (all numbers with Task 1 bounds). `scoreGrade(score:number): Grade`; `memoryGrade(matches:number): Grade`. `type Rng = () => number`. Result objects are flat and carry no user-supplied `grade`. No result from an unfinished state.
- Producers: `bubbleNew(now:number): BubbleState`, `bubbleTick(s:BubbleState, now:number,rng:Rng): BubbleState`, `bubblePop(s:BubbleState, cell:number, now:number): BubbleState`, `bubbleFinishAtDeadline(s:BubbleState): BubbleState`, `bubbleResult(s:BubbleState): BubbleResult|null`; `catchNew(now:number): CatchState`, `catchTick(s:CatchState,now:number,rng:Rng): CatchState`, `catchMove(s:CatchState,basketX:number): CatchState`, `catchFinishAtDeadline(s:CatchState): CatchState`, `catchResult(s:CatchState): CatchResult|null`; `memoryNew(now:number,rng:Rng,faces:readonly string[]): MemoryState|null`, `memoryTick(s:MemoryState,now:number): MemoryState`, `memoryFlip(s:MemoryState,index:number,now:number): MemoryState`, `memoryResult(s:MemoryState): MemoryResult|null`. Export named constants `GAME/CATCH/MEMORY` from corresponding modules. Result subtype is `Extract<GameResult,{game:…}>`. State field names/types follow the legacy initializer (typed arrays/records, `status:'playing'|'ended'`); panel uses `remainingMs`, `score`, `combo`, and board, items/basketX or cards respectively.

- [ ] **Step 1: Write failing tests** using fixed RNG, controlled virtual milliseconds, and no Tauri shim.

```ts
expect(bubbleNew(0).board).toHaveLength(16);
expect(bubbleTick(bubbleNew(0), 499, rng).board.every(x => x === null)).toBe(true);
expect(popFirstStar().score).toBe(32);
expect(popBombAfterStar()).toMatchObject({ score: 32, combo: 0 });
expect(popOnComboWindowBoundary(1200)).toBe(2);
expect(popOnComboWindowBoundary(1201)).toBe(1);
expect(popWithCombo(11).scoreDelta).toBe(50); // test-local star helper
expect(catchOneCake()).toMatchObject({ score: 12, caught: 1 });
expect(catchBombFrom12()).toMatchObject({ score: 0, combo: 0 });
expect(catchMove(catchNew(0), 2).basketX).toBe(0.98);
expect(memoryNew(0, rng, sevenFaces)).toBeNull();
expect(deckFrequencies()).toEqual(Array(8).fill(2));
expect(thirdFlipBeforeHide()).toEqual(stateWithTwoUnmatchedFlips);
expect(remainingOpenAfterMismatch(899)).toBe(2);
expect(remainingOpenAfterMismatch(900)).toBe(0);
expect(memoryResult(perfectWithOneMsLeft)).toMatchObject({ score: 1325, matched: 8, moves: 8, combo_max: 8 });
expect([4,5,8].map(memoryGrade)).toEqual(['lose','draw','win']);
expect([149,150,299,300].map(scoreGrade)).toEqual(['lose','draw','draw','win']);
expect(finishAtMs()).toEqual([30000,30000,60000]); // deterministic normal-speed timeouts
// Fixtures: tick to 29_999 * rate, then set nextSpawnAt to 30_000 * rate on both states.
for (const rate of [1, 0.7] as const) {
  const { bubble, caught } = arcadeStatesBeforeDeadline(rate);
  expect(bubbleResult(bubble)).toBeNull();
  expect(catchResult(caught)).toBeNull();
  const finalBubble = bubbleFinishAtDeadline(bubble);
  const finalCatch = catchFinishAtDeadline(caught);
  expect(finalBubble).toEqual({ ...bubble, status: 'ended', remainingMs: 0 });
  expect(finalCatch).toEqual({ ...caught, status: 'ended', remainingMs: 0 });
  expect(bubbleResult(finalBubble)).toMatchObject({ game: 'bubble', score: bubble.score });
  expect(catchResult(finalCatch)).toMatchObject({ game: 'catch', score: caught.score });
  expect(bubbleFinishAtDeadline(finalBubble)).toBe(finalBubble);
  expect(catchFinishAtDeadline(finalCatch)).toBe(finalCatch);
}
```

- [ ] **Step 2: Run red.** `npm test -- apps/desktop/test/games-rules.test.ts`; expect missing modules.
- [ ] **Step 3: Implement reducers.** Carry these exact constants/rules; injected RNG for *all* randomness (including Catch x and Memory shuffles). No catch-up spawn loop; ignore invalid cell, consumed card or input after stop. Panel uses the supplied clock; action input never bypasses the timer. Each `*FinishAtDeadline` is an idempotent finalizer that takes only state: set `status` to `ended` and `remainingMs` to `0`, keeping scores, combo, board/items and all other fields unchanged. No tick, RNG draw, spawn, movement, or collision. Return the same state if already ended. This lets Task 5 end an arcade round at the active-time deadline even if its simulation is short of 30 s.
  - **Bubble** (`core:251–352`): `DURATION_MS=30000, GRID=4, SPAWN_INTERVAL_MS=500, BUBBLE_LIFE_MS=1600, STAR_LIFE_MS=1200, STAR_P=.15, BOMB_P=.10, COMBO_WINDOW_MS=1200, WIN_SCORE=300, DRAW_SCORE=150, BASE=10, STAR_SCORE=30, BOMB_SCORE=-20, COMBO_CAP=10, REWARDS_PER_DAY=3`. Expire first; choose one random empty cell, then roll bomb `<.10`, star `<.25` else normal; bomb removes itself, resets combo/time and only signals −20 feedback (panel can inspect cell kind); positive consecutive hits at ≤1200 ms score `base+2*min(combo,10)`; update peak, no score for empty. Duration clamps at 0.
  - **Catch** (`core:379–470`): `DURATION_MS=30000, SPAWN_INTERVAL_MS=900, BASKET_W=.18, BASKET_Y=.92, CATCH_BAND=.05, FALL_BASE=.16, FALL_MAX=.42, CAKE_P=.75, STAR_P=.15, BOMB_P=.10, CAKE_SCORE=10, STAR_SCORE=30, BOMB_SCORE=-20, COMBO_WINDOW_MS=1500`. Same cutoffs as Bubble; spawn at `x=.08+.84*rng(), y=-.06`, one per tick; speed `.16+(1-remainingMs/30000)*(.42-.16)`, `y += speed*elapsedSeconds`; resolve once when `y>=.87`, caught if `abs(x-basketX)<=.18/2+.03`, remove resolved or `y>=1.05`. Positive score adds `2*min(combo,10)`; caught bomb resets combo and score floors at 0; miss resets combo except missed bomb; count caught/missed, basket starts `.5`, clamps `.02… .98`; grade as Bubble.
  - **Memory** (`core:475–479,490–624`): `PAIRS=8, GRID=4, DURATION_MS=60000, FLIP_BACK_MS=900, MATCH_SCORE=100, MISMATCH_PENALTY=10, COMBO_BONUS=20, COMBO_CAP=4, WIN_PAIRS=8, DRAW_PAIRS=5, TIME_BONUS_PER_SECOND=5`. Fisher–Yates backwards (`floor(rng()*(i+1))`), select 8 distinct from pack (null if fewer), duplicate and reshuffle; no built-in fallback faces. Count a move on second flip, mismatches block new flips until hide, deduct 10 floored at 0, reset combo; matches `100+20*min(combo,4)`, eighth ends immediately; time expires at zero; only wins add `5*ceil(remainingMs/1000)` (result uses integer ms), draw at 5–7, lose <5. `round(matched/moves*100)` for local accuracy, zero at no moves. Keep scoreboard grading local for display only.
- [ ] **Step 4: Run green.** `npm test -- apps/desktop/test/games-rules.test.ts`; expect all game tests pass with fixed RNG and clock.
- [ ] **Step 5: Commit.** `git add apps/desktop/{src/games/{rules,bubble,catch,memory}.ts,test/games-rules.test.ts} && git commit -m 'feat: port the three legacy game reducers'` (stage only owned files).

### Task 4: Private durable store and portable saves

**Files:** Create `apps/desktop/src-tauri/src/growth/{mod,store,portable}.rs`, `apps/desktop/src-tauri/tests/growth_store.rs`; modify `apps/desktop/src-tauri/{src/lib.rs,Cargo.toml}` and `Cargo.lock`.

**Interfaces:**
- Consumes Task 1 `GrowthData::{new,validate,record_recovery}` and `GrowthTime`; use base64 `0.22`, sha2 `0.10`, chrono `0.4` (already locked, add local clock feature here for desktop service).
- Produces `pub mod growth` in `src/lib.rs`, exposing `store` and `portable`. `GrowthStore::open(dir: Option<&Path>, now: GrowthTime, rng: &mut impl FnMut()->f64) -> Self`; `data(&self)->&GrowthData`; `data_mut(&mut self)->&mut GrowthData` (dirty); `recovery_warning(&self)->bool`; `flush(&mut self, monotonic_ms:u64, force:bool)->io::Result<()>`; `replace(&mut self, next:GrowthData, now: GrowthTime, monotonic_ms:u64, backup:bool)->io::Result<()>` (durably replace or report failure); `take_write_warning(&mut self)->bool` (once per process; set by failed flush/replace/open persistence failure). `encode(&GrowthData)->Result<String,&'static str>`, `decode(&str)->Result<GrowthData,&'static str>` in `portable.rs`.

- [ ] **Step 1: Write failing tests** with `tests/common/mod.rs::TestDir`, seeded RNG and injected clock. Exercise write failure by occupying the temp/rename destination (not chmod-only under root); unit-test the atomic writer with an injected failure immediately before rename for the existing-file case.

```rust
assert_eq!(decode(&encode(&g).unwrap()).unwrap(), g);
assert!(decode(&wrong_checksum).is_err());
assert!(decode(&correct_checksum_but_65_537_byte_json).is_err());
assert!(decode(&correct_checksum_but_invalid_affinity).is_err());
assert!(decode(&extra_prefs_field_code).is_err());
assert_eq!(mode(&growth_file) & 0o777, 0o600); // test-local helper
assert_eq!(mode(&growth_dir) & 0o777, 0o700);
assert_eq!(state_after_bad_file.mood, 70);
assert!(growth_corrupt_backup_exists && recovery_journal_exists);
assert!(periodic_write_at_9999_is_skipped && periodic_write_at_10000_applied);
assert!(failed_replace.is_err());
assert_eq!(file_after_failed_pre_rename_write, previous_file);
assert_eq!(ram_after_failed_replace, previous_ram);
assert_eq!([first_warning, next_warning], [true, false]);
assert!(retry_saved_the_dirty_state && force_flushed_before_10s);
```

- [ ] **Step 2: Run red.** `cargo test -p u2ac-desktop --test growth_store`; expect missing modules / API. Build frontend first if Tauri build needs `dist`: `npm run build -w @u2ac/desktop`.
- [ ] **Step 3: Implement persistence and codec.** Desktop passes `app_data_dir()/growth/` (private dir holding `growth.json`). Hold exclusive `File::try_lock()` for lifetime on `growth.lock` (`0600`, never replace lock inode); failure enters RAM mode rather than racing another writer. Create directories/files with explicit permissions; reject nonregular/symlink path instead of following it. Read at most 64 KiB + 1, use the same validator as import. `NotFound` means new; invalid data/version quarantines with `growth.corrupt-<unix_ms>.json`, emits recovery journal and notebook flag, and starts fresh. For quarantine/backup use a UUID suffix *only* on timestamp collision; if quarantine fails do not overwrite source, retry quarantine before flushing. Other read errors are not corruption: retain original on disk (RAM only for session after unreadable startup); expose one write warning. Save via unique same-dir `create_new` temp, write bytes, `sync_all`, rename, sync directory. Clean temp on failure. Use last-attempt timer for automatic 10,000 ms interval; exit forces final attempt; explicit confirmed imports/resets are durability boundaries outside batching. If directory sync fails after rename, report uncertain durability and retain the new value as dirty for retry (do not claim that a committed rename was undone).
  - Code format `U2AC1-<16 lowercase hex>-<base64url-no-padding>`, first 8 SHA-256 bytes of exact UTF-8 JSON; checksum catches corruption, not tampering. Trim surrounding whitespace; bound input before decode (encoded payload max 87,382 chars) and check decoded JSON ≤65,536 bytes (both export and import). Check prefix, canonical alphabet/checksum and UTF-8, then parse/validate. Use only private growth data. For confirmed import, durably back up latest valid *in-memory* snapshot as `growth.before-import-<unix_ms>.json` before replacing; abort if backup/write cannot complete. Reset uses same replace without before-import backup. Never delete the known good copy first.
- [ ] **Step 4: Run green.** `cargo test -p u2ac-desktop --lib --test growth_store`; expect permission/atomicity, corrupt and retry/codec cases green.
- [ ] **Step 5: Commit.** `git add Cargo.lock apps/desktop/src-tauri/{Cargo.toml,src/lib.rs,src/growth/{mod,store,portable}.rs,tests/growth_store.rs} && git commit -m 'feat: persist growth and validate portable save codes'`.

### Task 5: Game panel, keyboard controls, focus and motion

**Files:** Create `apps/desktop/src/games/{panel.ts,panel.css}`, `apps/desktop/test/games-panel.test.ts`.

**Interfaces:**
- Consumes Task 3 rules, `bubbleFinishAtDeadline`, `catchFinishAtDeadline` and `GameResult`; Task 6 injects the Rust adapters (do not import notebook or Tauri from this panel).
- Produces `GamePanelOptions { portraitUrl:string|null; memoryFaces: ReadonlyArray<{id:string;url:string}>; reducedMotion: boolean; begin(game:Game):Promise<string>; finish(roundId:string,result:GameResult):Promise<{grade:Grade;rewarded:boolean}> }`; `mountGamePanel(root:HTMLElement, options:GamePanelOptions): () => void` (disposer). Export `roundClock(startMs:number, rate:0.7|1)` returning `{ focus(focused:boolean, nowMs:number):void; read(nowMs:number):{ activeMs:number; simulationMs:number } }` for deterministic tests.

- [ ] **Step 1: Write failing tests** with `vi.fn`, a minimal DOM stub following `apps/desktop/test/preview.test.ts` and fake frame clock. Test pointer and keyboard reducers through the same activation path.

```ts
expect(clockReadAfter2000BlurredMs).toEqual({activeMs:1000,simulationMs:1000});
expect(reducedClockAfter1000Ms).toEqual({activeMs:1000,simulationMs:700});
expect(normalClockAfter1000Ms).toEqual({activeMs:1000,simulationMs:1000});
// Parameterize over Bubble/Catch and both rates. Choose the prior fake frame times so a spawn
// is due at the cutoff (last spawn at 30_000 * rate minus the game’s spawn interval).
frameAtActiveMs(29_999);
expect(finish).not.toHaveBeenCalled();
const rngCalls = rng.mock.calls.length;
const score = visibleScore();
frameAtActiveMs(30_000);
frameAtActiveMs(30_001);
activateGameInput();
expect(finish).toHaveBeenCalledTimes(1);
expect(finish).toHaveBeenCalledWith(roundId, expect.objectContaining({ game, score }));
expect(rng).toHaveBeenCalledTimes(rngCalls); // no spawn or scoring on the deadline frame
expect(finish).not.toHaveBeenCalled(); // separate case: dispose during paused mismatch/unfinished round
expect(tileAfterArrowRightFrom3).toBe(0);
expect(keyboardPopScore).toBe(pointerPopScore);
expect(basketAfterRightFromCentre).toBeCloseTo(0.57);
expect(memoryStartWithSevenFaces).toBeUndefined();
```

- [ ] **Step 2: Run red.** `npm test -- apps/desktop/test/games-panel.test.ts`; expect absent panel/clock.
- [ ] **Step 3: Implement panel and clock.** Native SVG objects with accessible names; use scoped CSS. Use one pack portrait when a game needs a Rose image (pass `portrait_url` as `portraitUrl: string|null` on `GamePanelOptions`), never bake Rose art into SVG. Bubble/Memory buttons use roving `tabIndex` and arrow wrap (`host:1150–1161`), Enter/Space activate; Catch arena handles pointer x and ±.07 per Left/Right (`host:1340–1348`). Use pack memory face URLs, no hardcoded asset paths; selectable games show titles **Bong bóng**, **Hứng bánh**, **Lật hình**. Keep game keys from handling input while the document lacks focus/is hidden. Pause virtual clocks for blur/hidden, including mismatch deadline, spawns, combos and time remaining. For Bubble/Catch, display `max(0, 30_000 - activeMs)` as time left and use `simulationMs` for gameplay (0.7× in reduced motion, no particles). Before any Bubble/Catch tick or input, if `activeMs >= 30_000`, call the corresponding Task 3 deadline finalizer instead of another tick, read the result, and submit it once. At that boundary the simulation clock reads 30,000 ms normally or 21,000 ms with reduced motion; neither mode spawns an extra object. Memory keeps its normal 60 s or 8 pairs, whichever is first. Hold one ongoing round, request a Rust ID before play, submit exactly once at finish, abort on tab exit/dispose without submission, and ignore a pending start reply after disposal. Keep board focus stable across render, show server grade and whether rewarded; buttons allow replay even after quota. Cancel RAF and listeners on disposal. Pack switch invalidates the current round, so newly chosen faces cannot be mixed into a deck.
- [ ] **Step 4: Run green.** `npm test -- apps/desktop/test/games-rules.test.ts apps/desktop/test/games-panel.test.ts && npm run build -w @u2ac/desktop`; expect passes and no type errors.
- [ ] **Step 5: Commit.** `git add apps/desktop/{src/games/{panel.ts,panel.css},test/games-panel.test.ts} && git commit -m 'feat: make Rose games playable by keyboard and pointer'`.

### Task 6: Notebook view and webview contract

**Files:** Create `apps/desktop/notebook.html`, `apps/desktop/src/{notebook.ts,notebook.css,growth-ipc.ts}`, `apps/desktop/test/notebook.test.ts`; modify `apps/desktop/vite.config.ts` (add notebook input using existing `resolve(import.meta.dirname, ...)`).

**Interfaces:**
- Consumes Task 2 PackView metadata via Rust projection, Task 3 `Game,GameResult,Grade`, existing Tauri `invoke` and `listen`. Task 10 installs the real game panel; use injected mounter in T6 tests, no cross-worktree imports from T5.
- Produces `growth-ipc.ts`: `GrowthKind = \`click.${string}\`|'burst'|'menu.feed'|'menu.poke'|'menu.praise'|'drag'|'dock'`; `GrowthCue = 'levelup'|'achievement'|'signin'|'quest'|'egg'|'game_start'|'game_win'|'game_draw'|'game_lose'`; `GrowthSummary { seq:number; epoch:number; mood:number; mood_tier:'low'|'mid'|'high'; affinity:number; satiety:number; level:number; nickname:string; newly_unlocked:string[]; cues:GrowthCue[] }`; event `u2ac://growth` to `main` and `notebook`, `get_growth_summary` to main only returns same shape with empty transients; `growth_event({kind}):Promise<InteractionAck>` main only, `InteractionAck { egg:boolean }`. Define `watchGrowth(apply:(value:GrowthSummary,initial:boolean)=>void):Promise<()=>void>` (subscribe first, reject older/equal revisions, distinguish fetch from events; load does not replay cues).
- `NotebookView { growth:GrowthSummary; display_name:string; title:string|null; portrait_url:string|null; companion_ms:number; week:{week:string;days:string[];rewarded1:boolean;rewarded3:boolean;rewarded7:boolean}; quests:{day:string;slots:{id:string;label:string;target:number;progress:number;claimed:boolean}[]}; achievements:{id:string;title:string;description:string;unlocked_at_ms:number|null}[]; journal:{at_ms:number;text:string}[]; recovered:boolean; rewarded_rounds_left:number; memory_faces:{id:string;url:string}[]; reduced_motion:boolean }`.
- Notebook-only commands/client API: `get_growth_notebook():NotebookView`, `signin():void`, `claim_quest({day,id}):void`, `set_growth_nickname({nickname}):void`, `game_start({game}):string`, `game_result({roundId,result}):{grade:Grade;rewarded:boolean}`, `export():string`, `preview_growth_import({code}):{token:string;level:number;achievement_count:number;first_seen:number}`, `import({token}):void`, `reset():void`. `claimQuest` takes `{day,id}`, `gameStart` client method takes a game value and `gameResult` takes the ID plus result. These names are Tauri wire names; export `notebookApi` with idiomatic TS methods wrapping them (e.g. `exportCode`, `previewImport`, `importCode`), all returning Promises. `mountNotebook(root:HTMLElement, api:typeof notebookApi, mountGames?:(root:HTMLElement,view:NotebookView)=>()=>void):()=>void`. Page uses `mountNotebook`; T10 supplies the last argument. Notebook refresh subscribes to `u2ac://growth`, `u2ac://pack`, `u2ac://prefs` as invalidations and reads a fresh projection; discard stale asynchronous reads (like `watchNotices` in `ipc.ts`).

- [ ] **Step 1: Write failing tests** in `apps/desktop/test/notebook.test.ts` with the repo’s minimal DOM stub style and a typed Rust-shaped fixture (43 visible entries + 2 hidden in native catalog, 12 journal lines, 3 quests, 7 weekday cells, 3 rewards left).

```ts
expect(tabLabels()).toEqual(['Tổng quan','Nhiệm vụ','Thành tựu','Nhật ký','Trò chơi','Cài đặt']);
expect(visibleOverview()).toMatchObject({mood:39,affinity:2000,satiety:29.85,level:5,title:'Người giữ hoa hồng',days:7});
expect(visibleQuestProgress()).toEqual(['1/1','2/5','0/1']);
expect(visibleAchievements()).toHaveLength(43);
expect(visibleJournal()).toHaveLength(12);
expect(claimQuest).toHaveBeenCalledWith({day:'2026-12-07',id:'signin-1'});
expect(importCode).not.toHaveBeenCalled(); // preview and cancel
expect(importCode).toHaveBeenCalledWith({token:'staged'}); // after confirm only, separate case
expect(reset).not.toHaveBeenCalled(); // before second confirmation, separate case
expect(documentNicknameText()).toBe('<b>tên</b>'); // literal, no HTML insertion
expect(staleRefreshOverwritesNew).toBe(false);
```

- [ ] **Step 2: Run red.** `npm test -- apps/desktop/test/notebook.test.ts`; expect notebook exports/entry missing.
- [ ] **Step 3: Implement view & API.** Tab buttons with accessible selected state, panel linkage and arrow navigation; weekly board starts Monday with dates/progress flags; use semantic labelled meters, text for exact numbers (including fractional satiety), portrait via pack URL and visible fallback; quests use native disabled claim buttons where not ready. Achievement grid uses SVG icons and roving arrow focus; show locked dimmed with readable descriptions and non-color state distinction; never synthesize the two hidden cards. Journal newest first with local times and recovery warning. Settings: form for 24-character nickname, selectable code (no clipboard permission), import preview with level/count/date + separate confirmation, reset with two distinct confirmations. Display four switched-off non-interactive controls labelled thời tiết / chủ đề prompt / phân loại lệnh shell / đọc thoại, with a “Chưa khả dụng” explanation; Group 4 owns activation and permissions. Show IPC errors in a local status region, never log code or nickname; `textContent` for all user/pack strings. Keep tab and input focus when stats arrive; reuse game mounter while playing (do not rebuild on every growth update); remount on faces/reduced-motion changes and dispose when leaving games. Include solid background, visible focus, AA text and disabled/locked state affordances. Only notebook imports notebook CSS.
- [ ] **Step 4: Run green.** `npm test -- apps/desktop/test/notebook.test.ts && npm run build -w @u2ac/desktop`; expect tests pass and build includes `apps/desktop/dist/notebook.html`.
- [ ] **Step 5: Commit.** `git add apps/desktop/{notebook.html,vite.config.ts,src/{notebook.ts,notebook.css,growth-ipc.ts},test/notebook.test.ts} && git commit -m 'feat: add the Rose notebook interface and IPC contract'`.

### Task 7: Growth-aware pose and speech selection

**Files:** Modify `packages/character-engine/src/{speech,director,index,types}.ts` (the dialogue spec declares `speech.ts`); extend the landed Rust Group 2 `when` type and loader/validation tests at the `crates/character-pack/src/validate.rs::validate_dir` seam; update any checked-in G2 schema that describes the *line* object (not the mere manifest dialogue reference). Create `packages/character-engine/test/growth-presentation.test.ts`.

**Interfaces:**
- Consumes Group 1 `PoseDirector.setDock(DockSide|null)`, `click/menu` returning `Reaction|undefined`, pose precedence and effects; Group 2 `SpeechDirector` inputs and result `{key,text,pose?,durationMs}|null`, `when` and placeholder handling; Task 2 pack fields.
- Produces engine `GrowthContext { mood:'low'|'mid'|'high'; level:number; satiety:number; nickname?:string }`, `GrowthSpeechKey = 'growth.levelup'|'growth.achievement'|'growth.signin'|'growth.quest'|'growth.hungry'|'growth.egg'|'game.win'|'game.draw'|'game.lose'|'game.start'`; `PoseDirector.setBondLevel(level:number):void`; `PoseDirector.takeBurst():boolean` (consumes whether last click crossed G1’s triple-click threshold, including when Lv7 egg exists without normal burst poses, without changing G1 `Reaction`); `PoseDirector.growthReaction(pose:string,now:number):void` (2,600 ms, validated reference, obeys attention/drag precedence); `SpeechDirector.setGrowth(context:GrowthContext|undefined):void`; `SpeechDirector.requestGrowth(key:GrowthSpeechKey):void` (one pending request, consumed by existing selector **only when it produces** a line, no bypass of ordinary cooldown). `SpeechDirector.clearGrowthRequest():void`; regular line ranking uses same growth context. Keep Group 2’s existing selector signature; do not introduce an alternate bubble path. Rust `when` gains `mood:Option<MoodTier>` (serialize low/mid/high; reuse Task 1 type only if dependency already legal, otherwise equivalent local enum), `bond_min:Option<u16>` (1–21), `satiety_below:Option<u8>` (0–100).

- [ ] **Step 1: Write failing tests** with frozen time/RNG and real Group 2 selector fixtures. Use a local `lineAt` helper wrapping the landed selector’s input signature, not a second speech API.

```ts
expect(lineAt({mood:'low',level:7,satiety:29,nickname:'Anh An'})).toMatchObject({text:'Anh An, em hơi buồn.'});
expect(lineAt({mood:'low',level:6,satiety:29})?.text).toBe('Em chào anh.');
expect(lineAt({mood:'low',level:7,satiety:30})?.text).toBe('Em chào anh.');
expect(requestedLinesDuring(['waiting','error','disconnected','preview'])).toEqual([null,null,null,null]);
expect(idlePoolAt(2)).not.toContain('bond-idle');
expect(idlePoolAt(3)).toContain('bond-idle');
expect(pickWhileDockedAndCelebrating().reason).toBe('reaction');
expect(pickWhileWaitingAndCelebrating().reason).toBe('state');
```

```rust
assert!(load_line_with_when(r#"{"mood":"low","bond_min":7,"satiety_below":30}"#).is_ok());
assert!(load_line_with_when(r#"{"mood":"sad","bond_min":22,"satiety_below":101}"#).is_err()); // also reject each separately
```

- [ ] **Step 2: Run red.** `npm test -- packages/character-engine/test/growth-presentation.test.ts` and `cargo test -p u2ac-character-pack`; expect missing interfaces/new `when` values refused.
- [ ] **Step 3: Implement APIs.** Filter by all supplied predicates (`level>=bond_min`, strict `<satiety_below`, mood equality and existing `night`). Prefer eligible conditioned lines over plain lines while preserving G2 anti-repeat; never fall back to a mismatched conditioned line. `{ten}` uses nonblank nickname, otherwise existing `{goi}` fallback. Route explicit cues through existing 6 s/night/quiet/mute, attention, preview rules; silent mode only allows actual user click-response (daily egg is the replacement for that click’s burst response, never a second line). Hungers are proactive, not click results. Register all keys as recognized in G2 validation; `growth.egg` is the one daily special key, not the every-burst `click.burst` key. Merge Lv3 poses into existing eligible idle pool, preserving dock/holiday/night priority. Record recognized burst in `click`, clear on each new click/pack change, and also detect it when the egg is eligible and no burst pose exists. Use normal reaction priority for a growth pose, never replace drag or attention; clear growth reactions on pack switch or entry to attention without altering unrelated Group 1 state.
- [ ] **Step 4: Run green.** `npm test && npm run typecheck && cargo test -p u2ac-character-pack`; expect no G1/G2 regressions.
- [ ] **Step 5: Commit.** Stage only the listed engine and landed pack dialogue validation files, then run `git commit -m 'feat: select poses and speech using growth context'`.

### Task 8: Accepted-event service, guarded commands and notebook lifecycle

**Files:** Create `apps/desktop/src-tauri/src/{notebook.rs,growth/service.rs,growth/commands.rs}`, `apps/desktop/src-tauri/tests/growth_ipc.rs`, `apps/desktop/src-tauri/capabilities/{avatar-commands,preview-commands,notice-commands,notebook-commands}.json`. Modify `apps/desktop/src-tauri/{src/{main,runtime,growth/mod}.rs,build.rs,tauri.conf.json,capabilities/default.json}` and the landed G2 `get_user_idle_ms` command if not in `main.rs`.

**Interfaces:**
- Consumes Task 1 `GrowthAction`, `GrowthChange` and `GameResult`, Task 4 `GrowthStore`, Task 6 wire names/types (including `epoch` and `InteractionAck`), `Runtime::tick`, `Core::apply(&AgentEvent,u64)->bool`, `Shell`'s `presentation`, `Settings.prefs`, `PackOutput::{Loaded,Missing}` and `require_label`. G1 `dock_on_drop() -> Option<DockSide>` / `Prefs.docked`, `set_avatar_visibility`, per-size and keyboard setup; G2 spec `get_user_idle_ms` and bubble commands (no dependency on its plan's file layout).
- Produces `Runtime::tick_with_accepted(&mut self, now_ms:u64, on_accepted:impl FnMut(&AgentEvent,u64))->Option<UiSnapshot>`; `tick` delegates with no-op (same tests/callers). `GrowthService::open(dir:Option<&Path>, now:GrowthTime, monotonic_ms:u64)->Self`; `on_accepted(&mut self, event:&AgentEvent, now:GrowthTime)`; `advance(&mut self, now:GrowthTime, monotonic_ms:u64, avatar_visible:bool)`; `observe_idle(&mut self, observed_ms:Option<u64>, monotonic_ms:u64, now:GrowthTime)`; `interaction(&mut self, kind:&str, pack:Option<&PackView>, now:GrowthTime, monotonic_ms:u64)->Result<InteractionAck,&'static str>`; `take_update(&mut self)->Option<GrowthSummary>`; `summary(&self)->GrowthSummary`; `notebook_view(&self,pack:Option<&PackView>,reduced_motion:bool)->NotebookView`; `close_notebook(&mut self)`; Rust `GrowthSummary`/`NotebookView` match T6 field-for-field. `InteractionAck { egg: bool }` is returned by `growth_event` (only true for consumed daily egg); cues also emitted on the main stream. `open_notebook(app:&AppHandle)->tauri::Result<()>` under `notebook.rs`.
- Commands in `growth/commands.rs` take `WebviewWindow` from Tauri (never caller string from JS), `AppHandle` where pack/prefs needed, `State<'_,Mutex<GrowthService>>` for state; use exact T6 args/results. Rename Rust `export_growth` and `import_growth` handlers to `export` and `import` with `#[tauri::command(rename = "…")]` so ACL grants wire names. `pub fn authorize(caller:&str,command:&str)->Result<(),&'static str>` covers all new growth commands and is called before reading or changing state. Native menus open the window (no open IPC).

- [ ] **Step 1: Write failing tests.** Put clock-driven accepted-event/drain tests in the existing `src/runtime.rs` `#[cfg(test)] mod tests`; reuse `runtime_with_clock()` and `EventInbox::test_clock` there, with `demo_script` events and derived valid IDs. Test scoring, sign-in, rounds, import, and idle in a `#[cfg(test)]` module in `growth/service.rs`, injecting `GrowthTime` and monotonic integers directly. Put lifecycle and direct `authorize` assertions in the existing binary unit tests in `src/main.rs`. Reserve `tests/growth_ipc.rs` for the checked-in ACL JSON matrix (all growth commands × `{main,notebook,preview,notice,bubble}` with exact allow lists and matching invoke names); it must not call the `pub(crate)`, `#[cfg(test)]` clock helper.

```rust
assert_eq!(counts_for_accepted_duplicate_failure_demo_interrupt(), (1, 1, 1, 1)); // prompts, tools, successes, failures; include a reducer-rejected completion and repeated accepted IDs
assert_eq!(accepted_after_duplicate_evicted_from_core_dedup(), 1); // growth counts once per live process
assert_eq!(count_for_uuid_and_its_uppercase_spelling(), 1);
assert_eq!(count_after_malformed_id_passed_directly_to_service(), 0); // defensive check; ingress already validates
assert_eq!(credits_at_ms([0, 1999, 2000]), [true, false, true]);
assert_eq!(different_click_kinds_at_same_time(), (true, true));
// Fresh service on Tuesday: same head tap at Tue 23:59:59.500 and Wed 00:00:00.500 local,
// monotonic 0 and 1_000 ms. Tuesday earned the first weekly milestone; Wednesday is only day two.
assert_eq!(after_midnight.last_signin, Some(wednesday));
assert_eq!(after_midnight.signin_streak, 2);
assert_eq!(after_midnight.quests.slots[0].progress, 1); // only Wednesday sign-in progress
assert_eq!(after_midnight.pats, before_midnight.pats);
assert_eq!(after_midnight.affinity, before_midnight.affinity); // no second pat or Wednesday weekly milestone
assert!(growth_event_for_unknown_zone.is_err());
assert!(dock_without_successful_native_drop.is_err());
assert_eq!(reloaded_already_signed_in_streak, 1);
assert_eq!(runtime_after_notebook_close, Running); // window policy helper + live T11 proof
assert!(authorize("main", "export").is_err());
assert!(authorize("notebook", "growth_event").is_err());
assert!(authorize("bubble", "get_growth_notebook").is_err());
assert!(same_round_second_result.is_err());
assert!(result_after_close.is_err() && result_without_start.is_err());
assert!(unavailable_memory_start.is_err());
assert!(preview_has_not_changed_state && confirmed_token_imported_and_backed_up);
assert!(!idle_samples_then_return([Some(7_200_000), None, Some(0)])); // test helper
assert!(idle_samples_then_return([Some(7_200_000), Some(0)]));
```

- [ ] **Step 2: Run red.** `cargo test -p u2ac-desktop --lib --bins --test growth_ipc`; expect missing service/command interfaces and incorrect ACL matrix, not broken Tauri setup.
- [ ] **Step 3: Implement service and live accounting.** Tap immediately after `self.core.apply(..)` returns true in the **live** `Runtime` drain before projection; demo uses its separate Core, preview never produces growth. Count `TurnStarted`, `ToolStarted` (missing category → `Other`), `TurnCompleted`, `TurnFailed` only; local time from receipt (convert receipt monotonic timestamp relative to current wall/monotonic sample); include tools while main hidden. Dedup credited events across the process beyond the existing 1,024-ID reducer ring via a RAM-only `HashSet<uuid::Uuid>` for counted types, not a retained AgentEvent. Use `Uuid::parse_str(&event.event_id)` before counting: the protocol field is a validated `String`, and UUID parsing also deduplicates case variants. If parsing fails (e.g. for an event injected directly in a test), ignore it for growth without affecting the agent reducer or logging the value. Reset/import do not clear dedup or cooldowns. Never store identifiers to disk. Calendar uses `chrono::Local`, decay uses monotonic elapsed only; start afresh on launch, use existing maintenance loop, advance at most once each second plus visibility transitions, count visible duration before a change of visibility (visible includes click-through). Inject the **existing** G2 idle sample into `observe_idle`; recognize high sample then return (<10 s, prior sample still fresh, up to 20 s) once. Missing/stale sample clears prior idle and never guesses. Keep old state running if corrupt storage. Serialize dirty writes under the growth mutex only; do not hold `presentation`, prefs or pack locks during disk writes or emission (the drain callback maps/counts only). Extend existing `refresh_status` tray text with one sticky Vietnamese save warning, no toast or pop-up; force flush from `RunEvent::Exit` (not child destruction), guarding concurrent maintenance.
- [ ] **Step 4: Implement window and command boundaries.**
  - `growth_event` checks main, visible live snapshot and click-through off; reject malformed input before mutation. `click.head` fallback for no zone, otherwise accept only IDs in active pack (belly/tail special, arbitrary declared IDs score as head). `menu.<growth>` requires an active declared item with that field. For every valid `click.<zone>`, call Task 1’s idempotent `Signin` using the current local day **before** checking the scoring cooldown. A tap just after midnight signs in even if its pat points are suppressed. Then apply the monotonic 2,000 ms limit per canonical scoring action (`click.head` and custom head-like IDs share cap); drag/dock separately limited for credit. A suppressed tap does not grant pat points or progress the pat counter/quest; it can still complete the sign-in quest. Record a one-use eligible dock transition at the existing successful G1 `dock_on_drop` path when a new dock snaps, not resize/restored prefs; consume only on `growth_event('dock')`, expire after 2 seconds or on pack/drag invalidation. Don't emit rewards for preview/demo clicks; maintain old native interaction feedback.
  - Take one bounded in-memory round per notebook with UUID, game, pack ID and start monotonic time. Result must match current token/pack/game and Task 1 bounds, duration not shorter than 30 s for Bubble/Catch or timeout Memory 60 s (Memory win may end sooner, check elapsed ≥ `60_000-remaining_ms`); invalid attempts do not credit. On valid finish consume before applying reward, update bests/cues once, return computed grade and paid bit; guard with same mutex. Open another game supersedes prior token; close, pack switch, reset or import invalidates token. `game_start` emits `GameStart`, prevents unsupported Memory. Import preview stages one validated candidate and issues opaque UUID, returns summary only; confirm consumes that token, calls Task 4 backup/replace, clears pending game and transient cues and increments projection `epoch`; reset increments `epoch` too and creates a fresh state via Task 4. Read/export never advance stats or expose raw input in errors; format status copy in Vietnamese.
  - `take_update()` increments `seq` only on projection change (including `epoch`) or emitted cues (coalesce clock samples; preserve all unique unlock IDs in the batch). Send `u2ac://snapshot` first in existing maintenance loop, then target `u2ac://growth` at `main` and at the notebook if present; no full notebook payload via events. Commands queue changes for this same publisher, not a second concurrent publisher. `summary()` never replays transients. Format journal, quest strings and Vietnamese catalog in Rust from typed entries; omit reserved achievements. Notebook fallback title null below Lv5 or missing pack title; mood portrait low→pack `game_lose`, high→`levelup`, otherwise idle, with idle/missing fallbacks. Notebook reads never return pack dialogue, paths, prefs object or other metadata beyond the projection.
  - Verify existing child lifecycle first with the window-event branch test and close `preview` under an available disposable test display; if unavailable, record the manual check for T11 without blocking implementation. Build `notebook` dynamically via `WebviewWindowBuilder` like `open_preview`, `WebviewUrl::App("notebook.html".into())`, `760×560`, title **Sổ tay Rose**, decorated, solid, non-topmost, centered, drag-drop disabled. If already present, show/focus same window. Native tray entry and app-owned last right-click item **Sổ tay** (including empty pack menu). Close destroys, clears staged route data; don't trigger `app.exit`. Main close continues to hide as before. Native menus, not Tauri JS, own creation.
  - `default.json`: append `notebook` (and preserve `bubble`), common permission list remains just listen/unlisten. `build.rs`: use `tauri_build::try_build(Attributes::new().app_manifest(AppManifest::new().commands(&[/* every registered app command */])))` (generated `allow-…` IDs use hyphens); name each capability in existing `tauri.conf.json` explicit list. Per-label command capabilities: main `get_snapshot,get_pack_view,get_prefs,start_drag,report_click,show_pose_menu`, its shipped G1 commands (`dock_on_drop,nudge_window,release_focus`), G2 `show_bubble,hide_bubble,get_user_idle_ms`, and T6 `get_growth_summary,growth_event`; preview `get_pack_view,get_prefs,preview_pose,play_demo,set_reduced_motion` and the landed G2 preview-only command(s); notice only `get_notices`; notebook exactly the ten T6 notebook commands; bubble no app commands. Preserve any other landed G1/G2 grants at their actual caller only; never solve a build failure by granting an app command to `default`. Keep command label checks in addition to capability grants. No remote origin or new CSP allowance.
- [ ] **Step 5: Run green.** `npm run build -w @u2ac/desktop && cargo test -p u2ac-desktop`; expect service, permissions, lifecycle and all existing prefs/ingress/pack tests green. Run `cargo build -p u2ac-desktop --features custom-protocol` to check embedded frontend + ACL generation.
- [ ] **Step 6: Commit.** Stage only owned Rust, capability/build/config files and tests, then run `git commit -m 'feat: wire live growth and the guarded notebook window'`.

### Task 9: Rose sample manifest and growth dialogue

**Files:** Modify `schemas/examples/rose-chibi.manifest.v1.json`, `characters/rose-chibi/dialogue.vi.json` (the spec-declared G2 artifact); create `crates/character-pack/tests/rose_growth_content.rs`.

**Interfaces:**
- Consumes Task 2 growth metadata, Task 7 `GrowthSpeechKey` and `when`, G2 pack validator/installer and voice/tone/content requirements. No product source files change here.
- Produces Rose example metadata plus exactly six *new* Vietnamese lines for each of the ten Task 7 keys (60), with separate audit of Group 2 key minima.

- [ ] **Step 1: Write failing tests** reading the tracked manifest/dialogue from `CARGO_MANIFEST_DIR` through repo-relative paths; use existing Rust manifest validation and G2 parsing seam (or stage using the test pack fixture style if the parser requires assets; no private artwork for CI).

```rust
assert_eq!(manifest.display_name.as_deref(), Some("Rose"));
assert_eq!(manifest.interactions.games.memory_faces.len(), 16);
assert_eq!(growth_keys.map(|key| parsed_line_count(key)), [6; 10]);
assert_eq!(distinct_normalized_growth_text.len(), 60);
assert!(all_pose_refs_exist_and_no_disallowed_words());
assert!(required_low_mood_examples_have_pack_poses());
```

- [ ] **Step 2: Run red.** `cargo test -p u2ac-character-pack --test rose_growth_content`; expect missing growth metadata/new keys.
- [ ] **Step 3: Add manifest data and dialogue.** `display_name: "Rose"`; set corresponding `growth` marker on pack menu `feed/poke/praise`; bond Lv3 idle `["daily-painting","daily-picnic"]`, Lv5 title `Người giữ hoa hồng`, Lv7 egg `meme-heart`; growth poses levelup→`levelup`, achievement→`achievement`, hungry→`daily-eat`, game_win→`game-win`, game_lose→`game-lose`; memory faces exactly `daily-coffee, daily-eat, daily-stretch, daily-pajama, daily-shower, daily-cooking, daily-fishing, daily-gaming, daily-painting, daily-picnic, cool-shades, meme-smug, meme-music, meme-kyun, meme-heart, wink` (`core:483–488`, all already in the example; reuse art). Write six original lines/key in owner-approved G2 voice (em/anh/chị; use `{goi}`/`{ten}` as appropriate), with general fallbacks. Tag suitable existing `idle.chat` and click lines `when.mood=low` with subdued pack pose e.g. `meme-cry`, leaving ordinary fallback lines and existing minima. Exercise each new predicate in at least one line; hunger is gentle, not a demand; no translation of legacy copy. Check 140 scalars/line, uniqueness across dialogue, Group 2 max file/count and forbidden copy rules. No new installer changes or art.
- [ ] **Step 4: Run green.** `cargo test -p u2ac-character-pack --test rose_growth_content` plus the landed G2 content validator; expect exactly 60 additional unique lines, existing keys still pass. Actual art install is T11.
- [ ] **Step 5: Commit.** `git add schemas/examples/rose-chibi.manifest.v1.json characters/rose-chibi/dialogue.vi.json crates/character-pack/tests/rose_growth_content.rs && git commit -m 'feat: give Rose growth poses and Vietnamese dialogue'`.

### Task 10: Connect growth to the avatar and mount games in the notebook

**Files:** Modify `apps/desktop/src/{overlay,notebook}.ts`; create `apps/desktop/test/overlay-growth.test.ts`.

**Interfaces:**
- Consumes Group 1 `PoseDirector.click/menu -> Reaction|undefined`, `Effect`, `DockSide`, `Prefs.{reduced_motion,keyboard_mode,scale,docked}`, G1 drag/drop and common keyboard/pointer path; G2 SpeechDirector and display/hide path. Consumes Tasks 5–8 `mountGamePanel`, `mountNotebook`, `watchGrowth`, `InteractionAck`, `GrowthContext`, `GrowthSpeechKey`, `setBondLevel`, `growthReaction`, `takeBurst`, and `requestGrowth`/`clearGrowthRequest`.
- Produces `queuedGrowthCue(cue:GrowthCue|'hungry'): { key:GrowthSpeechKey; pose?: 'levelup'|'achievement'|'hungry'|'game_win'|'game_lose'|'egg' }` (pure mapping testable separately in overlay with existing overlay-style IPC/DOM mocks); `canPresentGrowth(snapshot:UiSnapshot|undefined,visible:boolean,clickThrough:boolean):boolean`; growth state held only in main overlay JS, no localStorage.

- [ ] **Step 1: Write failing tests** in `apps/desktop/test/overlay-growth.test.ts`, with mocked TAURI `invoke/listen`, fake clock and fixture from existing overlay test. Exercise restore, pack swap, and arrival while in each attention state.

```ts
expect(growthKindsFromPointerAndKeys()).toEqual(['click.belly','click.belly']);
expect(menuKindFromDeclaredCustomItem).toBe('menu.feed');
expect(previewGrowthCalls).toEqual([]);
expect(poseAndBubbleWhileAttention).toEqual([]); // waiting, error and disconnected parameter cases
expect(playedAfterLiveSafeSnapshot).toEqual(['growth.achievement']);
expect(replayedAfterInitialFetchPackChangeOrDemo).toEqual([]);
expect(hungryCalls(29.99, [0,3599999,3600000])).toEqual([true,false,true]);
expect(hungryCalls(30, [0])).toEqual([false]);
// Use a deferred growth_event('burst') promise; allow the speech selector to run while it is pending.
expect(nativeBurstEffects).toHaveBeenCalledTimes(1);
expect(requestedSpeechKeysWhileBurstAckPending).not.toContain('click.burst');
expect(playedBurstKeysAfterDelayedAckTrue).toEqual(['growth.egg']); // also test cue arriving before ack
expect(playedBurstKeysAfterDelayedAckFalse).toEqual(['click.burst']);
expect(playedBurstKeysAfterAckForOldPack).toEqual([]);
expect(playedBurstKeysAfterRejectedAckWithoutCue).toEqual([]);
expect(servedGameOptions).toMatchObject({memoryFaces:validFaceUrls,reducedMotion:true});
```

- [ ] **Step 2: Run red.** `npm test -- apps/desktop/test/overlay-growth.test.ts`; expect no growth command/projection or panel mount.
- [ ] **Step 3: Wire avatar and notebook.** Route genuine mouse and keyboard taps through existing consolidated handler; derive `zoneAt`, fallback `head` only if no zone (never use the reaction kind as a zone ID); report each tap and a separate recognized burst, use pack `menu.growth` only; report real drag once and successful dock only when `dock_on_drop` returns a side. Do not emit growth for programmatic moves or previews. Render the native burst reaction/effects immediately. For a recognized burst, do not submit any ordinary speech for that tap until that exact `growth_event("burst")` invocation resolves. On `egg:true`, never request `click.burst`: only the Rust `Egg` cue requests `growth.egg`, whether the cue arrives before or after the reply. Capture the pack revision and growth epoch at dispatch. On `egg:false`, request `click.burst` once only if both still match (including a replacement pack with the same ID) and `canPresentGrowth` holds. On rejection or a stale reply, do not request fallback speech (a failed response may still have committed the egg). On summary update always set speech context and bond level (empty pack/initial state safe); listen before fetch via T6. Queue transient cues in order, collapse identical cue keys per outstanding batch (one celebration can represent several unlocks); do not enqueue from initial reads. Use `canPresentGrowth` (live, visible, non-click-through and no attention) before pose and again immediately before displaying any speech. Retain events arriving under attention until safe; never re-play a presented cue, discard stale queues on pack swap, `epoch` change (reset/import), or non-live mode. `levelup/achievement/signin/quest/egg` → `growth.<cue>`, game cue → `game.<start|win|draw|lose>`. Resolve optional growth pose from current pack, egg from bond Lv7; apply once via `growthReaction`, and pass speech intent through the sole Group 2 selector (no direct `show_bubble` bypass); drop exhausted requests when their pack lacks lines and move on. On unsafe transition clear an active growth *display* immediately under existing Group 2 hide and Group 1 baseline rules; preserve not-yet-presented unlock intents. Hungry in existing visible timer path only at `satiety<30` and `idle|sleeping|greet`, at most once per 3,600,000 monotonic ms; respect G2 proactive quiet/mute rules, no new timer. Without pack growth pose/line don't synthesize a fallback speech. Mount real games via T6's optional callback, combining `view.reduced_motion` with `matchMedia('(prefers-reduced-motion: reduce)')`; map begin/finish to `notebookApi` and dispose on close/tab exit.
- [ ] **Step 4: Run green.** `npm test && npm run typecheck && npm run build -w @u2ac/desktop`; expect all tests/build pass with G1 particles/motion and G2 bubble unchanged.
- [ ] **Step 5: Commit.** `git add apps/desktop/{src/{overlay,notebook}.ts,test/overlay-growth.test.ts} && git commit -m 'feat: show growth cues without obscuring agent status'`.

### Task 11: Integrated validation and owner-run Linux acceptance

**Files:** Create `docs/validation/ROSE_GROWTH.md` only. If verification finds a defect, route it back to the owning task rather than patching product code from this lane.

**Interfaces:**
- Consumes merged desktop binary and checked-in example, G2 installer, notebook commands and `docs/validation/PERFORMANCE.md` methodology.
- Produces committed run record with commit IDs, exact commands, environment, observed/untested verdicts and four tree-PSS states (G1+G2 baseline, G3 closed/cold, G3 open, G3 closed+30 s).

- [ ] **Step 1: Write acceptance checklist first.** In `docs/validation/ROSE_GROWTH.md` set status `untested` for each scenario and pin acceptance assertions; record clean stop vs process kill separately.

```text
assert reopen_notebook_focuses_existing AND after_close_main_still_accepts_events
assert all_three_games_finish_with_pointer AND all_three_finish_with_keyboard
assert fourth_round_no_reward AND blur_does_not_spend_time
assert signin_once AND quest_claim_once AND achievement_journal_once
assert attention_pose_unobstructed AND unlock_presented_after_clear
assert export_then_confirm_reset_then_confirm_import_restores_summary AND backup_exists
assert after_kill_last_durable_save_reloads AND malformed_save_quarantined_without_startup_failure
assert pss_closed - pss_baseline <= 5_000_000 bytes
assert pss_open - pss_closed <= 80_000_000 bytes
assert pss_after_30s - pss_closed <= 10_000_000 bytes
```

- [ ] **Step 2: Run automated checks before waiting for the owner.** `npm ci && npm test && npm run typecheck && npm run build -w @u2ac/desktop && cargo test --workspace --locked && cargo clippy --workspace --all-targets --locked -- -D warnings`; expect zero failures and compiler warnings. Build Linux package via `npm run tauri -w @u2ac/desktop -- build --bundles deb` in Linux build environment, record exact artifact. No sudo or install here. Record incomplete or failed checks as such.
- [ ] **Step 3: OWNER GATE — real session and art.** After owner approval/assistance for Linux X11 `:0` install (never replace a real user save), use isolated `HOME`, `XDG_DATA_HOME`, `XDG_CONFIG_HOME` and `XDG_RUNTIME_DIR`, separate socket and fresh test profile; build `cargo build --locked -p u2ac-character-pack --bin u2ac-pack`, run `PATH="$PWD/target/debug:$PATH" tools/install-rose-chibi.sh /path/to/owner-art` against that profile, then test the installed `.deb` with the checklist. First close `preview` and check the app survives. Inspect decorated solid window, visible focus/contrast, both native entry points, no ghosting, nonblocking user attention, repeat open/close, visible companion time vs hidden counters, reduced motion, and absence of prompt content. For crash wait for one durable write then kill during next interval; verify known-good state (record any expected sub-10 s unsaved interval). Corrupt only disposable `growth.json`. Don't commit assets, real saves, or screenshots containing private data.
- [ ] **Step 4: Measure and report.** Same Rose pack (or identical assets with the compatible manifests) and release settings before/after; follow the `/proc/PID/smaps_rollup` tree protocol in `PERFORMANCE.md` (+ no other WebKit mappings). Take 3×60 s samples every 5 s for baseline/closed/open; after each close take a point sample at 30 s and note whether Notebook resource/process disappeared. Compare means in raw bytes (document open-vs-closed and open-vs-baseline both); report missing evidence or misses without weakening limits. Mac smoke optional and explicitly `untested` if unavailable. **OWNER GATE — release sign-off:** review observed results and any budget miss; don't claim acceptance on automated-only evidence.
- [ ] **Step 5: Commit.** `git add docs/validation/ROSE_GROWTH.md && git commit -m 'docs: record Rose growth Linux acceptance and memory results'`.
