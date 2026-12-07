use socket2::{Domain, SockAddr, Socket, Type};
use std::{
    io::{Read, Write},
    sync::mpsc,
    time::{Duration, Instant},
};
use u2ac_event_protocol::{
    classify::{classify_prompt, classify_shell},
    event::{AgentEvent, EventKind, Keyword, Provider, ToolKind, Topic},
    features::{read_features, HookFeatures},
    normalize::{normalize, MAX_INPUT_BYTES},
    socket::{private_socket_ok, socket_path},
};

fn disable_core_dumps() -> bool {
    let limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    let core_limited = unsafe { libc::setrlimit(libc::RLIMIT_CORE, &limit) } == 0;
    #[cfg(target_os = "linux")]
    {
        // The Linux core limit alone does not prevent dumps to a piped core handler.
        let zero: libc::c_ulong = 0;
        let not_dumpable =
            unsafe { libc::prctl(libc::PR_SET_DUMPABLE, zero, zero, zero, zero) } == 0;
        core_limited && not_dumpable
    }
    #[cfg(not(target_os = "linux"))]
    core_limited
}

fn add_hints(
    event: AgentEvent,
    raw: &serde_json::Value,
    flags: HookFeatures,
    prompt: impl FnOnce(&str) -> (Option<Topic>, Vec<Keyword>),
    shell: impl FnOnce(&str) -> Option<ToolKind>,
) -> AgentEvent {
    let hook_name = raw
        .get("hook_event_name")
        .and_then(serde_json::Value::as_str);
    match (event.event, hook_name) {
        (EventKind::TurnStarted, Some("UserPromptSubmit")) if flags.prompt_topics => {
            if let Some(text) = raw.get("prompt").and_then(serde_json::Value::as_str) {
                let (topic, keywords) = prompt(text);
                return event.with_hints(topic, keywords, None);
            }
        }
        (EventKind::ToolStarted, Some("PreToolUse")) if flags.shell_kinds => {
            let tool = raw.get("tool_name").and_then(serde_json::Value::as_str);
            if matches!(
                (event.provider, tool),
                (_, Some("Bash")) | (Provider::Codex, Some("shell"))
            ) {
                if let Some(command) = raw
                    .get("tool_input")
                    .and_then(|input| input.get("command"))
                    .and_then(serde_json::Value::as_str)
                {
                    return event.with_hints(None, Vec::new(), shell(command));
                }
            }
        }
        _ => (),
    }
    event
}

fn run() -> Option<()> {
    let mut args = std::env::args().skip(1);
    if args.next()?.as_str() != "--provider" {
        return None;
    }
    let provider = match args.next()?.as_str() {
        "claude" => Provider::Claude,
        "codex" => Provider::Codex,
        _ => return None,
    };
    if args.next().is_some() {
        return None;
    }
    let classify_allowed = disable_core_dumps();
    let mut input = Vec::new();
    std::io::stdin()
        .take((MAX_INPUT_BYTES + 1) as u64)
        .read_to_end(&mut input)
        .ok()?;
    if input.len() > MAX_INPUT_BYTES {
        return None;
    }
    let raw = serde_json::from_slice(&input).ok()?;
    let now = time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .ok()?;
    let event = normalize(provider, &raw, &now)?;
    let path = socket_path();
    if !private_socket_ok(&path) {
        return None;
    }
    let flags = if classify_allowed {
        read_features(&path)
    } else {
        HookFeatures::default()
    };
    let mut line = if flags.prompt_topics || flags.shell_kinds {
        let enriched = add_hints(event.clone(), &raw, flags, classify_prompt, classify_shell);
        serde_json::to_vec(&enriched)
            .or_else(|_| serde_json::to_vec(&event))
            .ok()?
    } else {
        serde_json::to_vec(&event).ok()?
    };
    line.push(b'\n');
    let start = Instant::now();
    let socket = Socket::new(Domain::UNIX, Type::STREAM, None).ok()?;
    socket
        .connect_timeout(&SockAddr::unix(path).ok()?, Duration::from_millis(100))
        .ok()?;
    let remaining = Duration::from_millis(100).checked_sub(start.elapsed())?;
    if remaining.is_zero() {
        return None;
    }
    socket.set_write_timeout(Some(remaining)).ok()?;
    let mut stream = socket;
    stream.write_all(&line).ok()?;
    Some(())
}
fn main() {
    // Exiting the process also stops the worker if stdin is still waiting for EOF.
    let start = Instant::now();
    let (tx, rx) = mpsc::channel();
    let spawned = std::thread::Builder::new().spawn(move || {
        let _ = tx.send(run());
    });
    if spawned.is_err() {
        return; // fail open: no worker, no event
    }
    let _ = rx.recv_timeout(Duration::from_millis(500).saturating_sub(start.elapsed()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn classifiers_called_only_when_eligible() {
        let on = HookFeatures {
            prompt_topics: true,
            shell_kinds: true,
        };
        let prompt_only = HookFeatures {
            shell_kinds: false,
            ..on
        };
        let shell_only = HookFeatures {
            prompt_topics: false,
            ..on
        };
        let check = |provider, flags, name, fields: serde_json::Value, expected| {
            let mut raw = json!({"hook_event_name": name, "session_id": "synthetic"});
            raw.as_object_mut()
                .unwrap()
                .extend(fields.as_object().unwrap().clone());
            let event = normalize(provider, &raw, "2026-12-07T00:00:00Z").unwrap();
            let mut calls = (0, 0);
            let actual = add_hints(
                event.clone(),
                &raw,
                flags,
                |text| {
                    assert_eq!(text, "bug");
                    calls.0 += 1;
                    (Some(Topic::Bug), vec![Keyword::Thanks])
                },
                |text| {
                    assert_eq!(text, "git diff");
                    calls.1 += 1;
                    Some(ToolKind::Review)
                },
            );
            assert_eq!(calls, expected);
            assert_eq!(actual.event_id, event.event_id);
            assert_eq!(actual.occurred_at, event.occurred_at);
            if expected == (0, 0) {
                assert_eq!(actual, event);
            } else {
                assert_eq!(actual.schema_version, "1.2");
            }
        };
        for provider in [Provider::Claude, Provider::Codex] {
            let valid = json!({"prompt": "bug", "tool_name": "Bash", "tool_input": {"command": "git diff"}});
            for name in ["UserPromptSubmit", "PreToolUse"] {
                check(
                    provider,
                    HookFeatures::default(),
                    name,
                    valid.clone(),
                    (0, 0),
                );
            }
            check(provider, on, "PostToolUse", valid.clone(), (0, 0));
            check(
                provider,
                shell_only,
                "UserPromptSubmit",
                valid.clone(),
                (0, 0),
            );
            check(provider, prompt_only, "PreToolUse", valid.clone(), (0, 0));
            check(
                provider,
                prompt_only,
                "UserPromptSubmit",
                valid.clone(),
                (1, 0),
            );
            check(provider, shell_only, "PreToolUse", valid, (0, 1));
            check(
                provider,
                on,
                "UserPromptSubmit",
                json!({"prompt": ["bug"]}),
                (0, 0),
            );
            for tool_input in [json!(["git diff"]), json!({"command": true}), json!({})] {
                check(
                    provider,
                    on,
                    "PreToolUse",
                    json!({"tool_name": "Bash", "tool_input": tool_input}),
                    (0, 0),
                );
            }
            for tool_name in [json!("Read"), json!(["Bash"])] {
                check(
                    provider,
                    on,
                    "PreToolUse",
                    json!({"tool_name": tool_name, "tool_input": {"command": "git diff"}}),
                    (0, 0),
                );
            }
            check(
                provider,
                shell_only,
                "PreToolUse",
                json!({"tool_name": "shell", "tool_input": {"command": "git diff"}}),
                (0, u32::from(provider == Provider::Codex)),
            );
        }
    }

    #[test]
    fn invalid_prompt_hints_leave_the_original_event_intact() {
        let raw = json!({"hook_event_name": "UserPromptSubmit", "session_id": "synthetic", "prompt": "bug"});
        let legacy = normalize(Provider::Claude, &raw, "2026-12-07T00:00:00Z").unwrap();
        let result = add_hints(
            legacy.clone(),
            &raw,
            HookFeatures {
                prompt_topics: true,
                shell_kinds: false,
            },
            |_| (Some(Topic::Bug), vec![Keyword::Thanks; 4]),
            classify_shell,
        );
        assert_eq!(result, legacy);
    }
}
