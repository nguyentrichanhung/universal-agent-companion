use crate::event::{AgentEvent, EventKind as E, Payload, Provider, ToolCategory as T};
use sha2::{Digest, Sha256};
pub const MAX_INPUT_BYTES: usize = 1_048_576;
pub fn hash_id(raw: &str) -> String {
    format!("{:x}", Sha256::digest(raw.as_bytes()))[..16].to_owned()
}
pub fn tool_category(provider: Provider, name: &str) -> T {
    if name.starts_with("mcp__") {
        return T::Mcp;
    }
    match (provider, name) {
        (Provider::Claude, "Read") => T::Read,
        (Provider::Claude, "Edit" | "Write" | "MultiEdit" | "NotebookEdit")
        | (Provider::Codex, "apply_patch") => T::CodeEdit,
        (Provider::Claude, "Grep" | "Glob" | "WebSearch" | "WebFetch") => T::Search,
        (_, "Bash") | (Provider::Codex, "shell") => T::Shell,
        (Provider::Claude, "Task" | "Agent") => T::Subagent,
        _ => T::Other,
    }
}
pub fn session_label(cwd: &str) -> Option<String> {
    let component = cwd
        .trim_end_matches(['/', '\\'])
        .rsplit(['/', '\\'])
        .next()?;
    let label: String = component
        .chars()
        .filter(|&c| crate::event::label_char_ok(c))
        .take(48)
        .collect();
    if label.is_empty() || label == "." || label == ".." {
        None
    } else {
        Some(label)
    }
}
pub fn normalize(
    provider: Provider,
    raw: &serde_json::Value,
    now_rfc3339: &str,
) -> Option<AgentEvent> {
    let get = |key: &str| raw.get(key).and_then(|v| v.as_str());
    let event = match (provider, get("hook_event_name")?) {
        (_, "SessionStart") => E::SessionStarted,
        (_, "SessionEnd") => E::SessionEnded,
        (_, "UserPromptSubmit") => E::TurnStarted,
        (_, "PreToolUse") => E::ToolStarted,
        (_, "PostToolUse") => E::ToolCompleted,
        (Provider::Claude, "PostToolUseFailure") => E::ToolFailed,
        (_, "PermissionRequest") => E::ApprovalRequested,
        (_, "Stop") => E::TurnCompleted,
        (Provider::Claude, "StopFailure") => E::TurnFailed,
        (Provider::Codex, "Interrupt") => E::TurnInterrupted,
        (_, "SubagentStart") => E::SubagentStarted,
        (_, "SubagentStop") => E::SubagentEnded,
        _ => return None,
    };
    Some(AgentEvent {
        schema_version: "1.1".into(),
        event_id: uuid::Uuid::new_v4().to_string(),
        provider,
        host_id: "local".into(),
        session_id: hash_id(get("session_id")?),
        turn_id: if provider == Provider::Codex {
            get("turn_id").map(hash_id)
        } else {
            None
        },
        tool_call_id: if event == E::ApprovalRequested {
            None
        } else {
            get("tool_use_id").map(hash_id)
        },
        event,
        occurred_at: now_rfc3339.into(),
        payload: Payload {
            tool_category: get("tool_name").map(|name| tool_category(provider, name)),
            ..Payload::default()
        },
        session_label: get("cwd").and_then(session_label),
    })
}
