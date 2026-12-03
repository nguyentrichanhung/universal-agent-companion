use std::os::unix::net::UnixStream;
use u2ac_event_protocol::{presentation::PresentationState, socket::peer_uid};

#[test]
fn peer_uid_matches_own_uid() -> std::io::Result<()> {
    let (a, _b) = UnixStream::pair()?;
    assert_eq!(peer_uid(&a)?, unsafe { libc::geteuid() });
    Ok(())
}

#[test]
fn presentation_round_trips_all_states() {
    for state in PresentationState::ALL {
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(json, format!("\"{}\"", state.as_str()));
        assert_eq!(
            serde_json::from_str::<PresentationState>(&json).unwrap(),
            state
        );
    }
}
