use serde_json::{json, Value};
use std::{fs, path::PathBuf};
use u2ac_companion_core::{Connection, Core};
use u2ac_event_protocol::event::{
    validate, AgentEvent, EventKind as E, Payload, Provider, ToolCategory as T,
};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn ev(n: u64, kind: E, tool: Option<u64>, category: Option<T>) -> AgentEvent {
    AgentEvent {
        schema_version: "1.0".into(),
        event_id: format!("00000000-0000-4000-8000-{n:012x}"),
        provider: Provider::Claude,
        host_id: "local".into(),
        session_id: format!("{:016x}", 1),
        turn_id: None,
        tool_call_id: tool.map(|i| format!("{i:016x}")),
        event: kind,
        occurred_at: "2026-01-01T00:00:00Z".into(),
        payload: Payload {
            tool_category: category,
        },
    }
}
fn scenarios() -> Vec<(&'static str, Vec<(u64, Option<AgentEvent>)>)> {
    let mut out = Vec::new();
    for (name, path) in [
        ("real-claude-headless", "claude/headless-linux.jsonl"),
        ("real-claude-interactive", "claude/interactive-linux.jsonl"),
        ("real-codex-headless", "codex/headless-linux.jsonl"),
        ("real-codex-interactive", "codex/interactive-linux.jsonl"),
    ] {
        let contents = fs::read_to_string(root().join("fixtures").join(path)).unwrap();
        let mut lines: Vec<_> = contents
            .lines()
            .enumerate()
            .map(|(i, line)| {
                (
                    (i as u64 + 1) * 1000,
                    Some(serde_json::from_str(line).unwrap()),
                )
            })
            .collect();
        lines.push((lines.last().unwrap().0 + 5000, None));
        out.push((name, lines));
    }
    let e = |n, kind, tool, category| Some(ev(n, kind, tool, category));
    out.push((
        "parallel-tools",
        vec![
            (0, e(1, E::TurnStarted, None, None)),
            (1000, e(2, E::ToolStarted, Some(1), Some(T::Read))),
            (2000, e(3, E::ToolStarted, Some(2), Some(T::Shell))),
            (3000, e(4, E::ToolCompleted, Some(2), None)),
            (4000, e(5, E::ToolCompleted, Some(1), None)),
            (5000, e(6, E::TurnCompleted, None, None)),
            (7000, None),
        ],
    ));
    out.push((
        "nested-subagent",
        vec![
            (0, e(10, E::TurnStarted, None, None)),
            (1000, e(11, E::SubagentStarted, None, None)),
            (2000, e(12, E::SubagentStarted, None, None)),
            (3000, e(13, E::SubagentEnded, None, None)),
            (4000, e(14, E::SubagentEnded, None, None)),
            (5000, e(15, E::TurnCompleted, None, None)),
            (7000, None),
        ],
    ));
    let mut old = ev(20, E::TurnStarted, None, None);
    old.turn_id = Some(format!("{:016x}", 1));
    let mut new = ev(21, E::TurnStarted, None, None);
    new.turn_id = Some(format!("{:016x}", 2));
    let mut end = ev(22, E::TurnCompleted, None, None);
    end.turn_id = old.turn_id.clone();
    out.push((
        "duplicate-and-out-of-order",
        vec![
            (0, Some(old.clone())),
            (1000, Some(new)),
            (2000, Some(old)),
            (3000, Some(end)),
            (4000, e(23, E::TurnCompleted, None, None)),
            (6000, None),
        ],
    ));
    out.push((
        "missing-ids",
        vec![
            (0, e(30, E::TurnStarted, None, None)),
            (1000, e(31, E::ToolStarted, None, Some(T::Read))),
            (2000, e(32, E::ToolCompleted, None, None)),
            (3000, e(33, E::TurnCompleted, None, None)),
            (5000, None),
        ],
    ));
    out.push((
        "approval-attached-and-unattributed",
        vec![
            (0, e(40, E::ToolStarted, Some(1), Some(T::Shell))),
            (1000, e(41, E::ApprovalRequested, None, Some(T::Shell))),
            (2000, e(42, E::ToolCompleted, Some(1), None)),
            (3000, e(43, E::ApprovalRequested, None, None)),
            (4000, e(44, E::ToolCompleted, None, None)),
            (5000, e(45, E::TurnCompleted, None, None)),
            (7000, None),
        ],
    ));
    out.push((
        "interrupt",
        vec![
            (0, e(50, E::TurnStarted, None, None)),
            (1000, e(51, E::TurnInterrupted, None, None)),
            (3000, None),
        ],
    ));
    out.push((
        "stale",
        vec![
            (0, e(60, E::TurnStarted, None, None)),
            (599999, None),
            (600000, None),
        ],
    ));
    out.push((
        "sleep",
        vec![
            (0, None),
            (599999, None),
            (600000, None),
            (600001, e(70, E::SessionStarted, None, None)),
        ],
    ));
    let mut codex = ev(81, E::ToolStarted, Some(2), Some(T::Shell));
    codex.provider = Provider::Codex;
    codex.session_id = format!("{:016x}", 2);
    let mut codex_end = ev(83, E::SessionEnded, None, None);
    codex_end.provider = Provider::Codex;
    codex_end.session_id = codex.session_id.clone();
    out.push((
        "two-providers-aggregate",
        vec![
            (0, e(80, E::ToolStarted, Some(1), Some(T::Read))),
            (1000, Some(codex)),
            (2000, e(82, E::ApprovalRequested, Some(1), None)),
            (3000, e(84, E::ApprovalResolved, Some(1), None)),
            (4000, Some(codex_end)),
        ],
    ));
    out.push((
        "disconnect",
        vec![
            (0, e(90, E::TurnStarted, None, None)),
            (1000, None),
            (2000, None),
        ],
    ));
    out
}

#[test]
fn golden_files_match() {
    let schema: Value = serde_json::from_str(
        &fs::read_to_string(root().join("schemas/ui-snapshot.v1.schema.json")).unwrap(),
    )
    .unwrap();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for (name, lines) in scenarios() {
        let mut core = Core::new(0);
        let mut output = String::new();
        for (at, event) in lines {
            if name == "disconnect" && at == 1000 {
                core.set_connection(Connection::Disconnected);
            }
            if name == "disconnect" && at == 2000 {
                core.set_connection(Connection::Listening);
            }
            if let Some(ref ev) = event {
                validate(ev).unwrap();
                core.apply(ev, at);
            }
            let snapshot = serde_json::to_value(core.observe(at)).unwrap();
            assert!(validator.is_valid(&snapshot), "{name}: {snapshot}");
            output.push_str(
                &serde_json::to_string(&json!({"at_ms":at,"event":event,"expect":snapshot}))
                    .unwrap(),
            );
            output.push('\n');
        }
        let path = root().join("fixtures/golden").join(format!("{name}.jsonl"));
        if std::env::var_os("UPDATE_GOLDEN").is_some() {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, output).unwrap();
        } else {
            assert_eq!(
                fs::read_to_string(&path).unwrap(),
                output,
                "{}",
                path.display()
            );
        }
    }
}
#[test]
fn golden_has_no_identifiers() {
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        return;
    }
    for (name, _) in scenarios() {
        let path = root().join("fixtures/golden").join(format!("{name}.jsonl"));
        for line in fs::read_to_string(path).unwrap().lines() {
            let value: Value = serde_json::from_str(line).unwrap();
            let snapshot = value["expect"].as_object().unwrap();
            for key in ["session_id", "event_id", "provider"] {
                assert!(!snapshot.contains_key(key));
            }
        }
    }
}
