use serde::Deserialize;
use std::{
    env,
    io::{self, BufReader},
    os::unix::net::{UnixListener, UnixStream},
    path::PathBuf,
    sync::{
        atomic::{AtomicUsize, Ordering::Relaxed},
        mpsc::Sender,
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use u2ac_companion_core::{EventQueue, QUEUE_CAP};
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

pub struct ReceivedEvent {
    pub event: AgentEvent,
    pub received_ms: u64,
}

/// Shared bounded backlog between Unix socket workers and the runtime.
#[derive(Clone)]
pub struct EventInbox {
    queue: Arc<Mutex<EventQueue<ReceivedEvent>>>,
    epoch: Instant,
    start_ms: u64,
}

impl Default for EventInbox {
    fn default() -> Self {
        Self::new(0)
    }
}

impl EventInbox {
    pub(crate) fn new(start_ms: u64) -> Self {
        Self {
            queue: Arc::new(Mutex::new(EventQueue::new(QUEUE_CAP))),
            epoch: Instant::now(),
            start_ms,
        }
    }

    pub fn now_ms(&self) -> u64 {
        self.start_ms
            .saturating_add(self.epoch.elapsed().as_millis() as u64)
    }

    pub(crate) fn push(&self, event: AgentEvent) {
        let mut queue = self.queue.lock().unwrap();
        // Sample with the lock held so timestamps follow queue order across peers.
        queue.push(ReceivedEvent {
            event,
            received_ms: self.now_ms(),
        });
    }

    #[cfg(test)]
    pub(crate) fn push_at(&self, event: AgentEvent, received_ms: u64) {
        self.queue
            .lock()
            .unwrap()
            .push(ReceivedEvent { event, received_ms });
    }

    /// Takes one bounded batch so a busy producer cannot keep a tick from finishing.
    pub fn drain(&self) -> Vec<ReceivedEvent> {
        let mut queue = self.queue.lock().unwrap();
        std::iter::from_fn(|| queue.pop()).collect()
    }

    pub fn dropped(&self) -> u64 {
        self.queue.lock().unwrap().dropped()
    }
}

pub fn spawn(path: PathBuf, events: EventInbox, status: Sender<IngressStatus>) -> JoinHandle<()> {
    spawn_with_control(path, events, status, None)
}

/// Runs for the lifetime of the app. Test controls require both a sender and explicit opt-in.
pub fn spawn_with_control(
    path: PathBuf,
    events: EventInbox,
    status: Sender<IngressStatus>,
    controls: Option<Sender<ControlMsg>>,
) -> JoinHandle<()> {
    let controls = controls.filter(|_| env::var("U2AC_TEST_CONTROL").as_deref() == Ok("1"));
    thread::spawn(move || {
        let live = Arc::new(AtomicUsize::new(0));
        loop {
            let error = match bind(&path) {
                Ok(listener) => {
                    if status.send(IngressStatus::Listening).is_err() {
                        return;
                    }
                    accept_peers(listener, &live, |stream, until, slot| {
                        let events = events.clone();
                        let controls = controls.clone();
                        thread::Builder::new()
                            .spawn(move || {
                                let _slot = slot;
                                read_peer(stream, until, &events, controls.as_ref());
                            })
                            .map(|_| ())
                    })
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

fn accept_peers(
    listener: UnixListener,
    live: &Arc<AtomicUsize>,
    mut start_worker: impl FnMut(UnixStream, Instant, Slot) -> io::Result<()>,
) -> io::Error {
    // SAFETY: geteuid has no pointer arguments or preconditions.
    let uid = unsafe { libc::geteuid() };
    loop {
        let stream = match listener.accept() {
            Ok((stream, _)) => stream,
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return err,
        };
        let until = Instant::now() + PEER_DEADLINE;
        if live.load(Relaxed) >= MAX_CONNECTIONS || peer_uid(&stream).ok() != Some(uid) {
            continue;
        }
        live.fetch_add(1, Relaxed);
        if let Err(err) = start_worker(stream, until, Slot(Arc::clone(live))) {
            return err;
        }
    }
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
    events: &EventInbox,
    controls: Option<&Sender<ControlMsg>>,
) {
    let reader = BufReader::new(DeadlineReader { stream, until });
    let _ = read_lines(reader, |line| {
        if let Ok(event) = serde_json::from_slice::<AgentEvent>(line) {
            if validate(&event).is_ok() {
                events.push(event);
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

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod test_dir;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worker_start_failure_leaves_accept_loop_and_releases_slot() {
        let dir = test_dir::TestDir::new();
        let path = dir.path().join("ingress.sock");
        let listener = bind(&path).unwrap();
        let _peer = UnixStream::connect(path).unwrap();
        listener.set_nonblocking(true).unwrap();
        let live = Arc::new(AtomicUsize::new(0));
        let error = accept_peers(listener, &live, |_, _, _| {
            assert_eq!(live.load(Relaxed), 1);
            Err(io::ErrorKind::OutOfMemory.into())
        });
        assert_eq!(error.kind(), io::ErrorKind::OutOfMemory);
        assert_eq!(live.load(Relaxed), 0);
    }
}
