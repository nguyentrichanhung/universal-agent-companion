use super::{portable, store::GrowthStore};
use chrono::{Local, TimeZone, Timelike};
use serde::Serialize;
use std::{collections::HashSet, path::Path};
use u2ac_character_pack::{manifest::MenuGrowth, PackView};
use u2ac_companion_core::growth::{
    grade_result, mood_tier, quest_target, AchievementId, Game, GameResult, Grade, GrowthAction,
    GrowthChange, GrowthCue, GrowthData, GrowthTime, JournalKind, MoodTier, PatZone, QuestId,
    Quests, WeekSignin, ACHIEVEMENTS,
};
use u2ac_event_protocol::{
    event::{AgentEvent, EventKind, Keyword, ToolCategory},
    presentation::PresentationState,
};
use uuid::Uuid;

const COOLDOWN_MS: u64 = 2_000;
const MAX_SAVE_CODE_BYTES: usize = 64 * 1024;
const SAVE_ERROR: &str = "Không lưu được dữ liệu trưởng thành";
const BAD_INTERACTION: &str = "Tương tác không hợp lệ";
const BAD_ROUND: &str = "Ván chơi hoặc kết quả không hợp lệ";
const BAD_IMPORT: &str = "Mã lưu hoặc phiên nhập không hợp lệ";

pub fn local_time() -> GrowthTime {
    from_local(Local::now())
}

fn from_local(now: chrono::DateTime<Local>) -> GrowthTime {
    GrowthTime {
        unix_ms: now.timestamp_millis().max(0) as u64,
        day: now.date_naive(),
        hour: now.hour() as u8,
    }
}

pub fn receipt_time(wall: GrowthTime, monotonic_ms: u64, received_ms: u64) -> GrowthTime {
    let unix_ms = if received_ms <= monotonic_ms {
        wall.unix_ms.saturating_sub(monotonic_ms - received_ms)
    } else {
        wall.unix_ms.saturating_add(received_ms - monotonic_ms)
    };
    Local
        .timestamp_millis_opt(unix_ms as i64)
        .single()
        .map_or(wall, from_local)
}

fn random_fraction() -> f64 {
    let id = Uuid::new_v4();
    let bytes = id.as_bytes();
    f64::from(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])) / 4_294_967_296.0
}

#[derive(Clone, PartialEq, Serialize)]
pub struct GrowthSummary {
    pub seq: u64,
    pub epoch: u64,
    pub pack_generation: u64,
    pub mood: u8,
    pub mood_tier: MoodTier,
    pub affinity: u16,
    pub satiety: f64,
    pub level: u16,
    pub nickname: String,
    pub newly_unlocked: Vec<AchievementId>,
    pub cues: Vec<GrowthCue>,
}

#[derive(Serialize)]
pub struct InteractionAck {
    pub egg: bool,
}

#[derive(Serialize)]
pub struct NotebookView {
    growth: GrowthSummary,
    display_name: String,
    title: Option<String>,
    portrait_url: Option<String>,
    companion_ms: u64,
    week: WeekSignin,
    quests: NotebookQuests,
    achievements: Vec<NotebookAchievement>,
    journal: Vec<NotebookJournalEntry>,
    recovered: bool,
    rewarded_rounds_left: u8,
    memory_faces: Vec<MemoryFace>,
    reduced_motion: bool,
}

#[derive(Serialize)]
struct NotebookQuests {
    day: chrono::NaiveDate,
    slots: [NotebookQuest; 3],
}

#[derive(Serialize)]
struct NotebookQuest {
    id: QuestId,
    label: &'static str,
    target: u8,
    progress: u8,
    claimed: bool,
}

#[derive(Serialize)]
struct NotebookAchievement {
    id: AchievementId,
    title: &'static str,
    description: String,
    unlocked_at_ms: Option<u64>,
}

#[derive(Serialize)]
struct NotebookJournalEntry {
    at_ms: u64,
    text: String,
}

#[derive(Serialize)]
struct MemoryFace {
    id: String,
    url: String,
}

#[derive(Serialize)]
pub struct GameAck {
    pub grade: Grade,
    pub rewarded: bool,
}

#[derive(Serialize)]
pub struct ImportPreview {
    pub token: String,
    pub level: u16,
    pub achievement_count: usize,
    pub first_seen: u64,
}

struct Round {
    id: Uuid,
    game: Game,
    pack_id: Option<String>,
    started_ms: u64,
}

// The other notebook-only fields update through cues/epoch (journal and
// achievements) or the existing pack/prefs streams, not this invalidation key.
#[derive(PartialEq, Eq)]
struct NotebookProgress {
    quests: Quests,
    week: WeekSignin,
    companion_ms: u64,
    rewarded_rounds_left: u8,
}

impl NotebookProgress {
    fn from_data(data: &GrowthData) -> Self {
        Self {
            quests: data.quests.clone(),
            week: data.week.clone(),
            companion_ms: data.companion_ms,
            rewarded_rounds_left: 3_u8.saturating_sub(data.rewarded_rounds.count),
        }
    }
}

pub struct GrowthService {
    store: GrowthStore,
    credited: HashSet<Uuid>,
    prompt_topics: bool,
    feature_changed: bool,
    cooldowns: [Option<u64>; 9],
    dock_ready_ms: Option<u64>,
    high_idle_ms: Option<u64>,
    advanced_ms: u64,
    avatar_visible: bool,
    round: Option<Round>,
    staged: Option<(Uuid, GrowthData)>,
    pending: GrowthChange,
    published: GrowthSummary,
    published_notebook: NotebookProgress,
    epoch: u64,
    pack_generation: u64,
    pub save_warning: bool,
    pub exiting: bool,
}

impl GrowthService {
    pub fn open(dir: Option<&Path>, now: GrowthTime, monotonic_ms: u64) -> Self {
        Self::with_store(
            GrowthStore::open(dir, now, &mut random_fraction),
            now,
            monotonic_ms,
        )
    }

    pub fn open_app_data(dir: Option<&Path>, now: GrowthTime, monotonic_ms: u64) -> Self {
        Self::with_store(
            GrowthStore::open_app_data(dir, now, &mut random_fraction),
            now,
            monotonic_ms,
        )
    }

    fn with_store(mut store: GrowthStore, now: GrowthTime, monotonic_ms: u64) -> Self {
        // Refresh stale calendar entries on startup without counting time away.
        if store.data().quests.day < now.day {
            let _ = store.data_mut().apply(
                GrowthAction::Tick {
                    running_ms: 0,
                    visible_ms: 0,
                },
                now,
                &mut random_fraction,
            );
        }
        let published = projection(store.data(), 0, 0, 0);
        let published_notebook = NotebookProgress::from_data(store.data());
        let save_warning = store.take_write_warning();
        Self {
            store,
            credited: HashSet::new(),
            prompt_topics: false,
            feature_changed: false,
            cooldowns: [None; 9],
            dock_ready_ms: None,
            high_idle_ms: None,
            advanced_ms: monotonic_ms,
            avatar_visible: false,
            round: None,
            staged: None,
            pending: GrowthChange::default(),
            published,
            published_notebook,
            epoch: 0,
            pack_generation: 0,
            save_warning,
            exiting: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn data(&self) -> &GrowthData {
        self.store.data()
    }

    fn apply(&mut self, action: GrowthAction, now: GrowthTime) -> Result<bool, &'static str> {
        let change = self
            .store
            .data_mut()
            .apply(action, now, &mut random_fraction)?;
        let egg = change.cues.contains(&GrowthCue::Egg);
        self.pending.newly_unlocked.extend(change.newly_unlocked);
        for cue in change.cues {
            self.queue_cue(cue);
        }
        Ok(egg)
    }

    fn queue_cue(&mut self, cue: GrowthCue) {
        if !self.pending.cues.contains(&cue) {
            self.pending.cues.push(cue);
        }
    }

    pub fn set_prompt_topics(&mut self, enabled: bool) {
        if self.prompt_topics != enabled {
            self.prompt_topics = enabled;
            self.feature_changed = true;
            if !enabled {
                hide_keyword_unlocks(&mut self.pending.newly_unlocked, &mut self.pending.cues);
            }
        }
    }

    pub fn filter_outdated_update(&self, update: &mut GrowthSummary, stale: bool) {
        if stale || !self.prompt_topics {
            hide_keyword_unlocks(&mut update.newly_unlocked, &mut update.cues);
        }
    }

    pub fn on_accepted(&mut self, event: &AgentEvent, now: GrowthTime) {
        let action = match event.event {
            EventKind::TurnStarted if self.prompt_topics && !event.payload.keywords.is_empty() => {
                GrowthAction::KeywordPrompt {
                    thanks: event.payload.keywords.contains(&Keyword::Thanks),
                }
            }
            EventKind::TurnStarted => GrowthAction::Prompt,
            EventKind::ToolStarted => {
                GrowthAction::Tool(event.payload.tool_category.unwrap_or(ToolCategory::Other))
            }
            EventKind::TurnCompleted => GrowthAction::Success,
            EventKind::TurnFailed => GrowthAction::Failure,
            _ => return,
        };
        if let Ok(id) = Uuid::parse_str(&event.event_id) {
            if self.credited.insert(id) {
                let _ = self.apply(action, now);
            }
        }
    }

    pub fn advance(&mut self, now: GrowthTime, monotonic_ms: u64, avatar_visible: bool) {
        let elapsed = monotonic_ms.saturating_sub(self.advanced_ms);
        if elapsed < 1_000 && self.avatar_visible == avatar_visible {
            return;
        }
        let visible_ms = if self.avatar_visible { elapsed } else { 0 };
        self.advanced_ms = self.advanced_ms.max(monotonic_ms);
        self.avatar_visible = avatar_visible;
        let _ = self.apply(
            GrowthAction::Tick {
                running_ms: elapsed,
                visible_ms,
            },
            now,
        );
    }

    pub fn observe_idle(&mut self, observed_ms: Option<u64>, monotonic_ms: u64, now: GrowthTime) {
        let prior = self.high_idle_ms.take();
        match observed_ms {
            Some(ms) if ms >= 7_200_000 => self.high_idle_ms = Some(monotonic_ms),
            Some(ms)
                if ms < 10_000
                    && prior.is_some_and(|high| {
                        (high..=high.saturating_add(20_000)).contains(&monotonic_ms)
                    }) =>
            {
                let _ = self.apply(GrowthAction::Comeback, now);
            }
            _ => (),
        }
    }

    pub fn arm_dock(&mut self, monotonic_ms: u64) {
        self.dock_ready_ms = Some(monotonic_ms);
    }

    pub fn invalidate_dock(&mut self) {
        self.dock_ready_ms = None;
    }

    pub fn interaction(
        &mut self,
        kind: &str,
        pack: Option<&PackView>,
        now: GrowthTime,
        monotonic_ms: u64,
    ) -> Result<InteractionAck, &'static str> {
        let (slot, action) = if let Some(zone) = kind.strip_prefix("click.") {
            if zone != "head"
                && !pack.is_some_and(|p| p.interactions.zones.iter().any(|z| z.id == zone))
            {
                return Err(BAD_INTERACTION);
            }
            self.signin(now)?;
            match zone {
                "belly" => (1, GrowthAction::Pat(PatZone::Belly)),
                "tail" => (2, GrowthAction::Pat(PatZone::Tail)),
                _ => (0, GrowthAction::Pat(PatZone::Head)),
            }
        } else if let Some(menu) = kind.strip_prefix("menu.") {
            let (slot, action, declared) = match menu {
                "feed" => (3, GrowthAction::Feed, MenuGrowth::Feed),
                "poke" => (4, GrowthAction::Poke, MenuGrowth::Poke),
                "praise" => (5, GrowthAction::Praise, MenuGrowth::Praise),
                _ => return Err(BAD_INTERACTION),
            };
            if !pack.is_some_and(|p| {
                p.interactions
                    .menu
                    .iter()
                    .any(|item| item.growth == Some(declared))
            }) {
                return Err(BAD_INTERACTION);
            }
            (slot, action)
        } else {
            match kind {
                "burst" => (
                    6,
                    GrowthAction::Burst {
                        has_egg: pack.is_some_and(|p| p.interactions.bond.lv7.is_some()),
                    },
                ),
                "drag" => (7, GrowthAction::Drag),
                "dock" => {
                    if !self
                        .dock_ready_ms
                        .take()
                        .is_some_and(|at| monotonic_ms.saturating_sub(at) < COOLDOWN_MS)
                    {
                        return Err(BAD_INTERACTION);
                    }
                    (8, GrowthAction::Dock)
                }
                _ => return Err(BAD_INTERACTION),
            }
        };
        if self.cooldowns[slot].is_some_and(|last| monotonic_ms.saturating_sub(last) < COOLDOWN_MS)
        {
            return Ok(InteractionAck { egg: false });
        }
        let egg = self.apply(action, now).map_err(|_| BAD_INTERACTION)?;
        self.cooldowns[slot] = Some(monotonic_ms);
        Ok(InteractionAck { egg })
    }

    pub fn signin(&mut self, now: GrowthTime) -> Result<(), &'static str> {
        self.apply(GrowthAction::Signin, now)
            .map(|_| ())
            .map_err(|_| "Không điểm danh được")
    }

    pub fn claim_quest(
        &mut self,
        day: chrono::NaiveDate,
        id: QuestId,
        now: GrowthTime,
    ) -> Result<(), &'static str> {
        self.apply(GrowthAction::Claim { day, id }, now)
            .map(|_| ())
            .map_err(|_| "Chưa thể nhận thưởng nhiệm vụ này")
    }

    pub fn set_nickname(&mut self, nickname: &str) -> Result<(), &'static str> {
        self.store
            .data_mut()
            .set_nickname(nickname)
            .map_err(|_| "Tên riêng không hợp lệ (tối đa 24 ký tự)")
    }

    pub fn start_game(
        &mut self,
        game: Game,
        pack: Option<&PackView>,
        monotonic_ms: u64,
    ) -> Result<Uuid, &'static str> {
        if game == Game::Memory && memory_faces(pack).len() < 8 {
            return Err("Gói nhân vật chưa hỗ trợ Lật hình");
        }
        let id = Uuid::new_v4();
        self.round = Some(Round {
            id,
            game,
            pack_id: pack.map(|p| p.id.clone()),
            started_ms: monotonic_ms,
        });
        self.queue_cue(GrowthCue::GameStart);
        Ok(id)
    }

    pub fn finish_game(
        &mut self,
        id: Uuid,
        result: GameResult,
        pack: Option<&PackView>,
        now: GrowthTime,
        monotonic_ms: u64,
    ) -> Result<GameAck, &'static str> {
        let grade = grade_result(&result).map_err(|_| BAD_ROUND)?;
        let (game, min_ms) = match result {
            GameResult::Bubble { .. } => (Game::Bubble, 30_000),
            GameResult::Catch { .. } => (Game::Catch, 30_000),
            GameResult::Memory { remaining_ms, .. } => {
                (Game::Memory, 60_000 - u64::from(remaining_ms))
            }
        };
        if !self.round.as_ref().is_some_and(|round| {
            round.id == id
                && round.game == game
                && round.pack_id.as_deref() == pack.map(|p| p.id.as_str())
                && monotonic_ms.saturating_sub(round.started_ms) >= min_ms
        }) {
            return Err(BAD_ROUND);
        }
        self.round = None;
        let before = self.store.data().rewarded_rounds;
        self.apply(GrowthAction::GameResult(result), now)
            .map_err(|_| BAD_ROUND)?;
        let after = self.store.data().rewarded_rounds;
        Ok(GameAck {
            grade,
            rewarded: before != after,
        })
    }

    pub fn close_notebook(&mut self) {
        self.round = None;
        self.staged = None;
    }

    pub fn pack_changed(&mut self) {
        // The native pack object can change even when its ID is unchanged.
        self.pack_generation += 1;
        self.pending = GrowthChange::default();
        self.round = None;
        self.invalidate_dock();
    }

    pub fn export(&self) -> Result<String, &'static str> {
        let code = portable::encode(self.store.data()).map_err(|_| "Không xuất được mã lưu")?;
        if code.len() > MAX_SAVE_CODE_BYTES {
            return Err("Mã lưu vượt quá 64 KiB");
        }
        Ok(code)
    }

    pub fn preview_import(&mut self, code: &str) -> Result<ImportPreview, &'static str> {
        self.staged = None;
        if code.len() > MAX_SAVE_CODE_BYTES {
            return Err("Mã lưu vượt quá 64 KiB");
        }
        let candidate = portable::decode(code).map_err(|_| BAD_IMPORT)?;
        let token = Uuid::new_v4();
        let preview = ImportPreview {
            token: token.to_string(),
            level: candidate.level,
            achievement_count: candidate
                .achievements
                .iter()
                .filter(|a| self.prompt_topics || !keyword_achievement(a.id))
                .count(),
            first_seen: candidate.first_seen,
        };
        self.staged = Some((token, candidate));
        Ok(preview)
    }

    pub fn confirm_import(
        &mut self,
        token: Uuid,
        now: GrowthTime,
        monotonic_ms: u64,
    ) -> Result<(), &'static str> {
        if !self
            .staged
            .as_ref()
            .is_some_and(|(staged, _)| *staged == token)
        {
            return Err(BAD_IMPORT);
        }
        let (_, candidate) = self.staged.take().expect("matched staging token");
        self.replace(candidate, now, monotonic_ms, true)
    }

    pub fn reset(&mut self, now: GrowthTime, monotonic_ms: u64) -> Result<(), &'static str> {
        self.replace(
            GrowthData::new(now, &mut random_fraction),
            now,
            monotonic_ms,
            false,
        )
    }

    fn replace(
        &mut self,
        next: GrowthData,
        now: GrowthTime,
        monotonic_ms: u64,
        backup: bool,
    ) -> Result<(), &'static str> {
        let changes_data = self.store.data() != &next;
        let result = self.store.replace(next.clone(), now, monotonic_ms, backup);
        // Task 4 retains the renamed state in RAM if the final directory sync fails.
        if result.is_ok() || (changes_data && self.store.data() == &next) {
            self.close_notebook();
            self.invalidate_dock();
            self.high_idle_ms = None;
            self.pending = GrowthChange::default();
            self.advanced_ms = monotonic_ms;
            self.epoch = self.epoch.saturating_add(1);
        }
        result.map_err(|_| SAVE_ERROR)
    }

    pub fn flush(&mut self, monotonic_ms: u64, force: bool) {
        let _ = self.store.flush(monotonic_ms, force);
        self.save_warning |= self.store.take_write_warning();
    }

    pub fn summary(&self) -> GrowthSummary {
        projection(
            self.store.data(),
            self.published.seq,
            self.epoch,
            self.pack_generation,
        )
    }

    pub fn is_current_publication(&self, update: &GrowthSummary) -> bool {
        update.epoch == self.epoch && update.pack_generation == self.pack_generation
    }

    pub fn take_update(&mut self, notebook_open: bool) -> Option<GrowthSummary> {
        let mut next = self.summary();
        let notebook = notebook_open.then(|| NotebookProgress::from_data(self.store.data()));
        // Without the notebook, satiety only affects strict comparisons with integer thresholds.
        let satiety = next.satiety;
        if !notebook_open && satiety.floor() == self.published.satiety.floor() {
            next.satiety = self.published.satiety;
        }
        if !std::mem::take(&mut self.feature_changed)
            && self.published == next
            && notebook
                .as_ref()
                .is_none_or(|progress| *progress == self.published_notebook)
            && self.pending == GrowthChange::default()
        {
            return None;
        }
        next.satiety = satiety;
        next.seq = next.seq.saturating_add(1);
        self.published = next.clone();
        if let Some(progress) = notebook {
            self.published_notebook = progress;
        }
        let mut pending = std::mem::take(&mut self.pending);
        let mut distinct = HashSet::new();
        pending.newly_unlocked.retain(|id| distinct.insert(*id));
        next.newly_unlocked = pending.newly_unlocked;
        next.cues = pending.cues;
        Some(next)
    }

    pub fn notebook_view(&self, pack: Option<&PackView>, reduced_motion: bool) -> NotebookView {
        let data = self.store.data();
        let growth = self.summary();
        let display_name = pack.map_or("Nhân vật", |p| {
            p.display_name.as_deref().unwrap_or(&p.name)
        });
        let title = pack
            .and_then(|p| p.interactions.bond.lv5.as_ref())
            .filter(|_| data.level >= 5)
            .map(|bond| bond.title.clone());
        let portrait_url = pack.and_then(|p| {
            let poses = &p.interactions.growth_poses;
            let pose = match growth.mood_tier {
                MoodTier::Low => poses.game_lose.as_ref(),
                MoodTier::High => poses.levelup.as_ref(),
                MoodTier::Mid => None,
            };
            pose.and_then(|id| p.poses.get(id))
                .map(|pose| &pose.asset_url)
                .or_else(|| {
                    p.states
                        .get(&PresentationState::Idle)
                        .map(|state| &state.asset_url)
                })
                .cloned()
        });
        let achievements = ACHIEVEMENTS
            .iter()
            .filter(|a| self.prompt_topics || !keyword_achievement(a.id))
            .map(|a| NotebookAchievement {
                id: a.id,
                title: a.title,
                description: a.description.replace("{pack}", display_name),
                unlocked_at_ms: data
                    .achievements
                    .iter()
                    .find(|item| item.id == a.id)
                    .map(|item| item.at_ms),
            })
            .collect();
        let journal = data
            .journal
            .iter()
            .rev()
            .filter(|entry| {
                self.prompt_topics || !entry.achievement_id.is_some_and(keyword_achievement)
            })
            .take(12)
            .map(|entry| {
                let text = match entry.kind {
                    JournalKind::Achievement => {
                        let title = ACHIEVEMENTS
                            .iter()
                            .find(|a| Some(a.id) == entry.achievement_id)
                            .map_or("", |a| a.title);
                        format!("Mở khóa thành tựu: {title}")
                    }
                    JournalKind::Levelup => {
                        format!("Đạt cấp thân thiết {}", entry.level.unwrap_or_default())
                    }
                    JournalKind::Signin => "Đã điểm danh".into(),
                    JournalKind::Quest => format!(
                        "Đã nhận thưởng: {}",
                        entry.quest_id.map_or("Nhiệm vụ", quest_label)
                    ),
                    JournalKind::Weekly => format!(
                        "Điểm danh tuần: đạt mốc {} ngày",
                        entry.milestone.unwrap_or_default()
                    ),
                    JournalKind::Recovery => "Dữ liệu cũ bị lỗi; đã tạo sổ tay mới".into(),
                };
                NotebookJournalEntry {
                    at_ms: entry.at_ms,
                    text,
                }
            })
            .collect();
        NotebookView {
            growth,
            display_name: display_name.into(),
            title,
            portrait_url,
            companion_ms: data.companion_ms,
            week: data.week.clone(),
            quests: NotebookQuests {
                day: data.quests.day,
                slots: data.quests.slots.map(|s| NotebookQuest {
                    id: s.id,
                    label: quest_label(s.id),
                    target: quest_target(s.id),
                    progress: s.progress,
                    claimed: s.claimed,
                }),
            },
            achievements,
            journal,
            recovered: self.store.recovery_warning()
                || data
                    .journal
                    .iter()
                    .any(|entry| entry.kind == JournalKind::Recovery),
            rewarded_rounds_left: 3_u8.saturating_sub(data.rewarded_rounds.count),
            memory_faces: memory_faces(pack),
            reduced_motion,
        }
    }
}

fn projection(data: &GrowthData, seq: u64, epoch: u64, pack_generation: u64) -> GrowthSummary {
    GrowthSummary {
        seq,
        epoch,
        pack_generation,
        mood: data.mood,
        mood_tier: mood_tier(data.mood),
        affinity: data.affinity,
        satiety: data.satiety,
        level: data.level,
        nickname: data.nickname.clone(),
        newly_unlocked: vec![],
        cues: vec![],
    }
}

fn keyword_achievement(id: AchievementId) -> bool {
    matches!(id, AchievementId::Thanks | AchievementId::KeywordMaster)
}

fn hide_keyword_unlocks(ids: &mut Vec<AchievementId>, cues: &mut Vec<GrowthCue>) {
    let before = ids.len();
    ids.retain(|&id| !keyword_achievement(id));
    if before > 0 && ids.is_empty() {
        cues.retain(|cue| *cue != GrowthCue::Achievement);
    }
}

fn quest_label(id: QuestId) -> &'static str {
    match id {
        QuestId::Signin1 => "Điểm danh",
        QuestId::Messages5 => "Gửi 5 lượt prompt",
        QuestId::Success1 => "Agent hoàn thành 1 việc",
        QuestId::Pat3 => "Vỗ đầu 3 lần",
        QuestId::Tool3 => "Agent dùng công cụ 3 lần",
        QuestId::Feed1 => "Cho ăn 1 lần",
    }
}

fn memory_faces(pack: Option<&PackView>) -> Vec<MemoryFace> {
    let Some(pack) = pack else {
        return vec![];
    };
    pack.interactions
        .games
        .memory_faces
        .iter()
        .filter_map(|id| {
            let pose = pack.poses.get(id)?;
            Some(MemoryFace {
                id: id.clone(),
                url: pose.asset_url.clone(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn time(day: u32) -> GrowthTime {
        let day = chrono::NaiveDate::from_ymd_opt(2026, 12, day).unwrap();
        GrowthTime {
            unix_ms: day
                .and_hms_milli_opt(23, 59, 59, 500)
                .unwrap()
                .and_utc()
                .timestamp_millis() as u64,
            day,
            hour: 23,
        }
    }

    fn pack() -> PackView {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../characters/test-pack");
        let pack = u2ac_character_pack::validate_dir(&path).unwrap();
        u2ac_character_pack::pack_view(&pack, |_| "asset://test".into())
    }

    #[test]
    fn accepted_ids_are_normalized_and_invalid_ids_ignored() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        let mut event = u2ac_companion_core::demo_script()[1].1.clone();
        event.event_id = "invalid".into();
        svc.on_accepted(&event, now);
        assert_eq!(svc.data().prompts, 0);
        event.event_id = "abcdef01-1234-4321-abcd-123456789abc".into();
        svc.on_accepted(&event, now);
        event.event_id.make_ascii_uppercase();
        svc.on_accepted(&event, now);
        assert_eq!(svc.data().prompts, 1);
    }

    #[test]
    fn click_credits_have_canonical_cooldowns_and_validate_first() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        assert!(svc.interaction("click.unknown", None, now, 0).is_err());
        assert!(svc.interaction("dock", Some(&pack()), now, 0).is_err());
        assert_eq!(svc.data().last_signin, None);
        let credited = [0, 1999, 2000].map(|ms| {
            let old = svc.data().pats;
            svc.interaction("click.head", None, now, ms).unwrap();
            svc.data().pats != old
        });
        assert_eq!(credited, [true, false, true]);
        let mut p = pack();
        p.interactions.zones = ["belly", "custom"]
            .into_iter()
            .map(|id| u2ac_character_pack::manifest::Zone {
                id: id.into(),
                x0: 0.,
                y0: 0.,
                x1: 1.,
                y1: 1.,
                poses: vec![],
            })
            .collect();
        let before = svc.data().affinity;
        svc.interaction("click.belly", Some(&p), now, 2000).unwrap();
        assert_eq!(svc.data().affinity, before + 2);
        svc.interaction("click.custom", Some(&p), now, 2000)
            .unwrap();
        assert_eq!(svc.data().pats, 2);
        svc.arm_dock(2000);
        svc.interaction("dock", Some(&p), now, 3999).unwrap();
        assert!(svc.interaction("dock", Some(&p), now, 3999).is_err());
        svc.arm_dock(5000);
        assert!(svc.interaction("dock", Some(&p), now, 7000).is_err());
    }

    #[test]
    fn next_day_signin_precedes_pat_cooldown() {
        let tue = time(8);
        let wed = GrowthTime {
            unix_ms: tue.unix_ms + 1000,
            day: tue.day.succ_opt().unwrap(),
            hour: 0,
        };
        let mut svc = GrowthService::open(None, tue, 0);
        svc.interaction("click.head", None, tue, 0).unwrap();
        let before = svc.data().clone();
        assert!(before.week.rewarded1);
        svc.interaction("click.head", None, wed, 1000).unwrap();
        let after = svc.data();
        assert_eq!(after.last_signin, Some(wed.day));
        assert_eq!(after.signin_streak, 2);
        assert_eq!(after.quests.slots[0].progress, 1);
        assert_eq!(after.pats, before.pats);
        assert_eq!(after.affinity, before.affinity);
        assert!(svc.claim_quest(tue.day, QuestId::Signin1, wed).is_err());
        assert!(svc.claim_quest(wed.day, QuestId::Signin1, wed).is_ok());
        assert!(svc.claim_quest(wed.day, QuestId::Signin1, wed).is_err());
    }

    #[test]
    fn already_signed_in_streak_stays_one_after_reload() {
        let dir = TestDir::new();
        let tue = time(8);
        let mut svc = GrowthService::open(Some(dir.path()), tue, 0);
        svc.signin(tue).unwrap();
        svc.flush(0, true);
        drop(svc);
        let mut reloaded = GrowthService::open(Some(dir.path()), tue, 0);
        reloaded.signin(tue).unwrap();
        assert_eq!(reloaded.data().signin_streak, 1);
    }

    #[test]
    fn clock_batches_preserve_visibility_and_publish_only_changes_or_cues() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        svc.advance(now, 100, true);
        svc.advance(now, 500, true);
        assert_eq!(svc.data().companion_ms, 0);
        svc.advance(now, 600, false);
        svc.advance(now, 900, true);
        svc.advance(now, 1900, true);
        assert_eq!(svc.data().companion_ms, 1500);
        let update = svc.take_update(true).unwrap();
        assert_eq!(update.seq, 1);
        assert!(svc.take_update(true).is_none());
        svc.interaction("click.head", None, now, 2000).unwrap();
        let script = u2ac_companion_core::demo_script();
        svc.on_accepted(&script[2].1, now);
        let update = svc.take_update(true).unwrap();
        assert_eq!(update.seq, 2);
        assert!(update.newly_unlocked.contains(&AchievementId::FirstPat));
        assert!(update.newly_unlocked.contains(&AchievementId::FirstTool));
        assert_eq!(
            update
                .cues
                .iter()
                .filter(|&&cue| cue == GrowthCue::Achievement)
                .count(),
            1
        );
        assert!(svc.summary().newly_unlocked.is_empty());
        assert!(svc.summary().cues.is_empty());
        assert!(svc.take_update(true).is_none());
    }

    #[test]
    fn closed_notebook_skips_fractional_decay_but_publishes_speech_thresholds() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        svc.store.data_mut().satiety = 30.01;
        let initial = svc.take_update(false).unwrap();
        svc.advance(now, 0, true);
        svc.advance(now, 1_000, true);
        assert!(svc.data().satiety < initial.satiety);
        assert!(
            svc.take_update(false).is_none(),
            "a fractional decay tick must not wake the overlay"
        );
        assert_eq!(svc.summary().satiety, svc.data().satiety);
        assert_eq!(svc.take_update(true).unwrap().satiety, svc.data().satiety);
        svc.advance(now, 5_000, true);
        assert!(svc.take_update(false).unwrap().satiety < 30.0);
    }

    #[test]
    fn a_quest_only_change_invalidates_the_notebook_at_zero_satiety() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        let data = svc.store.data_mut();
        data.satiety = 0.0;
        data.quests.slots[1].id = QuestId::Messages5;
        let initial = svc.take_update(true).unwrap();
        let script = u2ac_companion_core::demo_script();
        svc.on_accepted(&script[1].1, now);
        assert_eq!(svc.data().quests.slots[1].progress, 1);
        let next = svc
            .take_update(true)
            .expect("quest progress must invalidate the notebook");
        assert_eq!(next.seq, initial.seq + 1);
        assert!(next.cues.is_empty());
        assert_eq!(next.satiety, initial.satiety);
        assert!(svc.take_update(true).is_none());
    }

    #[test]
    fn reset_preserves_process_dedup_and_cooldowns() {
        let dir = TestDir::new();
        let now = time(8);
        let mut svc = GrowthService::open(Some(dir.path()), now, 0);
        let script = u2ac_companion_core::demo_script();
        svc.on_accepted(&script[1].1, now);
        svc.interaction("click.head", None, now, 0).unwrap();
        svc.reset(now, 1).unwrap();
        let update = svc.take_update(true).unwrap();
        assert_eq!(update.epoch, 1);
        assert!(update.cues.is_empty());
        svc.on_accepted(&script[1].1, now);
        svc.interaction("click.head", None, now, 1000).unwrap();
        assert_eq!((svc.data().prompts, svc.data().pats), (0, 0));
        assert_eq!(svc.data().last_signin, Some(now.day));
    }

    #[test]
    fn round_is_bounded_and_one_use() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        let p = pack();
        let result = GameResult::Bubble {
            score: 310,
            combo_max: 10,
        };
        assert!(svc.start_game(Game::Memory, Some(&p), 0).is_err());
        assert!(svc
            .finish_game(Uuid::nil(), result, Some(&p), now, 30_000)
            .is_err());
        let round = svc.start_game(Game::Bubble, Some(&p), 0).unwrap();
        assert!(svc
            .finish_game(round, result, Some(&p), now, 29_999)
            .is_err());
        assert!(svc
            .finish_game(
                round,
                GameResult::Bubble {
                    score: 3001,
                    combo_max: 10
                },
                Some(&p),
                now,
                30_000
            )
            .is_err());
        let ack = svc
            .finish_game(round, result, Some(&p), now, 30_000)
            .unwrap();
        assert_eq!((ack.grade, ack.rewarded), (Grade::Win, true));
        assert!(svc
            .finish_game(round, result, Some(&p), now, 30_000)
            .is_err());
        let round = svc.start_game(Game::Bubble, Some(&p), 30_000).unwrap();
        svc.close_notebook();
        assert!(svc
            .finish_game(round, result, Some(&p), now, 60_000)
            .is_err());
        assert_eq!(svc.data().rewarded_rounds.count, 1);
    }

    #[test]
    fn import_requires_confirmation_and_preserves_backup() {
        let dir = TestDir::new();
        let now = time(8);
        let mut svc = GrowthService::open(Some(dir.path()), now, 0);
        let before = svc.data().clone();
        let mut candidate = before.clone();
        candidate.set_nickname("Bạn mới").unwrap();
        let code = portable::encode(&candidate).unwrap();
        let oversized = format!("{code}{}", " ".repeat(MAX_SAVE_CODE_BYTES));
        assert!(portable::decode(&oversized).is_ok());
        assert!(svc.preview_import(&oversized).is_err());
        let preview = svc.preview_import(&code).unwrap();
        assert_eq!(svc.data(), &before);
        assert!(svc.confirm_import(Uuid::nil(), now, 0).is_err());
        svc.confirm_import(preview.token.parse().unwrap(), now, 0)
            .unwrap();
        assert_eq!(svc.data(), &candidate);
        let backup = dir
            .path()
            .join(format!("growth.before-import-{}.json", now.unix_ms));
        assert_eq!(
            portable::parse(&std::fs::read(backup).unwrap()).unwrap(),
            before
        );
        assert!(svc
            .confirm_import(preview.token.parse().unwrap(), now, 0)
            .is_err());
        assert_eq!(svc.take_update(true).unwrap().epoch, 1);
    }

    #[test]
    fn replacing_even_the_same_pack_drops_pending_and_scheduled_cues_not_unlocks() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        svc.queue_cue(GrowthCue::GameWin);
        let scheduled = svc.take_update(true).unwrap();
        assert!(svc.is_current_publication(&scheduled));
        svc.apply(GrowthAction::Comeback, now).unwrap();
        assert!(!svc.pending.newly_unlocked.is_empty());

        svc.pack_changed();
        assert!(!svc.is_current_publication(&scheduled));
        let current = svc.take_update(true).unwrap();
        assert!(svc.is_current_publication(&current));
        assert!(current.cues.is_empty());
        assert!(current.newly_unlocked.is_empty());
        assert!(svc
            .data()
            .achievements
            .iter()
            .any(|a| a.id == AchievementId::Comeback));
    }

    #[test]
    fn app_data_startup_migrates_legacy_save_through_relocated_root() {
        use std::os::unix::fs::{symlink, PermissionsExt};
        let temp = TestDir::new();
        let root = temp.path().join("data");
        let relocated = temp.path().join("relocated");
        let now = time(8);
        {
            let mut legacy = GrowthService::open(Some(&root), now, 0);
            legacy.store.data_mut().nickname = "Mây".into();
            legacy.flush(0, true);
        }
        let original = std::fs::read(root.join("growth.json")).unwrap();
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o750)).unwrap();
        symlink(&root, &relocated).unwrap();
        {
            let mut current = GrowthService::open_app_data(Some(&relocated), now, 0);
            assert_eq!(current.summary().nickname, "Mây");
            current.store.data_mut().nickname = "Nắng".into();
            current.flush(0, true);
        }
        assert_eq!(
            std::fs::metadata(&root).unwrap().permissions().mode() & 0o777,
            0o750
        );
        assert_eq!(
            std::fs::metadata(root.join("growth"))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o700
        );
        assert_eq!(std::fs::read(root.join("growth.json")).unwrap(), original);
        assert_eq!(
            GrowthService::open_app_data(Some(&relocated), now, 0)
                .summary()
                .nickname,
            "Nắng"
        );
    }

    #[test]
    fn native_idle_pair_survives_avatar_hiding_and_pack_changes() {
        let now = time(8);
        let mut svc = GrowthService::open(None, now, 0);
        svc.advance(now, 0, true);
        svc.observe_idle(Some(7_200_000), 0, now);
        svc.advance(now, 1_000, false);
        svc.pack_changed();
        svc.observe_idle(Some(0), 5_000, now);
        assert!(svc
            .data()
            .achievements
            .iter()
            .any(|a| a.id == AchievementId::Comeback));
    }

    #[test]
    fn idle_requires_a_fresh_unbroken_sample_pair() {
        fn returned(samples: &[Option<u64>], step: u64) -> bool {
            let now = time(8);
            let mut svc = GrowthService::open(None, now, 0);
            for (i, sample) in samples.iter().enumerate() {
                svc.observe_idle(*sample, i as u64 * step, now);
            }
            svc.data()
                .achievements
                .iter()
                .any(|a| a.id == AchievementId::Comeback)
        }
        assert!(!returned(&[Some(7_200_000), None, Some(0)], 10_000));
        assert!(returned(&[Some(7_200_000), Some(0)], 20_000));
        assert!(!returned(&[Some(7_200_000), Some(0)], 20_001));
    }
}
