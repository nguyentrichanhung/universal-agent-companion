use std::sync::atomic::{AtomicU64, Ordering};
use u2ac_companion_core::{Connection, Core, NoticeKind, NoticeList, MAX_SESSIONS, STALE_MS};
use u2ac_event_protocol::{
    event::{AgentEvent, EventKind as E, Payload, Provider},
    presentation::PresentationState as P,
};

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn event(kind: E, session: u64) -> AgentEvent {
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    AgentEvent {
        schema_version: "1.0".into(),
        event_id: format!("00000000-0000-4000-8000-{id:012x}"),
        provider: Provider::Claude,
        host_id: "local".into(),
        session_id: format!("{session:016x}"),
        turn_id: None,
        tool_call_id: None,
        event: kind,
        occurred_at: "2026-01-01T00:00:00Z".into(),
        payload: Payload {
            tool_category: None,
            ..Payload::default()
        },
        session_label: None,
    }
}

fn apply(core: &mut Core, at: u64, session: u64, kind: E) {
    assert!(core.apply(&event(kind, session), at));
}

fn with_label(mut ev: AgentEvent, label: &str) -> AgentEvent {
    ev.schema_version = "1.1".into();
    ev.session_label = Some(label.into());
    ev
}

fn labeled(core: &mut Core, at: u64, session: u64, kind: E, label: &str) {
    assert!(core.apply(&with_label(event(kind, session), label), at));
}

fn done(core: &mut Core, at: u64, session: u64, label: &str) {
    labeled(core, at - 1, session, E::TurnStarted, label);
    apply(core, at, session, E::TurnCompleted);
}

fn items(list: &NoticeList) -> Vec<(Option<&str>, u32, NoticeKind)> {
    list.items
        .iter()
        .map(|item| (item.label.as_deref(), item.ordinal, item.kind))
        .collect()
}

#[test]
fn approval_notice_until_resolved() {
    let mut core = Core::new(0);
    let tool = |core: &mut Core, at, kind, id: &str| {
        let mut ev = event(kind, 1);
        ev.tool_call_id = Some(id.into());
        assert!(core.apply(&ev, at));
    };
    tool(&mut core, 1, E::ApprovalRequested, "a");
    tool(&mut core, 2, E::ApprovalRequested, "b");
    assert_eq!(items(&core.notices(2)), [(None, 1, NoticeKind::Approval)]);
    tool(&mut core, 3, E::ToolCompleted, "a");
    assert_eq!(items(&core.notices(3)), [(None, 1, NoticeKind::Approval)]);
    tool(&mut core, 4, E::ToolFailed, "b");
    assert_eq!(core.notices(4), NoticeList::empty());
    apply(&mut core, 5, 1, E::ApprovalRequested);
    assert_eq!(items(&core.notices(6)), [(None, 1, NoticeKind::Approval)]);
    apply(&mut core, 7, 1, E::TurnStarted);
    assert_eq!(core.notices(7), NoticeList::empty());
}

#[test]
fn done_notice_lasts_ten_seconds() {
    let mut core = Core::new(0);
    done(&mut core, 10, 1, "demo");
    assert_eq!(
        items(&core.notices(10_009)),
        [(Some("demo"), 1, NoticeKind::Done)]
    );
    assert_eq!(core.notices(10_010), NoticeList::empty());
}

#[test]
fn done_needs_open_turn() {
    let mut core = Core::new(0);
    apply(&mut core, 0, 1, E::TurnCompleted);
    assert_eq!(core.notices(0), NoticeList::empty());
    done(&mut core, 2, 1, "demo");
    let original = core.notices(2);
    assert_eq!(items(&original), [(Some("demo"), 1, NoticeKind::Done)]);
    apply(&mut core, 3, 1, E::TurnCompleted); // second hook invocation, distinct event ID
    assert_eq!(core.notices(3), original);
    assert_eq!(core.notices(10_002), NoticeList::empty());
    apply(&mut core, 10_003, 1, E::TurnCompleted);
    assert_eq!(core.notices(10_003), NoticeList::empty());
}

#[test]
fn codex_done_matches_the_open_turn() {
    let mut core = Core::new(0);
    let mut send = |at, kind, id| codex_turn(&mut core, at, kind, id);
    send(0, E::TurnStarted, Some("old"));
    send(1, E::TurnStarted, Some("current"));
    assert_eq!(send(2, E::TurnCompleted, Some("old")), NoticeList::empty());
    assert_eq!(
        items(&send(3, E::TurnCompleted, Some("current"))),
        [(None, 1, NoticeKind::Done)]
    );
    assert_eq!(send(4, E::TurnStarted, Some("third")), NoticeList::empty());
}

fn codex_turn(core: &mut Core, at: u64, kind: E, id: Option<&str>) -> NoticeList {
    let mut ev = event(kind, 1);
    ev.provider = Provider::Codex;
    ev.turn_id = id.map(String::from);
    core.apply(&ev, at);
    core.notices(at)
}

fn codex_interrupted_approval() -> (AgentEvent, AgentEvent) {
    let mut trace = include_str!("../../../fixtures/codex/interactive-linux.jsonl")
        .lines()
        .map(|line| serde_json::from_str::<AgentEvent>(line).unwrap());
    let approval = trace.find(|ev| ev.event == E::ApprovalRequested).unwrap();
    let interrupted = trace
        .find(|ev| ev.event == E::TurnInterrupted && ev.turn_id == approval.turn_id)
        .unwrap();
    assert!(approval.turn_id.is_some());
    (approval, interrupted)
}

#[test]
fn codex_mid_turn_approval_clears_on_matching_end_without_done() {
    let (approval, mut end) = codex_interrupted_approval();
    for kind in [E::TurnInterrupted, E::TurnCompleted, E::TurnFailed] {
        let mut core = Core::new(0);
        end.event = kind;
        assert!(core.apply(&approval, 0));
        assert_eq!(items(&core.notices(0)), [(None, 1, NoticeKind::Approval)]);

        let mut other_end = event(kind, 1);
        other_end.provider = Provider::Codex;
        other_end.session_id.clone_from(&approval.session_id);
        other_end.host_id.clone_from(&approval.host_id);
        other_end.turn_id = Some(TURN_A.into());
        core.apply(&other_end, 1);
        assert_eq!(items(&core.notices(1)), [(None, 1, NoticeKind::Approval)]);

        core.apply(&end, 2);
        assert_eq!(core.notices(2), NoticeList::empty(), "matched {kind:?}");
        assert_eq!(core.observe(2).pending_approvals, 0);
    }
}

#[test]
fn codex_end_of_animation_turn_preserves_another_turns_approval() {
    let (approval, end) = codex_interrupted_approval();
    let mut start = approval.clone();
    start.event = E::TurnStarted;
    start.event_id = event(E::TurnStarted, 1).event_id;
    start.turn_id = Some(TURN_A.into());
    let mut old_end = end.clone();
    old_end.event_id = event(E::TurnInterrupted, 1).event_id;
    old_end.turn_id.clone_from(&start.turn_id);
    let mut legacy_approval = approval.clone();
    legacy_approval.event_id = event(E::ApprovalRequested, 1).event_id;
    legacy_approval.turn_id = None;
    legacy_approval.tool_call_id = Some(TURN_A.into());

    let mut core = Core::new(0);
    assert!(core.apply(&start, 0));
    assert!(core.apply(&legacy_approval, 1));
    assert!(core.apply(&approval, 2));
    assert_eq!(core.observe(2).pending_approvals, 2);
    assert!(core.apply(&old_end, 3));
    assert_eq!(items(&core.notices(3)), [(None, 1, NoticeKind::Approval)]);
    assert_eq!(core.observe(3).pending_approvals, 1);
    assert!(core.apply(&end, 4));
    assert_eq!(core.notices(4), NoticeList::empty());
    assert_eq!(core.observe(4).pending_approvals, 0);
}

#[test]
fn codex_interrupt_preserves_another_turns_unattributed_approval() {
    let trace: Vec<AgentEvent> = include_str!("../../../fixtures/codex/interactive-linux.jsonl")
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    let mut core = Core::new(0);

    // Replay trace lines 8 → 4 → 5 without the turn or tool starts.
    assert!(core.apply(&trace[7], 0));
    assert!(core.apply(&trace[3], 1));
    assert!(core.apply(&trace[4], 2));
    assert_eq!(items(&core.notices(2)), [(None, 1, NoticeKind::Approval)]);
    assert_eq!(core.observe(2).pending_approvals, 1);

    assert!(core.apply(&trace[9], 3)); // end the remaining turn
    assert_eq!(core.notices(3), NoticeList::empty());
    assert_eq!(core.observe(3).pending_approvals, 0);
}

#[test]
fn codex_end_of_unobserved_turn_updates_the_session_label_without_done() {
    let (approval, mut end) = codex_interrupted_approval();
    end.event = E::TurnCompleted;
    let mut next_approval = approval.clone();
    next_approval.event_id = event(E::ApprovalRequested, 1).event_id;
    next_approval.turn_id = Some(TURN_A.into());

    let mut core = Core::new(0);
    assert!(core.apply(&with_label(approval, "old"), 0));
    assert!(core.apply(&with_label(end, "new"), 1));
    assert_eq!(core.notices(1), NoticeList::empty());
    assert!(core.apply(&next_approval, 2));
    assert_eq!(
        items(&core.notices(2)),
        [(Some("new"), 1, NoticeKind::Approval)]
    );
}

#[test]
fn codex_end_before_approval_rejects_the_late_request() {
    let (approval, interrupted) = codex_interrupted_approval();
    let mut core = Core::new(0);
    core.apply(&interrupted, 0);
    assert_eq!(core.notices(0), NoticeList::empty());
    assert!(!core.apply(&approval, 1));
    assert_eq!(core.notices(1), NoticeList::empty());
    assert_eq!(core.observe(1).pending_approvals, 0);
}

#[test]
fn codex_done_requires_present_turn_ids() {
    let mut core = Core::new(0);
    codex_turn(&mut core, 0, E::TurnStarted, None);
    assert_eq!(
        codex_turn(&mut core, 1, E::TurnCompleted, None),
        NoticeList::empty()
    );
}

#[test]
fn codex_idless_completion_does_not_consume_open_notice_turn() {
    let mut core = Core::new(0);
    let mut start = with_label(event(E::TurnStarted, 1), "before");
    start.provider = Provider::Codex;
    start.turn_id = Some("0000000000000001".into());
    assert!(core.apply(&start, 0));
    let mut other = with_label(event(E::SessionStarted, 2), "after");
    other.provider = Provider::Codex;
    assert!(core.apply(&other, 0));
    assert_eq!(
        codex_turn(&mut core, 1, E::TurnCompleted, None),
        NoticeList::empty()
    );
    let completed = core.observe(1);
    assert_eq!(completed.transient_until_ms, Some(2001));
    let mut completion = with_label(event(E::TurnCompleted, 1), "after");
    completion.provider = Provider::Codex;
    completion.turn_id = start.turn_id;
    let applied = core.apply(&completion, 2);
    assert_eq!(
        (applied, items(&core.notices(2))),
        (true, vec![(Some("after"), 2, NoticeKind::Done)])
    );
    let after = core.observe(2);
    assert_eq!(after.activity_seq, completed.activity_seq.map(|n| n + 1));
    assert_eq!(after.seq, completed.seq + 1);
    assert_eq!(
        after,
        u2ac_companion_core::UiSnapshot {
            activity_seq: after.activity_seq,
            seq: after.seq,
            ..completed
        }
    );
}

#[test]
fn stale_open_turn_cannot_emit_done() {
    let mut core = Core::new(0);
    apply(&mut core, 0, 1, E::TurnStarted);
    apply(&mut core, STALE_MS, 1, E::SessionStarted);
    apply(&mut core, STALE_MS + 1, 1, E::TurnCompleted);
    assert_eq!(core.notices(STALE_MS + 1), NoticeList::empty());
    done(&mut core, STALE_MS + 3, 1, "demo");
    assert_eq!(
        items(&core.notices(STALE_MS + 3)),
        [(Some("demo"), 1, NoticeKind::Done)]
    );
}

#[test]
fn failed_or_interrupted_turn_has_no_notice() {
    for kind in [E::TurnFailed, E::TurnInterrupted] {
        let mut core = Core::new(0);
        apply(&mut core, 0, 1, E::TurnStarted);
        apply(&mut core, 1, 1, E::ApprovalRequested);
        assert_eq!(items(&core.notices(1)), [(None, 1, NoticeKind::Approval)]);
        apply(&mut core, 2, 1, kind);
        assert_eq!(core.notices(2), NoticeList::empty());
        apply(&mut core, 3, 1, E::TurnCompleted);
        assert_eq!(core.notices(3), NoticeList::empty());
    }
}

#[test]
fn new_approval_replaces_done() {
    let mut core = Core::new(0);
    done(&mut core, 1, 1, "demo");
    assert_eq!(
        items(&core.notices(1)),
        [(Some("demo"), 1, NoticeKind::Done)]
    );
    let mut ev = event(E::ApprovalRequested, 1);
    ev.tool_call_id = Some("a".into());
    assert!(core.apply(&ev, 2));
    assert_eq!(
        items(&core.notices(2)),
        [(Some("demo"), 1, NoticeKind::Approval)]
    );
    ev.event_id = event(E::ApprovalResolved, 1).event_id;
    ev.event = E::ApprovalResolved;
    assert!(core.apply(&ev, 3));
    assert_eq!(core.notices(3), NoticeList::empty());
}

#[test]
fn done_survives_session_end() {
    let mut core = Core::new(0);
    done(&mut core, 10, 1, "demo");
    apply(&mut core, 2010, 1, E::SessionEnded); // even after the animation expired
    assert_eq!(
        items(&core.notices(10_009)),
        [(Some("demo"), 1, NoticeKind::Done)]
    );
    assert_eq!(core.notices(10_010), NoticeList::empty());
    labeled(&mut core, 10_011, 2, E::ApprovalRequested, "demo");
    assert_eq!(
        items(&core.notices(10_011)),
        [(Some("demo"), 1, NoticeKind::Approval)]
    );
}

#[test]
fn late_tool_completion_preserves_ended_done_until_original_expiry() {
    let mut core = Core::new(0);
    labeled(&mut core, 0, 1, E::SessionStarted, "demo");
    done(&mut core, 10, 2, "demo");
    apply(&mut core, 11, 2, E::SessionEnded);
    let mut late_tool = with_label(event(E::ToolCompleted, 2), "other");
    late_tool.tool_call_id = Some("0000000000000001".into());
    assert!(core.apply(&late_tool, 12));
    assert_eq!(core.observe(12).state, P::Idle);
    labeled(&mut core, 10_009, 2, E::ToolFailed, "other");
    assert_eq!(
        items(&core.notices(10_009)),
        [(Some("demo"), 2, NoticeKind::Done)]
    );
    assert_eq!(core.notices(10_010), NoticeList::empty());
    assert_eq!(core.observe(10_010).state, P::Error);
    labeled(&mut core, 10_010, 3, E::ApprovalRequested, "other");
    labeled(&mut core, 10_010, 4, E::ApprovalRequested, "demo");
    assert_eq!(
        items(&core.notices(10_010)),
        [
            (Some("other"), 1, NoticeKind::Approval),
            (Some("demo"), 2, NoticeKind::Approval),
        ]
    );
}

#[test]
fn ordering_approval_first_then_recent_done() {
    let mut core = Core::new(0);
    done(&mut core, 1, 3, "older-done");
    done(&mut core, 2, 4, "newer-done");
    labeled(&mut core, 3, 6, E::ApprovalRequested, "older-wait-high-key");
    labeled(&mut core, 3, 5, E::ApprovalRequested, "older-wait-low-key");
    labeled(&mut core, 4, 1, E::ApprovalRequested, "newer-wait");
    apply(&mut core, 5, 5, E::ApprovalRequested);
    assert_eq!(
        items(&core.notices(5)),
        [
            (Some("older-wait-low-key"), 1, NoticeKind::Approval),
            (Some("older-wait-high-key"), 1, NoticeKind::Approval),
            (Some("newer-wait"), 1, NoticeKind::Approval),
        ]
    );
    apply(&mut core, 6, 5, E::SessionEnded);
    apply(&mut core, 7, 6, E::SessionEnded);
    assert_eq!(
        items(&core.notices(7)),
        [
            (Some("newer-wait"), 1, NoticeKind::Approval),
            (Some("newer-done"), 1, NoticeKind::Done),
            (Some("older-done"), 1, NoticeKind::Done),
        ]
    );
}

#[test]
fn many_waiting_sessions_show_three_and_more() {
    let mut core = Core::new(0);
    for session in (1..=30).rev() {
        labeled(
            &mut core,
            1,
            session,
            E::ApprovalRequested,
            &format!("demo-{session}"),
        );
    }
    let list = core.notices(1);
    assert_eq!(list.more, 27);
    assert_eq!(
        items(&list),
        [
            (Some("demo-1"), 1, NoticeKind::Approval),
            (Some("demo-2"), 1, NoticeKind::Approval),
            (Some("demo-3"), 1, NoticeKind::Approval),
        ]
    );
    assert_eq!(core.notices(2), list);
}

#[test]
fn ordinals_stable_and_reuse_lowest_free() {
    use NoticeKind::Approval;
    let mut core = Core::new(0);
    labeled(&mut core, 0, 2, E::ApprovalRequested, "proj");
    labeled(&mut core, 1, 1, E::ApprovalRequested, "proj");
    assert_eq!(
        items(&core.notices(1)),
        [(Some("proj"), 1, Approval), (Some("proj"), 2, Approval)]
    );
    apply(&mut core, 2, 2, E::SessionEnded);
    labeled(&mut core, 3, 3, E::ApprovalRequested, "proj");
    assert_eq!(
        items(&core.notices(3)),
        [(Some("proj"), 2, Approval), (Some("proj"), 1, Approval)]
    );
    labeled(&mut core, 4, 3, E::SessionStarted, "other");
    labeled(&mut core, 5, 1, E::SessionStarted, "other");
    assert_eq!(
        items(&core.notices(5)),
        [(Some("other"), 2, Approval), (Some("other"), 1, Approval)]
    );
    let mut ev = with_label(event(E::ApprovalRequested, 4), "other");
    ev.provider = Provider::Codex;
    assert!(core.apply(&ev, 6));
    let list = core.notices(6);
    assert_eq!(list.items[2].provider, Provider::Codex);
    assert_eq!(items(&list)[2], (Some("other"), 1, Approval));
}

#[test]
fn label_survives_unlabeled_event() {
    let mut core = Core::new(0);
    labeled(&mut core, 1, 1, E::SessionStarted, "demo");
    apply(&mut core, 2, 1, E::ApprovalRequested);
    assert_eq!(
        items(&core.notices(2)),
        [(Some("demo"), 1, NoticeKind::Approval)]
    );
}

#[test]
fn unlabeled_sessions_get_distinct_ordinals() {
    let mut core = Core::new(0);
    apply(&mut core, 1, 1, E::ApprovalRequested);
    apply(&mut core, 2, 2, E::ApprovalRequested);
    assert_eq!(
        items(&core.notices(2)),
        [
            (None, 1, NoticeKind::Approval),
            (None, 2, NoticeKind::Approval)
        ]
    );
}

#[test]
fn stale_session_drops_approval_notice() {
    let mut core = Core::new(0);
    let mut old = event(E::ApprovalRequested, 1);
    old.tool_call_id = Some("old".into());
    assert!(core.apply(&old, 0));
    assert_eq!(
        items(&core.notices(STALE_MS - 1)),
        [(None, 1, NoticeKind::Approval)]
    );
    assert_eq!(core.notices(STALE_MS), NoticeList::empty());
    apply(&mut core, STALE_MS + 1, 1, E::SessionStarted);
    assert_eq!(core.notices(STALE_MS + 1), NoticeList::empty());
    let mut fresh = event(E::ApprovalRequested, 1);
    fresh.tool_call_id = Some("fresh".into());
    assert!(core.apply(&fresh, STALE_MS + 2));
    assert_eq!(
        items(&core.notices(STALE_MS + 2)),
        [(None, 1, NoticeKind::Approval)]
    );
    let mut resolved = event(E::ToolCompleted, 1);
    resolved.tool_call_id = fresh.tool_call_id;
    assert!(core.apply(&resolved, STALE_MS + 3));
    assert_eq!(core.notices(STALE_MS + 3), NoticeList::empty());
}

#[test]
fn disconnected_hides_notices() {
    let mut core = Core::new(0);
    apply(&mut core, 0, 1, E::ApprovalRequested);
    let waiting = core.notices(0);
    assert_eq!(items(&waiting), [(None, 1, NoticeKind::Approval)]);
    for state in [Connection::Disconnected, Connection::Error] {
        core.set_connection(state);
        assert_eq!(core.notices(1), NoticeList::empty());
    }
    core.set_connection(Connection::Listening);
    assert_eq!(core.notices(2), waiting);
    assert_eq!(core.notices(STALE_MS), NoticeList::empty());
}

#[test]
fn session_cap_evicts_idle_then_oldest_non_waiting() {
    let cap = MAX_SESSIONS as u64;
    for (idle, evicted) in [(true, 3), (false, 2)] {
        let mut core = Core::new(0);
        for session in 1..=cap {
            let kind = match session {
                1 => E::ApprovalRequested,
                3 | 4 if idle => E::SessionStarted,
                _ => E::TurnStarted,
            };
            apply(&mut core, session, session, kind);
        }
        labeled(&mut core, cap + 1, cap + 1, E::ApprovalRequested, "new");
        assert_eq!(
            items(&core.notices(cap + 1)),
            [
                (None, 1, NoticeKind::Approval),
                (Some("new"), 1, NoticeKind::Approval)
            ]
        );
        assert!(!core.apply(&event(E::SessionEnded, evicted), cap + 2));
        let kept = if idle { 2 } else { 3 };
        apply(&mut core, cap + 3, kept, E::SessionEnded);
        if idle {
            apply(&mut core, cap + 4, 4, E::SessionEnded);
        }
    }

    let mut core = Core::new(0);
    for session in 1..=cap {
        labeled(
            &mut core,
            session,
            session,
            E::ApprovalRequested,
            &format!("demo-{session}"),
        );
    }
    apply(&mut core, cap + 1, 1, E::SessionStarted); // oldest wait, but most recently seen
    labeled(&mut core, cap + 2, cap + 1, E::ApprovalRequested, "new");
    let list = core.notices(cap + 2);
    assert_eq!(list.more, 61);
    assert_eq!(items(&list)[0], (Some("demo-2"), 1, NoticeKind::Approval));
    assert!(!core.apply(&event(E::SessionEnded, 1), cap + 3));
    apply(&mut core, cap + 4, cap + 1, E::SessionEnded);
}

#[test]
fn notice_fixtures_match() {
    use serde_json::{to_value, Value};
    use std::{fs, path::Path};

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/notices");
    let update = std::env::var_os("UPDATE_GOLDEN").as_deref() == Some(std::ffi::OsStr::new("1"));
    for name in ["approval-and-done", "duplicate-labels", "disconnect"] {
        let path = root.join(format!("{name}.jsonl"));
        let contents = fs::read_to_string(&path).unwrap();
        let mut core = Core::new(0);
        let mut output = String::new();
        assert!(!contents.is_empty(), "{name}");
        for (line_no, line) in contents.lines().enumerate() {
            let mut row: Value = serde_json::from_str(line).unwrap();
            let at = row["at_ms"].as_u64().unwrap();
            assert_ne!(row.get("control").is_some(), row.get("event").is_some());
            if let Some(control) = row.get("control") {
                core.set_connection(serde_json::from_value(control["connection"].clone()).unwrap());
            } else if !row["event"].is_null() {
                // These synthetic fixtures use the event shape directly; ingress validation is T1.
                assert!(core.apply(&serde_json::from_value(row["event"].clone()).unwrap(), at));
            }
            let actual = to_value(core.notices(at)).unwrap();
            if update {
                row["expect"] = actual;
                output.push_str(&row.to_string());
                output.push('\n');
            } else {
                assert_eq!(actual, row["expect"], "{name}:{}", line_no + 1);
            }
        }
        if update {
            fs::write(path, output).unwrap();
        }
    }
}

#[test]
fn duplicate_terminal_events_do_not_remove_done_after_session_end() {
    let mut core = Core::new(0);
    done(&mut core, 1, 1, "demo");
    apply(&mut core, 2, 1, E::SessionEnded);
    let original = core.notices(2);
    assert!(!core.apply(&event(E::SessionEnded, 1), 3));
    assert_eq!(core.notices(3), original);
    apply(&mut core, 4, 1, E::TurnCompleted);
    assert_eq!(core.notices(4), original);
    assert_eq!(core.notices(10_001), NoticeList::empty());
}

#[test]
fn session_end_can_update_the_label_on_a_visible_done_notice() {
    let mut core = Core::new(0);
    done(&mut core, 1, 1, "demo");
    labeled(&mut core, 2, 1, E::SessionEnded, "new-demo");
    assert_eq!(
        items(&core.notices(2)),
        [(Some("new-demo"), 1, NoticeKind::Done)]
    );
}

#[test]
fn ended_session_without_notice_releases_its_ordinal_immediately() {
    let mut core = Core::new(0);
    labeled(&mut core, 1, 1, E::TurnStarted, "demo");
    apply(&mut core, 2, 1, E::TurnFailed);
    apply(&mut core, 3, 1, E::SessionEnded);
    labeled(&mut core, 4, 2, E::ApprovalRequested, "demo");
    assert_eq!(
        items(&core.notices(4)),
        [(Some("demo"), 1, NoticeKind::Approval)]
    );
}

const TURN_A: &str = "000000000000000a";

/// Codex: an ID-less completion closes the animation turn; the matching end arrives later.
fn codex_late_end(core: &mut Core, start_at: u64, idless_at: u64) {
    codex_turn(core, start_at, E::TurnStarted, Some(TURN_A));
    codex_turn(core, idless_at, E::TurnCompleted, None);
}

#[test]
fn late_matched_end_clears_approval_notice() {
    for (kind, expected) in [
        (E::TurnCompleted, vec![(None, 1, NoticeKind::Done)]),
        (E::TurnFailed, vec![]),
        (E::TurnInterrupted, vec![]),
    ] {
        let mut core = Core::new(0);
        codex_late_end(&mut core, 0, 1);
        let mut approval = event(E::ApprovalRequested, 1);
        approval.provider = Provider::Codex;
        assert!(core.apply(&approval, 2));
        assert_eq!(core.observe(2).pending_approvals, 1);
        assert_eq!(
            items(&codex_turn(&mut core, 3, kind, Some(TURN_A))),
            expected,
            "{kind:?}"
        );
        // Legacy animation counts are untouched by the notice-side reset.
        assert_eq!(core.observe(3).pending_approvals, 1);
        // The stale approval must not come back once a later, distinct approval resolves.
        let mut next = event(E::ApprovalRequested, 1);
        next.provider = Provider::Codex;
        next.tool_call_id = Some("000000000000000b".into());
        assert!(core.apply(&next, 4));
        let mut resolved = event(E::ToolCompleted, 1);
        resolved.provider = Provider::Codex;
        resolved.tool_call_id = next.tool_call_id.clone();
        assert!(core.apply(&resolved, 5));
        assert_eq!(core.notices(5), NoticeList::empty(), "{kind:?}");
    }
}

#[test]
fn late_matched_done_lasts_ten_seconds_even_when_stale() {
    let mut core = Core::new(0);
    codex_late_end(&mut core, 0, 1);
    // Accepted just before the session turns stale; the notice must still last 10 s.
    let end = STALE_MS - 1;
    assert_eq!(
        items(&codex_turn(&mut core, end, E::TurnCompleted, Some(TURN_A))),
        [(None, 1, NoticeKind::Done)]
    );
    assert_eq!(
        items(&core.notices(end + 9_999)),
        [(None, 1, NoticeKind::Done)]
    );
    assert_eq!(core.observe(end + 9_999).state, P::Idle);
    assert_eq!(core.notices(end + 10_000), NoticeList::empty());
}

#[test]
fn idless_codex_end_keeps_another_turns_approval() {
    let mut core = Core::new(0);
    codex_turn(&mut core, 0, E::TurnStarted, Some("000000000000000a"));
    for (at, turn) in [(1, "000000000000000a"), (2, "000000000000000b")] {
        let mut approval = event(E::ApprovalRequested, 1);
        approval.provider = Provider::Codex;
        approval.turn_id = Some(turn.into());
        assert!(core.apply(&approval, at));
    }
    assert_eq!(core.observe(2).pending_approvals, 2);
    // The ID-less end closes the open turn A only; B's approval must stay visible.
    codex_turn(&mut core, 3, E::TurnInterrupted, None);
    assert_eq!(core.observe(3).pending_approvals, 1);
    assert_eq!(items(&core.notices(3)), [(None, 1, NoticeKind::Approval)]);
    // The survivor is B's: ending B clears it.
    codex_turn(&mut core, 4, E::TurnInterrupted, Some("000000000000000b"));
    assert_eq!(core.observe(4).pending_approvals, 0);
    assert_eq!(core.notices(4), NoticeList::empty());
}
