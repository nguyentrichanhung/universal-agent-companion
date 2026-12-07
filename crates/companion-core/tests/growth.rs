use chrono::{Days, NaiveDate};
use serde_json::json;
use u2ac_companion_core::growth::{AchievementId::*, Grade::*, GrowthAction::*, MoodTier::*, *};
use u2ac_companion_core::growth::{GameResult, GrowthAction::GameResult as Finish};
use u2ac_event_protocol::event::ToolCategory::{CodeEdit, Read, Shell};

const DAY_MS: u64 = 86_400_000;

fn time(offset: u64) -> GrowthTime {
    GrowthTime {
        unix_ms: 1_800_000_000_000 + offset * DAY_MS,
        day: NaiveDate::from_ymd_opt(2026, 12, 7).unwrap() + Days::new(offset),
        hour: 12,
    }
}

fn new() -> GrowthData {
    GrowthData::new(time(0), &mut || 0.0)
}

fn apply(g: &mut GrowthData, action: GrowthAction, now: GrowthTime) -> GrowthChange {
    let change = g.apply(action, now, &mut || 0.0).unwrap();
    assert_eq!(g.validate(), Ok(()));
    change
}

fn stats(g: &GrowthData) -> (u8, u16, f64) {
    (g.mood, g.affinity, g.satiety)
}

fn bubble(score: u16, combo_max: u8) -> GameResult {
    GameResult::Bubble { score, combo_max }
}

fn catch(score: u16, combo_max: u8, caught: u8, missed: u8) -> GameResult {
    GameResult::Catch {
        score,
        combo_max,
        caught,
        missed,
    }
}

fn memory(score: u16, combo_max: u8, matched: u8, moves: u8, remaining_ms: u32) -> GameResult {
    GameResult::Memory {
        score,
        combo_max,
        matched,
        moves,
        remaining_ms,
    }
}

#[test]
fn stats_use_legacy_deltas_clamps_and_level_boundaries() {
    let g = new();
    assert_eq!((g.mood, g.affinity, g.satiety, g.level), (70, 0, 80.0, 1));
    assert_eq!([39, 40, 69, 70].map(mood_tier), [Low, Mid, Mid, High]);
    for (action, expected) in [
        (Pat(PatZone::Head), (54, 102, 40.0)),
        (Pat(PatZone::Belly), (53, 102, 40.0)),
        (Pat(PatZone::Tail), (52, 103, 40.0)),
        (Poke, (44, 100, 40.0)),
        (Feed, (53, 105, 70.0)),
        (Praise, (55, 108, 40.0)),
        (Burst { has_egg: false }, (60, 110, 40.0)),
        (Success, (53, 100, 40.0)),
        (Failure, (45, 100, 40.0)),
        (Drag, (50, 100, 40.0)),
        (Dock, (50, 100, 40.0)),
        (Prompt, (50, 100, 40.0)),
        (Tool(Read), (50, 100, 40.0)),
        (GrowthAction::Comeback, (50, 100, 40.0)),
        (Finish(memory(0, 8, 8, 8, 0)), (58, 112, 40.0)),
        (Finish(memory(0, 5, 5, 5, 0)), (52, 103, 40.0)),
        (Finish(bubble(0, 0)), (47, 100, 40.0)),
        (Finish(bubble(300, 6)), (58, 117, 40.0)),
    ] {
        let mut g = new();
        (g.mood, g.affinity, g.satiety) = (50, 100, 40.0);
        apply(&mut g, action, time(0));
        assert_eq!(stats(&g), expected, "{action:?}");
    }
    assert_eq!(
        [0, 499, 500, 10_000].map(|affinity| {
            let mut g = new();
            g.affinity = affinity;
            // Trigger the delta path with zero change to affinity.
            apply(&mut g, Poke, time(0));
            g.level
        }),
        [1, 1, 2, 21]
    );
    let mut g = new();
    (g.mood, g.affinity, g.level) = (99, 9_999, 20);
    let c = apply(&mut g, Feed, time(0));
    assert_eq!(stats(&g), (100, 10_000, 100.0));
    assert!(c.cues.contains(&GrowthCue::Levelup));
    assert!(g
        .journal
        .iter()
        .any(|e| e.kind == JournalKind::Levelup && e.level == Some(21)));
    g.mood = 1;
    apply(&mut g, Failure, time(0));
    assert_eq!(g.mood, 0);
}

#[test]
fn ticking_uses_running_and_visible_time_not_wall_clock() {
    let mut g = new();
    apply(
        &mut g,
        Tick {
            running_ms: 60_000,
            visible_ms: 0,
        },
        time(7),
    );
    assert!((g.satiety - 79.85).abs() < 1e-9);
    assert_eq!(g.companion_ms, 0);
    apply(
        &mut g,
        Tick {
            running_ms: u64::MAX,
            visible_ms: u64::MAX,
        },
        time(7),
    );
    apply(
        &mut g,
        Tick {
            running_ms: 2,
            visible_ms: 2,
        },
        time(6),
    );
    assert_eq!((g.satiety, g.companion_ms), (0.0, u64::MAX));
}

#[test]
fn calendar_signin_quests_and_weekly_milestones_are_idempotent() {
    let mut g = new();
    for day in 0..7 {
        g.mood = 50;
        let a = g.affinity;
        let c = apply(&mut g, Signin, time(day));
        let milestone = [0, 2, 6].contains(&day);
        assert_eq!(g.affinity - a, if milestone { 30 } else { 0 });
        assert_eq!(g.mood, if milestone { 60 } else { 55 });
        assert!(c.cues.contains(&GrowthCue::Signin));
        let snapshot = g.clone();
        apply(&mut g, Signin, time(day));
        assert_eq!(g, snapshot);
    }
    let milestones: Vec<_> = g.journal.iter().filter_map(|e| e.milestone).collect();
    assert_eq!(milestones, [1, 3, 7]);
    let sunday = time(6);
    let monday = GrowthTime {
        unix_ms: sunday.unix_ms + 23 * 3_600_000,
        ..time(7)
    };
    apply(&mut g, Signin, monday);
    assert_eq!(g.signin_streak, 8);
    assert_eq!(g.week.days, [monday.day]);
    let mut fresh = GrowthData::new(sunday, &mut || 0.0);
    apply(&mut fresh, Signin, sunday);
    apply(&mut fresh, Signin, monday);
    assert_eq!(fresh.signin_streak, 2);
    assert!(fresh
        .apply(
            Claim {
                day: sunday.day,
                id: QuestId::Signin1
            },
            monday,
            &mut || 0.0
        )
        .is_err());
    assert_eq!(fresh.quests.slots[0].progress, 1);
    apply(&mut fresh, Signin, time(10));
    assert_eq!(fresh.signin_streak, 1);
}

#[test]
fn quests_draw_without_replacement_and_only_claim_completed_current_slots() {
    use QuestId::*;
    let mut g = new();
    assert_eq!(g.quests.slots.map(|s| s.id), [Signin1, Messages5, Success1]);
    assert_eq!(
        [Signin1, Messages5, Success1, Pat3, Tool3, Feed1].map(quest_target),
        [1, 5, 1, 3, 3, 1]
    );
    apply(&mut g, Drag, time(1));
    assert_eq!(g.quests.slots.map(|s| s.id), [Signin1, Pat3, Tool3]);
    apply(&mut g, Drag, time(2));
    assert_eq!(g.quests.slots.map(|s| s.id), [Signin1, Messages5, Success1]);
    let other = GrowthData::new(time(0), &mut || 0.999999);
    assert_eq!(other.quests.slots.map(|s| s.id), [Signin1, Feed1, Tool3]);

    let now = time(2);
    let claim = |id| Claim { day: now.day, id };
    assert!(g.apply(claim(Messages5), now, &mut || 0.0).is_err());
    for _ in 0..6 {
        apply(&mut g, Prompt, now);
    }
    apply(&mut g, Success, now);
    apply(&mut g, Signin, now);
    assert_eq!(g.quests.slots.map(|s| s.progress), [1, 5, 1]);
    g.mood = 50;
    let a = g.affinity;
    for (id, mood, affinity) in [(Signin1, 52, 8), (Messages5, 54, 16), (Success1, 61, 44)] {
        let c = apply(&mut g, claim(id), now);
        assert!(c.cues.contains(&GrowthCue::Quest));
        assert_eq!((g.mood, g.affinity - a), (mood, affinity));
        let snapshot = g.clone();
        assert!(g.apply(claim(id), now, &mut || 0.0).is_err());
        assert_eq!(g, snapshot);
    }
}

#[test]
fn backward_dates_do_not_reopen_daily_credit_but_lifetime_activity_counts() {
    let mut g = new();
    apply(&mut g, Drag, time(1));
    let snapshot = g.clone();
    for action in [
        Signin,
        Pat(PatZone::Head),
        Tool(Read),
        Finish(bubble(300, 10)),
    ] {
        apply(&mut g, action, time(0));
    }
    assert_eq!(g.quests, snapshot.quests);
    assert_eq!(g.week, snapshot.week);
    assert_eq!(g.rewarded_rounds, snapshot.rewarded_rounds);
    assert_eq!(g.last_signin, None);
    assert_eq!(
        (g.pats, g.tools_by_category.read, g.games_won[&Game::Bubble]),
        (1, 1, 1)
    );
    assert_eq!(g.affinity, 2);
    apply(&mut g, Signin, time(1));
    assert!(g
        .apply(
            Claim {
                day: time(1).day,
                id: QuestId::Signin1
            },
            time(0),
            &mut || 0.0
        )
        .is_err());
    apply(
        &mut g,
        Claim {
            day: time(1).day,
            id: QuestId::Signin1,
        },
        time(1),
    );
}

#[test]
fn egg_requires_declared_pack_egg_and_level_and_is_daily() {
    let mut g = new();
    assert!(!apply(&mut g, Burst { has_egg: true }, time(0))
        .cues
        .contains(&GrowthCue::Egg));
    (g.affinity, g.level) = (3_000, 7);
    assert!(!apply(&mut g, Burst { has_egg: false }, time(0))
        .cues
        .contains(&GrowthCue::Egg));
    for (day, expected) in [(0, true), (0, false), (1, true), (0, false)] {
        assert_eq!(
            apply(&mut g, Burst { has_egg: true }, time(day))
                .cues
                .contains(&GrowthCue::Egg),
            expected
        );
    }
    assert_eq!(g.affinity, 3_050);
}

#[test]
fn results_are_graded_and_checked_before_writing() {
    for invalid in [
        bubble(3001, 10),
        bubble(10, 61),
        catch(1651, 1, 1, 0),
        catch(51, 1, 1, 0),
        catch(0, 2, 1, 0),
        catch(0, 1, 32, 2),
        memory(1621, 8, 8, 8, 60_000),
        memory(0, 7, 8, 8, 0),
        memory(0, 8, 8, 7, 0),
        memory(0, 0, 9, 9, 0),
        memory(0, 0, 0, 76, 0),
        memory(0, 6, 5, 8, 0),
        memory(0, 5, 5, 8, 1),
        memory(0, 8, 8, 8, 60_001),
        memory(121, 1, 1, 1, 0),
    ] {
        assert!(grade_result(&invalid).is_err(), "{invalid:?}");
        let mut g = new();
        let snapshot = g.clone();
        assert!(g.apply(Finish(invalid), time(1), &mut || 0.0).is_err());
        assert_eq!(g, snapshot);
    }
    assert_eq!(
        [149, 150, 299, 300].map(|s| grade_result(&bubble(s, 1)).unwrap()),
        [Lose, Draw, Draw, Win]
    );
    assert_eq!(
        [149, 150, 299, 300].map(|s| grade_result(&catch(s, 6, 6, 0)).unwrap()),
        [Lose, Draw, Draw, Win]
    );
    assert_eq!(
        [4, 5, 7, 8].map(|n| grade_result(&memory(0, n, n, 9, 0)).unwrap()),
        [Lose, Draw, Draw, Win]
    );
    assert_eq!(grade_result(&memory(1620, 8, 8, 8, 59_001)), Ok(Win));
    assert_eq!(grade_result(&catch(1650, 33, 33, 0)), Ok(Win));
    assert_eq!(grade_result(&bubble(3000, 60)), Ok(Win));
}

#[test]
fn rounds_share_quota_and_arcade_records_but_memory_has_its_own_best() {
    let mut g = new();
    let rounds = [
        bubble(300, 9),
        catch(200, 4, 4, 0),
        memory(1000, 8, 8, 8, 0),
        bubble(400, 10),
    ];
    let mut rewarded = vec![];
    for (i, round) in rounds.into_iter().enumerate() {
        let before = g.affinity;
        let c = apply(&mut g, Finish(round), time(0));
        assert_eq!(g.affinity - before, [17, 3, 17, 0][i]);
        assert_eq!(
            c.cues[0],
            [
                GrowthCue::GameWin,
                GrowthCue::GameDraw,
                GrowthCue::GameWin,
                GrowthCue::GameWin
            ][i]
        );
        rewarded.push(g.affinity > before);
    }
    assert_eq!(rewarded, [true, true, true, false]);
    assert_eq!(g.rewarded_rounds.count, 3);
    assert_eq!(g.games_played[&Game::Bubble], 2);
    assert_eq!(g.games_won[&Game::Bubble], 2);
    assert_eq!(g.games_memory_perfect, 1);
    assert_eq!(g.best_scores[&Game::Bubble], 400);
    assert_eq!(g.best_scores[&Game::Catch], 200);
    assert_eq!(g.best_scores[&Game::Memory], 1000);
    let affinity = g.affinity;
    apply(&mut g, Finish(catch(400, 8, 8, 0)), time(1));
    assert_eq!(g.affinity - affinity, 12, "ties do not earn record rewards");
    assert_eq!(g.rewarded_rounds.count, 1);
}

#[test]
fn catalog_has_legacy_ids_and_order() {
    let ids = ACHIEVEMENTS
        .iter()
        .map(|a| serde_json::to_value(a.id).unwrap())
        .collect::<Vec<_>>();
    assert_eq!(ids.len(), 45);
    assert_eq!(
        json!(ids),
        json!([
            "first-pat",
            "ten-pats",
            "hundred-pats",
            "first-feed",
            "first-triple",
            "thanks",
            "lv5",
            "lv10",
            "signin3",
            "signin7",
            "night-owl",
            "comeback",
            "day1",
            "day7",
            "day30",
            "day100",
            "day365",
            "first-tool",
            "tools-10",
            "tools-50",
            "tools-100",
            "first-code",
            "code-20",
            "first-success",
            "success-10",
            "first-failure",
            "fail-10",
            "messages-100",
            "messages-500",
            "keyword-master",
            "night-work",
            "balance-low",
            "game-first",
            "game-win",
            "game-combo10",
            "game-highscore",
            "memory-first",
            "memory-clear",
            "memory-perfect",
            "memory-combo6",
            "quest-first",
            "quest-all",
            "week-signin7",
            "bond-action",
            "bond-badge"
        ])
    );
    assert_eq!(ACHIEVEMENTS[31].title, "Nấp cạnh lần đầu");
}

fn unlocks_only_once(g: &mut GrowthData, id: AchievementId, action: GrowthAction, now: GrowthTime) {
    assert!(
        !g.achievements.iter().any(|a| a.id == id),
        "{id:?} unlocked too soon"
    );
    let c = apply(g, action, now);
    assert!(c.newly_unlocked.contains(&id), "{id:?} absent in {c:?}");
    assert!(c.cues.contains(&GrowthCue::Achievement));
    let entries = g
        .achievements
        .iter()
        .filter(|a| a.id == id)
        .collect::<Vec<_>>();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].at_ms, now.unix_ms);
    if !matches!(action, Claim { .. }) {
        assert!(!apply(g, action, now).newly_unlocked.contains(&id));
    } else {
        assert!(g.apply(action, now, &mut || 0.0).is_err());
    }
    let journal = g
        .journal
        .iter()
        .filter(|e| e.achievement_id == Some(id))
        .collect::<Vec<_>>();
    assert_eq!(journal.len(), 1);
    assert_eq!(
        (journal[0].kind, journal[0].at_ms),
        (JournalKind::Achievement, now.unix_ms)
    );
}

#[test]
fn lifetime_counters_unlock_at_each_exact_threshold() {
    for (id, threshold, action) in [
        (FirstPat, 1, Pat(PatZone::Head)),
        (TenPats, 10, Pat(PatZone::Head)),
        (HundredPats, 100, Pat(PatZone::Head)),
        (FirstFeed, 1, Feed),
        (FirstTool, 1, Tool(Read)),
        (Tools10, 10, Tool(Read)),
        (Tools50, 50, Tool(Read)),
        (Tools100, 100, Tool(Read)),
        (FirstCode, 1, Tool(CodeEdit)),
        (Code20, 20, Tool(Shell)),
        (FirstSuccess, 1, Success),
        (Success10, 10, Success),
        (FirstFailure, 1, Failure),
        (Fail10, 10, Failure),
        (Messages100, 100, Prompt),
        (Messages500, 500, Prompt),
    ] {
        let mut g = new();
        let t = time(0);
        for wrong in [Pat(PatZone::Belly), Pat(PatZone::Tail), Poke] {
            apply(&mut g, wrong, t);
        }
        for _ in 1..threshold {
            apply(&mut g, action, t);
        }
        if id == FirstCode {
            apply(&mut g, Tool(Read), t);
        }
        unlocks_only_once(&mut g, id, action, t);
    }
    let mut g = new();
    apply(&mut g, Tool(CodeEdit), time(0));
    apply(&mut g, Tool(Shell), time(0));
    assert_eq!(
        (
            g.code_edits,
            g.tools_by_category.code_edit,
            g.tools_by_category.shell
        ),
        (2, 1, 1)
    );
}

#[test]
fn levels_signin_and_elapsed_age_unlock_at_each_exact_threshold() {
    let t = time(0);
    for (id, threshold) in [(Lv5, 5), (Lv10, 10), (BondAction, 3), (BondBadge, 5)] {
        let mut g = new();
        (g.affinity, g.level) = ((threshold - 1) * 500 - 2, threshold - 1);
        apply(&mut g, Drag, t);
        unlocks_only_once(&mut g, id, Pat(PatZone::Head), t);
    }
    for (id, threshold) in [(Signin3, 3), (Signin7, 7), (WeekSignin7, 7)] {
        let mut g = new();
        for d in 0..threshold - 1 {
            apply(&mut g, Signin, time(d));
        }
        unlocks_only_once(&mut g, id, Signin, time(threshold - 1));
    }
    for (id, days) in [
        (Day1, 1),
        (Day7, 7),
        (Day30, 30),
        (Day100, 100),
        (Day365, 365),
    ] {
        let mut g = new();
        g.companion_ms = u64::MAX;
        let before = GrowthTime {
            unix_ms: g.first_seen + days * DAY_MS - 1,
            ..t
        };
        apply(
            &mut g,
            Drag,
            GrowthTime {
                unix_ms: t.unix_ms - 1,
                ..t
            },
        );
        apply(&mut g, Drag, before);
        unlocks_only_once(
            &mut g,
            id,
            Drag,
            GrowthTime {
                unix_ms: before.unix_ms + 1,
                ..t
            },
        );
    }
}

#[test]
fn event_unlocks_require_the_correct_transition() {
    let t = time(0);
    for (id, action) in [
        (FirstTriple, Burst { has_egg: false }),
        (BalanceLow, Dock),
        (AchievementId::Comeback, GrowthAction::Comeback),
    ] {
        let mut g = new();
        apply(
            &mut g,
            Tick {
                running_ms: 7_200_000,
                visible_ms: 7_200_000,
            },
            t,
        );
        unlocks_only_once(&mut g, id, action, t);
    }
    let flags = [5, 6, 21, 22].map(|hour| {
        let c = apply(&mut new(), Tool(Read), GrowthTime { hour, ..t });
        assert!(!c.newly_unlocked.contains(&NightOwl));
        c.newly_unlocked.contains(&NightWork)
    });
    assert_eq!(flags, [true, false, false, true]);
    for action in [
        Pat(PatZone::Head),
        Feed,
        Praise,
        Poke,
        Burst { has_egg: false },
        Drag,
        Dock,
    ] {
        let mut g = new();
        apply(&mut g, action, GrowthTime { hour: 21, ..t });
        apply(&mut g, Tool(Read), GrowthTime { hour: 22, ..t });
        unlocks_only_once(&mut g, NightOwl, action, GrowthTime { hour: 22, ..t });
    }
    let mut g = new();
    apply(&mut g, Tool(Read), GrowthTime { hour: 6, ..t });
    unlocks_only_once(&mut g, NightWork, Tool(Read), GrowthTime { hour: 5, ..t });
    let mut g = new();
    let flags = [bubble(300, 6), catch(200, 4, 4, 0)].map(|r| {
        apply(&mut g, Finish(r), t)
            .newly_unlocked
            .contains(&GameHighscore)
    });
    assert_eq!(flags, [true, false]);
    // Remove the unlock to observe the second predicate, not just deduplication.
    g.achievements.retain(|a| a.id != GameHighscore);
    apply(&mut g, Finish(catch(300, 6, 6, 0)), t);
    assert!(!g.achievements.iter().any(|a| a.id == GameHighscore));
    let mut g = new();
    apply(&mut g, Finish(memory(600, 5, 5, 5, 0)), t);
    apply(&mut g, Finish(bubble(0, 0)), t);
    unlocks_only_once(&mut g, GameHighscore, Finish(bubble(1, 1)), t);
}

#[test]
fn game_and_quest_achievements_see_finishes_grades_combos_and_claims() {
    let t = time(0);
    for (id, before, action) in [
        (GameFirst, None, bubble(0, 0)),
        (GameWin, Some(bubble(299, 9)), catch(300, 6, 6, 0)),
        (GameCombo10, Some(bubble(0, 9)), bubble(0, 10)),
        (MemoryFirst, Some(bubble(0, 0)), memory(0, 0, 0, 0, 0)),
        (
            MemoryClear,
            Some(memory(0, 7, 7, 7, 0)),
            memory(0, 7, 8, 9, 0),
        ),
        (
            MemoryPerfect,
            Some(memory(0, 7, 8, 9, 0)),
            memory(0, 8, 8, 8, 0),
        ),
        (
            MemoryCombo6,
            Some(memory(0, 5, 6, 7, 0)),
            memory(0, 6, 6, 7, 0),
        ),
    ] {
        let mut g = new();
        if let Some(before) = before {
            apply(&mut g, Finish(before), t);
        }
        unlocks_only_once(&mut g, id, Finish(action), t);
    }
    let mut g = new();
    for _ in 0..3 {
        apply(&mut g, Finish(bubble(0, 0)), t);
    }
    unlocks_only_once(&mut g, MemoryFirst, Finish(memory(0, 0, 0, 0, 0)), t);
    let mut g = new();
    apply(&mut g, Signin, t);
    let claim = |id| Claim { day: t.day, id };
    unlocks_only_once(&mut g, QuestFirst, claim(QuestId::Signin1), t);
    for _ in 0..5 {
        apply(&mut g, Prompt, t);
    }
    apply(&mut g, Success, t);
    apply(&mut g, claim(QuestId::Messages5), t);
    unlocks_only_once(&mut g, QuestAll, claim(QuestId::Success1), t);
}

#[test]
fn reserved_achievements_stay_disabled_and_counters_saturate() {
    let mut g = new();
    g.pats = u64::MAX;
    g.feeds = u64::MAX;
    g.prompts = u64::MAX;
    g.successes = u64::MAX;
    g.failures = u64::MAX;
    g.tools_by_category.shell = u64::MAX;
    g.tools_by_category.code_edit = u64::MAX;
    g.code_edits = u64::MAX;
    g.night_tools = u64::MAX;
    g.games_played.insert(Game::Memory, u64::MAX);
    g.games_won.insert(Game::Memory, u64::MAX);
    g.games_memory_perfect = u64::MAX;
    let now = GrowthTime {
        hour: 22,
        ..time(366)
    };
    for action in [
        Pat(PatZone::Head),
        Feed,
        Prompt,
        Success,
        Failure,
        Tool(Shell),
        Signin,
        Burst { has_egg: true },
        Poke,
        Praise,
        Drag,
        Dock,
        GrowthAction::Comeback,
        Finish(bubble(300, 10)),
        Finish(memory(1320, 8, 8, 8, 0)),
        Tick {
            running_ms: u64::MAX,
            visible_ms: u64::MAX,
        },
        Claim {
            day: now.day,
            id: QuestId::Signin1,
        },
    ] {
        let c = apply(&mut g, action, now);
        assert!(!c
            .newly_unlocked
            .iter()
            .any(|id| matches!(id, Thanks | KeywordMaster)));
    }
    assert_eq!(
        [
            g.pats,
            g.feeds,
            g.prompts,
            g.successes,
            g.failures,
            g.tools_by_category.shell,
            g.code_edits,
            g.night_tools,
            g.games_played[&Game::Memory],
            g.games_won[&Game::Memory],
            g.games_memory_perfect,
            g.companion_ms
        ],
        [u64::MAX; 12]
    );
    for trigger in [
        AchievementTrigger::None,
        AchievementTrigger::Burst,
        AchievementTrigger::NightInteraction,
        AchievementTrigger::Comeback,
        AchievementTrigger::Dock,
        AchievementTrigger::ArcadeRecord,
    ] {
        for id in [Thanks, KeywordMaster] {
            assert!(!achievement_eligible(
                id,
                &g,
                GrowthTime {
                    unix_ms: u64::MAX,
                    ..now
                },
                trigger
            ));
        }
    }
}

#[test]
fn strict_storage_validation_rejects_invalid_values_and_payloads() {
    let mut g = new();
    g.set_nickname("  Bé mèo  ").unwrap();
    assert_eq!(g.nickname, "Bé mèo");
    for bad in [
        "test\nname",
        "\u{202e}test",
        "test\u{061c}",
        &"é".repeat(25),
    ] {
        assert!(g.set_nickname(bad).is_err());
        assert_eq!(g.nickname, "Bé mèo");
    }
    apply(&mut g, Signin, time(0));
    for at in 0..51 {
        g.record_recovery(at);
    }
    assert_eq!(g.journal.len(), 50);
    assert_eq!((g.journal[0].at_ms, g.journal[49].at_ms), (1, 50));
    let wire = serde_json::to_value(&g).unwrap();
    let decoded: GrowthData = serde_json::from_value(wire.clone()).unwrap();
    assert_eq!(decoded, g);
    assert_eq!(decoded.validate(), Ok(()));
    for (path, bad) in [
        ("/schema_version", json!(2)),
        ("/mood", json!(101)),
        ("/affinity", json!(10001)),
        ("/satiety", json!(-0.1)),
        ("/level", json!(2)),
        ("/first_seen", json!(u64::MAX)),
        ("/nickname", json!(" padded ")),
        ("/week/week", json!("2026-12-08")),
        ("/week/days", json!(["2026-12-07", "2026-12-07"])),
        ("/week/days", json!(["2026-12-08", "2026-12-07"])),
        ("/week/days", json!(["2026-12-14"])),
        ("/week/rewarded3", json!(true)),
        ("/quests/slots/1/id", json!("signin-1")),
        ("/quests/slots/1/progress", json!(6)),
        ("/quests/slots/1/claimed", json!(true)),
        ("/rewarded_rounds/count", json!(4)),
        ("/games_won", json!({"memory": 1})),
        ("/games_memory_perfect", json!(1)),
        ("/games_combo_max", json!({"memory": 9})),
        ("/best_scores", json!({"catch":1651})),
        ("/journal/0", json!({"at_ms":0,"kind":"recovery","level":3})),
        ("/journal/0/at_ms", json!(u64::MAX)),
        (
            "/achievements",
            json!([
                {"at_ms": 0, "id": "first-pat"}, {"at_ms": 1, "id": "first-pat"}
            ]),
        ),
    ] {
        let mut invalid = wire.clone();
        *invalid.pointer_mut(path).unwrap() = bad;
        assert!(
            serde_json::from_value::<GrowthData>(invalid)
                .unwrap()
                .validate()
                .is_err(),
            "{path}"
        );
    }
    for (path, field) in [
        ("", "prefs"),
        ("/week", "unknown"),
        ("/tools_by_category", "typo"),
        ("/games_played", "snake"),
        ("/journal/0", "message"),
    ] {
        let mut invalid = wire.clone();
        invalid.pointer_mut(path).unwrap()[field] = json!(1);
        assert!(
            serde_json::from_value::<GrowthData>(invalid).is_err(),
            "{path}/{field}"
        );
    }
    assert!(serde_json::from_value::<GameResult>(
        json!({"game":"bubble","score":1,"combo_max":1,"grade":"win"})
    )
    .is_err());
    g.satiety = f64::NAN;
    assert!(g.validate().is_err());
}
