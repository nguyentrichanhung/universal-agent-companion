use serde::Deserialize;
use std::{
    collections::{BTreeMap, VecDeque},
    env, fs,
    io::{self, BufReader, Write},
    os::{
        fd::{AsRawFd, FromRawFd},
        unix::{
            ffi::OsStrExt,
            fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt},
            net::{UnixListener, UnixStream},
        },
    },
    path::{Path, PathBuf},
    sync::{mpsc::Sender, Arc, Condvar, Mutex},
    thread::{self, JoinHandle},
    time::{Duration, Instant},
};
use u2ac_companion_core::QUEUE_CAP;
use u2ac_event_protocol::{
    event::{validate, AgentEvent, Provider},
    features::HookFeatures,
    socket::{parent_dir, peer_uid, private_dir_ok, try_read_lines, DeadlineReader},
};

#[cfg(test)]
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub use u2ac_event_protocol::socket::socket_path;

const MAX_CONNECTIONS: usize = 16;
const ADMISSION_GRACE: Duration = Duration::from_millis(250);
const PEER_DEADLINE: Duration = Duration::from_secs(5);
const ORDER_HOLD_MS: u64 = 250;
const BIND_RETRY: Duration = Duration::from_secs(5);
const PATH_CHECK_MS: libc::c_int = 250;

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

/// Accepted event counts and most recent receipt times, by provider.
#[derive(Clone, Copy, Default)]
pub struct ProviderStats {
    pub claude: Option<(u64, u64)>,
    pub codex: Option<(u64, u64)>,
}

#[derive(Default)]
struct InboxState {
    next_seq: u64,
    open: BTreeMap<u64, u64>,
    pending: VecDeque<(u64, ReceivedEvent)>,
    dropped: u64,
    stats: ProviderStats,
    hooks: HookFeatures,
}

impl InboxState {
    fn ordering_barrier(&self, now_ms: u64) -> Option<(u64, u64)> {
        self.open.iter().find_map(|(&seq, &opened_ms)| {
            let age_ms = now_ms.saturating_sub(opened_ms);
            (age_ms < ORDER_HOLD_MS).then(|| (seq, ORDER_HOLD_MS - age_ms))
        })
    }

    /// How long the runtime may sleep before draining or ticking; 0 means now.
    fn wait_ms(&self, now_ms: u64, next_tick_ms: u64) -> u64 {
        let wait_ms = next_tick_ms.saturating_sub(now_ms);
        if self.pending.is_empty() {
            return wait_ms;
        }
        match self.ordering_barrier(now_ms) {
            // Wake when the oldest live blocker's hold expires, not at the next tick.
            Some((seq, remaining_ms)) if self.pending.iter().all(|item| item.0 > seq) => {
                wait_ms.min(remaining_ms)
            }
            _ => 0,
        }
    }
}

/// Shared bounded backlog between Unix socket workers and the runtime.
#[derive(Clone)]
pub struct EventInbox {
    shared: Arc<(Mutex<InboxState>, Condvar)>,
    epoch: Instant,
    start_ms: u64,
    #[cfg(test)]
    clock: Option<Arc<AtomicU64>>,
}

impl Default for EventInbox {
    fn default() -> Self {
        Self::new(0)
    }
}

impl EventInbox {
    pub(crate) fn new(start_ms: u64) -> Self {
        Self {
            shared: Arc::default(),
            epoch: Instant::now(),
            start_ms,
            #[cfg(test)]
            clock: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn test_clock(start_ms: u64) -> (Self, Arc<AtomicU64>) {
        let clock = Arc::new(AtomicU64::new(start_ms));
        let inbox = Self {
            clock: Some(Arc::clone(&clock)),
            ..Self::new(start_ms)
        };
        (inbox, clock)
    }

    pub fn now_ms(&self) -> u64 {
        #[cfg(test)]
        if let Some(clock) = &self.clock {
            return clock.load(Relaxed);
        }
        self.start_ms
            .saturating_add(self.epoch.elapsed().as_millis() as u64)
    }

    /// Wait until an event can be drained or the regular maintenance tick is due.
    pub fn wait_for_tick(&self, next_tick_ms: u64) {
        let (mutex, changed) = &*self.shared;
        let mut state = mutex.lock().unwrap();
        loop {
            let wait_ms = state.wait_ms(self.now_ms(), next_tick_ms);
            if wait_ms == 0 {
                return;
            }
            // Recheck under the same lock after notifications, timeouts or spurious wakes.
            (state, _) = changed
                .wait_timeout(state, Duration::from_millis(wait_ms))
                .unwrap();
        }
    }

    pub fn open_connection(&self) -> u64 {
        let mut state = self.shared.0.lock().unwrap();
        let seq = state.next_seq;
        state.next_seq += 1;
        state.open.insert(seq, self.now_ms());
        seq
    }

    pub(crate) fn set_hook_features(&self, flags: HookFeatures) {
        let mut state = self.shared.0.lock().unwrap();
        state.hooks = flags;
        for (_, received) in &mut state.pending {
            mask_hints(&mut received.event, flags);
        }
    }

    pub fn push(&self, seq: u64, mut event: AgentEvent) {
        let mut state = self.shared.0.lock().unwrap();
        mask_hints(&mut event, state.hooks);
        let received_ms = self.now_ms();
        let stats = match event.provider {
            Provider::Claude => &mut state.stats.claude,
            Provider::Codex => &mut state.stats.codex,
        };
        *stats = Some((
            stats.map_or(0, |(count, _)| count).saturating_add(1),
            received_ms,
        ));
        if state.pending.len() == QUEUE_CAP {
            state.pending.pop_front();
            state.dropped = state.dropped.saturating_add(1);
        }
        state
            .pending
            .push_back((seq, ReceivedEvent { event, received_ms }));
        drop(state);
        self.shared.1.notify_one();
    }

    pub fn close_connection(&self, seq: u64) {
        self.shared.0.lock().unwrap().open.remove(&seq);
        self.shared.1.notify_one();
    }

    /// Takes one bounded batch so a busy producer cannot keep a tick from finishing.
    pub fn drain(&self) -> Vec<ReceivedEvent> {
        let mut state = self.shared.0.lock().unwrap();
        let barrier = state.ordering_barrier(self.now_ms());
        // Preserve receipt order in the backlog for overflow eviction, and line order
        // within each connection when sorting the batch by sequence.
        let mut ready = Vec::new();
        for _ in 0..state.pending.len() {
            let item = state.pending.pop_front().unwrap();
            if barrier.is_some_and(|(seq, _)| item.0 > seq) {
                state.pending.push_back(item);
            } else {
                ready.push(item);
            }
        }
        drop(state);
        ready.sort_by_key(|(seq, _)| *seq);
        ready.into_iter().map(|(_, received)| received).collect()
    }

    pub fn dropped(&self) -> u64 {
        self.shared.0.lock().unwrap().dropped
    }

    pub fn provider_stats(&self) -> ProviderStats {
        self.shared.0.lock().unwrap().stats
    }
}

pub(crate) fn mask_hints(event: &mut AgentEvent, flags: HookFeatures) {
    if !flags.prompt_topics {
        event.payload.topic = None;
        event.payload.keywords.clear();
    }
    if !flags.shell_kinds {
        event.payload.tool_kind = None;
    }
}

/// Identity verified by the listener's startup probe, not re-captured by the callback.
pub struct OwnedSocket {
    path: PathBuf,
    identity: (u64, u64),
}

impl OwnedSocket {
    pub(crate) fn checked_path(&self) -> io::Result<&Path> {
        if socket_identity(&self.path)? == self.identity {
            Ok(&self.path)
        } else {
            Err(io::ErrorKind::AddrNotAvailable.into())
        }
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
    spawn_with_control_and_on_bound(path, events, status, controls, |_| {})
}

pub fn spawn_with_control_and_on_bound(
    path: PathBuf,
    events: EventInbox,
    status: Sender<IngressStatus>,
    controls: Option<Sender<ControlMsg>>,
    on_bound: impl Fn(&Path) + Send + 'static,
) -> JoinHandle<()> {
    spawn_with_owned_socket(path, events, status, controls, move |socket| {
        on_bound(&socket.path)
    })
}

pub fn spawn_with_owned_socket(
    path: PathBuf,
    events: EventInbox,
    status: Sender<IngressStatus>,
    controls: Option<Sender<ControlMsg>>,
    on_bound: impl Fn(OwnedSocket) + Send + 'static,
) -> JoinHandle<()> {
    let controls = controls.filter(|_| env::var("U2AC_TEST_CONTROL").as_deref() == Ok("1"));
    thread::spawn(move || {
        let slots = Arc::new(PeerSlots::default());
        // After we have owned the path once, a socket found there belongs to someone else:
        // macOS may refuse connections to a live listener with a full backlog.
        let mut owned_once = false;
        loop {
            let bound = bind_impl(&path, !owned_once)
                .and_then(|listener| prepare_listener(listener, &path));
            let error = match bound {
                Ok(bound) => {
                    owned_once = true;
                    on_bound(OwnedSocket {
                        path: path.clone(),
                        identity: bound.identity,
                    });
                    if status.send(IngressStatus::Listening).is_err() {
                        return;
                    }
                    accept_peers(bound, &path, &slots, &events, |stream, until, peer| {
                        let controls = controls.clone();
                        thread::Builder::new()
                            .spawn(move || {
                                let _ = read_peer(stream, until, peer, controls.as_ref());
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

#[cfg(test)]
fn bind_listener(path: &Path) -> io::Result<UnixListener> {
    bind_impl(path, true)
}

fn bind_impl(path: &Path, remove_refused: bool) -> io::Result<UnixListener> {
    let dir = parent_dir(path);
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)?;
    if !private_dir_ok(dir) {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    match socket_identity(path) {
        Ok(identity) => match connect_probe(path) {
            Ok(_) => return Err(io::ErrorKind::AddrInUse.into()),
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => {
                return Err(io::ErrorKind::AddrInUse.into());
            }
            Err(err) if err.kind() == io::ErrorKind::ConnectionRefused => {
                if !remove_refused {
                    return Err(io::ErrorKind::AddrInUse.into());
                }
                if socket_identity(path)? != identity {
                    return Err(io::ErrorKind::AddrNotAvailable.into());
                }
                fs::remove_file(path)?;
            }
            Err(err) => return Err(err),
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => (),
        Err(err) => return Err(err),
    }
    let listener = UnixListener::bind(path)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

struct BoundListener {
    listener: UnixListener,
    identity: (u64, u64),
    early_peers: VecDeque<UnixStream>,
}

fn prepare_listener(listener: UnixListener, path: &Path) -> io::Result<BoundListener> {
    listener.set_nonblocking(true)?;
    let identity = socket_identity(path)?;
    let mut probe = connect_probe(path)?;
    let token = *uuid::Uuid::new_v4().as_bytes();
    probe.write_all(&token)?;

    // The probe is already queued. Keep the first peers in order, but discard excess
    // peers without stopping the search for the probe.
    let mut early_peers = VecDeque::new();
    loop {
        let (stream, _) = match listener.accept() {
            Ok(peer) => peer,
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => break,
            Err(err) => return Err(err),
        };
        let mut received = [0; 16];
        // SAFETY: the accepted fd is open and received is writable for the supplied length.
        let len = unsafe {
            libc::recv(
                stream.as_raw_fd(),
                received.as_mut_ptr().cast(),
                received.len(),
                libc::MSG_PEEK | libc::MSG_DONTWAIT,
            )
        };
        if len == token.len() as isize && received == token {
            if socket_identity(path)? != identity {
                break;
            }
            return Ok(BoundListener {
                listener,
                identity,
                early_peers,
            });
        }
        if early_peers.len() < MAX_CONNECTIONS {
            early_peers.push_back(stream);
        }
    }
    Err(io::ErrorKind::AddrNotAvailable.into())
}

fn connect_probe(path: &Path) -> io::Result<UnixStream> {
    // Unlike UnixStream::connect, this won't block on a replacement's full backlog.
    // SAFETY: zero is valid for sockaddr_un's integer and byte-array fields.
    let mut addr: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    let bytes = path.as_os_str().as_bytes();
    if bytes.is_empty() || bytes.len() >= addr.sun_path.len() || bytes.contains(&0) {
        return Err(io::ErrorKind::InvalidInput.into());
    }
    addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
    for (dest, &byte) in addr.sun_path.iter_mut().zip(bytes) {
        *dest = byte as libc::c_char;
    }
    let len =
        (std::mem::offset_of!(libc::sockaddr_un, sun_path) + bytes.len() + 1) as libc::socklen_t;
    #[cfg(target_os = "macos")]
    {
        addr.sun_len = len as u8;
    }
    #[cfg(target_os = "linux")]
    let kind = libc::SOCK_STREAM | libc::SOCK_CLOEXEC;
    #[cfg(not(target_os = "linux"))]
    let kind = libc::SOCK_STREAM;
    // SAFETY: the constants specify a local stream socket, with no pointer arguments.
    let fd = unsafe { libc::socket(libc::AF_UNIX, kind, 0) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: socket returned a new owned stream fd.
    let stream = unsafe { UnixStream::from_raw_fd(fd) };
    // SAFETY: the stream owns fd and fcntl takes an integer argument for F_SETFD.
    #[cfg(not(target_os = "linux"))]
    if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
        return Err(io::Error::last_os_error());
    }
    stream.set_nonblocking(true)?;
    // SAFETY: addr holds an initialized sockaddr_un and len is within its size.
    if unsafe { libc::connect(fd, (&addr as *const libc::sockaddr_un).cast(), len) } < 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(stream)
}

fn socket_identity(path: &Path) -> io::Result<(u64, u64)> {
    let entry = fs::symlink_metadata(path)?;
    if !entry.file_type().is_socket() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    Ok((entry.dev(), entry.ino()))
}

fn accept_peers(
    bound: BoundListener,
    path: &Path,
    slots: &Arc<PeerSlots>,
    events: &EventInbox,
    start_worker: impl FnMut(UnixStream, Instant, PeerConnection) -> io::Result<()>,
) -> io::Error {
    let BoundListener {
        listener,
        identity,
        early_peers,
    } = bound;
    let error = accept_loop(
        &listener,
        identity,
        early_peers,
        path,
        slots,
        events,
        start_worker,
    );
    // Free a path we still own so the retry can rebind it (retries never remove a socket
    // they did not create). The listener stays open until then, so no other app can have
    // cleaned up and rebound this path in between.
    if socket_identity(path).ok() == Some(identity) {
        let _ = fs::remove_file(path);
    }
    drop(listener);
    error
}

fn accept_loop(
    listener: &UnixListener,
    identity: (u64, u64),
    mut early_peers: VecDeque<UnixStream>,
    path: &Path,
    slots: &Arc<PeerSlots>,
    events: &EventInbox,
    mut start_worker: impl FnMut(UnixStream, Instant, PeerConnection) -> io::Result<()>,
) -> io::Error {
    // SAFETY: geteuid has no pointer arguments or preconditions.
    let uid = unsafe { libc::geteuid() };
    let mut ready = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        // An unlinked or replaced path leaves the listening fd valid, even when no hooks can reach it.
        match socket_identity(path) {
            Ok(current) if current == identity => (),
            Ok(_) => return io::ErrorKind::AddrNotAvailable.into(),
            Err(err) => return err,
        }
        if early_peers.is_empty() {
            // SAFETY: ready is one initialized pollfd and listener keeps the fd open.
            match unsafe { libc::poll(&mut ready, 1, PATH_CHECK_MS) } {
                0 => continue,
                n if n < 0 => {
                    let err = io::Error::last_os_error();
                    if err.kind() == io::ErrorKind::Interrupted {
                        continue;
                    }
                    return err;
                }
                _ => (),
            }
        }
        // Let transient bursts queue in the listener backlog without adding a worker.
        // After a bounded wait, reject excess peers if all slots are still occupied.
        slots.wait_for_capacity();
        let stream = match early_peers
            .pop_front()
            .map_or_else(|| listener.accept().map(|(stream, _)| stream), Ok)
        {
            Ok(stream) => stream,
            Err(err)
                if matches!(
                    err.kind(),
                    io::ErrorKind::Interrupted | io::ErrorKind::WouldBlock
                ) =>
            {
                continue;
            }
            Err(err) => return err,
        };
        let until = Instant::now() + PEER_DEADLINE;
        if peer_uid(&stream).ok() != Some(uid) || !slots.try_acquire() {
            continue;
        }
        let peer = PeerConnection {
            slots: Arc::clone(slots),
            seq: events.open_connection(),
            events: events.clone(),
        };
        // Keep deadline-based reads blocking even on platforms that inherit O_NONBLOCK.
        if let Err(err) = stream
            .set_nonblocking(false)
            .and_then(|()| start_worker(stream, until, peer))
        {
            return err;
        }
    }
}

#[derive(Default)]
struct PeerSlots {
    live: Mutex<usize>,
    available: Condvar,
}

impl PeerSlots {
    fn wait_for_capacity(&self) {
        drop(
            self.available
                .wait_timeout_while(self.live.lock().unwrap(), ADMISSION_GRACE, |live| {
                    *live >= MAX_CONNECTIONS
                })
                .unwrap(),
        );
    }

    fn try_acquire(&self) -> bool {
        let mut live = self.live.lock().unwrap();
        if *live >= MAX_CONNECTIONS {
            return false;
        }
        *live += 1;
        true
    }
}

struct PeerConnection {
    slots: Arc<PeerSlots>,
    seq: u64,
    events: EventInbox,
}

impl Drop for PeerConnection {
    fn drop(&mut self) {
        self.events.close_connection(self.seq);
        *self.slots.live.lock().unwrap() -= 1;
        self.slots.available.notify_one();
    }
}

fn read_peer(
    stream: UnixStream,
    until: Instant,
    peer: PeerConnection,
    controls: Option<&Sender<ControlMsg>>,
) -> io::Result<()> {
    let mut reader = BufReader::new(DeadlineReader { stream, until });
    let result = try_read_lines(&mut reader, |reader, line| {
        if line == br#"{"query":"status"}"# {
            write_status(&mut reader.get_mut().stream, until, &peer.events)?;
        } else if let Ok(event) = serde_json::from_slice::<AgentEvent>(line) {
            if validate(&event).is_ok() {
                peer.events.push(peer.seq, event);
            }
        } else if let Some(controls) = controls {
            if let Ok(control) = serde_json::from_slice::<ControlMsg>(line) {
                let _ = controls.send(control);
            }
        }
        Ok(())
    });
    // EOF observed by the sender also means the worker's admission slot is free.
    drop(peer);
    result
}

fn write_status(stream: &mut UnixStream, until: Instant, events: &EventInbox) -> io::Result<()> {
    let stats = events.provider_stats();
    let now_ms = events.now_ms();
    let provider = |activity: Option<(u64, u64)>| {
        serde_json::json!({
            "last_event_ms_ago": activity.map(|(_, last_ms)| now_ms.saturating_sub(last_ms)),
            "events": activity.map_or(0, |(count, _)| count),
        })
    };
    let reply = serde_json::json!({"providers": {
        "claude": provider(stats.claude),
        "codex": provider(stats.codex)
    }});
    let reply = format!("{reply}\n");
    let mut remaining = reply.as_bytes();
    while !remaining.is_empty() {
        // Replies share the peer's absolute read deadline, even on short writes.
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        stream.set_write_timeout(Some(left))?;
        match stream.write(remaining) {
            Ok(0) => return Err(io::ErrorKind::WriteZero.into()),
            Ok(written) => remaining = &remaining[written..],
            Err(err) if err.kind() == io::ErrorKind::Interrupted => continue,
            Err(err) => return Err(err),
        }
    }
    Ok(())
}

fn reason(error: &io::Error) -> &'static str {
    match error.kind() {
        io::ErrorKind::PermissionDenied => {
            "không có quyền truy cập hoặc thư mục không có quyền 0700"
        }
        io::ErrorKind::AddrInUse => "cổng sự kiện đang được sử dụng",
        io::ErrorKind::AddrNotAvailable => "cổng sự kiện không còn ở đường dẫn đã gắn",
        io::ErrorKind::AlreadyExists => "đường dẫn cổng sự kiện đã có tệp khác",
        io::ErrorKind::NotFound => "không tìm thấy đường dẫn cổng sự kiện",
        _ => "lỗi vào ra tại cổng sự kiện",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(number: u64) -> AgentEvent {
        let mut event = u2ac_companion_core::demo_script()[0].1.clone();
        event.session_id = format!("{number:016x}");
        event
    }

    #[test]
    fn accept_order_is_kept_across_ticks() {
        let (inbox, _) = EventInbox::test_clock(0);
        let a = inbox.open_connection();
        let b = inbox.open_connection();
        assert!(a < b);
        inbox.push(b, event(2));
        inbox.close_connection(b);
        assert!(inbox.drain().is_empty());

        inbox.push(a, event(1));
        inbox.close_connection(a);
        let events: Vec<_> = inbox.drain().into_iter().map(|item| item.event).collect();
        assert_eq!(events, [event(1), event(2)]);
    }

    #[test]
    fn stuck_connection_delays_at_most_250ms() {
        let (inbox, clock) = EventInbox::test_clock(0);
        let _stuck = inbox.open_connection();
        let b = inbox.open_connection();
        inbox.push(b, event(2));
        inbox.close_connection(b);

        clock.store(100, Relaxed);
        assert!(inbox.drain().is_empty());
        clock.store(249, Relaxed);
        assert!(inbox.drain().is_empty());
        clock.store(260, Relaxed);
        let mut events = inbox.drain();
        assert_eq!(events.len(), 1);
        let received = events.pop().unwrap();
        assert_eq!(received.event, event(2));
        assert_eq!(received.received_ms, 0);
    }

    #[test]
    fn waiter_wakes_when_the_blocker_hold_expires() {
        let (inbox, clock) = EventInbox::test_clock(0);
        let wait =
            |now_ms, next_tick_ms| inbox.shared.0.lock().unwrap().wait_ms(now_ms, next_tick_ms);
        assert_eq!(
            wait(10, 1_000),
            990,
            "nothing pending: sleep until the tick"
        );
        let _stuck = inbox.open_connection();
        let b = inbox.open_connection();
        inbox.push(b, event(2));
        inbox.close_connection(b);

        clock.store(10, Relaxed);
        assert!(inbox.drain().is_empty(), "live blocker holds the event");
        assert_eq!(
            wait(10, 1_000),
            240,
            "wake at the hold deadline, not the tick"
        );
        assert_eq!(wait(10, 100), 90, "an earlier tick still wins");
        assert_eq!(wait(250, 1_000), 0, "hold expired: drain now");
    }

    #[test]
    fn expired_peer_does_not_bypass_a_younger_open_peer() {
        let (inbox, clock) = EventInbox::test_clock(0);
        let _stuck = inbox.open_connection();
        clock.store(200, Relaxed);
        let b = inbox.open_connection();
        let c = inbox.open_connection();
        inbox.push(b, event(1));
        inbox.push(c, event(3));
        inbox.push(b, event(2));
        inbox.close_connection(c);

        clock.store(250, Relaxed);
        let events: Vec<_> = inbox.drain().into_iter().map(|item| item.event).collect();
        assert_eq!(events, [event(1), event(2)]);
        inbox.close_connection(b);
        let events: Vec<_> = inbox.drain().into_iter().map(|item| item.event).collect();
        assert_eq!(events, [event(3)]);
    }

    // Linux only: shutdown(Read) makes the reply fail with EPIPE there. macOS still accepts
    // writes after the peer's SHUT_RD, and dropping the client races with forks from other
    // tests (the child briefly holds the fd). The code under test is platform-independent.
    #[cfg(target_os = "linux")]
    #[test]
    fn peer_stops_after_failed_status_reply() {
        use std::net::Shutdown;
        let (inbox, _) = EventInbox::test_clock(0);
        let (server, mut client) = UnixStream::pair().unwrap();
        client.shutdown(Shutdown::Read).unwrap();
        writeln!(client, "{{\"query\":\"status\"}}").unwrap();
        writeln!(client, "{}", serde_json::to_string(&event(1)).unwrap()).unwrap();
        client.shutdown(Shutdown::Write).unwrap();

        let slots = Arc::new(PeerSlots::default());
        assert!(slots.try_acquire());
        let peer = PeerConnection {
            slots,
            seq: inbox.open_connection(),
            events: inbox.clone(),
        };
        assert!(read_peer(server, Instant::now() + PEER_DEADLINE, peer, None).is_err());
        assert!(
            inbox.drain().is_empty(),
            "processed a line after reply failure"
        );
    }

    #[test]
    fn status_age_uses_the_most_recent_receipt() {
        use std::io::BufRead;
        let (inbox, clock) = EventInbox::test_clock(25);
        let seq = inbox.open_connection();
        inbox.push(seq, event(1));
        clock.store(100, Relaxed);
        inbox.push(seq, event(2));
        inbox.close_connection(seq);
        inbox.drain();
        clock.store(450, Relaxed);

        let (mut server, client) = UnixStream::pair().unwrap();
        write_status(&mut server, Instant::now() + PEER_DEADLINE, &inbox).unwrap();
        drop(server);
        let mut reply = String::new();
        BufReader::new(client).read_line(&mut reply).unwrap();
        let reply: serde_json::Value = serde_json::from_str(&reply).unwrap();
        assert_eq!(reply["providers"]["claude"]["last_event_ms_ago"], 350);
        assert_eq!(reply["providers"]["claude"]["events"], 2);
    }

    #[test]
    fn rejects_socket_replaced_before_identity_capture() {
        let dir = crate::test_dir::TestDir::new();
        let path = dir.path().join("ingress.sock");
        let listener = bind_listener(&path).unwrap();
        // Even a readable original listener cannot prove where a new connection goes.
        let _early_peer = UnixStream::connect(&path).unwrap();
        let other_path = dir.path().join("other.sock");
        let _replacement = bind_listener(&other_path).unwrap();
        fs::rename(other_path, &path).unwrap();

        let error = match prepare_listener(listener, &path) {
            Ok(_) => panic!("replacement passed startup check"),
            Err(error) => error,
        };
        assert_eq!(error.kind(), io::ErrorKind::AddrNotAvailable);
    }

    #[test]
    fn startup_probe_survives_seventeen_queued_peers() {
        use std::io::Read;

        let dir = crate::test_dir::TestDir::new();
        let path = dir.path().join("ingress.sock");
        let listener = bind_listener(&path).unwrap();
        let _clients: Vec<_> = (0..17)
            .map(|id| {
                let mut client = connect_probe(&path).unwrap();
                client.write_all(&[id]).unwrap();
                client
            })
            .collect();

        let bound = prepare_listener(listener, &path).expect("listener reachable during burst");
        assert_eq!(bound.early_peers.len(), 16);
        for (id, mut stream) in (0..16).zip(bound.early_peers) {
            stream
                .set_read_timeout(Some(Duration::from_secs(1)))
                .unwrap();
            let mut message = [0];
            stream.read_exact(&mut message).unwrap();
            assert_eq!(message, [id]);
        }
    }

    #[test]
    fn worker_start_failure_leaves_accept_loop_and_releases_slot() {
        let dir = crate::test_dir::TestDir::new();
        let path = dir.path().join("ingress.sock");
        let listener = bind_listener(&path).unwrap();
        let mut early_peer = UnixStream::connect(&path).unwrap();
        early_peer.write_all(b"early data").unwrap();
        let bound = prepare_listener(listener, &path).unwrap();
        let slots = Arc::new(PeerSlots::default());
        let (inbox, _) = EventInbox::test_clock(0);
        let error = accept_peers(bound, &path, &slots, &inbox, |mut stream, _, _| {
            use std::io::Read;
            stream.set_read_timeout(Some(Duration::from_secs(1)))?;
            let mut message = [0; 10];
            stream.read_exact(&mut message)?;
            assert_eq!(&message, b"early data");
            assert_eq!(*slots.live.lock().unwrap(), 1);
            Err(io::ErrorKind::OutOfMemory.into())
        });
        assert_eq!(error.kind(), io::ErrorKind::OutOfMemory);
        assert_eq!(*slots.live.lock().unwrap(), 0);
        // Our own path is released, so a retry that keeps foreign sockets can still rebind.
        let rebound = bind_impl(&path, false).expect("rebind after worker failure");
        drop(rebound);
        let next = inbox.open_connection();
        inbox.push(next, event(1));
        assert_eq!(inbox.drain().len(), 1);
    }
}
