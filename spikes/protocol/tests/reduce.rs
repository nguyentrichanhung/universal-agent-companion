use u2ac_protocol::{
    event::{AgentEvent, EventKind as E, Payload, Provider, ToolCategory as T},
    reduce::{PresentationState as P, Sessions},
};
fn event(kind: E, id: &str, category: Option<T>, session: &str) -> AgentEvent {
    AgentEvent {
        schema_version: "1.0".into(),
        event_id: "id".into(),
        provider: Provider::Claude,
        host_id: "local".into(),
        session_id: session.into(),
        turn_id: None,
        tool_call_id: if id.is_empty() { None } else { Some(id.into()) },
        event: kind,
        occurred_at: "2026-01-01T00:00:00Z".into(),
        payload: Payload {
            tool_category: category,
        },
    }
}
fn apply(s: &mut Sessions, k: E, id: &str, c: Option<T>, session: &str, t: u64) {
    s.apply(&event(k, id, c, session), t);
}
#[test]
fn turn_lifecycle() {
    let mut s = Sessions::new();
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    assert_eq!(s.presentation(0), P::Processing);
    apply(&mut s, E::ToolStarted, "a", Some(T::CodeEdit), "s", 1);
    assert_eq!(s.presentation(1), P::Coding);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 2);
    assert_eq!(s.presentation(2), P::Processing);
    apply(&mut s, E::TurnCompleted, "", None, "s", 3);
    assert_eq!(s.presentation(3), P::Completed);
    assert_eq!(s.presentation(2004), P::Idle);
}
#[test]
fn parallel_tools_keep_working() {
    let mut s = Sessions::new();
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s", 0);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s", 1);
    assert_eq!(s.presentation(1), P::Terminal);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 2);
    assert_eq!(s.presentation(2), P::Reading);
}
#[test]
fn approval_cleared_only_by_same_tool() {
    let mut s = Sessions::new();
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 0);
    apply(&mut s, E::ApprovalRequested, "b", None, "s", 1);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 2);
    assert_eq!(s.presentation(2), P::Waiting);
}
#[test]
fn failure_is_not_completion() {
    let mut s = Sessions::new();
    apply(&mut s, E::TurnFailed, "", None, "s", 5);
    assert_eq!(s.presentation(5), P::Error);
    assert_eq!(s.presentation(3005), P::Idle);
}
#[test]
fn sessions_are_isolated() {
    let mut s = Sessions::new();
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s2", 0);
    apply(&mut s, E::TurnCompleted, "", None, "s1", 1);
    assert_eq!(s.presentation(1), P::Reading);
}
#[test]
fn duplicate_tool_completed_is_harmless() {
    let mut s = Sessions::new();
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 1);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 2);
    assert_eq!(s.presentation(2), P::Processing);
}
#[test]
fn precedence_and_timeouts() {
    let mut s = Sessions::new();
    apply(&mut s, E::ToolStarted, "a", Some(T::Shell), "s", 0);
    apply(&mut s, E::ToolFailed, "b", None, "s", 1);
    assert_eq!(s.presentation(1), P::Error);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 2);
    assert_eq!(s.presentation(2), P::Waiting);
    apply(&mut s, E::ApprovalResolved, "a", None, "s", 3);
    assert_eq!(s.presentation(3001), P::Terminal);
    apply(&mut s, E::TurnInterrupted, "", None, "s", 3002);
    assert_eq!(s.presentation(3002), P::Interrupted);
    assert_eq!(s.presentation(5002), P::Idle);
}
#[test]
fn latest_session_breaks_priority_ties() {
    let mut s = Sessions::new();
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s1", 1);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s2", 2);
    assert_eq!(s.presentation(2), P::Terminal);
}
#[test]
fn approval_without_id_attaches_to_unique_matching_tool() {
    let mut s = Sessions::new();
    apply(&mut s, E::ToolStarted, "a", Some(T::Read), "s", 0);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s", 1);
    apply(&mut s, E::ApprovalRequested, "", Some(T::Shell), "s", 2);
    assert_eq!(s.presentation(2), P::Waiting);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 3);
    assert_eq!(s.presentation(3), P::Waiting);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 4);
    assert_ne!(s.presentation(4), P::Waiting);
}
#[test]
fn approval_without_any_tool_is_cleared_by_turn_end() {
    let mut s = Sessions::new();
    apply(&mut s, E::ApprovalRequested, "", None, "s", 0);
    assert_eq!(s.presentation(0), P::Waiting);
    apply(&mut s, E::TurnCompleted, "", None, "s", 1);
    assert_eq!(s.presentation(1), P::Completed);
}
#[test]
fn unattributed_approval_survives_tool_completion_or_failure() {
    for kind in [E::ToolCompleted, E::ToolFailed] {
        let mut s = Sessions::new();
        apply(&mut s, E::ApprovalRequested, "", None, "s", 0);
        apply(&mut s, kind, "", None, "other", 1);
        assert_eq!(s.presentation(1), P::Waiting);
        apply(&mut s, kind, "", None, "s", 2);
        assert_eq!(s.presentation(2), P::Waiting);
        apply(&mut s, E::SessionEnded, "", None, "other", 3);
        apply(&mut s, E::TurnStarted, "", None, "s", 4);
        assert_eq!(s.presentation(4), P::Processing);
    }
}

#[test]
fn new_turn_clears_denied_approval() {
    let mut s = Sessions::new();
    apply(&mut s, E::TurnStarted, "", None, "s", 0);
    apply(&mut s, E::ToolStarted, "a", Some(T::Shell), "s", 1);
    apply(&mut s, E::ApprovalRequested, "", None, "s", 2);
    assert_eq!(s.presentation(2), P::Waiting);
    apply(&mut s, E::TurnStarted, "", None, "s", 3);
    assert_eq!(s.presentation(3), P::Processing);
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
            let mut s = Sessions::new();
            let mut first_approval_seen = false;
            let mut last_now = 0;
            for (i, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                let event: AgentEvent = serde_json::from_str(line).unwrap();
                last_now = (i as u64 + 1) * 100;
                s.apply(&event, last_now);
                if interactive_claude && !first_approval_seen && event.event == E::ApprovalRequested
                {
                    assert_eq!(
                        s.presentation(last_now),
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
                s.presentation(last_now + 5000),
                P::Idle,
                "{}",
                path.display()
            );
        }
    }
}

#[test]
fn unrelated_completion_preserves_attached_and_unattributed_approvals() {
    let mut s = Sessions::new();
    apply(&mut s, E::ToolStarted, "a", Some(T::Shell), "s", 1);
    apply(&mut s, E::ToolStarted, "b", Some(T::Shell), "s", 2);
    apply(&mut s, E::ApprovalRequested, "a", None, "s", 3);
    apply(&mut s, E::ApprovalRequested, "", Some(T::Shell), "s", 4);
    apply(&mut s, E::ToolCompleted, "b", None, "s", 5);
    assert_eq!(s.presentation(5), P::Waiting);
    apply(&mut s, E::ToolCompleted, "a", None, "s", 6);
    assert_eq!(s.presentation(6), P::Waiting);
    apply(&mut s, E::SessionEnded, "", None, "s", 7);
    assert_eq!(s.presentation(7), P::Idle);
}
