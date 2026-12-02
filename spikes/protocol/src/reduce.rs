use crate::event::{AgentEvent, EventKind as E, Provider, ToolCategory as T};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Default)]
struct SessionState {
    turn_active: bool,
    tools: Vec<(String, T)>,
    approvals: HashSet<String>,
    completed_at: Option<u64>,
    failed_at: Option<u64>,
    interrupted_at: Option<u64>,
    last_seen_ms: u64,
}
#[derive(Default)]
pub struct Sessions {
    sessions: HashMap<(Provider, String), SessionState>,
}
impl Sessions {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn apply(&mut self, ev: &AgentEvent, now_ms: u64) {
        let key = (ev.provider, ev.session_id.clone());
        if ev.event == E::SessionEnded {
            self.sessions.remove(&key);
            return;
        }
        let s = self.sessions.entry(key).or_default();
        s.last_seen_ms = now_ms;
        match ev.event {
            E::TurnStarted => {
                // Claude emits no event after a denied permission, so the next turn ends it.
                s.tools.clear();
                s.approvals.clear();
                s.turn_active = true;
                s.completed_at = None;
                s.failed_at = None;
                s.interrupted_at = None;
            }
            E::ToolStarted => {
                if let Some(id) = &ev.tool_call_id {
                    s.tools.retain(|(x, _)| x != id);
                    s.tools
                        .push((id.clone(), ev.payload.tool_category.unwrap_or(T::Other)));
                }
            }
            E::ToolCompleted | E::ToolFailed => {
                if let Some(id) = &ev.tool_call_id {
                    s.tools.retain(|(x, _)| x != id);
                    s.approvals.remove(id);
                }
                if ev.event == E::ToolFailed {
                    s.failed_at = Some(now_ms);
                }
            }
            E::ApprovalRequested => {
                // Infer a match only when exactly one active tool fits.
                let id = ev
                    .tool_call_id
                    .as_deref()
                    .or_else(|| {
                        let mut candidates = s.tools.iter().filter(|(_, category)| {
                            ev.payload
                                .tool_category
                                .is_none_or(|hint| hint == *category)
                        });
                        let (id, _) = candidates.next()?;
                        candidates.next().is_none().then_some(id.as_str())
                    })
                    .unwrap_or("__unattributed__");
                s.approvals.insert(id.to_owned());
            }
            E::ApprovalResolved => {
                if let Some(id) = &ev.tool_call_id {
                    s.approvals.remove(id);
                }
            }
            E::TurnCompleted | E::TurnFailed | E::TurnInterrupted => {
                s.turn_active = false;
                s.tools.clear();
                s.approvals.clear();
                s.completed_at = None;
                s.failed_at = None;
                s.interrupted_at = None;
                match ev.event {
                    E::TurnCompleted => s.completed_at = Some(now_ms),
                    E::TurnFailed => s.failed_at = Some(now_ms),
                    _ => s.interrupted_at = Some(now_ms),
                }
            }
            _ => (),
        }
    }
    pub fn presentation(&self, now_ms: u64) -> PresentationState {
        use PresentationState as P;
        self.sessions
            .values()
            .map(|s| {
                let (priority, state) = if !s.approvals.is_empty() {
                    (7, P::Waiting)
                } else if s.failed_at.is_some_and(|t| now_ms.saturating_sub(t) < 3000) {
                    (6, P::Error)
                } else if let Some((_, category)) = s.tools.last() {
                    (
                        5,
                        match category {
                            T::Read => P::Reading,
                            T::CodeEdit => P::Coding,
                            T::Search => P::Searching,
                            T::Shell => P::Terminal,
                            T::Test => P::Testing,
                            T::Subagent => P::MultiAgent,
                            T::Mcp | T::Other => P::Working,
                        },
                    )
                } else if s.turn_active {
                    (4, P::Processing)
                } else if s
                    .interrupted_at
                    .is_some_and(|t| now_ms.saturating_sub(t) < 2000)
                {
                    (3, P::Interrupted)
                } else if s
                    .completed_at
                    .is_some_and(|t| now_ms.saturating_sub(t) < 2000)
                {
                    (2, P::Completed)
                } else {
                    (1, P::Idle)
                };
                (priority, s.last_seen_ms, state)
            })
            .max_by_key(|(priority, last, _)| (*priority, *last))
            .map(|(_, _, state)| state)
            .unwrap_or(P::Idle)
    }
}
