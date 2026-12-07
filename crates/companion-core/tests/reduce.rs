use std::sync::atomic::{AtomicU64, Ordering};
use u2ac_companion_core::{
    demo_script, present, Connection, Core, EventQueue, Override, Source, UiSnapshot, DEDUP_WINDOW,
    QUEUE_CAP, SLEEP_MS, STALE_MS,
};
use u2ac_event_protocol::{
    event::{validate, AgentEvent, EventKind as E, Payload, Provider, ToolCategory as T},
    presentation::PresentationState as P,
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn event_id(n: u64) -> String {
    format!("00000000-0000-4000-8000-{n:012x}")
}

fn event(kind: E, id: &str, category: Option<T>, session: &str) -> AgentEvent {
    AgentEvent {
        schema_version: "1.0".into(),
        event_id: event_id(NEXT_ID.fetch_add(1, Ordering::Relaxed)),
        provider: Provider::Claude,
        host_id: "local".into(),
        session_id: session.into(),
        turn_id: None,
        tool_call_id: if id.is_empty() { None } else { Some(id.into()) },
        event: kind,
        occurred_at: "2026-01-01T00:00:00Z".into(),
        payload: Payload {
            tool_category: category,
            ..Payload::default()
        },
        session_label: None,
    }
}
fn apply(s: &mut Core, k: E, id: &str, c: Option<T>, session: &str, t: u64) {
    s.apply(&event(k, id, c, session), t);
}
#[test]
fn working_keeps_category_and_activity() {
    let mut core = Core::new(0);
    assert_eq!(core.observe(0).activity_seq, None);
    let mcp_event = event(E::ToolStarted, "a", Some(T::Mcp), "s");
    assert!(core.apply(&mcp_event, 1));
    let mcp = core.observe(1);
    let other_event = event(E::ToolStarted, "b", Some(T::Other), "s");
    assert!(core.apply(&other_event, 2));
    let other = core.observe(2);
    assert_eq!((mcp.state, other.state), (P::Working, P::Working));
    assert_eq!(mcp.tool_category, Some(T::Mcp));
    assert_eq!(other.tool_category, Some(T::Other));
    assert_eq!(other.activity_seq, mcp.activity_seq.map(|n| n + 1));
    assert!(!core.apply(&other_event, 3));
    assert_eq!(core.observe(3).activity_seq, other.activity_seq);
    let same = event(E::ToolStarted, "b", Some(T::Other), "s");
    assert!(core.apply(&same, 4));
    let next = core.observe(4);
    assert_eq!(
        next,
        UiSnapshot {
            activity_seq: other.activity_seq.map(|n| n + 1),
            seq: other.seq + 1,
            ..other
        }
    );
    let ov = Override {
        state: P::Working,
        source: Source::Preview,
        until_ms: 100,
    };
    let (preview, _) = present(&next, Some(&ov), 4);
    assert_eq!((preview.tool_category, preview.activity_seq), (None, None));
    apply(&mut core, E::ApprovalRequested, "b", None, "s", 5);
    let waiting = core.observe(5);
    assert_eq!((waiting.state, waiting.tool_category), (P::Waiting, None));
}

#[test]
fn category_belongs_to_winning_session_only() {
    let mut core = Core::new(0);
    apply(&mut core, E::ToolStarted, "a", Some(T::Shell), "a", 1);
    apply(&mut core, E::ApprovalRequested, "b", None, "b", 2);
    let waiting = core.observe(2);
    assert_eq!((waiting.state, waiting.tool_category), (P::Waiting, None));
    core.set_connection(Connection::Disconnected);
    assert_eq!(core.observe(3).tool_category, None);
}

#[test]
fn turn_lifecycle() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    assert_eq!(s.observe(0).state, P::Processing);
    apply(&mut s, E::ToolStarted, "a", Some(T::CodeEdit), "s", 1);
    assert_eq!(s.observe(1).state, P::Coding);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 2);
    assert_eq!(s.observe(2).state, P::Processing);
    apply(&mut s, E::TurnCompleted, "", None, "s", 3);
    assert_eq!(s.observe(3).state, P::Completed);
    assert_eq!(s.observe(2004).state, P::Idle);
}
#[test]
fn parallel_tools_keep_working() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s", 0);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s", 1);
    assert_eq!(s.observe(1).state, P::Terminal);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 2);
    assert_eq!(s.observe(2).state, P::Reading);
}
#[test]
fn approval_cleared_only_by_same_tool() {
    let mut s = Core::new(0);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 0);
    apply(&mut s, E::ApprovalRequested, "b", None, "s", 1);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 2);
    assert_eq!(s.observe(2).state, P::Waiting);
}
#[test]
fn failure_is_not_completion() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnFailed, "", None, "s", 5);
    assert_eq!(s.observe(5).state, P::Error);
    assert_eq!(s.observe(4005).state, P::Idle);
}
#[test]
fn sessions_are_isolated() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s2", 0);
    apply(&mut s, E::TurnCompleted, "", None, "s1", 1);
    assert_eq!(s.observe(1).state, P::Reading);
}
#[test]
fn duplicate_tool_completed_is_harmless() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 1);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 2);
    assert_eq!(s.observe(2).state, P::Processing);
}
#[test]
fn precedence_and_timeouts() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Shell), "s", 0);
    apply(&mut s, E::ToolFailed, "b", None, "s", 1);
    assert_eq!(s.observe(1).state, P::Error);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 2);
    assert_eq!(s.observe(2).state, P::Waiting);
    apply(&mut s, E::ApprovalResolved, "a", None, "s", 3);
    assert_eq!(s.observe(4001).state, P::Terminal);
    apply(&mut s, E::TurnInterrupted, "", None, "s", 4002);
    assert_eq!(s.observe(4002).state, P::Interrupted);
    assert_eq!(s.observe(6002).state, P::Idle);
}
#[test]
fn latest_session_breaks_priority_ties() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s1", 1);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s2", 2);
    assert_eq!(s.observe(2).state, P::Terminal);
}
#[test]
fn approval_without_id_attaches_to_unique_matching_tool() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s", 0);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s", 1);
    apply(&mut s, E::ApprovalRequested, "", Some(T::Shell), "s", 2);
    assert_eq!(s.observe(2).state, P::Waiting);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 3);
    assert_eq!(s.observe(3).state, P::Waiting);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 4);
    assert_ne!(s.observe(4).state, P::Waiting);
}
#[test]
fn approval_without_any_tool_is_cleared_by_turn_end() {
    let mut s = Core::new(0);
    apply(&mut s, E::ApprovalRequested, "", None, "s", 0);
    assert_eq!(s.observe(0).state, P::Waiting);
    apply(&mut s, E::TurnCompleted, "", None, "s", 1);
    assert_eq!(s.observe(1).state, P::Completed);
}
#[test]
fn unattributed_approval_survives_tool_completion_or_failure() {
    for kind in [E::ToolCompleted, E::ToolFailed] {
        let mut s = Core::new(0);
        apply(&mut s, E::ApprovalRequested, "", None, "s", 0);
        apply(&mut s, kind, "", None, "other", 1);
        assert_eq!(s.observe(1).state, P::Waiting);
        apply(&mut s, kind, "", None, "s", 2);
        assert_eq!(s.observe(2).state, P::Waiting);
        apply(&mut s, E::SessionEnded, "", None, "other", 3);
        // The other session may retain a tool-failure transient until 4002.
        apply(&mut s, E::TurnStarted, "", None, "s", 4004);
        assert_eq!(s.observe(4004).state, P::Processing);
    }
}

#[test]
fn new_turn_clears_denied_approval() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Shell), "s", 1);
    apply(&mut s, E::ApprovalRequested, "", None, "s", 2);
    assert_eq!(s.observe(2).state, P::Waiting);
    apply(&mut s, E::TurnStarted, "", None, "s", 3);
    assert_eq!(s.observe(3).state, P::Processing);
}

#[test]
fn real_fixtures_end_idle() {
    for provider in ["claude", "codex"] {
        let dir = format!("{}/../../fixtures/{provider}", env!("CARGO_MANIFEST_DIR"));
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_none_or(|ext| ext != "jsonl") {
                continue;
            }
            let interactive_claude =
                provider == "claude" && path.file_name().unwrap() == "interactive-linux.jsonl";
            let mut s = Core::new(0);
            let mut first_approval_seen = false;
            let mut last_now = 0;
            for (i, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                let event: AgentEvent = serde_json::from_str(line).unwrap();
                last_now = (i as u64 + 1) * 100;
                s.apply(&event, last_now);
                if interactive_claude && !first_approval_seen && event.event == E::ApprovalRequested
                {
                    assert_eq!(
                        s.observe(last_now).state,
                        P::Waiting,
                        "{} line {}",
                        path.display(),
                        i + 1
                    );
                    first_approval_seen = true;
                }
            }
            assert!(
                !interactive_claude || first_approval_seen,
                "no approval in {}",
                path.display()
            );
            assert_eq!(
                s.observe(last_now + 5000).state,
                P::Idle,
                "{}",
                path.display()
            );
        }
    }
}

#[test]
fn unrelated_completion_preserves_attached_and_unattributed_approvals() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Shell), "s", 1);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s", 2);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 3);
    apply(&mut s, E::ApprovalRequested, "", Some(T::Shell), "s", 4);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 5);
    assert_eq!(s.observe(5).state, P::Waiting);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 6);
    assert_eq!(s.observe(6).state, P::Waiting);
    apply(&mut s, E::SessionEnded, "", None, "s", 7);
    assert_eq!(s.observe(7).state, P::Idle);
}

#[test]
fn duplicate_event_id_ignored() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    let tool = event(E::ToolStarted, "a", Some(T::Shell), "s");
    assert!(s.apply(&tool, 1));
    assert!(!s.apply(&tool, 2));
    apply(&mut s, E::ToolCompleted, "a", None, "s", 3);
    assert_eq!(s.observe(3).state, P::Processing);
}

#[test]
fn dedup_evicts_oldest_event_id() {
    let mut s = Core::new(0);
    let oldest = event(E::SessionStarted, "", None, "s");
    assert!(s.apply(&oldest, 0));
    for n in 1..DEDUP_WINDOW as u64 {
        apply(&mut s, E::SessionStarted, "", None, "s", n);
    }
    assert!(!s.apply(&oldest, DEDUP_WINDOW as u64));
    apply(
        &mut s,
        E::SessionStarted,
        "",
        None,
        "s",
        DEDUP_WINDOW as u64,
    );
    assert!(s.apply(&oldest, DEDUP_WINDOW as u64 + 1));
}

#[test]
fn stale_turn_id_does_not_close_new_turn() {
    let mut s = Core::new(0);
    for (now, id) in [(0, "a"), (1, "b")] {
        let mut start = event(E::TurnStarted, "", None, "s");
        start.turn_id = Some(id.into());
        assert!(s.apply(&start, now));
    }
    let mut end = event(E::TurnCompleted, "", None, "s");
    end.turn_id = Some("a".into());
    assert!(!s.apply(&end, 2));
    assert_eq!(s.observe(2).state, P::Processing);
    assert_eq!(s.observe(STALE_MS + 1).state, P::Unknown);
}

#[test]
fn turn_end_without_id_closes_open_turn() {
    let mut s = Core::new(0);
    let mut start = event(E::TurnStarted, "", None, "s");
    start.turn_id = Some("a".into());
    assert!(s.apply(&start, 0));
    apply(&mut s, E::TurnCompleted, "", None, "s", 1);
    let snapshot = s.observe(1);
    assert_eq!(snapshot.state, P::Completed);
    assert_eq!(snapshot.active_sessions, 0);
    assert_eq!(snapshot.transient_until_ms, Some(2001));
}

#[test]
fn subagent_end_never_ends_turn() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, E::SubagentEnded, "", None, "s", 1);
    apply(&mut s, E::SubagentEnded, "", None, "s", 2);
    assert_eq!(s.observe(2).state, P::Processing);
    apply(&mut s, E::SubagentStarted, "", None, "s", 3);
    assert_eq!(s.observe(3).state, P::Working);
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s", 4);
    apply(&mut s, E::SubagentEnded, "", None, "s", 5);
    assert_eq!(s.observe(5).state, P::Reading);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 6);
    assert_eq!(s.observe(6).state, P::Processing);
}

#[test]
fn stale_active_session_becomes_unknown() {
    let mut s = Core::new(0);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 0);
    assert_eq!(s.observe(STALE_MS - 1).state, P::Waiting);
    let snapshot = s.observe(STALE_MS);
    assert_eq!(snapshot.state, P::Unknown);
    assert_eq!(snapshot.active_sessions, 1);
    assert_eq!(snapshot.pending_approvals, 1);
    apply(&mut s, E::ApprovalResolved, "a", None, "s", STALE_MS + 1);
    assert_eq!(s.observe(STALE_MS + 1).state, P::Idle);
}

#[test]
fn stale_child_only_session_becomes_unknown_and_recovers() {
    let mut s = Core::new(0);
    apply(&mut s, E::SubagentStarted, "", None, "s", 0);
    let working = s.observe(STALE_MS - 1);
    assert_eq!((working.state, working.active_sessions), (P::Working, 0));
    let stale = s.observe(STALE_MS);
    assert_eq!((stale.state, stale.active_sessions), (P::Unknown, 0));

    apply(&mut s, E::SessionStarted, "", None, "s", STALE_MS + 1);
    let recovered = s.observe(STALE_MS + 1);
    assert_eq!(
        (recovered.state, recovered.active_sessions),
        (P::Working, 0)
    );
    apply(&mut s, E::SubagentEnded, "", None, "s", STALE_MS + 2);
    assert_eq!(s.observe(STALE_MS + 2).state, P::Idle);
    assert_eq!(s.observe(2 * STALE_MS + 2).state, P::Sleeping);
}

#[test]
fn stale_child_only_session_recovers_without_intervening_observe() {
    let mut s = Core::new(0);
    apply(&mut s, E::SubagentStarted, "", None, "s", 0);
    apply(&mut s, E::SessionStarted, "", None, "s", STALE_MS);
    let snapshot = s.observe(STALE_MS);
    assert_eq!((snapshot.state, snapshot.active_sessions), (P::Working, 0));
}

#[test]
fn stale_idle_session_dropped() {
    let mut s = Core::new(0);
    apply(&mut s, E::SessionStarted, "", None, "s", 0);
    apply(&mut s, E::SessionStarted, "", None, "keep-awake", 1);
    assert_eq!(s.observe(STALE_MS).state, P::Idle);
    assert!(!s.apply(&event(E::SessionEnded, "", None, "s"), STALE_MS));
    assert!(s.apply(&event(E::SessionEnded, "", None, "keep-awake"), STALE_MS));
}

#[test]
fn sleeping_after_quiet_period() {
    let mut s = Core::new(12);
    assert_eq!(s.observe(12 + SLEEP_MS - 1).state, P::Idle);
    assert_eq!(s.observe(12 + SLEEP_MS).state, P::Sleeping);
    apply(&mut s, E::SessionStarted, "", None, "s", 13 + SLEEP_MS);
    apply(&mut s, E::SessionEnded, "", None, "s", 14 + SLEEP_MS);
    assert_eq!(s.observe(14 + SLEEP_MS).state, P::Idle);
    assert_eq!(s.observe(14 + 2 * SLEEP_MS).state, P::Sleeping);
}

#[test]
fn disconnected_overrides_state() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    for connection in [Connection::Disconnected, Connection::Error] {
        s.set_connection(connection);
        let snapshot = s.observe(1);
        assert_eq!(snapshot.state, P::Disconnected);
        assert_eq!(snapshot.active_sessions, 1);
        assert_eq!(snapshot.connection, connection);
        assert_eq!(snapshot.transient_until_ms, None);
    }
    s.set_connection(Connection::Listening);
    assert_eq!(s.observe(2).state, P::Processing);
}

#[test]
fn error_transient_4s() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnFailed, "", None, "s", 100);
    let error = s.observe(4099);
    assert_eq!(error.state, P::Error);
    assert_eq!(error.transient_until_ms, Some(4100));
    let idle = s.observe(4100);
    assert_eq!(idle.state, P::Idle);
    assert_eq!(idle.transient_until_ms, None);
}

#[test]
fn seq_increments_only_on_change() {
    let mut s = Core::new(0);
    let idle = s.observe(0);
    assert_eq!(s.observe(1), idle);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 2);
    let waiting = s.observe(2);
    assert_eq!(waiting.seq, idle.seq + 1);
    assert_eq!(waiting.pending_approvals, 1);
    apply(&mut s, E::ApprovalRequested, "b", None, "s", 3);
    let two_waiting = s.observe(3);
    assert_eq!(two_waiting.seq, waiting.seq + 1);
    assert_eq!(two_waiting.state, waiting.state);
    assert_eq!(two_waiting.pending_approvals, 2);
    apply(&mut s, E::ApprovalRequested, "b", None, "s", 4);
    let repeated = s.observe(5);
    assert_eq!(
        repeated.activity_seq,
        two_waiting.activity_seq.map(|n| n + 1)
    );
    assert_eq!(repeated.seq, two_waiting.seq + 1);
}

#[test]
fn provider_and_session_key_break_remaining_ties() {
    let mut s = Core::new(0);
    let mut codex = event(E::ToolStarted, "a", Some(T::Shell), "a");
    codex.provider = Provider::Codex;
    assert!(s.apply(&codex, 0));
    apply(&mut s, E::ToolStarted, "b", Some(T::Read), "a", 0);
    apply(&mut s, E::ToolStarted, "c", Some(T::Search), "z", 0);
    let snapshot = s.observe(0);
    assert_eq!(snapshot.active_sessions, 3);
    assert_eq!(snapshot.state, P::Terminal);
    let mut end = event(E::SessionEnded, "", None, "a");
    end.provider = Provider::Codex;
    assert!(s.apply(&end, 1));
    assert_eq!(s.observe(1).state, P::Searching);
}

#[test]
fn queue_drops_oldest() {
    let mut queue = EventQueue::new(QUEUE_CAP);
    for n in 1..=300 {
        let mut ev = event(E::SessionStarted, "", None, "s");
        ev.event_id = event_id(n);
        queue.push(ev);
    }
    assert_eq!(queue.dropped(), 44);
    for n in 45..=300 {
        assert_eq!(queue.pop().unwrap().event_id, event_id(n));
    }
    assert!(queue.pop().is_none());
}

#[test]
fn zero_capacity_queue_drops_every_event() {
    let mut queue = EventQueue::new(0);
    queue.push(event(E::SessionStarted, "", None, "s"));
    assert!(queue.pop().is_none());
    assert_eq!(queue.dropped(), 1);
}

#[test]
fn live_waiting_beats_override() {
    let mut s = Core::new(0);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 0);
    let live = s.observe(0);
    let ov = Override {
        state: P::Completed,
        source: Source::Preview,
        until_ms: 1000,
    };
    assert_eq!(present(&live, Some(&ov), 0), (live, false));
}

#[test]
fn live_error_beats_demo() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnFailed, "", None, "s", 0);
    let live = s.observe(0);
    let ov = Override {
        state: P::Working,
        source: Source::Demo,
        until_ms: 1000,
    };
    assert_eq!(present(&live, Some(&ov), 0), (live, false));
}

#[test]
fn override_expires() {
    let live = Core::new(0).observe(1000);
    let ov = Override {
        state: P::Completed,
        source: Source::Preview,
        until_ms: 1000,
    };
    assert_eq!(present(&live, Some(&ov), 1000), (live.clone(), false));
    assert_eq!(present(&live, None, 1000), (live, false));
}

#[test]
fn override_shown_when_live_is_working() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Other), "s", 0);
    let live = s.observe(0);
    assert_eq!(live.state, P::Working);
    let ov = Override {
        state: P::Completed,
        source: Source::Preview,
        until_ms: 1000,
    };
    let (shown, keep) = present(&live, Some(&ov), 999);
    assert!(keep);
    assert_eq!(
        shown,
        UiSnapshot {
            state: P::Completed,
            source: Source::Preview,
            transient_until_ms: Some(1000),
            tool_category: None,
            activity_seq: None,
            ..live
        }
    );
}

#[test]
fn demo_script_drives_core_through_working_and_completed() {
    let mut s = Core::new(0);
    let script = demo_script();
    let mut states = Vec::new();
    for (i, (now, ev)) in script.iter().enumerate() {
        assert_eq!(*now, i as u64 * 1500);
        validate(ev).unwrap();
        assert!(s.apply(ev, *now));
        states.push(s.observe(*now).state);
    }
    assert_eq!(
        states,
        [
            P::Idle,
            P::Processing,
            P::Reading,
            P::Processing,
            P::Coding,
            P::Terminal,
            P::Terminal,
            P::Processing,
            P::Waiting,
            P::Processing,
            P::Working,
            P::Completed
        ]
    );
    assert_eq!(s.observe(script.last().unwrap().0 + 2000).state, P::Idle);
}

#[test]
fn snapshot_serializes_only_presentation_data() {
    let mut s = Core::new(0);
    s.set_connection(Connection::Error);
    let snapshot = s.observe(0);
    let mut value = serde_json::to_value(&snapshot).unwrap();
    assert_eq!(
        value,
        serde_json::json!({
            "schema_version": "1.0", "state": "disconnected", "active_sessions": 0,
            "pending_approvals": 0, "connection": "error", "source": "live",
            "transient_until_ms": null, "seq": snapshot.seq
        })
    );
    assert_eq!(
        serde_json::from_value::<UiSnapshot>(value.clone()).unwrap(),
        snapshot
    );
    value["unexpected"] = true.into();
    assert!(serde_json::from_value::<UiSnapshot>(value).is_err());
}

#[test]
fn uncorrelated_tool_end_updates_liveness_without_closing_tool() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Shell), "s", 0);
    assert!(s.apply(&event(E::ToolCompleted, "", None, "s"), STALE_MS - 1));
    assert_eq!(s.observe(STALE_MS).state, P::Terminal);
    assert_eq!(s.observe(2 * STALE_MS - 1).state, P::Unknown);
}

fn assert_ended_transient(kind: E, state: P, duration: u64) {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, kind, "", None, "s", 100);
    apply(&mut s, E::SessionEnded, "", None, "s", 110);
    let snapshot = s.observe(120);
    assert_eq!(
        (
            snapshot.state,
            snapshot.transient_until_ms,
            snapshot.active_sessions
        ),
        (state, Some(100 + duration), 0)
    );
    assert_eq!(s.observe(100 + duration).state, P::Idle);
}
#[test]
fn session_end_keeps_completed_transient() {
    assert_ended_transient(E::TurnCompleted, P::Completed, 2000);
}
#[test]
fn session_end_keeps_refreshed_completed_transient_after_duplicate_completion() {
    let mut core = Core::new(0);
    for (at, kind) in [
        (0, E::TurnStarted),
        (10, E::TurnCompleted),
        (11, E::SessionEnded),
        (12, E::TurnCompleted),
        (13, E::SessionEnded),
    ] {
        assert!(core.apply(&event(kind, "", None, "s"), at), "{kind:?}");
    }
    let snapshot = core.observe(2011);
    assert_eq!(snapshot.state, P::Completed);
    assert_eq!(snapshot.transient_until_ms, Some(2012));
    assert_eq!(core.observe(2012).state, P::Idle);
    assert_eq!(core.notices(10_009).items.len(), 1);
    assert!(core.notices(10_010).items.is_empty());
}

#[test]
fn session_end_keeps_error_transient() {
    assert_ended_transient(E::TurnFailed, P::Error, 4000);
}
#[test]
fn session_end_keeps_interrupted_transient() {
    assert_ended_transient(E::TurnInterrupted, P::Interrupted, 2000);
}
#[test]
fn session_end_without_turn_end_removes_immediately() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, E::SessionEnded, "", None, "s", 10);
    assert_eq!(s.observe(10).state, P::Idle);
}
#[test]
fn ended_session_contributes_only_transient_and_later_event_is_fresh() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnFailed, "", None, "s", 1);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 2);
    apply(&mut s, E::SubagentStarted, "", None, "s", 3);
    apply(&mut s, E::SessionEnded, "", None, "s", 4);
    let snap = s.observe(4);
    assert_eq!(
        (snap.state, snap.active_sessions, snap.pending_approvals),
        (P::Error, 0, 0)
    );
    apply(&mut s, E::SessionStarted, "", None, "s", 5);
    assert_eq!(s.observe(5).state, P::Idle);
}

#[test]
fn session_end_keeps_tool_failure_transient_without_turn_end() {
    let mut s = Core::new(0);
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, E::ToolFailed, "a", None, "s", 100);
    apply(&mut s, E::SessionEnded, "", None, "s", 110);
    let snapshot = s.observe(120);
    assert_eq!(
        (
            snapshot.state,
            snapshot.transient_until_ms,
            snapshot.active_sessions
        ),
        (P::Error, Some(4100), 0)
    );
    assert_eq!(s.observe(4100).state, P::Idle);
}

#[test]
fn late_older_receipt_does_not_reorder_sessions() {
    let mut s = Core::new(0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "a", 100);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "b", 50);
    apply(&mut s, E::SessionStarted, "", None, "a", 10);
    assert_eq!(s.observe(100).state, P::Reading);
}

#[test]
fn late_older_receipt_does_not_start_sleep_early() {
    let mut s = Core::new(0);
    apply(&mut s, E::SessionStarted, "", None, "s", 100);
    apply(&mut s, E::SessionStarted, "", None, "s", 10);
    assert_eq!(s.observe(100 + SLEEP_MS - 1).state, P::Idle);
    assert_eq!(s.observe(100 + SLEEP_MS).state, P::Sleeping);
}

#[test]
fn duplicate_registrations_give_same_pose_after_each_pair() {
    // Two registrations of the hook (G2: an old project hook next to the plugin) deliver
    // every event twice: same session, new event_id, 5–50 ms apart.
    let script = [
        (E::SessionStarted, "", None),
        (E::TurnStarted, "", None),
        (E::ToolStarted, "a", Some(T::Shell)),
        (E::ToolStarted, "b", Some(T::Read)),
        (E::ToolCompleted, "b", None),
        (E::ToolCompleted, "a", None),
        (E::TurnCompleted, "", None),
    ];
    let mut once = Core::new(0);
    let mut twice = Core::new(0);
    for (i, (k, id, c)) in script.iter().enumerate() {
        let t = 1000 * (i as u64 + 1);
        apply(&mut once, *k, id, *c, "s", t);
        apply(&mut twice, *k, id, *c, "s", t);
        apply(&mut twice, *k, id, *c, "s", t + 30);
        assert_eq!(
            once.observe(t + 30).state,
            twice.observe(t + 30).state,
            "after {k:?}"
        );
    }
    // The second completion restarts the Completed timer, so it ends 30 ms later.
    assert_eq!(once.observe(9000).state, P::Idle);
    assert_eq!(twice.observe(9000).state, P::Completed);
    assert_eq!(twice.observe(9030).state, P::Idle);
}

#[test]
fn presentation_unchanged_by_notices() {
    use serde_json::Value;
    use std::{fs, path::Path};

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden");
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|ext| ext != "jsonl") {
            continue;
        }
        let mut core = Core::new(0);
        for (line_no, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
            let row: Value = serde_json::from_str(line).unwrap();
            let at = row["at_ms"].as_u64().unwrap();
            if let Some(control) = row.get("control") {
                core.set_connection(serde_json::from_value(control["connection"].clone()).unwrap());
            } else if !row["event"].is_null() {
                core.apply(&serde_json::from_value(row["event"].clone()).unwrap(), at);
            }
            core.notices(at);
            assert_eq!(
                serde_json::to_value(core.observe(at)).unwrap(),
                row["expect"],
                "{}:{}",
                path.display(),
                line_no + 1
            );
        }
    }
}

#[test]
fn winning_tool_context_is_scoped() {
    use u2ac_event_protocol::event::ToolKind;
    let mut core = Core::new(0);
    let a = event(E::ToolStarted, "a", Some(T::Shell), "a").with_hints(
        None,
        vec![],
        Some(ToolKind::Review),
    );
    let b = event(E::ToolStarted, "b", Some(T::Shell), "b").with_hints(
        None,
        vec![],
        Some(ToolKind::Deploy),
    );
    core.apply(&a, 1);
    core.apply(&b, 2);
    assert_eq!(
        core.observe(2).context.unwrap().tool_kind,
        Some(ToolKind::Deploy)
    );
    apply(&mut core, E::ToolCompleted, "a", None, "a", 3);
    assert_eq!(
        core.observe(3).context.unwrap().tool_kind,
        Some(ToolKind::Deploy)
    );
    apply(&mut core, E::ToolCompleted, "b", None, "b", 4);
    assert!(core.observe(4).context.is_none());
}

#[test]
fn same_kind_tools_expose_distinct_winning_start_ids() {
    use u2ac_event_protocol::event::{ToolKind, Topic};
    let mut core = Core::new(0);
    let prompt = event(E::TurnStarted, "", None, "s").with_hints(Some(Topic::Code), vec![], None);
    let start = |id| {
        event(E::ToolStarted, id, Some(T::Shell), "s").with_hints(
            None,
            vec![],
            Some(ToolKind::Review),
        )
    };
    let a = start("a");
    let b = start("b");
    core.apply(&prompt, 1);
    core.apply(&a, 2);
    let context_at =
        |core: &mut Core, at| serde_json::to_value(core.observe(at).context.unwrap()).unwrap();
    assert_eq!(context_at(&mut core, 2)["tool_run_id"], a.event_id);
    core.apply(&b, 3);
    assert_eq!(context_at(&mut core, 3)["tool_run_id"], b.event_id);
    apply(&mut core, E::ToolCompleted, "a", None, "s", 4);
    assert_eq!(context_at(&mut core, 4)["tool_run_id"], b.event_id);
    core.clear_hints(true, false);
    let cleared = context_at(&mut core, 5);
    assert!(cleared.get("tool_run_id").is_none());
    assert!(cleared.get("tool_kind").is_none());
}

#[test]
fn only_live_fresh_context() {
    use u2ac_event_protocol::event::{Keyword, Topic};
    let mut core = Core::new(0);
    let prompt = event(E::TurnStarted, "", None, "s").with_hints(
        Some(Topic::Code),
        vec![Keyword::Thanks],
        None,
    );
    assert!(core.apply(&prompt, 1));
    let first = core.observe(1);
    assert_eq!(
        first
            .context
            .as_ref()
            .unwrap()
            .keyword_cue
            .as_ref()
            .unwrap()
            .event_id,
        prompt.event_id
    );
    core.discard_keyword_cues();
    assert!(!core.apply(&prompt, 2));
    assert!(core.observe(2).context.unwrap().keyword_cue.is_none());
    let second = event(E::TurnStarted, "", None, "s").with_hints(
        Some(Topic::Code),
        vec![Keyword::Thanks],
        None,
    );
    core.apply(&second, 3);
    let second_snapshot = core.observe(3);
    let third = event(E::TurnStarted, "", None, "s").with_hints(
        Some(Topic::Code),
        vec![Keyword::Thanks],
        None,
    );
    core.apply(&third, 3);
    let live = core.observe(3);
    assert_ne!(second_snapshot.seq, live.seq);
    for source in [Source::Preview, Source::Demo] {
        assert!(present(
            &live,
            Some(&Override {
                state: P::Coding,
                source,
                until_ms: 10
            }),
            3
        )
        .0
        .context
        .is_none());
    }
    core.clear_hints(false, false);
    core.clear_hints(true, true);
    assert!(core.observe(4).context.is_none());
    let fresh = event(E::TurnStarted, "", None, "s").with_hints(
        Some(Topic::Code),
        vec![Keyword::Thanks],
        None,
    );
    core.apply(&fresh, 5);
    assert!(core.observe(5).context.is_some());
    core.set_connection(Connection::Disconnected);
    assert!(core.observe(5).context.is_none());
    core.set_connection(Connection::Listening);
    assert!(core.observe(STALE_MS + 5).context.is_none());
}

#[test]
fn session_start_clears_hints_without_changing_presentation() {
    use u2ac_event_protocol::event::{Keyword, ToolKind, Topic};
    let mut core = Core::new(0);
    let prompt = event(E::TurnStarted, "", None, "s").with_hints(
        Some(Topic::Code),
        vec![Keyword::Thanks],
        None,
    );
    let tool = event(E::ToolStarted, "a", Some(T::Shell), "s").with_hints(
        None,
        vec![],
        Some(ToolKind::Review),
    );
    core.apply(&prompt, 1);
    core.apply(&tool, 2);
    let before = core.observe(2);
    let context = before.context.as_ref().unwrap();
    assert_eq!(context.topic, Some(Topic::Code));
    assert_eq!(context.tool_kind, Some(ToolKind::Review));
    assert!(context.keyword_cue.is_some());
    assert!(core.apply(&event(E::SessionStarted, "", None, "s"), 3));
    let after = core.observe(3);
    assert_eq!(after.state, before.state);
    assert_eq!(after.active_sessions, before.active_sessions);
    assert_eq!(after.pending_approvals, before.pending_approvals);
    assert!(after.context.is_none());
    apply(&mut core, E::ToolCompleted, "a", None, "s", 4);
    assert!(core.observe(4).context.is_none());
}

#[test]
fn independent_disables_and_new_turn_clear_only_their_hints() {
    use u2ac_event_protocol::event::{Keyword, ToolKind, Topic};
    let mut core = Core::new(0);
    let prompt = event(E::TurnStarted, "", None, "s").with_hints(
        Some(Topic::Bug),
        vec![Keyword::Help],
        None,
    );
    let tool = event(E::ToolStarted, "a", Some(T::Shell), "s").with_hints(
        None,
        vec![],
        Some(ToolKind::Debug),
    );
    core.apply(&prompt, 1);
    core.apply(&tool, 2);
    core.clear_hints(false, true);
    let context = core.observe(2).context.unwrap();
    assert_eq!(context.topic, None);
    assert!(context.keyword_cue.is_none());
    assert_eq!(context.tool_kind, Some(ToolKind::Debug));
    core.clear_hints(true, true);
    assert!(core.observe(3).context.unwrap().topic.is_none());
    let prompt2 = event(E::TurnStarted, "", None, "s").with_hints(
        Some(Topic::Bug),
        vec![Keyword::Help],
        None,
    );
    let tool2 = event(E::ToolStarted, "b", Some(T::Shell), "s").with_hints(
        None,
        vec![],
        Some(ToolKind::Debug),
    );
    core.apply(&prompt2, 4);
    core.apply(&tool2, 5);
    core.clear_hints(true, false);
    let context = core.observe(5).context.unwrap();
    assert_eq!(context.topic, Some(Topic::Bug));
    assert!(context.keyword_cue.is_some());
    assert_eq!(context.tool_kind, None);
    core.clear_hints(true, true);
    assert!(core.observe(6).context.unwrap().tool_kind.is_none());
    apply(&mut core, E::TurnStarted, "", None, "s", 7);
    assert!(core.observe(7).context.is_none());
}
