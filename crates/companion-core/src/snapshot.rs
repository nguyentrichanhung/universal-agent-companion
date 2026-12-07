use serde::{Deserialize, Serialize};
use u2ac_event_protocol::{
    event::{Keyword, ToolCategory, ToolKind, Topic},
    presentation::PresentationState,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeywordCue {
    pub event_id: String,
    pub ids: Vec<Keyword>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveContext {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic: Option<Topic>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keyword_cue: Option<KeywordCue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_kind: Option<ToolKind>,
    // Validated start-event UUID, not a provider tool call ID.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_run_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_category: Option<ToolCategory>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Connection {
    Listening,
    Disconnected,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Live,
    Preview,
    Demo,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSnapshot {
    pub schema_version: String,
    pub state: PresentationState,
    pub active_sessions: u32,
    pub pending_approvals: u32,
    pub connection: Connection,
    pub source: Source,
    #[serde(deserialize_with = "Option::deserialize")]
    pub transient_until_ms: Option<u64>,
    pub seq: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context: Option<LiveContext>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_category: Option<ToolCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub activity_seq: Option<u64>,
}
