use crate::{COMPLETED_MS, ERROR_MS, INTERRUPTED_MS, STALE_MS};
use std::collections::{HashMap, HashSet};
use u2ac_event_protocol::{
    event::{AgentEvent, EventKind as E, Provider, ToolCategory as T},
    presentation::PresentationState as P,
};

#[derive(Default)]
struct SessionState {
    ended: bool,
    // An open turn may have no ID (e.g. Claude).
    turn: Option<Option<String>>,
    tools: Vec<(String, T)>,
    approvals: HashSet<String>,
    children: u32,
    completed_at: Option<u64>,
    failed_at: Option<u64>,
    interrupted_at: Option<u64>,
    last_seen_ms: u64,
}

impl SessionState {
    fn active(&self) -> bool {
        !self.ended && (self.turn.is_some() || !self.tools.is_empty() || !self.approvals.is_empty())
    }

    fn stale(&self, now_ms: u64) -> bool {
        now_ms.saturating_sub(self.last_seen_ms) >= STALE_MS
    }

    fn stale_idle(&self, now_ms: u64) -> bool {
        self.stale(now_ms) && !self.active() && self.children == 0
    }

    fn transient(&self, now_ms: u64) -> Option<(u8, P, u64)> {
        [
            (self.failed_at, ERROR_MS, 6, P::Error),
            (self.interrupted_at, INTERRUPTED_MS, 3, P::Interrupted),
            (self.completed_at, COMPLETED_MS, 2, P::Completed),
        ]
        .into_iter()
        .find_map(|(at, duration, priority, state)| {
            at.map(|t| t.saturating_add(duration))
                .filter(|&until| now_ms < until)
                .map(|until| (priority, state, until))
        })
    }

    fn presentation(&self, now_ms: u64) -> (u8, P, Option<u64>) {
        if self.ended {
            return self
                .transient(now_ms)
                .map_or((0, P::Idle, None), |(priority, state, until)| {
                    (priority, state, Some(until))
                });
        }
        let deadline = |at: Option<u64>, duration| {
            at.map(|t| t.saturating_add(duration))
                .filter(|&until| now_ms < until)
        };
        if self.stale(now_ms) {
            (1, P::Unknown, None)
        } else if !self.approvals.is_empty() {
            (7, P::Waiting, None)
        } else if let Some(until) = deadline(self.failed_at, ERROR_MS) {
            (6, P::Error, Some(until))
        } else if let Some((_, category)) = self.tools.last() {
            let state = match category {
                T::Read => P::Reading,
                T::CodeEdit => P::Coding,
                T::Search => P::Searching,
                T::Shell => P::Terminal,
                T::Test => P::Testing,
                T::Subagent => P::MultiAgent,
                T::Mcp | T::Other => P::Working,
            };
            (5, state, None)
        } else if self.children > 0 {
            (5, P::Working, None)
        } else if self.turn.is_some() {
            (4, P::Processing, None)
        } else if let Some(until) = deadline(self.interrupted_at, INTERRUPTED_MS) {
            (3, P::Interrupted, Some(until))
        } else if let Some(until) = deadline(self.completed_at, COMPLETED_MS) {
            (2, P::Completed, Some(until))
        } else {
            (0, P::Idle, None)
        }
    }
}

#[derive(Default)]
pub(crate) struct Sessions {
    sessions: HashMap<(Provider, String, String), SessionState>,
}

impl Sessions {
    pub(crate) fn apply(&mut self, ev: &AgentEvent, now_ms: u64) -> bool {
        self.sessions
            .retain(|_, s| !s.ended || s.transient(now_ms).is_some());
        let key = (ev.provider, ev.host_id.clone(), ev.session_id.clone());
        if self
            .sessions
            .get(&key)
            .is_some_and(|s| s.ended || s.stale_idle(now_ms))
        {
            self.sessions.remove(&key);
        }
        let existing = self.sessions.get(&key);
        match ev.event {
            E::SessionEnded => {
                if let Some(s) = self.sessions.get_mut(&key) {
                    if s.transient(now_ms).is_some() {
                        s.ended = true;
                        s.approvals.clear();
                        return true;
                    }
                }
                return self.sessions.remove(&key).is_some();
            }
            E::TurnCompleted | E::TurnFailed | E::TurnInterrupted => {
                if let Some(id) = &ev.turn_id {
                    let open_id = existing.and_then(|s| s.turn.as_ref()?.as_ref());
                    if open_id != Some(id) {
                        return false;
                    }
                }
            }
            _ => (),
        }

        // An uncorrelated tool or approval event still shows that the session is alive.
        let s = self.sessions.entry(key).or_default();
        s.last_seen_ms = now_ms;
        match ev.event {
            E::TurnStarted => {
                // Claude emits no event after a denied permission, so the next turn ends it.
                s.tools.clear();
                s.approvals.clear();
                s.turn = Some(ev.turn_id.clone());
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
                s.turn = None;
                s.tools.clear();
                s.approvals.clear();
                s.completed_at = (ev.event == E::TurnCompleted).then_some(now_ms);
                s.failed_at = (ev.event == E::TurnFailed).then_some(now_ms);
                s.interrupted_at = (ev.event == E::TurnInterrupted).then_some(now_ms);
            }
            E::SubagentStarted => s.children = s.children.saturating_add(1),
            E::SubagentEnded => s.children = s.children.saturating_sub(1),
            E::SessionStarted | E::SessionEnded => (),
        }
        true
    }

    pub(crate) fn presentation(&mut self, now_ms: u64) -> (P, Option<u64>, u32, u32) {
        self.sessions
            .retain(|_, s| !(s.ended && s.transient(now_ms).is_none()) && !s.stale_idle(now_ms));
        let mut active: u32 = 0;
        let mut pending: u32 = 0;
        let (state, until) = self
            .sessions
            .iter()
            .map(|((provider, host, id), s)| {
                active = active.saturating_add(u32::from(s.active()));
                pending =
                    pending.saturating_add(u32::try_from(s.approvals.len()).unwrap_or(u32::MAX));
                let provider = match provider {
                    Provider::Claude => "claude",
                    Provider::Codex => "codex",
                };
                let (priority, state, until) = s.presentation(now_ms);
                ((priority, s.last_seen_ms, provider, host, id), state, until)
            })
            .max_by_key(|(key, _, _)| *key)
            .map_or((P::Idle, None), |(_, state, until)| (state, until));
        (state, until, active, pending)
    }
}
