use u2ac_event_protocol::{
    event::{EventKind, Provider, ToolCategory},
    normalize::{hash_id, normalize, tool_category},
};
fn fixture(provider: &str, name: &str) -> serde_json::Value {
    serde_json::from_str(
        &std::fs::read_to_string(format!(
            "{}/tests/data/{provider}/{name}.json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap(),
    )
    .unwrap()
}
#[test]
fn maps_every_supported_hook() {
    for (provider, dir) in [(Provider::Claude, "claude"), (Provider::Codex, "codex")] {
        for (file, expected) in [
            ("session_start", Some(EventKind::SessionStarted)),
            ("session_end", Some(EventKind::SessionEnded)),
            ("user_prompt_submit", Some(EventKind::TurnStarted)),
            ("pre_tool_use", Some(EventKind::ToolStarted)),
            ("post_tool_use", Some(EventKind::ToolCompleted)),
            ("permission_request", Some(EventKind::ApprovalRequested)),
            ("stop", Some(EventKind::TurnCompleted)),
            ("subagent_start", Some(EventKind::SubagentStarted)),
            ("subagent_stop", Some(EventKind::SubagentEnded)),
            ("pre_compact", None),
        ] {
            assert_eq!(
                normalize(provider, &fixture(dir, file), "2026-01-01T00:00:00Z").map(|e| e.event),
                expected,
                "{dir}/{file}"
            );
        }
    }
    for (file, expected) in [
        ("post_tool_use_failure", Some(EventKind::ToolFailed)),
        ("stop_failure", Some(EventKind::TurnFailed)),
        ("notification", None),
    ] {
        assert_eq!(
            normalize(
                Provider::Claude,
                &fixture("claude", file),
                "2026-01-01T00:00:00Z"
            )
            .map(|e| e.event),
            expected
        );
    }
    assert_eq!(
        normalize(
            Provider::Codex,
            &fixture("codex", "interrupt"),
            "2026-01-01T00:00:00Z"
        )
        .unwrap()
        .event,
        EventKind::TurnInterrupted
    );
    for (p, name) in [
        (Provider::Claude, "Interrupt"),
        (Provider::Claude, "PermissionDenied"),
        (Provider::Claude, "PostToolBatch"),
        (Provider::Codex, "PostToolUseFailure"),
        (Provider::Codex, "StopFailure"),
        (Provider::Codex, "PermissionDenied"),
        (Provider::Codex, "PostCompact"),
        (Provider::Codex, "PreModelRequest"),
        (Provider::Codex, "PostModelRequest"),
    ] {
        let mut raw = fixture("codex", "session_start");
        raw["hook_event_name"] = name.into();
        assert!(normalize(p, &raw, "2026-01-01T00:00:00Z").is_none());
    }
}
#[test]
fn never_leaks_raw_content() {
    for p in ["claude", "codex"] {
        for f in
            std::fs::read_dir(format!("{}/tests/data/{p}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        {
            let raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(f.unwrap().path()).unwrap()).unwrap();
            if let Some(e) = normalize(
                if p == "claude" {
                    Provider::Claude
                } else {
                    Provider::Codex
                },
                &raw,
                "2026-01-01T00:00:00Z",
            ) {
                let s = serde_json::to_string(&e).unwrap();
                for forbidden in [
                    "SECRET_PROMPT",
                    "transcript",
                    "/home",
                    "tool_input",
                    "tool_response",
                    "cwd",
                    "prompt",
                ] {
                    assert!(!s.contains(forbidden), "{s}");
                }
            }
        }
    }
}
#[test]
fn ids_are_hashed() {
    let e = normalize(
        Provider::Claude,
        &fixture("claude", "pre_tool_use"),
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    assert_eq!(e.session_id, hash_id("raw-session"));
    assert_eq!(e.session_id.len(), 16);
    assert_ne!(e.session_id, "raw-session");
    assert_eq!(e.tool_call_id, Some(hash_id("raw-tool")));
}
#[test]
fn codex_turn_id_is_kept() {
    assert_eq!(
        normalize(
            Provider::Codex,
            &fixture("codex", "user_prompt_submit"),
            "2026-01-01T00:00:00Z"
        )
        .unwrap()
        .turn_id,
        Some(hash_id("raw-turn"))
    );
}
#[test]
fn unknown_tool_is_other() {
    assert_eq!(tool_category(Provider::Claude, "Zzz"), ToolCategory::Other);
    assert_eq!(
        tool_category(Provider::Claude, "mcp__x__y"),
        ToolCategory::Mcp
    );
}
#[test]
fn tool_categories_use_names_only() {
    for (provider, name, expected) in [
        (Provider::Claude, "Read", ToolCategory::Read),
        (Provider::Claude, "Edit", ToolCategory::CodeEdit),
        (Provider::Claude, "Write", ToolCategory::CodeEdit),
        (Provider::Claude, "MultiEdit", ToolCategory::CodeEdit),
        (Provider::Claude, "NotebookEdit", ToolCategory::CodeEdit),
        (Provider::Claude, "Grep", ToolCategory::Search),
        (Provider::Claude, "Glob", ToolCategory::Search),
        (Provider::Claude, "WebSearch", ToolCategory::Search),
        (Provider::Claude, "WebFetch", ToolCategory::Search),
        (Provider::Claude, "Bash", ToolCategory::Shell),
        (Provider::Claude, "Task", ToolCategory::Subagent),
        (Provider::Claude, "Agent", ToolCategory::Subagent),
        (Provider::Codex, "Bash", ToolCategory::Shell),
        (Provider::Codex, "shell", ToolCategory::Shell),
        (Provider::Codex, "apply_patch", ToolCategory::CodeEdit),
        (Provider::Codex, "mcp__x", ToolCategory::Mcp),
        (Provider::Codex, "Read", ToolCategory::Other),
        (Provider::Claude, "shell", ToolCategory::Other),
    ] {
        assert_eq!(
            tool_category(provider, name),
            expected,
            "{provider:?}: {name}"
        );
    }
    assert_eq!(hash_id("abc"), "ba7816bf8f01cfea");
}
#[test]
fn permission_request_has_no_tool_call_id() {
    for (provider, dir) in [(Provider::Claude, "claude"), (Provider::Codex, "codex")] {
        let mut raw = fixture(dir, "permission_request");
        assert_eq!(
            normalize(provider, &raw, "2026-01-01T00:00:00Z")
                .unwrap()
                .tool_call_id,
            None
        );
        raw["tool_use_id"] = "unexpected".into();
        assert_eq!(
            normalize(provider, &raw, "2026-01-01T00:00:00Z")
                .unwrap()
                .tool_call_id,
            None
        );
    }
}

#[test]
fn normalize_adds_label_from_cwd() {
    for (provider, dir, file) in [
        (Provider::Claude, "claude", "pre_tool_use"),
        (Provider::Codex, "codex", "post_tool_use"),
    ] {
        let event = normalize(provider, &fixture(dir, file), "2026-01-01T00:00:00Z").unwrap();
        assert_eq!(event.schema_version, "1.1");
        assert_eq!(event.session_label.as_deref(), Some("SECRET_PATH"));
        assert!(!serde_json::to_string(&event).unwrap().contains("/home"));
    }
}

#[test]
fn session_label_takes_last_component() {
    use u2ac_event_protocol::normalize::session_label;
    for (input, expected) in [
        (
            "/home/a/universal-agent-companion",
            Some("universal-agent-companion"),
        ),
        ("/home/a/proj/", Some("proj")),
        (r"C:\work\proj\", Some("proj")),
        ("/", None),
        ("", None),
        (".", None),
        ("..", None),
    ] {
        assert_eq!(session_label(input).as_deref(), expected);
    }
}

#[test]
fn session_label_sanitizes_hostile_names() {
    use u2ac_event_protocol::normalize::session_label;
    assert_eq!(
        session_label("/x/a\u{202e}b\nc\u{7}").as_deref(),
        Some("abc")
    );
    assert_eq!(
        session_label(&format!("/x/{}", "é".repeat(200))),
        Some("é".repeat(48))
    );
    assert_eq!(
        session_label(&format!("/x/{}👩‍💻", "a".repeat(47))),
        Some(format!("{}👩", "a".repeat(47)))
    );
    let html = "<img src=x onerror=alert(1)>";
    assert_eq!(session_label(html).as_deref(), Some(html));
    assert_eq!(session_label("/x/\u{202e}"), None);
}

#[test]
fn hintless_normalization_is_legacy() {
    let mut event = normalize(
        Provider::Claude,
        &serde_json::json!({"hook_event_name":"UserPromptSubmit","session_id":"abc","prompt":"thanks"}),
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    assert_eq!(event.schema_version, "1.1");
    assert_eq!(
        serde_json::to_string(&event.payload).unwrap(),
        r#"{"tool_category":null}"#
    );
    event.event_id = "00000000-0000-4000-8000-000000000012".into();
    assert_eq!(
        serde_json::to_string(&event).unwrap(),
        r#"{"schema_version":"1.1","event_id":"00000000-0000-4000-8000-000000000012","provider":"claude","host_id":"local","session_id":"ba7816bf8f01cfea","turn_id":null,"tool_call_id":null,"event":"turn.started","occurred_at":"2026-01-01T00:00:00Z","payload":{"tool_category":null}}"#
    );
}

#[test]
fn with_hints_upgrades_only_eligible_legacy_events() {
    use u2ac_event_protocol::event::{validate, Keyword, ToolKind, Topic};

    let turn = normalize(
        Provider::Claude,
        &fixture("claude", "user_prompt_submit"),
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    assert_eq!(turn.clone().with_hints(None, vec![], None), turn);
    assert_eq!(
        turn.clone()
            .with_hints(None, vec![], Some(ToolKind::Review)),
        turn
    );
    assert_eq!(
        turn.clone()
            .with_hints(None, vec![Keyword::Thanks; 2], None),
        turn
    );
    assert_eq!(
        turn.clone().with_hints(
            None,
            vec![
                Keyword::Thanks,
                Keyword::Help,
                Keyword::Cute,
                Keyword::Morning
            ],
            None
        ),
        turn
    );

    let hinted = turn.with_hints(Some(Topic::Bug), vec![Keyword::Help, Keyword::Thanks], None);
    assert_eq!(hinted.schema_version, "1.2");
    assert_eq!(
        serde_json::to_string(&hinted.payload).unwrap(),
        r#"{"tool_category":null,"topic":"bug","keywords":["help","thanks"]}"#
    );
    assert!(validate(&hinted).is_ok());
    assert_eq!(
        hinted.clone().with_hints(Some(Topic::Code), vec![], None),
        hinted
    );

    let mut tool = normalize(
        Provider::Claude,
        &fixture("claude", "pre_tool_use"),
        "2026-01-01T00:00:00Z",
    )
    .unwrap();
    assert_eq!(
        tool.clone().with_hints(Some(Topic::Bug), vec![], None),
        tool
    );
    assert_eq!(
        tool.clone()
            .with_hints(Some(Topic::Bug), vec![], Some(ToolKind::Debug)),
        tool
    );
    tool.schema_version = "1.0".into();
    tool.session_label = None;
    let hinted = tool.with_hints(None, vec![], Some(ToolKind::Deploy));
    assert_eq!(hinted.schema_version, "1.2");
    assert_eq!(
        serde_json::to_string(&hinted.payload).unwrap(),
        r#"{"tool_category":"shell","tool_kind":"deploy"}"#
    );
    assert!(validate(&hinted).is_ok());
}
