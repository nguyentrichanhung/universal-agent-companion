use crate::{Source, UiSnapshot};
use u2ac_event_protocol::presentation::PresentationState;

pub struct Override {
    pub state: PresentationState,
    pub source: Source,
    pub until_ms: u64,
}

/// Selects a pose without changing the live reducer's counts, connection or sequence.
pub fn present(live: &UiSnapshot, ov: Option<&Override>, now_ms: u64) -> (UiSnapshot, bool) {
    if let Some(ov) = ov.filter(|ov| now_ms < ov.until_ms) {
        if !matches!(
            live.state,
            PresentationState::Waiting | PresentationState::Error | PresentationState::Disconnected
        ) {
            return (
                UiSnapshot {
                    context: None,
                    state: ov.state,
                    source: ov.source,
                    transient_until_ms: Some(ov.until_ms),
                    tool_category: if ov.source == Source::Live {
                        live.tool_category
                    } else {
                        None
                    },
                    activity_seq: if ov.source == Source::Live {
                        live.activity_seq
                    } else {
                        None
                    },
                    ..live.clone()
                },
                true,
            );
        }
    }
    (live.clone(), false)
}
