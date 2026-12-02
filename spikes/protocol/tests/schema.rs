use u2ac_protocol::{event::Provider, normalize::normalize};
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
            serde_json::from_value::<u2ac_protocol::event::AgentEvent>(bad.clone()).is_err()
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
        serde_json::from_value::<u2ac_protocol::event::AgentEvent>(value).unwrap();
    }
}
