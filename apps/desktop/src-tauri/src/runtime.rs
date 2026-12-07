use crate::ingress::{EventInbox, IngressStatus, ReceivedEvent};
use std::vec::IntoIter;
use u2ac_companion_core::{
    demo_script, present, Connection, Core, NoticeList, Override, Source, UiSnapshot, COMPLETED_MS,
};
use u2ac_event_protocol::{event::AgentEvent, presentation::PresentationState};

const MAX_PREVIEW_MS: u64 = 10_000;

pub struct Runtime {
    core: Core,
    queue: EventInbox,
    preview: Option<Override>,
    demo: Option<Demo>,
    previous: Option<UiSnapshot>,
    previous_notices: Option<NoticeList>,
    last_error: Option<String>,
}

impl Runtime {
    pub fn new(start_ms: u64) -> Self {
        Self {
            core: Core::new(start_ms),
            queue: EventInbox::new(start_ms),
            preview: None,
            demo: None,
            previous: None,
            previous_notices: None,
            last_error: None,
        }
    }

    /// Pass this inbox directly to ingress to bound pending events even between ticks.
    pub fn event_inbox(&self) -> EventInbox {
        self.queue.clone()
    }

    pub fn on_event(&mut self, ev: AgentEvent) {
        let seq = self.queue.open_connection();
        self.queue.push(seq, ev);
        self.queue.close_connection(seq);
    }

    pub fn on_status(&mut self, status: IngressStatus) {
        let connection = match status {
            IngressStatus::Listening => {
                self.last_error = None;
                Connection::Listening
            }
            IngressStatus::Error(reason) => {
                self.last_error = Some(reason);
                Connection::Error
            }
        };
        self.core.set_connection(connection);
    }

    pub fn preview(&mut self, state: PresentationState, ms: u64, now_ms: u64) {
        self.demo = None;
        self.preview = Some(Override {
            state,
            source: Source::Preview,
            until_ms: now_ms.saturating_add(ms.min(MAX_PREVIEW_MS)),
        });
    }

    pub fn start_demo(&mut self, now_ms: u64) {
        self.preview = None;
        let script = demo_script();
        // Keep the final completed pose for the reducer's normal completion hold.
        let end_ms = now_ms
            .saturating_add(script.last().map_or(0, |(offset, _)| *offset))
            .saturating_add(COMPLETED_MS);
        self.demo = Some(Demo {
            start_ms: now_ms,
            end_ms,
            core: Core::new(now_ms),
            final_pose_shown: false,
            script: script.into_iter().peekable(),
        });
    }

    pub fn tick(&mut self, now_ms: u64) -> Option<UiSnapshot> {
        self.tick_with_accepted(now_ms, |_, _| {})
    }

    pub fn tick_with_accepted(
        &mut self,
        mut now_ms: u64,
        mut on_accepted: impl FnMut(&AgentEvent, u64),
    ) -> Option<UiSnapshot> {
        for ReceivedEvent { event, received_ms } in self.queue.drain() {
            if self.core.apply(&event, received_ms) {
                on_accepted(&event, received_ms);
            }
            // A peer may have enqueued an event since the caller sampled tick time.
            now_ms = now_ms.max(received_ms);
        }
        let live = self.core.observe(now_ms);
        let demo = self.demo.as_mut().and_then(|demo| demo.advance(now_ms));
        let (mut snapshot, overridden) =
            present(&live, demo.as_ref().or(self.preview.as_ref()), now_ms);
        if !overridden {
            self.preview = None;
            self.demo = None;
        }

        // Compare the presented snapshot, not either reducer's private sequence.
        snapshot.seq = self.previous.as_ref().map_or(0, |previous| previous.seq);
        if self.previous.as_ref() == Some(&snapshot) {
            return None;
        }
        snapshot.seq = snapshot.seq.saturating_add(1);
        self.previous = Some(snapshot.clone());
        Some(snapshot)
    }

    pub fn notices(&mut self, now_ms: u64) -> Option<NoticeList> {
        let list = self.core.notices(now_ms);
        if self.previous_notices.as_ref() == Some(&list) {
            return None;
        }
        self.previous_notices = Some(list.clone());
        Some(list)
    }

    pub fn current_notices(&self) -> NoticeList {
        self.previous_notices
            .clone()
            .unwrap_or_else(NoticeList::empty)
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
}

struct Demo {
    core: Core,
    start_ms: u64,
    end_ms: u64,
    final_pose_shown: bool,
    script: std::iter::Peekable<IntoIter<(u64, AgentEvent)>>,
}

impl Demo {
    fn advance(&mut self, now_ms: u64) -> Option<Override> {
        if self.final_pose_shown {
            return None;
        }
        // Publish the reducer's final idle for one tick before returning to live.
        self.final_pose_shown = now_ms >= self.end_ms;
        while let Some((offset, _)) = self.script.peek() {
            let at_ms = self.start_ms.saturating_add(*offset);
            if at_ms > now_ms {
                break;
            }
            let (_, event) = self.script.next().unwrap();
            self.core.apply(&event, at_ms);
        }
        Some(Override {
            state: self.core.observe(now_ms).state,
            source: Source::Demo,
            until_ms: self.end_ms.max(now_ms.saturating_add(1)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::Runtime;
    use crate::ingress::{EventInbox, IngressStatus};
    use std::sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc,
    };
    use u2ac_companion_core::{demo_script, Connection, NoticeKind, NoticeList, Source};
    use u2ac_event_protocol::{event::EventKind, presentation::PresentationState as P};

    fn runtime_with_clock() -> (Runtime, Arc<AtomicU64>) {
        let mut runtime = Runtime::new(0);
        let (inbox, clock) = EventInbox::test_clock(0);
        runtime.queue = inbox;
        (runtime, clock)
    }

    #[test]
    fn live_drain_only_taps_reducer_accepted_events_at_receipt() {
        use crate::growth::service::{local_time, GrowthService};
        let (mut runtime, clock) = runtime_with_clock();
        let script = demo_script();
        let prompt = script[1].1.clone();
        let tool = script[2].1.clone();
        let success = script.last().unwrap().1.clone();
        let mut rejected = success.clone();
        rejected.event_id = uuid::Uuid::from_u128(200).to_string();
        rejected.turn_id = Some("0000000000000002".into());
        let mut failure = success.clone();
        failure.event = EventKind::TurnFailed;
        failure.event_id = uuid::Uuid::from_u128(201).to_string();
        failure.turn_id = None;
        let mut interrupted = failure.clone();
        interrupted.event = EventKind::TurnInterrupted;
        interrupted.event_id = uuid::Uuid::from_u128(202).to_string();
        let mut growth = GrowthService::open(None, local_time(), 0);
        runtime.start_demo(0);
        for (i, event) in [
            prompt.clone(),
            prompt,
            tool.clone(),
            tool,
            rejected,
            success.clone(),
            success,
            failure.clone(),
            failure,
            interrupted,
        ]
        .into_iter()
        .enumerate()
        {
            clock.store(i as u64 + 11, Relaxed);
            runtime.on_event(event);
        }
        let mut received = vec![];
        runtime.tick_with_accepted(100, |event, ms| {
            received.push(ms);
            growth.on_accepted(event, local_time());
        });
        runtime.tick_with_accepted(6_000, |_, _| panic!("demo must not enter the live tap"));
        assert_eq!(received, [11, 13, 16, 18, 20]);
        let d = growth.data();
        assert_eq!(
            (
                d.prompts,
                d.tools_by_category.shell
                    + d.tools_by_category.read
                    + d.tools_by_category.code_edit
                    + d.tools_by_category.search
                    + d.tools_by_category.test
                    + d.tools_by_category.mcp
                    + d.tools_by_category.subagent
                    + d.tools_by_category.other,
                d.successes,
                d.failures
            ),
            (1, 1, 1, 1)
        );
    }

    #[test]
    fn growth_keeps_dedup_after_core_ring_eviction() {
        use crate::growth::service::{local_time, GrowthService};
        let (mut runtime, clock) = runtime_with_clock();
        let script = demo_script();
        let event = &script[1].1;
        let now = local_time();
        let mut growth = GrowthService::open(None, now, 0);
        runtime.on_event(event.clone());
        runtime.tick_with_accepted(0, |event, _| growth.on_accepted(event, now));
        for i in 0..u2ac_companion_core::DEDUP_WINDOW {
            clock.store(i as u64 + 1, Relaxed);
            let mut filler = script[0].1.clone();
            filler.event_id = uuid::Uuid::from_u128(10_000 + i as u128).to_string();
            runtime.on_event(filler);
            runtime.tick_with_accepted(i as u64 + 1, |event, _| growth.on_accepted(event, now));
        }
        runtime.on_event(event.clone());
        let mut reducer_accepted = false;
        runtime.tick_with_accepted(2_000, |event, _| {
            reducer_accepted = true;
            growth.on_accepted(event, now);
        });
        assert!(reducer_accepted);
        assert_eq!(growth.data().prompts, 1);
    }

    #[test]
    fn stalled_peer_blocks_the_tick_until_the_hold_expires() {
        // The wait-duration decision is covered by
        // ingress::tests::waiter_wakes_when_the_blocker_hold_expires; the real-clock
        // condvar wake at hold expiry is not tested end to end.
        let (mut runtime, clock) = runtime_with_clock();
        assert_eq!(runtime.tick(0).unwrap().state, P::Idle);
        let inbox = runtime.event_inbox();
        let stalled = inbox.open_connection();
        let later = inbox.open_connection();
        inbox.push(later, demo_script()[2].1.clone());
        inbox.close_connection(later);

        clock.store(10, Relaxed);
        assert!(runtime.tick(10).is_none(), "bypassed a live blocker");
        clock.store(250, Relaxed);
        assert_eq!(runtime.tick(250).unwrap().state, P::Reading);
        inbox.close_connection(stalled);
    }

    #[test]
    fn same_tick_prefers_the_more_recent_session() {
        use u2ac_event_protocol::event::{Provider, ToolCategory};
        let (mut runtime, clock) = runtime_with_clock();
        let mut earlier = demo_script()[2].1.clone();
        let later = earlier.clone();
        earlier.event_id = demo_script()[3].1.event_id.clone();
        earlier.provider = Provider::Codex; // Wins the lexical tie-break.
        earlier.payload.tool_category = Some(ToolCategory::Shell);
        runtime.on_event(earlier);
        clock.store(2, Relaxed);
        runtime.on_event(later);
        let snapshot = runtime.tick(runtime.queue.now_ms()).unwrap();
        assert_eq!(snapshot.active_sessions, 2);
        assert_eq!(snapshot.state, P::Reading);
    }

    #[test]
    fn tick_emits_only_on_change() {
        let mut runtime = Runtime::new(0);
        let idle = runtime.tick(0).unwrap();
        assert_eq!(idle.state, P::Idle);
        assert!(runtime.tick(1).is_none());

        runtime.preview(P::Working, 20_000, 2);
        let preview = runtime.tick(2).unwrap();
        assert_eq!(preview.state, P::Working);
        assert_eq!(preview.source, Source::Preview);
        assert_eq!(preview.transient_until_ms, Some(10_002));
        assert!(preview.seq > idle.seq);
        assert!(runtime.tick(10_001).is_none());
        let live = runtime.tick(10_002).unwrap();
        assert_eq!(live.state, P::Idle);
        assert_eq!(live.source, Source::Live);
        assert!(live.seq > preview.seq);
        assert!(runtime.tick(10_003).is_none());
    }

    #[test]
    fn empty_notices_are_reported_once() {
        let mut runtime = Runtime::new(0);
        runtime.tick(0);
        assert_eq!(runtime.notices(0), Some(NoticeList::empty()));
        assert_eq!(runtime.notices(1), None);
    }

    #[test]
    fn notices_emit_only_on_change() {
        let (mut runtime, _) = runtime_with_clock();
        let script = demo_script();
        runtime.tick(0);
        assert_eq!(runtime.notices(0), Some(NoticeList::empty()));
        for index in [0, 1, 8] {
            runtime.on_event(script[index].1.clone());
        }
        runtime.tick(1);
        let waiting = runtime.notices(1).unwrap();
        assert_eq!(waiting.items.len(), 1);
        assert_eq!(waiting.items[0].kind, NoticeKind::Approval);
        assert_eq!(runtime.notices(2), None);

        runtime.on_event(script[9].1.clone()); // The pending tool completed.
        runtime.tick(3);
        assert_eq!(runtime.notices(3), Some(NoticeList::empty()));
        assert_eq!(runtime.notices(4), None);
    }

    #[test]
    fn notices_ignore_demo_and_preview() {
        let (mut runtime, clock) = runtime_with_clock();
        runtime.start_demo(0);
        let demo = runtime.tick(12_000).unwrap();
        assert_eq!((demo.source, demo.state), (Source::Demo, P::Waiting));
        assert_eq!(runtime.notices(12_000), Some(NoticeList::empty()));

        runtime.preview(P::Waiting, 10_000, 12_001);
        let preview = runtime.tick(12_001).unwrap();
        assert_eq!(
            (preview.source, preview.state),
            (Source::Preview, P::Waiting)
        );
        assert_eq!(runtime.notices(12_001), None);

        let script = demo_script();
        clock.store(12_002, Relaxed);
        for index in [0, 1, 11] {
            runtime.on_event(script[index].1.clone());
        }
        runtime.tick(12_002);
        assert_eq!(runtime.previous.as_ref().unwrap().source, Source::Preview);
        let live = runtime.notices(12_002).unwrap();
        assert_eq!(live.items.len(), 1);
        assert_eq!(live.items[0].kind, NoticeKind::Done);
    }

    #[test]
    fn done_notice_expires_without_events() {
        let (mut runtime, clock) = runtime_with_clock();
        let script = demo_script();
        runtime.on_event(script[0].1.clone());
        runtime.on_event(script[1].1.clone());
        runtime.tick(0);
        assert_eq!(runtime.notices(0), Some(NoticeList::empty()));

        let done_at = 200;
        clock.store(done_at, Relaxed);
        runtime.on_event(script[11].1.clone());
        runtime.tick(done_at);
        let notices = runtime.notices(done_at).unwrap();
        assert_eq!(notices.items.len(), 1);
        assert_eq!(notices.items[0].kind, NoticeKind::Done);
        runtime.tick(done_at + 9_999);
        assert_eq!(runtime.notices(done_at + 9_999), None);
        assert!(runtime.tick(done_at + 10_000).is_none());
        assert_eq!(runtime.notices(done_at + 10_000), Some(NoticeList::empty()));
    }

    #[test]
    fn demo_runs_through_working_then_ends() {
        let mut runtime = Runtime::new(40);
        runtime.tick(40).unwrap();
        runtime.start_demo(50);
        let demo = runtime.tick(50).unwrap();
        assert_eq!(demo.source, Source::Demo);
        let working = runtime.tick(15_050).unwrap();
        assert_eq!(working.state, P::Working);
        assert_eq!(working.source, Source::Demo);
        assert_eq!(working.active_sessions, 0);
        assert_eq!(working.pending_approvals, 0);
        assert!(working.seq > demo.seq);
        let completed = runtime.tick(18_549).unwrap();
        assert_eq!(completed.state, P::Completed);
        assert_eq!(completed.source, Source::Demo);
        let final_idle = runtime.tick(18_550).unwrap();
        assert_eq!(final_idle.state, P::Idle);
        assert_eq!(final_idle.source, Source::Demo);
        let live = runtime.tick(18_800).unwrap();
        assert_eq!(live.state, P::Idle);
        assert_eq!(live.source, Source::Live);
        assert!(live.seq > final_idle.seq);
    }

    #[test]
    fn live_waiting_and_errors_cancel_overrides() {
        for (kind, expected) in [
            (EventKind::ApprovalRequested, P::Waiting),
            (EventKind::TurnFailed, P::Error),
        ] {
            let (mut runtime, clock) = runtime_with_clock();
            runtime.on_event(demo_script()[1].1.clone());
            runtime.tick(0).unwrap();
            if expected == P::Waiting {
                runtime.start_demo(1);
            } else {
                runtime.preview(P::Working, 10_000, 1);
            }
            assert_ne!(runtime.tick(1).unwrap().source, Source::Live);
            let mut ev = demo_script()[8].1.clone();
            ev.event = kind;
            clock.store(2, Relaxed);
            runtime.on_event(ev);
            let live = runtime.tick(2).unwrap();
            assert_eq!(live.state, expected);
            assert_eq!(live.source, Source::Live);
            if expected == P::Waiting {
                let mut resolved = demo_script()[9].1.clone();
                resolved.event = EventKind::ApprovalResolved;
                clock.store(3, Relaxed);
                runtime.on_event(resolved);
                assert_eq!(runtime.tick(3).unwrap().source, Source::Live);
            } else {
                assert_eq!(runtime.tick(4_002).unwrap().source, Source::Live);
            }
        }
    }

    #[test]
    fn connection_failure_preserves_the_live_reducer() {
        let (mut runtime, _) = runtime_with_clock();
        runtime.on_event(demo_script()[2].1.clone());
        assert_eq!(runtime.tick(0).unwrap().state, P::Reading);
        runtime.on_status(IngressStatus::Error("không có quyền".into()));
        let failed = runtime.tick(1).unwrap();
        assert_eq!(failed.connection, Connection::Error);
        assert_eq!(failed.state, P::Disconnected);
        assert_eq!(runtime.last_error(), Some("không có quyền"));
        runtime.on_status(IngressStatus::Listening);
        assert_eq!(runtime.tick(2).unwrap().state, P::Reading);
        assert_eq!(runtime.last_error(), None);
    }

    fn assert_disconnect_hides_override_and_notice(source: Source) {
        let (mut runtime, _) = runtime_with_clock();
        let script = demo_script();
        for index in [0, 1, 11] {
            runtime.on_event(script[index].1.clone());
        }
        match source {
            Source::Preview => runtime.preview(P::Working, 10_000, 0),
            Source::Demo => runtime.start_demo(0),
            Source::Live => unreachable!(),
        }
        assert_eq!(runtime.tick(0).unwrap().source, source);
        let notices = runtime.notices(0).unwrap();
        assert_eq!(notices.items.len(), 1);
        assert_eq!(notices.items[0].kind, NoticeKind::Done);

        runtime.on_status(IngressStatus::Error("không có quyền".into()));
        let failed = runtime.tick(1).unwrap();
        assert_eq!(runtime.notices(1), Some(NoticeList::empty()));
        assert_eq!(failed.connection, Connection::Error);
        assert_eq!(failed.state, P::Disconnected);
        assert_eq!(failed.source, Source::Live);
        assert_eq!(failed.transient_until_ms, None);

        runtime.on_status(IngressStatus::Listening);
        let reconnected = runtime.tick(2).unwrap();
        assert_eq!(
            (reconnected.state, reconnected.source),
            (P::Completed, Source::Live)
        );
        assert_eq!(runtime.notices(2), Some(notices));
    }

    #[test]
    fn disconnect_hides_preview_and_notice() {
        assert_disconnect_hides_override_and_notice(Source::Preview);
    }

    #[test]
    fn disconnect_hides_demo_and_notice() {
        assert_disconnect_hides_override_and_notice(Source::Demo);
    }

    #[test]
    fn queue_overflow_counts_drops() {
        let (mut runtime, _) = runtime_with_clock();
        runtime.on_event(demo_script()[2].1.clone());
        for _ in 0..256 {
            runtime.on_event(demo_script()[0].1.clone());
        }
        assert_eq!(runtime.queue.dropped(), 1);
        assert_eq!(runtime.tick(0).unwrap().state, P::Idle);
    }
}
