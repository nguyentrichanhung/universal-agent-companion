//! Per-session notice list shown beside the character (P4). Contract only; T2 fills in logic.
use serde::{Deserialize, Serialize};
use u2ac_event_protocol::event::Provider;

pub const NOTICE_DONE_MS: u64 = 10_000;
pub const MAX_NOTICES: usize = 3;
pub const MAX_SESSIONS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeKind {
    Approval,
    Done,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Notice {
    pub provider: Provider,
    #[serde(deserialize_with = "Option::deserialize")]
    pub label: Option<String>,
    pub ordinal: u32,
    pub kind: NoticeKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoticeList {
    pub schema_version: String,
    pub items: Vec<Notice>,
    pub more: u32,
}

impl NoticeList {
    pub fn empty() -> Self {
        Self {
            schema_version: "1.0".into(),
            items: Vec::new(),
            more: 0,
        }
    }
}
