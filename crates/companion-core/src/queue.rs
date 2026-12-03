use std::collections::VecDeque;

pub struct EventQueue<T> {
    events: VecDeque<T>,
    cap: usize,
    dropped: u64,
}

impl<T> EventQueue<T> {
    pub fn new(cap: usize) -> Self {
        Self {
            events: VecDeque::new(),
            cap,
            dropped: 0,
        }
    }

    pub fn push(&mut self, ev: T) {
        if self.events.len() == self.cap {
            self.events.pop_front();
            self.dropped = self.dropped.saturating_add(1);
        }
        if self.cap != 0 {
            self.events.push_back(ev);
        }
    }

    pub fn pop(&mut self) -> Option<T> {
        self.events.pop_front()
    }

    pub fn dropped(&self) -> u64 {
        self.dropped
    }
}
