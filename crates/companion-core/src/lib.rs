mod demo;
pub mod growth;
mod notices;
mod present;
mod queue;
mod sessions;
mod snapshot;

pub use demo::demo_script;
pub use notices::{Notice, NoticeKind, NoticeList, MAX_NOTICES, MAX_SESSIONS, NOTICE_DONE_MS};
pub use present::{present, Override};
pub use queue::EventQueue;
pub use snapshot::{Connection, KeywordCue, LiveContext, Source, UiSnapshot};

use sessions::Sessions;
use std::collections::{HashSet, VecDeque};
use u2ac_event_protocol::{event::AgentEvent, presentation::PresentationState as P};

pub const DEDUP_WINDOW: usize = 1024;
pub const QUEUE_CAP: usize = 256;
pub const STALE_MS: u64 = 600_000;
pub const SLEEP_MS: u64 = 600_000;
pub const COMPLETED_MS: u64 = 2_000;
pub const ERROR_MS: u64 = 4_000;
pub const INTERRUPTED_MS: u64 = 2_000;

pub struct Core {
    sessions: Sessions,
    recent_ids: VecDeque<String>,
    seen_ids: HashSet<String>,
    last_seen_ms: u64,
    connection: Connection,
    previous: Option<UiSnapshot>,
    activity_seq: u64,
}

impl Core {
    pub fn new(start_ms: u64) -> Self {
        Self {
            sessions: Sessions::default(),
            recent_ids: VecDeque::new(),
            seen_ids: HashSet::new(),
            last_seen_ms: start_ms,
            connection: Connection::Listening,
            previous: None,
            activity_seq: 0,
        }
    }

    pub fn apply(&mut self, ev: &AgentEvent, now_ms: u64) -> bool {
        if !self.seen_ids.insert(ev.event_id.clone()) {
            return false;
        }
        self.recent_ids.push_back(ev.event_id.clone());
        if self.recent_ids.len() > DEDUP_WINDOW {
            self.seen_ids.remove(&self.recent_ids.pop_front().unwrap());
        }
        if !self.sessions.apply(ev, now_ms) {
            return false;
        }
        self.activity_seq = self.activity_seq.saturating_add(1);
        self.last_seen_ms = self.last_seen_ms.max(now_ms);
        true
    }

    /// Sessions needing the user (approval pending, turn just done).
    pub fn notices(&mut self, now_ms: u64) -> NoticeList {
        if self.connection == Connection::Listening {
            self.sessions.notices(now_ms)
        } else {
            NoticeList::empty()
        }
    }

    pub fn set_connection(&mut self, c: Connection) {
        self.connection = c;
    }

    pub fn clear_hints(&mut self, prompt_topics: bool, shell_kinds: bool) {
        self.sessions.clear_hints(prompt_topics, shell_kinds);
    }

    pub fn discard_keyword_cues(&mut self) {
        self.sessions.discard_keyword_cues();
    }

    pub fn observe(&mut self, now_ms: u64) -> UiSnapshot {
        let sessions::Presentation {
            mut state,
            mut transient_until_ms,
            active_sessions,
            pending_approvals,
            mut context,
            mut tool_category,
        } = self.sessions.presentation(now_ms);
        if self.connection != Connection::Listening {
            state = P::Disconnected;
            context = None;
            transient_until_ms = None;
            tool_category = None;
        } else if state == P::Idle && now_ms.saturating_sub(self.last_seen_ms) >= SLEEP_MS {
            state = P::Sleeping;
        }
        let mut snapshot = UiSnapshot {
            schema_version: "1.0".into(),
            state,
            active_sessions,
            pending_approvals,
            connection: self.connection,
            source: Source::Live,
            transient_until_ms,
            context,
            tool_category,
            activity_seq: (self.activity_seq != 0).then_some(self.activity_seq),
            seq: self.previous.as_ref().map_or(0, |previous| previous.seq),
        };
        if self.previous.as_ref() != Some(&snapshot) {
            snapshot.seq = snapshot.seq.saturating_add(1);
            self.previous = Some(snapshot.clone());
        }
        snapshot
    }
}
