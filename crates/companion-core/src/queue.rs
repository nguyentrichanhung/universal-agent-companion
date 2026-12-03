use std::collections::VecDeque;
use u2ac_event_protocol::event::AgentEvent;

pub struct EventQueue {
    events: VecDeque<AgentEvent>,
    cap: usize,
    dropped: u64,
}

impl EventQueue {
    pub fn new(cap: usize) -> Self {
        Self {
            events: VecDeque::new(),
            cap,
            dropped: 0,
        }
    }

    pub fn push(&mut self, ev: AgentEvent) {
        if self.events.len() == self.cap {
            self.events.pop_front();
            self.dropped = self.dropped.saturating_add(1);
        }
        if self.cap != 0 {
            self.events.push_back(ev);
        }
    }

    pub fn pop(&mut self) -> Option<AgentEvent> {
        self.events.pop_front()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}
