use crate::event::{Keyword, ToolKind, Topic};

const TOPICS: &[(Topic, [&str; 3])] = &[
    (Topic::Deploy, ["triển khai", "trien khai", "deploy"]),
    (Topic::Bug, ["lỗi", "loi", "bug"]),
    (Topic::Data, ["cơ sở dữ liệu", "co so du lieu", "database"]),
    (Topic::Code, ["viết mã", "viet ma", "write code"]),
    (
        Topic::Write,
        ["soạn văn bản", "soan van ban", "draft an email"],
    ),
    (
        Topic::Research,
        ["tra cứu tài liệu", "tra cuu tai lieu", "literature review"],
    ),
];

const KEYWORDS: &[(Keyword, [&str; 3])] = &[
    (Keyword::Thanks, ["cảm ơn", "cam on", "thank you"]),
    (Keyword::Tired, ["mệt quá", "met qua", "so tired"]),
    (Keyword::Hungry, ["đói quá", "doi qua", "so hungry"]),
    (
        Keyword::Goodnight,
        ["chúc ngủ ngon", "chuc ngu ngon", "good night"],
    ),
    (Keyword::Cheer, ["cố lên", "co len", "you got this"]),
    (Keyword::Help, ["cứu với", "cuu voi", "send help"]),
    (Keyword::Praise, ["giỏi quá", "gioi qua", "well done"]),
    (Keyword::Hug, ["ôm một cái", "om mot cai", "virtual hug"]),
    (Keyword::Cute, ["dễ thương quá", "de thuong qua", "so cute"]),
    (
        Keyword::Morning,
        ["chào buổi sáng", "chao buoi sang", "good morning"],
    ),
    (
        Keyword::Worker,
        ["dân công sở", "dan cong so", "office worker"],
    ),
    (Keyword::Slack, ["trốn việc", "tron viec", "slacking off"]),
    (
        Keyword::Ddl,
        ["sắp đến hạn", "sap den han", "deadline looms"],
    ),
    (Keyword::Cake, ["hứa hão", "hua hao", "empty promise"]),
    (
        Keyword::Crazy,
        ["phát điên mất", "phat dien mat", "losing my mind"],
    ),
    (
        Keyword::Flag,
        ["cắm cờ tự tin", "cam co tu tin", "famous last words"],
    ),
    (
        Keyword::Bugtalk,
        ["lỗi khó hiểu", "loi kho hieu", "weird bug"],
    ),
    (
        Keyword::Kyun,
        ["rụng tim", "rung tim", "heart skipped a beat"],
    ),
    (Keyword::Omg, ["trời ơi", "troi oi", "oh my gosh"]),
    (Keyword::Doge, ["cười xỉu", "cuoi xiu", "dying of laughter"]),
    (
        Keyword::Sike,
        ["dễ như ăn bánh", "de nhu an banh", "piece of cake"],
    ),
    (
        Keyword::Worship,
        ["xin bái phục", "xin bai phuc", "teach me your ways"],
    ),
    (
        Keyword::Peace,
        ["bình tĩnh nào", "binh tinh nao", "take it easy"],
    ),
    (
        Keyword::Doubt,
        ["thật không vậy", "that khong vay", "are you sure"],
    ),
    (
        Keyword::Wakuwaku,
        ["háo hức quá", "hao huc qua", "so excited"],
    ),
    (
        Keyword::Smilepain,
        [
            "cười trong nước mắt",
            "cuoi trong nuoc mat",
            "smiling through tears",
        ],
    ),
    (
        Keyword::Ojisan,
        ["chán quá đi", "chan qua di", "bored to tears"],
    ),
    (Keyword::Deploy, ["lên sóng", "len song", "go live"]),
    (Keyword::Meeting, ["họp hành", "hop hanh", "team meeting"]),
    (Keyword::Review, ["duyệt mã", "duyet ma", "code review"]),
];

/// Classifies only the bounded prefix, never a token cut short at the limit.
pub fn classify_prompt(prompt: &str) -> (Option<Topic>, Vec<Keyword>) {
    let prefix = bounded_prefix(prompt, 4096);
    if prefix.trim().is_empty() {
        return (None, Vec::new());
    }
    let lower = prefix.to_lowercase();
    let mut words: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect();
    if prefix.len() < prompt.len() && lower.ends_with(char::is_alphanumeric) {
        words.pop();
    }
    let topic = matching_aliases(&words, TOPICS)
        .next()
        .unwrap_or(Topic::General);
    let keywords = matching_aliases(&words, KEYWORDS).take(3).collect();
    (Some(topic), keywords)
}

fn matching_aliases<'a, T: Copy>(
    words: &'a [&str],
    table: &'a [(T, [&str; 3])],
) -> impl Iterator<Item = T> + 'a {
    table.iter().filter_map(|&(id, aliases)| {
        aliases
            .iter()
            .any(|alias| {
                let alias = alias.split_ascii_whitespace();
                words
                    .windows(alias.clone().count())
                    .any(|window| window.iter().copied().eq(alias.clone()))
            })
            .then_some(id)
    })
}

fn bounded_prefix(text: &str, max: usize) -> &str {
    let bytes = &text.as_bytes()[..text.len().min(max)];
    match std::str::from_utf8(bytes) {
        Ok(prefix) => prefix,
        Err(cut) => &text[..cut.valid_up_to()],
    }
}

/// Lexes just the command head; never evaluates shell syntax or scans a later command.
pub fn classify_shell(command: &str) -> Option<ToolKind> {
    let mut rest = bounded_prefix(command, 1024);
    let truncated = rest.len() < command.len();
    let (mut executable, mut debug) = shell_head(&mut rest, truncated)?;
    if executable == "cd" {
        if let Some(mut next) = after_cd_prefix(rest, truncated) {
            let (next_executable, next_debug) = shell_head(&mut next, truncated)?;
            executable = next_executable;
            debug |= next_debug;
            rest = next;
        }
    }
    if debug {
        return Some(ToolKind::Debug);
    }
    let mut argument = || shell_literal(shell_word(&mut rest, truncated)?);
    match executable {
        "git" if matches!(argument(), Some("diff" | "log" | "show")) => Some(ToolKind::Review),
        "gh" if argument() == Some("pr") && matches!(argument(), Some("view" | "diff")) => {
            Some(ToolKind::Review)
        }
        "docker" | "kubectl" | "helm" | "vercel" => Some(ToolKind::Deploy),
        "terraform" if argument() == Some("apply") => Some(ToolKind::Deploy),
        "fly" if argument() == Some("deploy") => Some(ToolKind::Deploy),
        "systemctl" if argument() == Some("restart") => Some(ToolKind::Deploy),
        "gdb" | "lldb" | "strace" | "ltrace" | "valgrind" | "perf" => Some(ToolKind::Debug),
        _ => None,
    }
}

fn after_cd_prefix(mut rest: &str, truncated: bool) -> Option<&str> {
    // Require at least one literal argument and never cross a different operator.
    loop {
        shell_literal(shell_word(&mut rest, truncated)?)?;
        if let Some(next) = rest.trim_start_matches([' ', '\t']).strip_prefix("&&") {
            return Some(next);
        }
    }
}

fn shell_head<'a>(rest: &mut &'a str, truncated: bool) -> Option<(&'a str, bool)> {
    let mut debug = false;
    loop {
        let word = shell_word(rest, truncated)?;
        if let Some((name, value)) = word.split_once('=') {
            let mut name_bytes = name.bytes();
            if matches!(name_bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
                && name_bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
            {
                shell_literal(value)?;
                debug |= matches!(name, "DEBUG" | "RUST_BACKTRACE");
                continue;
            }
        }
        let executable = shell_literal(word)?;
        return (!executable.is_empty()).then_some((executable, debug));
    }
}

fn shell_word<'a>(rest: &mut &'a str, truncated: bool) -> Option<&'a str> {
    let text = rest.trim_start_matches([' ', '\t']);
    if text.starts_with('#') {
        return None;
    }
    let mut quote = None;
    for (i, c) in text.char_indices() {
        match (quote, c) {
            (Some(q), c) if q == c => quote = None,
            (Some(_), _) => (),
            (None, '\'' | '"') => quote = Some(c),
            (None, ' ' | '\t' | '\n' | ';' | '&' | '|' | '(' | ')' | '<' | '>') => {
                *rest = &text[i..];
                return (i != 0).then_some(&text[..i]);
            }
            _ => (),
        }
    }
    *rest = "";
    (!truncated && quote.is_none() && !text.is_empty()).then_some(text)
}

fn shell_literal(word: &str) -> Option<&str> {
    if let Some(single) = word.strip_prefix('\'').and_then(|s| s.strip_suffix('\'')) {
        return (!single.contains(['\'', '\0'])).then_some(single);
    }
    if let Some(double) = word.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return (!double.contains(['"', '$', '`', '\\', '\0'])).then_some(double);
    }
    (!word.contains([
        '\'', '"', '$', '`', '\\', '*', '?', '[', '{', '}', '~', '\0',
    ]))
    .then_some(word)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_lexeme_has_word_boundary_cases() {
        for &(topic, aliases) in TOPICS {
            for alias in aliases {
                assert_eq!(classify_prompt(&alias.to_uppercase()).0, Some(topic));
                assert_ne!(classify_prompt(&format!("zz{alias}zz")).0, Some(topic));
            }
        }
        for &(keyword, aliases) in KEYWORDS {
            for alias in aliases {
                assert!(classify_prompt(&alias.to_uppercase()).1.contains(&keyword));
                assert!(!classify_prompt(&format!("zz{alias}zz"))
                    .1
                    .contains(&keyword));
            }
        }
        assert_eq!(
            classify_prompt("git API help flag cr nb fix thanks"),
            (Some(Topic::General), vec![])
        );
        assert_eq!(classify_prompt("\t \u{2003}"), (None, vec![]));
        assert!(classify_prompt("CẢM ƠN, loi deploy")
            .1
            .contains(&Keyword::Thanks));
        assert_eq!(classify_prompt("loi").0, Some(Topic::Bug));
        assert_eq!(
            classify_prompt("lỗi, khó-hiểu"),
            (Some(Topic::Bug), vec![Keyword::Bugtalk])
        );
        assert_eq!(
            classify_prompt("good night; cảm ơn, CẢM ƠN; so hungry, well done"),
            (
                Some(Topic::General),
                vec![Keyword::Thanks, Keyword::Hungry, Keyword::Goodnight]
            )
        );
        assert_eq!(
            classify_prompt("cảm ơn, CẢM ƠN; so hungry, good night, well done; lỗi, deploy"),
            (
                Some(Topic::Deploy),
                vec![Keyword::Thanks, Keyword::Hungry, Keyword::Goodnight]
            )
        );
    }

    #[test]
    fn prompt_lowercases_before_tokenization() {
        // Lowercasing U+0130 introduces a combining dot, a token separator.
        assert_eq!(classify_prompt("İbug"), (Some(Topic::Bug), vec![]));
        let cutoff = " ".repeat(4091) + "İbug";
        assert_eq!(classify_prompt(&cutoff), (Some(Topic::Bug), vec![]));
        assert_eq!(
            classify_prompt(&(cutoff + "gy")),
            (Some(Topic::General), vec![])
        );
    }

    #[test]
    fn prompt_has_bounded_utf8_and_no_partial_boundary_word() {
        assert_ne!(
            classify_prompt(&(" ".repeat(4094) + "lỗi")).0,
            Some(Topic::Bug)
        );
        assert_eq!(
            classify_prompt(&(" ".repeat(4092) + "bug ")).0,
            Some(Topic::Bug)
        );
        assert_ne!(
            classify_prompt(&(" ".repeat(4092) + "buggy")).0,
            Some(Topic::Bug)
        );
        assert_ne!(
            classify_prompt(&(" ".repeat(4093) + "bug deploy")).0,
            Some(Topic::Bug)
        );
        assert_eq!(
            classify_prompt(&(" ".repeat(4092) + "bug deploy")).0,
            Some(Topic::Bug)
        );
    }

    #[test]
    fn shell_table_matches_commands_only() {
        use ToolKind::*;
        for (kind, commands) in [
            (
                Review,
                &[
                    "git diff",
                    "git log",
                    "git show",
                    "gh pr view",
                    "gh pr diff",
                ][..],
            ),
            (
                Deploy,
                &[
                    "docker",
                    "docker compose",
                    "kubectl",
                    "helm",
                    "terraform apply",
                    "fly deploy",
                    "vercel",
                    "systemctl restart",
                ],
            ),
            (
                Debug,
                &[
                    "gdb",
                    "lldb",
                    "strace",
                    "ltrace",
                    "valgrind",
                    "perf",
                    "DEBUG=1 cargo test",
                    "DEBUG=1 cd x",
                    "RUST_BACKTRACE=0 git diff",
                ],
            ),
        ] {
            for command in commands {
                assert_eq!(classify_shell(command), Some(kind), "{command}");
                assert_eq!(classify_shell(&format!("echo {command}")), None);
            }
        }
        for command in [
            "gh pr list",
            "terraform plan",
            "echo x && docker ps",
            "echo x | docker ps",
            "echo x\ndocker ps",
            "$(git diff)",
            "git 'diff",
            "git di*",
            "git; diff",
            "cd x; git diff",
            "cd $DIR && git diff",
        ] {
            assert_eq!(classify_shell(command), None, "{command}");
        }
        assert_eq!(classify_shell("cd x && git diff"), Some(Review));
        assert_eq!(classify_shell("cd 'x && y' && git diff"), Some(Review));
        assert_eq!(classify_shell("cd x&&DEBUG=1 git diff"), Some(Debug));
        assert_eq!(classify_shell("VAR_1=x git diff|cat '"), Some(Review));
    }

    #[test]
    fn shell_never_uses_bytes_after_1024() {
        assert_eq!(classify_shell(&(" ".repeat(1017) + "git diff")), None);
        assert_eq!(
            classify_shell(&(" ".repeat(1016) + "git diff")),
            Some(ToolKind::Review)
        );
        assert_eq!(classify_shell(&(" ".repeat(1016) + "git different")), None);
        assert_eq!(
            classify_shell(&(" ".repeat(1015) + "git diff é")),
            Some(ToolKind::Review)
        );
    }
}
