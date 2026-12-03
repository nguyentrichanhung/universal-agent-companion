use u2ac_event_protocol::event::AgentEvent;

pub fn demo_script() -> Vec<(u64, AgentEvent)> {
    include_str!("../../../fixtures/synthetic/lifecycle.jsonl")
        .lines()
        .filter(|line| !line.trim().is_empty())
        .enumerate()
        .map(|(index, line)| {
            (
                index as u64 * 1_500,
                serde_json::from_str(line).expect("invalid embedded demo event"),
            )
        })
        .collect()
}
