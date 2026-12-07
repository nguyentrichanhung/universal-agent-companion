use crate::{
    KeywordCue, LiveContext, Notice, NoticeKind, NoticeList, COMPLETED_MS, DEDUP_WINDOW, ERROR_MS,
    INTERRUPTED_MS, MAX_NOTICES, MAX_SESSIONS, NOTICE_DONE_MS, STALE_MS,
};
use std::collections::{HashMap, VecDeque};
use u2ac_event_protocol::{
    event::{AgentEvent, EventKind as E, Provider, ToolCategory as T, ToolKind, Topic},
    presentation::PresentationState as P,
};

#[derive(Clone)]
struct Identity {
    label: Option<String>,
    ordinal: u32,
}

struct Done {
    at: u64,
    // A completed turn uses the live identity until its session ends.
    ended_identity: Option<Identity>,
}

#[derive(Eq, Hash, PartialEq)]
struct ApprovalKey {
    // Codex can supply this even when we missed the start of the turn.
    turn_id: Option<String>,
    tool_id: Option<String>,
}

struct ToolHint {
    kind: ToolKind,
    start_event_id: String,
}

#[derive(Default)]
struct SessionState {
    ended: bool,
    // An open turn may have no ID (e.g. Claude).
    turn: Option<Option<String>>,
    tools: Vec<(String, T, Option<ToolHint>)>,
    topic: Option<Topic>,
    keyword_cue: Option<KeywordCue>,
    // Stale approvals stay in animation counts but no longer produce notices (false).
    approvals: HashMap<ApprovalKey, bool>,
    identity: Option<Identity>,
    waiting_since: Option<u64>,
    // Kept independently of animation: only Claude can open an ID-less notice turn.
    notice_turn: Option<Option<String>>,
    done: Option<Done>,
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

    fn waiting_since(&self, now_ms: u64) -> Option<u64> {
        self.waiting_since
            .filter(|_| !self.ended && !self.stale(now_ms))
    }

    fn clear_waiting_if_resolved(&mut self) {
        if self.waiting_since.is_some() && !self.approvals.values().any(|&fresh| fresh) {
            self.waiting_since = None;
        }
    }

    fn resolve_tool_approval(&mut self, tool_id: &str, turn_id: Option<&str>) {
        self.approvals.retain(|key, _| {
            key.tool_id.as_deref() != Some(tool_id)
                || matches!((turn_id, key.turn_id.as_deref()), (Some(end), Some(turn)) if end != turn)
        });
    }

    fn end_notice_turn(&mut self, kind: E, now_ms: u64) {
        self.notice_turn = None;
        if kind == E::TurnCompleted {
            self.done = Some(Done {
                at: now_ms,
                ended_identity: None,
            });
        }
    }

    fn ended_identity(&self) -> Option<&Identity> {
        self.done.as_ref()?.ended_identity.as_ref()
    }

    fn retained(&self, now_ms: u64) -> bool {
        if self.ended || self.identity.is_none() {
            self.transient(now_ms).is_some() || self.done.is_some()
        } else {
            // An unexpired done notice outlives stale pruning (prune drops expired ones first).
            !self.stale_idle(now_ms) || self.done.is_some()
        }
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
        let transient = self.transient(now_ms);
        let transient_presentation = || {
            transient.map_or((0, P::Idle, None), |(priority, state, until)| {
                (priority, state, Some(until))
            })
        };
        // A stale idle session kept only for its done notice must not extend the animation.
        if self.ended || self.stale_idle(now_ms) {
            return transient_presentation();
        }
        if self.stale(now_ms) {
            (1, P::Unknown, None)
        } else if !self.approvals.is_empty() {
            (7, P::Waiting, None)
        } else if transient.is_some_and(|(_, state, _)| state == P::Error) {
            transient_presentation()
        } else if let Some((_, category, _)) = self.tools.last() {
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
        } else {
            transient_presentation()
        }
    }
}

pub(crate) struct Presentation {
    pub(crate) state: P,
    pub(crate) transient_until_ms: Option<u64>,
    pub(crate) active_sessions: u32,
    pub(crate) pending_approvals: u32,
    pub(crate) context: Option<LiveContext>,
    pub(crate) tool_category: Option<T>,
}

type SessionKey = (Provider, String, String);

fn stable_key((provider, host, id): &SessionKey) -> (&'static str, &str, &str) {
    let provider = match provider {
        Provider::Claude => "claude",
        Provider::Codex => "codex",
    };
    (provider, host, id)
}

#[derive(Default)]
pub(crate) struct Sessions {
    sessions: HashMap<SessionKey, SessionState>,
    // Keep a bounded history even when an end arrives before we know the session.
    ended_codex_turns: VecDeque<(SessionKey, String)>,
}

impl Sessions {
    fn prune(&mut self, now_ms: u64) {
        self.sessions.retain(|_, s| {
            if s.done
                .as_ref()
                .is_some_and(|done| now_ms >= done.at.saturating_add(NOTICE_DONE_MS))
            {
                s.done = None;
            }
            s.retained(now_ms)
        });
    }

    fn make_room(&mut self, now_ms: u64) {
        if self.sessions.len() < MAX_SESSIONS {
            return;
        }
        // Choose from existing sessions only, so even a new idle session is admitted.
        let victim = self.sessions.iter().min_by_key(|(key, s)| {
            let priority = if let Some(since) = s.waiting_since(now_ms) {
                (2, since)
            } else if s.presentation(now_ms).1 == P::Idle {
                (0, s.last_seen_ms)
            } else {
                (1, s.last_seen_ms)
            };
            (priority, stable_key(key))
        });
        if let Some(key) = victim.map(|(key, _)| key.clone()) {
            self.sessions.remove(&key);
        }
    }

    fn labeled_session(
        &mut self,
        key: SessionKey,
        label: Option<&str>,
        now_ms: u64,
    ) -> &mut SessionState {
        let existing = self.sessions.get(&key);
        if existing
            .and_then(|s| s.identity.as_ref())
            .is_some_and(|p| label.is_none() || p.label.as_deref() == label)
        {
            return self.sessions.get_mut(&key).unwrap();
        }
        let previous = existing.and_then(SessionState::ended_identity);
        let identity = if let Some(previous) = previous.filter(|p| {
            p.label.as_deref() == label
                || (label.is_none() && existing.is_some_and(|s| s.identity.is_none()))
        }) {
            previous.clone()
        } else {
            if existing.is_none() {
                self.make_room(now_ms);
            }
            // A session can have both a live identity and a frozen notice.
            let mut used = [false; 2 * MAX_SESSIONS];
            for ((provider, _, _), s) in &self.sessions {
                if *provider == key.0 {
                    for identity in s.identity.iter().chain(s.ended_identity()) {
                        if identity.label.as_deref() == label {
                            used[identity.ordinal as usize - 1] = true;
                        }
                    }
                }
            }
            Identity {
                label: label.map(str::to_owned),
                ordinal: (used.iter().position(|taken| !taken).unwrap() + 1) as u32,
            }
        };
        let s = self.sessions.entry(key).or_default();
        s.identity = Some(identity);
        s
    }

    pub(crate) fn apply(&mut self, ev: &AgentEvent, now_ms: u64) -> bool {
        self.prune(now_ms);
        let key = (ev.provider, ev.host_id.clone(), ev.session_id.clone());
        if let (Provider::Codex, Some(turn_id)) = (ev.provider, &ev.turn_id) {
            match ev.event {
                E::ApprovalRequested
                    if self
                        .ended_codex_turns
                        .iter()
                        .any(|(session, turn)| session == &key && turn == turn_id) =>
                {
                    return false;
                }
                E::TurnCompleted | E::TurnFailed | E::TurnInterrupted => {
                    if self.ended_codex_turns.len() == DEDUP_WINDOW {
                        self.ended_codex_turns.pop_front();
                    }
                    self.ended_codex_turns
                        .push_back((key.clone(), turn_id.clone()));
                }
                _ => (),
            }
        }
        if let Some(s) = self.sessions.get_mut(&key).filter(|s| s.ended) {
            if s.done.is_some() {
                // Keep the notice, but start fresh animation on the next accepted event.
                *s = SessionState {
                    ended: true,
                    done: s.done.take(),
                    ..SessionState::default()
                };
            } else {
                self.sessions.remove(&key);
            }
        }
        let existing = self.sessions.get_mut(&key);
        let notice_matches = match ev.event {
            E::SessionEnded => {
                if existing.as_ref().is_some_and(|s| s.ended) {
                    return false;
                }
                if let Some(s) =
                    existing.filter(|s| s.transient(now_ms).is_some() || s.done.is_some())
                {
                    let has_identity = s.identity.is_some();
                    let s = if has_identity {
                        self.labeled_session(key, ev.session_label.as_deref(), now_ms)
                    } else {
                        s
                    };
                    s.ended = true;
                    s.approvals.clear();
                    s.waiting_since = None;
                    s.notice_turn = None;
                    let identity = s.identity.take();
                    if let Some(done) = s.done.as_mut().filter(|done| done.ended_identity.is_none())
                    {
                        done.ended_identity = identity;
                    }
                    return true;
                }
                return self.sessions.remove(&key).is_some();
            }
            E::TurnCompleted | E::TurnFailed | E::TurnInterrupted => {
                let id = ev.turn_id.as_ref();
                let animation_matches =
                    id.is_none() || existing.as_ref().and_then(|s| s.turn.as_ref()?.as_ref()) == id;
                let notice_matches = existing.as_ref().is_some_and(|s| {
                    !s.stale(now_ms)
                        && match ev.provider {
                            Provider::Claude => animation_matches && s.notice_turn.is_some(),
                            Provider::Codex => {
                                id.is_some()
                                    && s.notice_turn.as_ref().and_then(Option::as_ref) == id
                            }
                        }
                });
                if !animation_matches {
                    let approvals_removed = existing.is_some_and(|s| {
                        let before = s.approvals.len();
                        s.approvals.retain(|key, _| key.turn_id.as_ref() != id);
                        s.clear_waiting_if_resolved();
                        s.approvals.len() != before
                    });
                    if !notice_matches && !approvals_removed {
                        return false;
                    }
                    let s = self.labeled_session(key, ev.session_label.as_deref(), now_ms);
                    // A matching Codex end may update notices after the legacy animation closed.
                    if notice_matches {
                        s.end_notice_turn(ev.event, now_ms);
                        // For ID-less approvals, keep legacy counts but stop showing the notices.
                        for (key, fresh) in &mut s.approvals {
                            if key.turn_id.is_none() {
                                *fresh = false;
                            }
                        }
                        s.clear_waiting_if_resolved();
                    }
                    return true;
                }
                notice_matches
            }
            _ => false,
        };

        let opens_activity = matches!(
            ev.event,
            E::SessionStarted
                | E::TurnStarted
                | E::ToolStarted
                | E::ApprovalRequested
                | E::SubagentStarted
        );
        let s = match self.sessions.get_mut(&key) {
            // Trailing events may drive animation, but don't reopen an ended session's identity.
            Some(s) if s.identity.is_none() && !opens_activity => s,
            _ => self.labeled_session(key, ev.session_label.as_deref(), now_ms),
        };
        if s.stale(now_ms) {
            s.waiting_since = None;
            s.approvals.values_mut().for_each(|fresh| *fresh = false);
            s.notice_turn = None;
            s.topic = None;
            s.keyword_cue = None;
            for tool in &mut s.tools {
                tool.2 = None;
            }
        }
        s.ended = false;
        s.last_seen_ms = s.last_seen_ms.max(now_ms);
        let approval_turn_id = match ev.provider {
            Provider::Claude => None,
            Provider::Codex => ev.turn_id.as_deref(),
        };
        match ev.event {
            E::TurnStarted => {
                // Claude emits no event after a denied permission, so the next turn ends it.
                s.tools.clear();
                s.approvals.clear();
                s.turn = Some(ev.turn_id.clone());
                s.topic = ev.payload.topic;
                s.keyword_cue = (!ev.payload.keywords.is_empty()).then(|| KeywordCue {
                    event_id: ev.event_id.clone(),
                    ids: ev.payload.keywords.clone(),
                });
                s.notice_turn = match ev.provider {
                    Provider::Claude => Some(None),
                    Provider::Codex => ev.turn_id.clone().map(Some),
                };
                s.done = None;
                s.completed_at = None;
                s.failed_at = None;
                s.interrupted_at = None;
            }
            E::ToolStarted => {
                if let Some(id) = &ev.tool_call_id {
                    s.tools.retain(|(x, _, _)| x != id);
                    s.tools.push((
                        id.clone(),
                        ev.payload.tool_category.unwrap_or(T::Other),
                        ev.payload.tool_kind.map(|kind| ToolHint {
                            kind,
                            start_event_id: ev.event_id.clone(),
                        }),
                    ));
                }
            }
            E::ToolCompleted | E::ToolFailed => {
                if let Some(id) = &ev.tool_call_id {
                    s.tools.retain(|(x, _, _)| x != id);
                    s.resolve_tool_approval(id, approval_turn_id);
                }
                if ev.event == E::ToolFailed {
                    s.failed_at = Some(now_ms);
                }
            }
            E::ApprovalRequested => {
                // Infer a match only when exactly one active tool fits.
                let id = ev.tool_call_id.as_deref().or_else(|| {
                    let mut candidates = s.tools.iter().filter(|(_, category, _)| {
                        ev.payload
                            .tool_category
                            .is_none_or(|hint| hint == *category)
                    });
                    let (id, _, _) = candidates.next()?;
                    candidates.next().is_none().then_some(id.as_str())
                });
                s.approvals.insert(
                    ApprovalKey {
                        turn_id: approval_turn_id.map(str::to_owned),
                        tool_id: id.map(str::to_owned),
                    },
                    true,
                );
                s.waiting_since.get_or_insert(now_ms);
                s.done = None;
            }
            E::ApprovalResolved => {
                if let Some(id) = &ev.tool_call_id {
                    s.resolve_tool_approval(id, approval_turn_id);
                }
            }
            E::TurnCompleted | E::TurnFailed | E::TurnInterrupted => {
                if notice_matches {
                    s.end_notice_turn(ev.event, now_ms);
                }
                // An ID-less end closes the open turn, not approvals of other known turns.
                let end_id = ev.turn_id.clone().or_else(|| s.turn.clone().flatten());
                s.turn = None;
                s.topic = None;
                s.keyword_cue = None;
                s.tools.clear();
                s.approvals.retain(|key, _| {
                    matches!((&end_id, &key.turn_id), (Some(end), Some(turn)) if end != turn)
                });
                s.completed_at = (ev.event == E::TurnCompleted).then_some(now_ms);
                s.failed_at = (ev.event == E::TurnFailed).then_some(now_ms);
                s.interrupted_at = (ev.event == E::TurnInterrupted).then_some(now_ms);
            }
            E::SubagentStarted => s.children = s.children.saturating_add(1),
            E::SubagentEnded => s.children = s.children.saturating_sub(1),
            E::SessionStarted => {
                s.topic = None;
                s.keyword_cue = None;
                for tool in &mut s.tools {
                    tool.2 = None;
                }
            }
            E::SessionEnded => (),
        }
        s.clear_waiting_if_resolved();
        true
    }

    pub(crate) fn notices(&mut self, now_ms: u64) -> NoticeList {
        self.prune(now_ms);
        let mut candidates: Vec<_> = self
            .sessions
            .iter()
            .filter_map(|(key, s)| {
                if let Some((at, identity)) = s.waiting_since(now_ms).zip(s.identity.as_ref()) {
                    Some((
                        (0, at, stable_key(key)),
                        key.0,
                        identity,
                        NoticeKind::Approval,
                    ))
                } else {
                    let done = s.done.as_ref()?;
                    let identity = done.ended_identity.as_ref().or(s.identity.as_ref())?;
                    Some((
                        (1, u64::MAX - done.at, stable_key(key)),
                        key.0,
                        identity,
                        NoticeKind::Done,
                    ))
                }
            })
            .collect();
        candidates.sort_unstable_by_key(|(rank, _, _, _)| *rank);
        let more = candidates.len().saturating_sub(MAX_NOTICES) as u32;
        let items = candidates
            .into_iter()
            .take(MAX_NOTICES)
            .map(|(_, provider, identity, kind)| Notice {
                provider,
                label: identity.label.clone(),
                ordinal: identity.ordinal,
                kind,
            })
            .collect();
        NoticeList {
            items,
            more,
            ..NoticeList::empty()
        }
    }

    pub(crate) fn clear_hints(&mut self, prompt_topics: bool, shell_kinds: bool) {
        for s in self.sessions.values_mut() {
            if !prompt_topics {
                s.topic = None;
                s.keyword_cue = None;
            }
            if !shell_kinds {
                for tool in &mut s.tools {
                    tool.2 = None;
                }
            }
        }
    }

    pub(crate) fn discard_keyword_cues(&mut self) {
        for s in self.sessions.values_mut() {
            s.keyword_cue = None;
        }
    }

    pub(crate) fn presentation(&mut self, now_ms: u64) -> Presentation {
        self.prune(now_ms);
        let mut active_sessions: u32 = 0;
        let mut pending_approvals: u32 = 0;
        let (state, transient_until_ms, context, tool_category) = self
            .sessions
            .iter()
            .map(|(key, s)| {
                active_sessions = active_sessions.saturating_add(u32::from(s.active()));
                pending_approvals = pending_approvals
                    .saturating_add(u32::try_from(s.approvals.len()).unwrap_or(u32::MAX));
                let (priority, state, until) = s.presentation(now_ms);
                let tool = s.tools.last();
                let context = if !s.ended
                    && !s.stale(now_ms)
                    && !matches!(state, P::Waiting | P::Error | P::Unknown | P::Disconnected)
                {
                    let hint = tool.and_then(|t| t.2.as_ref());
                    let category = if s.topic.is_some() || hint.is_some() {
                        tool.map(|t| t.1)
                    } else {
                        None
                    };
                    if s.topic.is_some() || s.keyword_cue.is_some() || hint.is_some() {
                        Some(LiveContext {
                            topic: s.topic,
                            keyword_cue: s.keyword_cue.clone(),
                            tool_kind: hint.map(|hint| hint.kind),
                            tool_run_id: hint.map(|hint| hint.start_event_id.clone()),
                            tool_category: category,
                        })
                    } else {
                        None
                    }
                } else {
                    None
                };
                let tool_category = tool.filter(|_| priority == 5).map(|t| t.1);
                (
                    (priority, s.last_seen_ms, stable_key(key)),
                    state,
                    until,
                    context,
                    tool_category,
                )
            })
            .max_by_key(|(key, _, _, _, _)| *key)
            .map_or(
                (P::Idle, None, None, None),
                |(_, state, until, context, category)| (state, until, context, category),
            );
        Presentation {
            state,
            transient_until_ms,
            active_sessions,
            pending_approvals,
            context,
            tool_category,
        }
    }
}
