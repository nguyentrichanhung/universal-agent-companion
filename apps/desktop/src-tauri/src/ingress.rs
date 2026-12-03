use serde::Deserialize;
use std::{
    env,
    io::{self, BufReader},
    os::unix::net::UnixStream,
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc::Sender,
        Arc,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use u2ac_event_protocol::{
    event::{validate, AgentEvent},
    socket::{bind, peer_uid, read_lines, DeadlineReader},
};

pub use u2ac_event_protocol::socket::socket_path;

const MAX_CONNECTIONS: usize = 16;
const PEER_DEADLINE: Duration = Duration::from_secs(5);
const BIND_RETRY: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq, Eq)]
pub enum IngressStatus {
    Listening,
    Error(String),
}

#[derive(Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "control", rename_all = "snake_case", deny_unknown_fields)]
pub enum ControlMsg {
    ClickThrough { value: bool },
    PlayDemo,
}

pub fn spawn(
    path: PathBuf,
    events: Sender<AgentEvent>,
    status: Sender<IngressStatus>,
) -> JoinHandle<()> {
    spawn_with_control(path, events, status, None)
}

/// Runs for the lifetime of the app. Test controls require both a sender and explicit opt-in.
pub fn spawn_with_control(
    path: PathBuf,
    events: Sender<AgentEvent>,
    status: Sender<IngressStatus>,
    controls: Option<Sender<ControlMsg>>,
) -> JoinHandle<()> {
    let controls = controls.filter(|_| env::var("U2AC_TEST_CONTROL").as_deref() == Ok("1"));
    thread::spawn(move || {
        let live = Arc::new(AtomicUsize::new(0));
        // SAFETY: geteuid has no pointer arguments or preconditions.
        let uid = unsafe { libc::geteuid() };
        loop {
            let error = match bind(&path) {
                Ok(listener) => {
                    if status.send(IngressStatus::Listening).is_err() {
                        return;
                    }
                    loop {
                        let stream = match listener.accept() {
                            Ok((stream, _)) => stream,
                            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
                            Err(err) => break err,
                        };
                        let until = Instant::now() + PEER_DEADLINE;
                        if live.load(Relaxed) >= MAX_CONNECTIONS
                            || peer_uid(&stream).ok() != Some(uid)
                        {
                            continue;
                        }
                        live.fetch_add(1, Relaxed);
                        let slot = Slot(Arc::clone(&live));
                        let events = events.clone();
                        let controls = controls.clone();
                        let _ = thread::Builder::new().spawn(move || {
                            let _slot = slot;
                            read_peer(stream, until, &events, controls.as_ref());
                        });
                    }
                }
                Err(err) => err,
            };
            if status
                .send(IngressStatus::Error(reason(&error).into()))
                .is_err()
            {
                return;
            }
            thread::sleep(BIND_RETRY);
        }
    })
}

struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Relaxed);
    }
}

fn read_peer(
    stream: UnixStream,
    until: Instant,
    events: &Sender<AgentEvent>,
    controls: Option<&Sender<ControlMsg>>,
) {
    let reader = BufReader::new(DeadlineReader { stream, until });
    let _ = read_lines(reader, |line| {
        if let Ok(event) = serde_json::from_slice::<AgentEvent>(line) {
            if validate(&event).is_ok() {
                let _ = events.send(event);
            }
        } else if let Some(controls) = controls {
            if let Ok(control) = serde_json::from_slice::<ControlMsg>(line) {
                let _ = controls.send(control);
            }
        }
    });
}

fn reason(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::PermissionDenied => {
            "không có quyền truy cập hoặc thư mục không có quyền 0700"
        }
        io::ErrorKind::AddrInUse => "cổng sự kiện đang được sử dụng",
        io::ErrorKind::AlreadyExists => "đường dẫn cổng sự kiện đã có tệp khác",
        io::ErrorKind::NotFound => "không tìm thấy đường dẫn cổng sự kiện",
        _ => "lỗi vào ra tại cổng sự kiện",
    }
}
