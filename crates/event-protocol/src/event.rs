use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Provider {
    Codex,
    Claude,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    #[serde(rename = "session.started")]
    SessionStarted,
    #[serde(rename = "session.ended")]
    SessionEnded,
    #[serde(rename = "turn.started")]
    TurnStarted,
    #[serde(rename = "turn.completed")]
    TurnCompleted,
    #[serde(rename = "turn.failed")]
    TurnFailed,
    #[serde(rename = "turn.interrupted")]
    TurnInterrupted,
    #[serde(rename = "tool.started")]
    ToolStarted,
    #[serde(rename = "tool.completed")]
    ToolCompleted,
    #[serde(rename = "tool.failed")]
    ToolFailed,
    #[serde(rename = "approval.requested")]
    ApprovalRequested,
    #[serde(rename = "approval.resolved")]
    ApprovalResolved,
    #[serde(rename = "subagent.started")]
    SubagentStarted,
    #[serde(rename = "subagent.ended")]
    SubagentEnded,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToolCategory {
    Read,
    CodeEdit,
    Search,
    Shell,
    Test,
    Mcp,
    Subagent,
    Other,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Topic {
    Code,
    Bug,
    Deploy,
    Data,
    Write,
    Research,
    General,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolKind {
    Review,
    Deploy,
    Debug,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Keyword {
    Thanks,
    Tired,
    Hungry,
    Goodnight,
    Cheer,
    Help,
    Praise,
    Hug,
    Cute,
    Morning,
    Worker,
    Slack,
    Ddl,
    Cake,
    Crazy,
    Flag,
    Bugtalk,
    Kyun,
    Omg,
    Doge,
    Sike,
    Worship,
    Peace,
    Doubt,
    Wakuwaku,
    Smilepain,
    Ojisan,
    Deploy,
    Meeting,
    Review,
}
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Payload {
    #[serde(deserialize_with = "Option::deserialize")]
    pub tool_category: Option<ToolCategory>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub topic: Option<Topic>,
    #[serde(
        default,
        deserialize_with = "deserialize_keywords",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub keywords: Vec<Keyword>,
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub tool_kind: Option<ToolKind>,
}

impl Payload {
    fn has_hints(&self) -> bool {
        self.topic.is_some() || !self.keywords.is_empty() || self.tool_kind.is_some()
    }

    fn hints_fit(&self, event: EventKind) -> bool {
        ((self.topic.is_none() && self.keywords.is_empty()) || event == EventKind::TurnStarted)
            && (self.tool_kind.is_none()
                || (event == EventKind::ToolStarted
                    && self.tool_category == Some(ToolCategory::Shell)))
            && self.keywords.len() <= 3
            && self
                .keywords
                .iter()
                .enumerate()
                .all(|(i, keyword)| !self.keywords[..i].contains(keyword))
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentEvent {
    pub schema_version: String,
    pub event_id: String,
    pub provider: Provider,
    pub host_id: String,
    pub session_id: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub turn_id: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub tool_call_id: Option<String>,
    pub event: EventKind,
    pub occurred_at: String,
    pub payload: Payload,
    /// Last component of the session's working directory (schema 1.1); never a full path.
    #[serde(
        default,
        deserialize_with = "deserialize_present",
        skip_serializing_if = "Option::is_none"
    )]
    pub session_label: Option<String>,
}

impl AgentEvent {
    /// Add eligible hints to a legacy event, leaving it unchanged if none can be attached.
    pub fn with_hints(
        mut self,
        topic: Option<Topic>,
        keywords: Vec<Keyword>,
        tool_kind: Option<ToolKind>,
    ) -> Self {
        let payload = Payload {
            tool_category: self.payload.tool_category,
            topic,
            keywords,
            tool_kind,
        };
        if matches!(self.schema_version.as_str(), "1.0" | "1.1")
            && payload.has_hints()
            && payload.hints_fit(self.event)
        {
            self.payload = payload;
            self.schema_version = "1.2".into();
        }
        self
    }
}

fn deserialize_present<'de, T: Deserialize<'de>, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

fn deserialize_keywords<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<Keyword>, D::Error> {
    let keywords = Vec::deserialize(deserializer)?;
    if keywords.is_empty() {
        return Err(serde::de::Error::custom("keywords must not be empty"));
    }
    Ok(keywords)
}

pub(crate) fn label_char_ok(c: char) -> bool {
    !c.is_control()
        && !matches!(c, '/' | '\\' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

pub fn label_ok(label: &str) -> bool {
    let count = label.chars().count();
    (1..=48).contains(&count) && label.chars().all(label_char_ok)
}

pub fn validate(event: &AgentEvent) -> Result<(), String> {
    fn hashed(id: &str) -> bool {
        id.len() == 16
            && id
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
    }
    let host = &event.host_id;
    let stamp = &event.occurred_at;
    let fields = [
        (
            "schema_version",
            matches!(event.schema_version.as_str(), "1.0" | "1.1" | "1.2"),
        ),
        (
            "session_label",
            event
                .session_label
                .as_deref()
                .is_none_or(|label| event.schema_version != "1.0" && label_ok(label)),
        ),
        (
            "payload hints",
            !event.payload.has_hints()
                || (event.schema_version == "1.2" && event.payload.hints_fit(event.event)),
        ),
        (
            "event_id",
            event.event_id.len() == 36 && uuid::Uuid::parse_str(&event.event_id).is_ok(),
        ),
        ("host_id", host == "local"),
        ("session_id", hashed(&event.session_id)),
        ("turn_id", event.turn_id.as_deref().is_none_or(hashed)),
        (
            "tool_call_id",
            event.tool_call_id.as_deref().is_none_or(hashed),
        ),
        (
            "occurred_at",
            (stamp.ends_with(['Z', 'z']) || stamp.ends_with("+00:00"))
                && time::OffsetDateTime::parse(
                    stamp,
                    &time::format_description::well_known::Rfc3339,
                )
                .is_ok(),
        ),
    ];
    match fields.into_iter().find(|(_, valid)| !valid) {
        Some((name, _)) => Err(format!("invalid v1 {name}")),
        None => Ok(()),
    }
}
