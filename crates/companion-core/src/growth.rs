//! Deterministic growth state and rules. The desktop adapter owns trust, local
//! calendar conversion, elapsed time measurement, and interaction throttling.

mod achievements;

pub use achievements::{
    achievement_eligible, AchievementDef, AchievementId, AchievementTrigger, ACHIEVEMENTS,
};
use chrono::{DateTime, Datelike, Days, NaiveDate, Weekday};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use u2ac_event_protocol::event::ToolCategory;

const MAX_AFFINITY: u16 = 10_000;
const MAX_JOURNAL: usize = 50;
const DAILY_ROUNDS: u8 = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GrowthTime {
    pub unix_ms: u64,
    pub day: NaiveDate,
    pub hour: u8,
}

impl GrowthTime {
    fn is_night(self) -> bool {
        self.hour >= 22 || self.hour < 6
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MoodTier {
    Low,
    Mid,
    High,
}

pub fn mood_tier(mood: u8) -> MoodTier {
    match mood {
        0..=39 => MoodTier::Low,
        40..=69 => MoodTier::Mid,
        _ => MoodTier::High,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Game {
    Bubble,
    Catch,
    Memory,
}

impl Game {
    const ALL: [Self; 3] = [Self::Bubble, Self::Catch, Self::Memory];

    fn score_max(self) -> u16 {
        match self {
            Self::Bubble => 3000,
            Self::Catch => 1650,
            Self::Memory => memory_score_max(8, 60_000),
        }
    }

    fn combo_cap(self) -> u8 {
        match self {
            Self::Bubble => 60,
            Self::Catch => 33,
            Self::Memory => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Grade {
    Win,
    Draw,
    Lose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "game", rename_all = "lowercase", deny_unknown_fields)]
pub enum GameResult {
    Bubble {
        score: u16,
        combo_max: u8,
    },
    Catch {
        score: u16,
        combo_max: u8,
        caught: u8,
        missed: u8,
    },
    Memory {
        score: u16,
        combo_max: u8,
        matched: u8,
        moves: u8,
        remaining_ms: u32,
    },
}

fn memory_score_max(matched: u8, remaining_ms: u32) -> u16 {
    let combo_sum = (1..=u16::from(matched)).map(|n| n.min(4)).sum::<u16>();
    100 * u16::from(matched) + 20 * combo_sum + 5 * remaining_ms.div_ceil(1000) as u16
}

pub fn grade_result(result: &GameResult) -> Result<Grade, &'static str> {
    let (game, score, combo) = result.summary();
    if score > game.score_max() || combo > game.combo_cap() {
        return Err("game score or combo out of range");
    }
    match *result {
        GameResult::Bubble { .. } => (),
        GameResult::Catch { caught, missed, .. } => {
            if u16::from(caught) + u16::from(missed) > 33
                || combo > caught
                || score > 50 * u16::from(caught)
            {
                return Err("invalid Catch result");
            }
        }
        GameResult::Memory {
            matched,
            moves,
            remaining_ms,
            ..
        } => {
            if matched > 8
                || moves < matched
                || moves > 75
                || combo > matched
                || remaining_ms > 60_000
                || (matched != 8 && remaining_ms != 0)
                || (matched == 8 && moves == 8 && combo != 8)
                || score > memory_score_max(matched, remaining_ms)
            {
                return Err("invalid Memory result");
            }
            return Ok(match matched {
                8 => Grade::Win,
                5..=7 => Grade::Draw,
                _ => Grade::Lose,
            });
        }
    }
    Ok(match score {
        300.. => Grade::Win,
        150..=299 => Grade::Draw,
        _ => Grade::Lose,
    })
}

impl GameResult {
    fn summary(self) -> (Game, u16, u8) {
        match self {
            Self::Bubble { score, combo_max } => (Game::Bubble, score, combo_max),
            Self::Catch {
                score, combo_max, ..
            } => (Game::Catch, score, combo_max),
            Self::Memory {
                score, combo_max, ..
            } => (Game::Memory, score, combo_max),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatZone {
    Head,
    Belly,
    Tail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum QuestId {
    #[serde(rename = "signin-1")]
    Signin1,
    #[serde(rename = "messages-5")]
    Messages5,
    #[serde(rename = "success-1")]
    Success1,
    #[serde(rename = "pat-3")]
    Pat3,
    #[serde(rename = "tool-3")]
    Tool3,
    #[serde(rename = "feed-1")]
    Feed1,
}

pub fn quest_target(id: QuestId) -> u8 {
    match id {
        QuestId::Signin1 | QuestId::Success1 | QuestId::Feed1 => 1,
        QuestId::Pat3 | QuestId::Tool3 => 3,
        QuestId::Messages5 => 5,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GrowthAction {
    Pat(PatZone),
    Feed,
    Poke,
    Praise,
    Burst { has_egg: bool },
    Drag,
    Dock,
    Prompt,
    KeywordPrompt { thanks: bool },
    Tool(ToolCategory),
    Success,
    Failure,
    Signin,
    Claim { day: NaiveDate, id: QuestId },
    GameResult(GameResult),
    Tick { running_ms: u64, visible_ms: u64 },
    Comeback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GrowthCue {
    Levelup,
    Achievement,
    Signin,
    Quest,
    Egg,
    GameStart,
    GameWin,
    GameDraw,
    GameLose,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GrowthChange {
    pub newly_unlocked: Vec<AchievementId>,
    pub cues: Vec<GrowthCue>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeekSignin {
    pub week: NaiveDate,
    pub days: Vec<NaiveDate>,
    pub rewarded1: bool,
    pub rewarded3: bool,
    pub rewarded7: bool,
}

impl WeekSignin {
    fn new(week: NaiveDate) -> Self {
        Self {
            week,
            days: vec![],
            rewarded1: false,
            rewarded3: false,
            rewarded7: false,
        }
    }

    fn record(&mut self, day: NaiveDate) -> Option<u8> {
        // Sign-in only credits dates strictly after the last one.
        self.days.push(day);
        let (milestone, rewarded) = match self.days.len() {
            1 => (1, &mut self.rewarded1),
            3 => (3, &mut self.rewarded3),
            7 => (7, &mut self.rewarded7),
            _ => return None,
        };
        if std::mem::replace(rewarded, true) {
            None
        } else {
            Some(milestone)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuestSlot {
    pub id: QuestId,
    pub progress: u8,
    pub claimed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quests {
    pub day: NaiveDate,
    pub slots: [QuestSlot; 3],
}

impl Quests {
    fn new(day: NaiveDate, previous: Option<&Self>, rng: &mut impl FnMut() -> f64) -> Self {
        use QuestId::*;
        let pool = [Messages5, Success1, Pat3, Tool3, Feed1];
        let mut candidates = pool.to_vec();
        if let Some(yesterday) = previous.filter(|q| Some(q.day) == day.pred_opt()) {
            candidates.retain(|id| !yesterday.slots.iter().any(|s| s.id == *id));
            if candidates.len() < 2 {
                candidates = pool.to_vec();
            }
        }
        let mut draw = || candidates.remove((rng() * candidates.len() as f64).floor() as usize);
        let slots = [Signin1, draw(), draw()].map(|id| QuestSlot {
            id,
            progress: 0,
            claimed: false,
        });
        Self { day, slots }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RewardedRounds {
    pub day: NaiveDate,
    pub count: u8,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToolsByCategory {
    pub read: u64,
    pub code_edit: u64,
    pub search: u64,
    pub shell: u64,
    pub test: u64,
    pub mcp: u64,
    pub subagent: u64,
    pub other: u64,
}

impl ToolsByCategory {
    fn increment(&mut self, category: ToolCategory) {
        let counter = match category {
            ToolCategory::Read => &mut self.read,
            ToolCategory::CodeEdit => &mut self.code_edit,
            ToolCategory::Search => &mut self.search,
            ToolCategory::Shell => &mut self.shell,
            ToolCategory::Test => &mut self.test,
            ToolCategory::Mcp => &mut self.mcp,
            ToolCategory::Subagent => &mut self.subagent,
            ToolCategory::Other => &mut self.other,
        };
        increment(counter);
    }

    fn total(&self) -> u64 {
        [
            self.read,
            self.code_edit,
            self.search,
            self.shell,
            self.test,
            self.mcp,
            self.subagent,
            self.other,
        ]
        .into_iter()
        .fold(0, u64::saturating_add)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UnlockedAchievement {
    pub id: AchievementId,
    pub at_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JournalKind {
    Achievement,
    Levelup,
    Signin,
    Quest,
    Weekly,
    Recovery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JournalEntry {
    pub at_ms: u64,
    pub kind: JournalKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achievement_id: Option<AchievementId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quest_id: Option<QuestId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub milestone: Option<u8>,
}

impl JournalEntry {
    fn new(at_ms: u64, kind: JournalKind) -> Self {
        Self {
            at_ms,
            kind,
            achievement_id: None,
            level: None,
            quest_id: None,
            milestone: None,
        }
    }

    fn valid(self) -> bool {
        use JournalKind::*;
        valid_timestamp(self.at_ms)
            && matches!(
                (
                    self.kind,
                    self.achievement_id,
                    self.level,
                    self.quest_id,
                    self.milestone
                ),
                (Achievement, Some(_), None, None, None)
                    | (Levelup, None, Some(2..=21), None, None)
                    | (Quest, None, None, Some(_), None)
                    | (Weekly, None, None, None, Some(1 | 3 | 7))
                    | (Signin | Recovery, None, None, None, None)
            )
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GrowthData {
    pub schema_version: u8,
    pub mood: u8,
    pub affinity: u16,
    pub satiety: f64,
    pub level: u16,
    pub last_signin: Option<NaiveDate>,
    pub signin_streak: u64,
    pub week: WeekSignin,
    pub quests: Quests,
    pub last_egg_day: Option<NaiveDate>,
    pub achievements: Vec<UnlockedAchievement>,
    pub pats: u64,
    pub feeds: u64,
    pub prompts: u64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub keyword_count: u64,
    pub tools_by_category: ToolsByCategory,
    pub code_edits: u64,
    pub successes: u64,
    pub failures: u64,
    pub night_tools: u64,
    pub games_played: BTreeMap<Game, u64>,
    pub games_won: BTreeMap<Game, u64>,
    pub games_combo_max: BTreeMap<Game, u8>,
    pub games_memory_perfect: u64,
    pub best_scores: BTreeMap<Game, u16>,
    pub journal: Vec<JournalEntry>,
    pub first_seen: u64,
    pub companion_ms: u64,
    pub rewarded_rounds: RewardedRounds,
    pub nickname: String,
}

fn valid_timestamp(ms: u64) -> bool {
    i64::try_from(ms)
        .ok()
        .and_then(DateTime::from_timestamp_millis)
        .is_some()
}

fn valid_day(day: NaiveDate) -> bool {
    (0..=9999).contains(&day.year())
}

fn monday(day: NaiveDate) -> NaiveDate {
    day - Days::new(day.weekday().num_days_from_monday().into())
}

fn level_for(affinity: u16) -> u16 {
    affinity / 500 + 1
}

fn increment(counter: &mut u64) {
    *counter = counter.saturating_add(1);
}

fn checked_nickname(nickname: &str) -> Result<&str, &'static str> {
    let trimmed = nickname.trim();
    if trimmed.chars().count() > 24
        || nickname.chars().any(|c| {
            c.is_control() || matches!(c, '\u{061c}' | '\u{200e}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        Err("invalid nickname")
    } else {
        Ok(trimmed)
    }
}

fn is_zero(value: &u64) -> bool {
    *value == 0
}

impl GrowthData {
    /// `now` comes from the runtime clock, and `rng` must sample in `[0, 1)`.
    pub fn new(now: GrowthTime, rng: &mut impl FnMut() -> f64) -> Self {
        Self {
            schema_version: 1,
            mood: 70,
            affinity: 0,
            satiety: 80.0,
            level: 1,
            last_signin: None,
            signin_streak: 0,
            week: WeekSignin::new(monday(now.day)),
            quests: Quests::new(now.day, None, rng),
            last_egg_day: None,
            achievements: vec![],
            pats: 0,
            feeds: 0,
            prompts: 0,
            keyword_count: 0,
            tools_by_category: ToolsByCategory::default(),
            code_edits: 0,
            successes: 0,
            failures: 0,
            night_tools: 0,
            games_played: BTreeMap::new(),
            games_won: BTreeMap::new(),
            games_combo_max: BTreeMap::new(),
            games_memory_perfect: 0,
            best_scores: BTreeMap::new(),
            journal: vec![],
            first_seen: now.unix_ms,
            companion_ms: 0,
            rewarded_rounds: RewardedRounds {
                day: now.day,
                count: 0,
            },
            nickname: String::new(),
        }
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if self.schema_version != 1 {
            return Err("unsupported growth schema version");
        }
        if self.mood > 100
            || self.affinity > MAX_AFFINITY
            || !(0.0..=100.0).contains(&self.satiety)
            || self.level != level_for(self.affinity)
            || !valid_timestamp(self.first_seen)
        {
            return Err("invalid growth stats");
        }
        if checked_nickname(&self.nickname)? != self.nickname {
            return Err("nickname is not trimmed");
        }
        self.validate_calendar()?;
        if self.night_tools > self.tools_by_category.total()
            || self.code_edits
                != self
                    .tools_by_category
                    .code_edit
                    .saturating_add(self.tools_by_category.shell)
        {
            return Err("inconsistent tool counts");
        }
        for game in Game::ALL {
            if self.wins(game) > self.plays(game)
                || self.combo(game) > game.combo_cap()
                || self.best(game) > game.score_max()
            {
                return Err("invalid game records");
            }
        }
        if self.games_memory_perfect > self.wins(Game::Memory) {
            return Err("invalid perfect round count");
        }
        let mut ids = HashSet::new();
        if self
            .achievements
            .iter()
            .any(|a| !valid_timestamp(a.at_ms) || !ids.insert(a.id))
        {
            return Err("invalid achievement entries");
        }
        if self.journal.len() > MAX_JOURNAL || self.journal.iter().any(|e| !e.valid()) {
            return Err("invalid growth journal");
        }
        Ok(())
    }

    fn validate_calendar(&self) -> Result<(), &'static str> {
        let day = self.quests.day;
        let week = &self.week;
        if !valid_day(day)
            || !valid_day(week.week)
            || week.week.weekday() != Weekday::Mon
            || week.week != monday(day)
            || self.rewarded_rounds.day != day
            || self.rewarded_rounds.count > DAILY_ROUNDS
            || self.last_egg_day.is_some_and(|d| !valid_day(d) || d > day)
        {
            return Err("invalid growth calendar");
        }
        let n = week.days.len();
        if n > 7
            || week.days.windows(2).any(|d| d[0] >= d[1])
            || week
                .days
                .iter()
                .any(|&d| !valid_day(d) || d < week.week || d > day)
            || (week.rewarded1, week.rewarded3, week.rewarded7) != (n >= 1, n >= 3, n >= 7)
            || self.last_signin.is_some_and(|d| !valid_day(d) || d > day)
            || self.last_signin.is_some() != (self.signin_streak > 0)
            || self.last_signin.filter(|d| *d >= week.week) != week.days.last().copied()
        {
            return Err("invalid sign-in calendar");
        }
        let [signin, first, second] = self.quests.slots;
        if signin.id != QuestId::Signin1
            || signin.id == first.id
            || signin.id == second.id
            || first.id == second.id
            || self.quests.slots.iter().any(|s| {
                let target = quest_target(s.id);
                s.progress > target || (s.claimed && s.progress != target)
            })
        {
            return Err("invalid quest slots");
        }
        Ok(())
    }

    pub fn set_nickname(&mut self, nickname: &str) -> Result<(), &'static str> {
        self.nickname = checked_nickname(nickname)?.to_owned();
        Ok(())
    }

    pub fn record_recovery(&mut self, unix_ms: u64) {
        if valid_timestamp(unix_ms) {
            self.push_journal(JournalEntry::new(unix_ms, JournalKind::Recovery));
        }
    }

    fn push_journal(&mut self, entry: JournalEntry) {
        self.journal.push(entry);
        if self.journal.len() > MAX_JOURNAL {
            self.journal.remove(0);
        }
    }

    fn delta(&mut self, mood: i16, affinity: u16, satiety: f64) {
        self.mood = (i16::from(self.mood) + mood).clamp(0, 100) as u8;
        self.affinity = self.affinity.saturating_add(affinity).min(MAX_AFFINITY);
        self.satiety = (self.satiety + satiety).clamp(0.0, 100.0);
        self.level = level_for(self.affinity);
    }

    fn progress(&mut self, id: QuestId, today: bool) {
        if today {
            if let Some(slot) = self.quests.slots.iter_mut().find(|slot| slot.id == id) {
                slot.progress = slot.progress.saturating_add(1).min(quest_target(id));
            }
        }
    }

    fn refresh(&mut self, day: NaiveDate, rng: &mut impl FnMut() -> f64) -> bool {
        // The last observed calendar day is the high-water mark for daily credit.
        if day > self.quests.day {
            self.quests = Quests::new(day, Some(&self.quests), rng);
            self.rewarded_rounds = RewardedRounds { day, count: 0 };
            let monday = monday(day);
            if monday > self.week.week {
                self.week = WeekSignin::new(monday);
            }
        }
        day == self.quests.day
    }

    fn signin(&mut self, now: GrowthTime, change: &mut GrowthChange) {
        if self.last_signin.is_some_and(|last| last >= now.day) {
            return;
        }
        self.signin_streak = match self.last_signin {
            Some(last) if Some(last) == now.day.pred_opt() => self.signin_streak.saturating_add(1),
            _ => 1,
        };
        self.last_signin = Some(now.day);
        self.progress(QuestId::Signin1, true);
        self.delta(5, 0, 0.0);
        change.cues.push(GrowthCue::Signin);
        self.push_journal(JournalEntry::new(now.unix_ms, JournalKind::Signin));
        if let Some(milestone) = self.week.record(now.day) {
            self.delta(5, 30, 0.0);
            self.push_journal(JournalEntry {
                milestone: Some(milestone),
                ..JournalEntry::new(now.unix_ms, JournalKind::Weekly)
            });
        }
    }

    fn claim(
        &mut self,
        id: QuestId,
        now: GrowthTime,
        change: &mut GrowthChange,
    ) -> Result<(), &'static str> {
        let slot = self
            .quests
            .slots
            .iter_mut()
            .find(|s| s.id == id && !s.claimed && s.progress == quest_target(id))
            .ok_or("quest is not claimable")?;
        slot.claimed = true;
        self.delta(2, 8, 0.0);
        if self.quests.slots.iter().all(|s| s.claimed) {
            self.delta(5, 20, 0.0);
        }
        change.cues.push(GrowthCue::Quest);
        self.push_journal(JournalEntry {
            quest_id: Some(id),
            ..JournalEntry::new(now.unix_ms, JournalKind::Quest)
        });
        Ok(())
    }

    fn plays(&self, game: Game) -> u64 {
        self.games_played.get(&game).copied().unwrap_or_default()
    }

    fn wins(&self, game: Game) -> u64 {
        self.games_won.get(&game).copied().unwrap_or_default()
    }

    fn combo(&self, game: Game) -> u8 {
        self.games_combo_max.get(&game).copied().unwrap_or_default()
    }

    fn best(&self, game: Game) -> u16 {
        self.best_scores.get(&game).copied().unwrap_or_default()
    }

    fn finish_round(
        &mut self,
        result: GameResult,
        grade: Grade,
        today: bool,
        change: &mut GrowthChange,
    ) -> bool {
        let (game, score, combo) = result.summary();
        let best = match game {
            Game::Memory => self.best(game),
            _ => self.best(Game::Bubble).max(self.best(Game::Catch)),
        };
        let record = score > best;
        increment(self.games_played.entry(game).or_default());
        if grade == Grade::Win {
            increment(self.games_won.entry(game).or_default());
            if matches!(result, GameResult::Memory { moves: 8, .. }) {
                increment(&mut self.games_memory_perfect);
            }
        }
        self.games_combo_max
            .insert(game, combo.max(self.combo(game)));
        self.best_scores.insert(game, score.max(self.best(game)));
        let (cue, mood, affinity) = match grade {
            Grade::Win => (GrowthCue::GameWin, 8, 12),
            Grade::Draw => (GrowthCue::GameDraw, 2, 3),
            Grade::Lose => (GrowthCue::GameLose, -3, 0),
        };
        change.cues.push(cue);
        if today && self.rewarded_rounds.count < DAILY_ROUNDS {
            self.rewarded_rounds.count += 1;
            self.delta(mood, affinity, 0.0);
            if record {
                self.delta(0, 5, 0.0);
            }
        }
        record && game != Game::Memory
    }

    /// Apply a trusted event or maintain the calendar with a zero-duration tick.
    /// Refresh also happens before evaluating a potentially stale claim.
    pub fn apply(
        &mut self,
        action: GrowthAction,
        now: GrowthTime,
        rng: &mut impl FnMut() -> f64,
    ) -> Result<GrowthChange, &'static str> {
        use GrowthAction::*;
        if !valid_timestamp(now.unix_ms) || !valid_day(now.day) || now.hour > 23 {
            return Err("invalid growth time");
        }
        let game_grade = match action {
            GameResult(result) => Some(grade_result(&result)?),
            _ => None,
        };
        let today = self.refresh(now.day, rng);
        let mut change = GrowthChange::default();
        let mut trigger = AchievementTrigger::None;
        let old_level = self.level;
        match action {
            Pat(PatZone::Head) => {
                self.delta(4, 2, 0.0);
                increment(&mut self.pats);
                self.progress(QuestId::Pat3, today);
            }
            Pat(PatZone::Belly) => self.delta(3, 2, 0.0),
            Pat(PatZone::Tail) => self.delta(2, 3, 0.0),
            Feed => {
                self.delta(3, 5, 30.0);
                increment(&mut self.feeds);
                self.progress(QuestId::Feed1, today);
            }
            Poke => self.delta(-6, 0, 0.0),
            Praise => self.delta(5, 8, 0.0),
            Burst { has_egg } => {
                self.delta(10, 10, 0.0);
                trigger = AchievementTrigger::Burst;
                if today && has_egg && self.level >= 7 && self.last_egg_day != Some(now.day) {
                    self.last_egg_day = Some(now.day);
                    change.cues.push(GrowthCue::Egg);
                }
            }
            Drag => (),
            Dock => trigger = AchievementTrigger::Dock,
            Prompt | KeywordPrompt { .. } => {
                if let KeywordPrompt { thanks } = action {
                    increment(&mut self.keyword_count);
                    if thanks {
                        self.delta(6, 20, 0.0);
                    }
                    trigger = AchievementTrigger::Keyword { thanks };
                }
                increment(&mut self.prompts);
                self.progress(QuestId::Messages5, today);
            }
            Tool(category) => {
                self.tools_by_category.increment(category);
                if matches!(category, ToolCategory::CodeEdit | ToolCategory::Shell) {
                    increment(&mut self.code_edits);
                }
                if now.is_night() {
                    increment(&mut self.night_tools);
                }
                self.progress(QuestId::Tool3, today);
            }
            Success => {
                self.delta(3, 0, 0.0);
                increment(&mut self.successes);
                self.progress(QuestId::Success1, today);
            }
            Failure => {
                self.delta(-5, 0, 0.0);
                increment(&mut self.failures);
            }
            Signin if today => self.signin(now, &mut change),
            Signin => (),
            Claim { day, id } => {
                if !today || day != now.day {
                    return Err("stale quest day");
                }
                self.claim(id, now, &mut change)?;
            }
            GameResult(result) => {
                if self.finish_round(
                    result,
                    game_grade.expect("grade checked before refresh"),
                    today,
                    &mut change,
                ) {
                    trigger = AchievementTrigger::ArcadeRecord;
                }
            }
            Tick {
                running_ms,
                visible_ms,
            } => {
                self.delta(0, 0, -(running_ms as f64 / 60_000.0 * 0.15));
                self.companion_ms = self.companion_ms.saturating_add(visible_ms);
            }
            Comeback => trigger = AchievementTrigger::Comeback,
        }
        if self.level > old_level {
            change.cues.push(GrowthCue::Levelup);
            self.push_journal(JournalEntry {
                level: Some(self.level),
                ..JournalEntry::new(now.unix_ms, JournalKind::Levelup)
            });
        }
        let night_interaction = matches!(
            action,
            Pat(_) | Feed | Poke | Praise | Burst { .. } | Drag | Dock
        );
        for def in ACHIEVEMENTS {
            let context = if def.id == AchievementId::NightOwl && night_interaction {
                AchievementTrigger::NightInteraction
            } else {
                trigger
            };
            if !self.achievements.iter().any(|a| a.id == def.id)
                && achievement_eligible(def.id, self, now, context)
            {
                self.achievements.push(UnlockedAchievement {
                    id: def.id,
                    at_ms: now.unix_ms,
                });
                self.push_journal(JournalEntry {
                    achievement_id: Some(def.id),
                    ..JournalEntry::new(now.unix_ms, JournalKind::Achievement)
                });
                change.newly_unlocked.push(def.id);
            }
        }
        if !change.newly_unlocked.is_empty() {
            change.cues.push(GrowthCue::Achievement);
        }
        Ok(change)
    }
}
