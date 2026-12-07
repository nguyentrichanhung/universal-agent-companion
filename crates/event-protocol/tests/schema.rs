use u2ac_event_protocol::{event::Provider, normalize::normalize};
fn schema() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../schemas/agent-event.v1.schema.json")).unwrap()
}
#[test]
fn normalized_events_validate_against_schema() {
    let schema = schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    for (provider, dir) in [(Provider::Claude, "claude"), (Provider::Codex, "codex")] {
        for f in
            std::fs::read_dir(format!("{}/tests/data/{dir}", env!("CARGO_MANIFEST_DIR"))).unwrap()
        {
            let raw: serde_json::Value =
                serde_json::from_slice(&std::fs::read(f.unwrap().path()).unwrap()).unwrap();
            if let Some(event) = normalize(provider, &raw, "2026-01-01T00:00:00Z") {
                let value = serde_json::to_value(event).unwrap();
                assert!(validator.is_valid(&value), "{value}");
            }
        }
    }
}
#[test]
fn schema_rejects_extra_fields_and_bad_version() {
    let schema = schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let raw = serde_json::json!({"session_id":"s","hook_event_name":"SessionStart"});
    let event = normalize(Provider::Claude, &raw, "2026-01-01T00:00:00Z").unwrap();
    let base = serde_json::to_value(&event).unwrap();
    for field in ["top", "payload", "version"] {
        let mut bad = base.clone();
        match field {
            "top" => bad["prompt"] = "secret".into(),
            "payload" => bad["payload"]["prompt"] = "secret".into(),
            _ => bad["schema_version"] = "2.0".into(),
        }
        assert!(!validator.is_valid(&bad));
        assert!(
            serde_json::from_value::<u2ac_event_protocol::event::AgentEvent>(bad.clone()).is_err()
                || field == "version"
        );
    }
}

#[test]
fn synthetic_fixtures_validate() {
    let schema = schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let fixture = include_str!("../../../fixtures/synthetic/lifecycle.jsonl");
    for (i, line) in fixture.lines().enumerate() {
        let value: serde_json::Value = serde_json::from_str(line).unwrap();
        assert!(validator.is_valid(&value), "line {}: {value}", i + 1);
        serde_json::from_value::<u2ac_event_protocol::event::AgentEvent>(value).unwrap();
    }
}

#[test]
fn real_fixtures_validate() {
    let schema = schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let fixtures = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut dirs = vec![fixtures.join("claude"), fixtures.join("codex")];
    let mut count = 0;
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|ext| ext == "jsonl") {
                for (i, line) in std::fs::read_to_string(&path).unwrap().lines().enumerate() {
                    let value: serde_json::Value = serde_json::from_str(line).unwrap();
                    assert!(
                        validator.is_valid(&value),
                        "{} line {}: {value}",
                        path.display(),
                        i + 1
                    );
                    count += 1;
                }
            }
        }
    }
    assert!(count > 0, "no fixture events found");
}

#[test]
fn rejects_invalid_values_in_known_event_fields() {
    use u2ac_event_protocol::event::{validate, AgentEvent};
    let line = include_str!("../../../fixtures/synthetic/lifecycle.jsonl")
        .lines()
        .next()
        .unwrap();
    let valid: serde_json::Value = serde_json::from_str(line).unwrap();
    assert!(validate(&serde_json::from_value(valid.clone()).unwrap()).is_ok());
    for (field, value) in [
        ("schema_version", "2.0"),
        ("event_id", "00000000000040008000000000000012"),
        ("host_id", "LOCAL!"),
        ("host_id", "my-project"),
        ("session_id", "111111111111111X"),
        ("turn_id", "private-turn-id"),
        ("tool_call_id", "private-tool-id"),
        ("occurred_at", "2026-12-02T12:00:00+09:00"),
        ("occurred_at", "2026-02-30T12:00:00Z"),
    ] {
        let mut json = valid.clone();
        json[field] = value.into();
        let event: AgentEvent = serde_json::from_value(json).unwrap();
        assert!(validate(&event).unwrap_err().ends_with(field));
    }
    let mut missing = valid;
    missing.as_object_mut().unwrap().remove("tool_call_id");
    assert!(serde_json::from_value::<AgentEvent>(missing).is_err());
}

#[test]
fn versions_and_labels_match_schema_and_validation() {
    use u2ac_event_protocol::event::{validate, AgentEvent};
    let schema = schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(
        include_str!("../../../fixtures/synthetic/lifecycle.jsonl")
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    for (version, label, valid) in [
        ("1.0", None, true),
        ("1.0", Some("project".to_string()), false),
        ("1.1", None, true),
        ("1.1", Some("project".to_string()), true),
        ("1.1", Some(String::new()), false),
        ("1.1", Some("é".repeat(48)), true),
        ("1.1", Some("é".repeat(49)), false),
        ("1.1", Some("a/b".to_string()), false),
        ("1.1", Some("a\\b".to_string()), false),
        ("1.1", Some("a\u{2066}b".to_string()), false),
        ("1.1", Some("a\u{85}b".to_string()), false),
        ("1.2", None, true),
        ("1.2", Some("project".to_string()), true),
        ("1.2", Some("a/b".to_string()), false),
        ("1.3", None, false),
    ] {
        value["schema_version"] = version.into();
        value.as_object_mut().unwrap().remove("session_label");
        if let Some(label) = label {
            value["session_label"] = label.into();
        }
        let event: AgentEvent = serde_json::from_value(value.clone()).unwrap();
        assert_eq!(validate(&event).is_ok(), valid, "Rust: {value}");
        assert_eq!(validator.is_valid(&value), valid, "schema: {value}");
    }
}

#[test]
fn explicit_null_label_is_rejected_by_rust_and_schema() {
    use u2ac_event_protocol::event::AgentEvent;
    let schema = schema();
    let validator = jsonschema::validator_for(&schema).unwrap();
    let mut value: serde_json::Value = serde_json::from_str(
        include_str!("../../../fixtures/synthetic/lifecycle.jsonl")
            .lines()
            .next()
            .unwrap(),
    )
    .unwrap();
    for version in ["1.0", "1.1", "1.2"] {
        value["schema_version"] = version.into();
        value["session_label"] = serde_json::Value::Null;
        assert!(!validator.is_valid(&value), "schema: {version}");
        assert!(
            serde_json::from_value::<AgentEvent>(value.clone()).is_err(),
            "Rust: {version}"
        );
    }
}

#[test]
fn hints_require_eligible_v12_event() {
    use serde_json::json;
    use u2ac_event_protocol::event::{validate, AgentEvent};

    let validator = jsonschema::validator_for(&schema()).unwrap();
    let base = json!({
        "event_id": "00000000-0000-4000-8000-000000000012",
        "provider": "claude",
        "host_id": "local",
        "session_id": "1111111111111111",
        "turn_id": null,
        "tool_call_id": null,
        "occurred_at": "2026-01-01T00:00:00Z"
    });
    let assert_contract = |version: &str, label: Option<&str>, kind: &str, payload, expected| {
        let mut value = base.clone();
        value["schema_version"] = version.into();
        value["event"] = kind.into();
        value["payload"] = payload;
        if let Some(label) = label {
            value["session_label"] = label.into();
        }
        let decoded = serde_json::from_value::<AgentEvent>(value.clone());
        assert_eq!(
            decoded.is_ok_and(|event| validate(&event).is_ok()),
            expected,
            "Rust: {value}"
        );
        assert_eq!(validator.is_valid(&value), expected, "schema: {value}");
    };

    assert_contract(
        "1.0",
        None,
        "turn.started",
        json!({"tool_category":null}),
        true,
    );
    assert_contract(
        "1.1",
        Some("repo"),
        "turn.started",
        json!({"tool_category":null,"topic":"bug"}),
        false,
    );
    assert_contract(
        "1.2",
        Some("repo"),
        "turn.started",
        json!({"tool_category":null,"topic":"bug","keywords":["thanks"]}),
        true,
    );
    assert_contract(
        "1.2",
        None,
        "tool.started",
        json!({"tool_category":"shell","tool_kind":"review"}),
        true,
    );
    assert_contract(
        "1.2",
        None,
        "tool.completed",
        json!({"tool_category":"shell","tool_kind":"review"}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "tool.started",
        json!({"tool_category":"read","tool_kind":"review"}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "turn.started",
        json!({"tool_category":null,"keywords":["help","thanks","cute","morning"]}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "turn.started",
        json!({"tool_category":null,"keywords":["thanks","thanks"]}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "turn.started",
        json!({"tool_category":null,"topic":null}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "turn.started",
        json!({"tool_category":null,"topic":"raw prompt"}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "turn.started",
        json!({"tool_category":null,"keywords":["help","thanks","ojisan"]}),
        true,
    );
    assert_contract(
        "1.2",
        None,
        "turn.completed",
        json!({"tool_category":null,"keywords":["thanks"]}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "tool.started",
        json!({"tool_category":"shell","topic":"bug","tool_kind":"review"}),
        false,
    );
    assert_contract(
        "1.2",
        None,
        "tool.started",
        json!({"tool_category":"shell","tool_kind":null}),
        false,
    );
    assert_contract(
        "1.0",
        None,
        "tool.started",
        json!({"tool_category":"shell","tool_kind":"review"}),
        false,
    );
    for version in ["1.0", "1.1", "1.2"] {
        assert_contract(
            version,
            None,
            "turn.started",
            json!({"tool_category":null,"keywords":[]}),
            false,
        );
    }
    assert_contract("1.2", None, "turn.started", json!({"topic":"bug"}), false);
}
