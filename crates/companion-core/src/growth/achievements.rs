use super::{Game, GrowthData, GrowthTime};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AchievementDef {
    pub id: AchievementId,
    pub title: &'static str,
    pub description: &'static str,
}

// Keep the wire IDs, text, and legacy display order in one declaration.
macro_rules! catalog {
    ($($id:ident, $wire:literal, $title:literal, $description:literal;)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum AchievementId {
            $(#[serde(rename = $wire)] $id,)*
        }
        pub const ACHIEVEMENTS: &[AchievementDef] = &[
            $(AchievementDef { id: AchievementId::$id, title: $title, description: $description },)*
        ];
    };
}

catalog! {
    FirstPat, "first-pat", "Cái vỗ đầu tiên", "Vỗ đầu {pack} lần đầu tiên.";
    TenPats, "ten-pats", "Mười cái vỗ đầu", "Vỗ đầu {pack} 10 lần.";
    HundredPats, "hundred-pats", "Trăm cái vỗ đầu", "Vỗ đầu {pack} 100 lần.";
    FirstFeed, "first-feed", "Bữa ăn đầu tiên", "Cho {pack} ăn lần đầu tiên.";
    FirstTriple, "first-triple", "Ba nhịp liền", "Bấm ba lần liên tiếp lên {pack}.";
    Thanks, "thanks", "Lời cảm ơn", "Nói lời cảm ơn với {pack}.";
    Lv5, "lv5", "Thân thiết cấp 5", "Đạt cấp thân thiết 5.";
    Lv10, "lv10", "Thân thiết cấp 10", "Đạt cấp thân thiết 10.";
    Signin3, "signin3", "Khách quen", "Điểm danh 3 ngày liên tiếp.";
    Signin7, "signin7", "Hẹn nhau cả tuần", "Điểm danh 7 ngày liên tiếp.";
    NightOwl, "night-owl", "Cú đêm", "Tương tác với {pack} từ 22:00 đến 05:59.";
    Comeback, "comeback", "Mừng bạn trở lại", "Trở lại sau ít nhất 2 giờ vắng mặt.";
    Day1, "day1", "Ngày đầu bên nhau", "Gặp {pack} lần đầu cách đây ít nhất 1 ngày.";
    Day7, "day7", "Một tuần bên nhau", "Gặp {pack} lần đầu cách đây ít nhất 7 ngày.";
    Day30, "day30", "Ba mươi ngày bên nhau", "Gặp {pack} lần đầu cách đây ít nhất 30 ngày.";
    Day100, "day100", "Một trăm ngày bên nhau", "Gặp {pack} lần đầu cách đây ít nhất 100 ngày.";
    Day365, "day365", "Một năm bên nhau", "Gặp {pack} lần đầu cách đây ít nhất 365 ngày.";
    FirstTool, "first-tool", "Bắt tay vào việc", "Agent bắt đầu dùng công cụ lần đầu tiên.";
    Tools10, "tools-10", "Mười lượt công cụ", "Agent bắt đầu dùng công cụ 10 lần.";
    Tools50, "tools-50", "Năm mươi lượt công cụ", "Agent bắt đầu dùng công cụ 50 lần.";
    Tools100, "tools-100", "Trăm lượt công cụ", "Agent bắt đầu dùng công cụ 100 lần.";
    FirstCode, "first-code", "Lần đầu làm việc với mã", "Agent bắt đầu sửa mã hoặc chạy lệnh lần đầu tiên.";
    Code20, "code-20", "Hai mươi lượt thao tác mã", "Agent bắt đầu sửa mã hoặc chạy lệnh 20 lần.";
    FirstSuccess, "first-success", "Việc đầu hoàn tất", "Agent hoàn thành công việc lần đầu tiên.";
    Success10, "success-10", "Mười việc hoàn tất", "Agent hoàn thành công việc 10 lần.";
    FirstFailure, "first-failure", "Vấp lần đầu", "Agent gặp lỗi lần đầu tiên.";
    Fail10, "fail-10", "Mười lần vấp", "Agent gặp lỗi 10 lần.";
    Messages100, "messages-100", "Một trăm lượt prompt", "Gửi 100 lượt prompt cho agent.";
    Messages500, "messages-500", "Năm trăm lượt prompt", "Gửi 500 lượt prompt cho agent.";
    KeywordMaster, "keyword-master", "Bạn hiểu ý", "Tương tác 10 lần bằng từ khóa đã bật.";
    NightWork, "night-work", "Làm việc về đêm", "Agent bắt đầu dùng công cụ từ 22:00 đến 05:59.";
    BalanceLow, "balance-low", "Nấp cạnh lần đầu", "Đưa {pack} về nấp cạnh màn hình lần đầu tiên.";
    GameFirst, "game-first", "Ván đầu tiên", "Chơi hết ván minigame đầu tiên.";
    GameWin, "game-win", "Chiến thắng đầu tiên", "Thắng một ván minigame bất kỳ.";
    GameCombo10, "game-combo10", "Chuỗi mười", "Đạt chuỗi 10 trong một ván minigame.";
    GameHighscore, "game-highscore", "Kỷ lục mới", "Lập kỷ lục điểm chung của Bong bóng và Hứng bánh.";
    MemoryFirst, "memory-first", "Lần đầu lật hình", "Chơi hết ván Lật hình đầu tiên.";
    MemoryClear, "memory-clear", "Nhớ hết rồi", "Tìm đủ 8 cặp trong một ván Lật hình.";
    MemoryPerfect, "memory-perfect", "Không lật nhầm", "Thắng Lật hình mà không lật sai cặp.";
    MemoryCombo6, "memory-combo6", "Trí nhớ liền mạch", "Ghép đúng 6 cặp liên tiếp trong Lật hình.";
    QuestFirst, "quest-first", "Phần thưởng đầu tiên", "Nhận thưởng một nhiệm vụ hằng ngày.";
    QuestAll, "quest-all", "Trọn vẹn một ngày", "Nhận thưởng cả 3 nhiệm vụ trong cùng một ngày.";
    WeekSignin7, "week-signin7", "Đủ cả tuần", "Điểm danh đủ 7 ô trong cùng một tuần.";
    BondAction, "bond-action", "Động tác mới", "Đạt cấp thân thiết 3.";
    BondBadge, "bond-badge", "Danh hiệu đầu tiên", "Đạt cấp thân thiết 5.";
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AchievementTrigger {
    None,
    Burst,
    Keyword { thanks: bool },
    NightInteraction,
    Comeback,
    Dock,
    ArcadeRecord,
}

pub fn achievement_eligible(
    id: AchievementId,
    data: &GrowthData,
    now: GrowthTime,
    trigger: AchievementTrigger,
) -> bool {
    use AchievementId::*;
    let age = |days: u64| now.unix_ms.saturating_sub(data.first_seen) >= days * 86_400_000;
    match id {
        FirstPat => data.pats >= 1,
        TenPats => data.pats >= 10,
        HundredPats => data.pats >= 100,
        FirstFeed => data.feeds >= 1,
        FirstTriple => trigger == AchievementTrigger::Burst,
        Thanks => matches!(trigger, AchievementTrigger::Keyword { thanks: true }),
        KeywordMaster => {
            matches!(trigger, AchievementTrigger::Keyword { .. }) && data.keyword_count >= 10
        }
        Lv5 | BondBadge => data.level >= 5,
        Lv10 => data.level >= 10,
        Signin3 => data.signin_streak >= 3,
        Signin7 => data.signin_streak >= 7,
        NightOwl => trigger == AchievementTrigger::NightInteraction && now.is_night(),
        Comeback => trigger == AchievementTrigger::Comeback,
        Day1 => age(1),
        Day7 => age(7),
        Day30 => age(30),
        Day100 => age(100),
        Day365 => age(365),
        FirstTool => data.tools_by_category.total() >= 1,
        Tools10 => data.tools_by_category.total() >= 10,
        Tools50 => data.tools_by_category.total() >= 50,
        Tools100 => data.tools_by_category.total() >= 100,
        FirstCode => data.code_edits >= 1,
        Code20 => data.code_edits >= 20,
        FirstSuccess => data.successes >= 1,
        Success10 => data.successes >= 10,
        FirstFailure => data.failures >= 1,
        Fail10 => data.failures >= 10,
        Messages100 => data.prompts >= 100,
        Messages500 => data.prompts >= 500,
        NightWork => data.night_tools >= 1,
        BalanceLow => trigger == AchievementTrigger::Dock,
        GameFirst => Game::ALL.into_iter().any(|game| data.plays(game) >= 1),
        GameWin => Game::ALL.into_iter().any(|game| data.wins(game) >= 1),
        GameCombo10 => Game::ALL.into_iter().any(|game| data.combo(game) >= 10),
        GameHighscore => trigger == AchievementTrigger::ArcadeRecord,
        MemoryFirst => data.plays(Game::Memory) >= 1,
        MemoryClear => data.wins(Game::Memory) >= 1,
        MemoryPerfect => data.games_memory_perfect >= 1,
        MemoryCombo6 => data.combo(Game::Memory) >= 6,
        QuestFirst => data.quests.slots.iter().any(|s| s.claimed),
        QuestAll => data.quests.slots.iter().all(|s| s.claimed),
        WeekSignin7 => data.week.days.len() == 7,
        BondAction => data.level >= 3,
    }
}
