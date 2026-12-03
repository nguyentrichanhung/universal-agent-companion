use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PresentationState {
    Idle,
    Greet,
    Processing,
    Planning,
    Working,
    Coding,
    Reading,
    Searching,
    Terminal,
    Testing,
    Waiting,
    Completed,
    Error,
    Interrupted,
    Sleeping,
    MultiAgent,
    Unknown,
    Disconnected,
}

impl PresentationState {
    pub const ALL: [Self; 18] = [
        Self::Idle,
        Self::Greet,
        Self::Processing,
        Self::Planning,
        Self::Working,
        Self::Coding,
        Self::Reading,
        Self::Searching,
        Self::Terminal,
        Self::Testing,
        Self::Waiting,
        Self::Completed,
        Self::Error,
        Self::Interrupted,
        Self::Sleeping,
        Self::MultiAgent,
        Self::Unknown,
        Self::Disconnected,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Greet => "greet",
            Self::Processing => "processing",
            Self::Planning => "planning",
            Self::Working => "working",
            Self::Coding => "coding",
            Self::Reading => "reading",
            Self::Searching => "searching",
            Self::Terminal => "terminal",
            Self::Testing => "testing",
            Self::Waiting => "waiting",
            Self::Completed => "completed",
            Self::Error => "error",
            Self::Interrupted => "interrupted",
            Self::Sleeping => "sleeping",
            Self::MultiAgent => "multi_agent",
            Self::Unknown => "unknown",
            Self::Disconnected => "disconnected",
        }
    }
}
