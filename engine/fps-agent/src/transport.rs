// SPDX-License-Identifier: GPL-3.0-only
//! The user space datapath as a [`Transport`] of the workers (AGT-25).
//!
//! The workers of `fps-runtime` and the UDP workers of [`crate::udp`] open
//! every session through a [`Transport`] (ENG-31). On the kernel backend each
//! worker binds its own sockets. The datapath of TRN-27 serves a port once for
//! all server hosts of all lanes, while the agent starts one server worker for
//! each plan worker and mix entry on the same port, each with its own slice of
//! the server hosts. [`DatapathTransport`] bridges the two:
//!
//! * Clients dial with [`Connector::connect`] and [`Connector::connect_udp`].
//!   The source is a client host of the plan and the destination a server
//!   host, which the workers pick from the pools.
//! * A server `listen` call names the addresses of one worker. The first call
//!   for a port starts `Datapath::listen_sink` (TCP) or
//!   `Datapath::listen_udp` for it, once. A session that the datapath accepts
//!   on the port goes to the call whose addresses hold the session's
//!   `local_addr()` (for TCP the thread of the lane hands it over, for UDP a
//!   task of the *hub* routes it), so two workers that listen on one port with
//!   different hosts each get the sessions of their own hosts, as two kernel
//!   sockets bound to different addresses would.
//! * A TCP session whose host no call names is kept for [`PENDING_GRACE`] for
//!   the next call that names it (bug #688), and reset after that. A UDP
//!   session whose host no call names, and a session whose queue is full, is
//!   dropped (UDP). A TCP session whose call queue is full is not reset: it
//!   stays in the accept queue of its lane and counts in the backlog of the
//!   lane, and the lane offers it again until the call has room, as a kernel
//!   with `tcp_abort_on_overflow` 0 keeps a connection that the accept queue
//!   has no room for (TRN-46). The client's SYN retransmission and the full
//!   backlog of the lane, which drops SYNs, absorb an overload.
//!
//! # How a TCP session reaches its call
//!
//! The thread of each lane hands a session to the call (TRN-46). The port
//! listens through [`Datapath::listen_sink`]: in its pass, the thread of a lane
//! offers every session that finished its handshake to the port, which
//! reserves room in the queue of the call that holds the host of the session
//! (under the lock of the lane's stack; the reservation is one atomic
//! operation of the channel) and then, after the lane let go of that lock,
//! sends the session into the queue. No TCP session passes through the hub:
//! the stack lock is not taken by a task of a runtime for an accept, and the
//! wake of the worker is made by the lane thread and not by a second
//! thread. The queue of a call (`QUEUE`) holds 1,024 sessions. When it is
//! full the port answers that it has no room *for that host*, which keeps the
//! sessions of that host in the lane's accept queue and does not hold back the
//! sessions of another host of the lane. A session whose host no call holds is
//! parked as before (`PENDING_GRACE`, `PENDING_MAX`), and is reset when it
//! cannot be parked.
//!
//! A call that is dropped hands the sessions that are still in its queue back
//! to the port, which parks them as sessions whose host no call holds (bug
//! #807). The data ports of the instances drop their listener as soon as no
//! instance waits, while a lane may have queued more sessions for it. They
//! keep the order and the time of their arrival, so their grace is not started
//! again. A UDP port has no grace and a port that closes with its last call has
//! no later call, so both drop what is queued.
//!
//! # The hub
//!
//! `Datapath::listen_sink` needs no runtime, but a port must outlive the
//! worker that listened first, and the grace timers and UDP need a task. The
//! transport therefore owns a small runtime on a thread of its own, the hub.
//! It holds the datapath listeners of the run, the timers that reset the parked
//! sessions after their grace, and the UDP routing tasks.
//! [`DatapathTransport::shutdown`] stops it, which frees every port.
//!
//! # Ports that stay open
//!
//! A port that a worker asked for by number stays open on the datapath until
//! the transport shuts down, even when the last worker that listened on it is
//! gone. The data ports of the instances (`fps-runtime`) bind a port when a
//! waiter comes and release it when the last waiter leaves, and a second bind
//! on the datapath would fail while the first listener lives, so one listener
//! that lasts the run lets every later waiter bind again at once. While no
//! worker listens, the stack still accepts the handshake of a connection, and
//! the hub resets it after [`PENDING_GRACE`], so the peer sees a reset
//! connection, as it does on the kernel while the port is closed. Nothing is left to the kernel.
//!
//! A port that the transport chose for a `listen` on port 0 (a SIP media port,
//! say) is different: it closes when its last listener drops, because every
//! call would otherwise leave one more listener behind.
//!
//! # What this transport does not do
//!
//! DHCP hosts are refused when the backend starts, see [`crate::backend`].
//! The addresses are IPv4 or IPv6 (AGT-28): both pools of a run use one
//! family, and the datapath finds the lane of a session by the family of its
//! hosts.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::{
    Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard, Weak,
};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use fps_datapath::{
    AcceptPermit, AcceptSink, Connector, Datapath, DatapathError, DatapathSession, Reserve,
    SinkListener, UdpListener,
};
use fps_hosts::{HostPool, HostRange};
use fps_io::SessionIo;
use fps_runtime::transport::{
    BoxFuture, DatagramListener, DatagramSession, StreamListener, StreamSession, Transport,
};
use fps_tcp_own::LeaseBoard;
use tokio::runtime::Handle;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::{mpsc, oneshot, Notify};

/// The sessions that wait for one `listen` call, at most.
const QUEUE: usize = 1024;

/// How long the hub keeps a TCP session that arrived while no call held its
/// host, for the next call that subscribes the host (bug #688). A server worker
/// binds its port when its scenario reaches the listen step, and a client that
/// starts a moment earlier completes the handshake first; a kernel answers such
/// a SYN with a reset before the handshake, which the client retries, but the
/// stack of the datapath has already completed it, so a reset now fails the
/// session. The grace equals `OPEN_GRACE` of `fps-runtime`, which is how long
/// the server side of a spawned flow retries its bind. After the grace the session is reset, as a port that no call
/// listens on resets it.
const PENDING_GRACE: Duration = Duration::from_secs(2);

/// The sessions that wait for a call on one port, at most. A playback of
/// `hls/vod_segments` has 33 flows on one port.
const PENDING_MAX: usize = 256;

/// The ports that the transport picks for a `listen` on port 0.
const EPHEMERAL_FIRST: u32 = 32_768;
const EPHEMERAL_COUNT: u32 = 28_000;

/// What the hub did, for the `stack second` line of the agent (AGT-32).
///
/// The counters are totals since the transport started and count TCP sessions
/// only. The two maxima cover one second: [`DatapathTransport::take_hub_figures`]
/// returns them and starts the next second. Every update is one relaxed atomic
/// operation, so the hub thread pays a few nanoseconds for each session.
#[derive(Debug, Default)]
pub struct HubStats {
    routed: AtomicU64,
    reset_queue_full: AtomicU64,
    reset_no_call: AtomicU64,
    queue_depth_max: AtomicU64,
    lag_max_us: AtomicU64,
    /// The time of the first timer delay above [`FIRST_LAG_US`] since the last
    /// read of the second, in microseconds of `CLOCK_MONOTONIC` (0: none).
    first_lag_us: AtomicU64,
}

/// A timer delay of the hub above this many microseconds is the first long
/// delay of its second (TRN-41 round 4, follow-up to step 1).
pub const FIRST_LAG_US: u64 = 10_000;

/// The hub figures of one second, from [`DatapathTransport::take_hub_figures`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HubFigures {
    /// TCP sessions handed to the queue of a call, since the start.
    pub routed: u64,
    /// TCP sessions reset because the queue of the call that holds their host
    /// was full (or its call had gone), since the start.
    pub reset_queue_full: u64,
    /// TCP sessions reset because no call took them: the ones whose grace
    /// ended, and the ones that the port could not park (its park was full),
    /// since the start.
    pub reset_no_call: u64,
    /// The deepest queue of a call that a routed session found, in the second.
    pub queue_depth_max: u64,
    /// The largest delay of a timer of 1 ms on the hub runtime, in
    /// microseconds, in the second. A hub thread that a task blocks shows it.
    pub lag_max_us: u64,
    /// The time that the hub runtime spent in tasks, in nanoseconds, since the
    /// start.
    pub busy_ns: u64,
    /// The time of the first timer delay above 10 ms in the second, in
    /// microseconds of `CLOCK_MONOTONIC`, which the stacks' first event times
    /// share (0: none in the second). The read of the second takes it
    /// (TRN-41 round 4).
    pub first_lag_us: u64,
}

impl HubStats {
    /// Notes a timer delay of `us` microseconds.
    fn lag(&self, us: u64) {
        self.lag_max_us.fetch_max(us, Ordering::Relaxed);
        if us > FIRST_LAG_US && self.first_lag_us.load(Ordering::Relaxed) == 0 {
            let _ = self.first_lag_us.compare_exchange(
                0,
                fps_datapath::monotonic_us(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
        }
    }

    fn depth(&self, depth: usize) {
        // A read first: the lanes of a port share this atomic, and a write to
        // it that changes nothing would still pass the cache line between them.
        let depth = depth as u64;
        if self.queue_depth_max.load(Ordering::Relaxed) < depth {
            self.queue_depth_max.fetch_max(depth, Ordering::Relaxed);
        }
    }

    /// The deepest queue, the largest delay, and the time of the first long
    /// delay since the last call, which starts the next second.
    fn take(&self) -> (u64, u64, u64) {
        (
            self.queue_depth_max.swap(0, Ordering::Relaxed),
            self.lag_max_us.swap(0, Ordering::Relaxed),
            self.first_lag_us.swap(0, Ordering::Relaxed),
        )
    }
}

/// The delay that a timer of this length is measured against.
const LAG_TICK: Duration = Duration::from_millis(1);

/// A task of the hub runtime that sleeps [`LAG_TICK`] in a loop and records
/// the largest time that a sleep took beyond it. A thread of the hub that a
/// long task blocks wakes the timer late, so the figure is the stall of the
/// thread as the accept and routing tasks see it.
async fn measure_lag(stats: Arc<HubStats>) {
    loop {
        let began = Instant::now();
        tokio::time::sleep(LAG_TICK).await;
        let late = began.elapsed().saturating_sub(LAG_TICK);
        let us = u64::try_from(late.as_micros()).unwrap_or(u64::MAX);
        stats.lag(us);
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // A critical section here only pushes, removes, or reads whole values, so a
    // panic in another one leaves the data consistent.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Maps a datapath error to an I/O error that keeps the error as its cause
/// and the kind that the runtime acts on: it retries a refused connect and a
/// bind that finds the port in use.
fn to_io(e: DatapathError) -> io::Error {
    let kind = e.io_kind().unwrap_or(match &e {
        DatapathError::UnknownSource(_) | DatapathError::UnknownDestination(_) => {
            io::ErrorKind::InvalidInput
        }
        DatapathError::Unsupported(_) => io::ErrorKind::Unsupported,
        _ => io::ErrorKind::Other,
    });
    io::Error::new(kind, e)
}

fn invalid(detail: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, detail.to_owned())
}

fn stopped() -> io::Error {
    io::Error::new(
        io::ErrorKind::ConnectionAborted,
        "the datapath transport was shut down",
    )
}

// ---------------------------------------------------------------------------
// One datapath port and the listen calls that share it
// ---------------------------------------------------------------------------

/// One `listen` call that waits on a port: the addresses it named and the
/// queue that the hub fills.
struct Sub<T> {
    id: u64,
    hosts: Vec<IpAddr>,
    tx: Queue<T>,
    open: Gate,
}

/// The queue of one call. Each session travels with the host that it reached
/// and the time that it arrived at the port, which its grace counts from when
/// the port parks it.
type Queue<T> = mpsc::Sender<(Instant, IpAddr, T)>;

/// Whether a call still takes sessions. A lane holds the read side while it
/// sends into the queue of the call, and the drop of the call writes `false`
/// before it empties the queue, so no session enters a queue that was emptied.
type Gate = Arc<RwLock<bool>>;

struct PortState<T> {
    subs: Vec<Sub<T>>,
    /// The index of the call in `subs` that holds each host. A lane thread
    /// looks the host of a session up with the lock of its stack held, so the
    /// lookup is one hash and not a scan of every call's hosts (TRN-46). It is
    /// rebuilt when a call comes or goes.
    by_host: HashMap<IpAddr, usize>,
    /// Sessions whose host no call holds, or whose call had no room, in the
    /// order of the time that they arrived, oldest first.
    pending: VecDeque<(Instant, IpAddr, T)>,
    /// Set when the last call of a port of the transport's own choice left.
    /// A call that finds it set takes another port.
    dead: bool,
}

impl<T> Default for PortState<T> {
    fn default() -> Self {
        Self {
            subs: Vec::new(),
            by_host: HashMap::new(),
            pending: VecDeque::new(),
            dead: false,
        }
    }
}

/// What the lane threads read of a port without taking its mutex (TRN-46).
/// A lane asks for room with the lock of its stack held, and the lanes of a
/// port share the port, so nothing here is held by one lane while another
/// asks: the senders are behind a read lock that only a call coming or going
/// takes for writing, and the park figures are atomics.
struct LaneView<T> {
    /// The queue of the call that holds each host. It is rebuilt, with the
    /// mutex of the port held, when a call comes or goes.
    senders: RwLock<HashMap<IpAddr, (Queue<T>, Gate)>>,
    /// Places in `pending` that a lane reserved and has not filled yet.
    parks_reserved: AtomicUsize,
    /// The length of `pending`, which the code that changes it sets with the
    /// mutex held.
    pending_len: AtomicUsize,
}

impl<T> Default for LaneView<T> {
    fn default() -> Self {
        Self {
            senders: RwLock::new(HashMap::new()),
            parks_reserved: AtomicUsize::new(0),
            pending_len: AtomicUsize::new(0),
        }
    }
}

fn read<T>(l: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    l.read().unwrap_or_else(PoisonError::into_inner)
}

fn write<T>(l: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    l.write().unwrap_or_else(PoisonError::into_inner)
}

impl<T> PortState<T> {
    fn reindex(&mut self, view: &LaneView<T>) {
        self.by_host.clear();
        let mut senders = HashMap::with_capacity(self.by_host.capacity());
        for (i, sub) in self.subs.iter().enumerate() {
            for host in &sub.hosts {
                self.by_host.insert(*host, i);
                senders.insert(*host, (sub.tx.clone(), Arc::clone(&sub.open)));
            }
        }
        // The old map is dropped after the write lock is let go.
        let old = std::mem::replace(&mut *write(&view.senders), senders);
        drop(old);
    }

    fn sub_of(&self, host: IpAddr) -> Option<&Sub<T>> {
        self.by_host.get(&host).and_then(|i| self.subs.get(*i))
    }
}

/// A port of the datapath that the hub serves.
struct Port<T> {
    number: u16,
    /// How long a session that no call holds waits for one. Zero refuses it at
    /// once.
    grace: Duration,
    /// A port that the transport chose, which closes with its last call.
    ephemeral: bool,
    /// Ends a session that the port cannot park any more.
    reset: fn(T),
    state: Mutex<PortState<T>>,
    /// What the lanes read without the mutex.
    lanes: LaneView<T>,
    /// Ends the task of the hub that serves the port.
    close: Notify,
    /// Told when a lane parked a session, so the task of the hub arms the
    /// timer of its grace (TRN-46).
    parked: Notify,
    registry: Weak<Registry<T>>,
    /// The figures of the hub, for the ports that are counted (TCP).
    stats: Option<Arc<HubStats>>,
}

type Ports<T> = Mutex<HashMap<u16, Arc<Port<T>>>>;

/// The open ports of one protocol.
struct Registry<T> {
    ports: Ports<T>,
}

impl<T> Port<T> {
    /// Adds a call for `addresses`, whose hosts no other call of the port
    /// holds.
    fn subscribe(
        self: &Arc<Self>,
        ids: &AtomicU64,
        addresses: &[SocketAddr],
    ) -> io::Result<Subscription<T>> {
        let hosts: Vec<IpAddr> = addresses.iter().map(SocketAddr::ip).collect();
        let (tx, rx) = mpsc::channel(QUEUE);
        let id = ids.fetch_add(1, Ordering::Relaxed);
        {
            let mut state = lock(&self.state);
            if state.dead {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    "the port is closing",
                ));
            }
            if let Some(held) = state
                .subs
                .iter()
                .flat_map(|s| s.hosts.iter())
                .find(|h| hosts.contains(h))
            {
                return Err(io::Error::new(
                    io::ErrorKind::AddrInUse,
                    format!("{held}:{} is already listened on", self.number),
                ));
            }
            // Give the call the sessions of its hosts that came first. A
            // session that the call's queue cannot take stays parked.
            let mut rest = VecDeque::with_capacity(state.pending.len());
            for (at, host, item) in std::mem::take(&mut state.pending) {
                if hosts.contains(&host) {
                    match tx.try_send((at, host, item)) {
                        Ok(()) => {
                            if let Some(stats) = &self.stats {
                                stats.routed.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(e) => {
                            let (at, _, item) = e.into_inner();
                            rest.push_back((at, host, item));
                        }
                    }
                    continue;
                }
                rest.push_back((at, host, item));
            }
            self.lanes.pending_len.store(rest.len(), Ordering::Relaxed);
            state.pending = rest;
            state.subs.push(Sub {
                id,
                hosts,
                tx,
                open: Arc::new(RwLock::new(true)),
            });
            state.reindex(&self.lanes);
        }
        Ok(Subscription {
            port: Arc::clone(self),
            id,
            addresses: addresses.to_vec(),
            rx,
        })
    }

    /// Hands `item`, which arrived at `host`, to the call that holds the host.
    /// When no call holds it, the port keeps it for `grace` and gives it to the
    /// next call that holds the host (see [`Port::expire`]). Gives it back when
    /// the port cannot keep it or the call's queue is full or gone.
    fn route(&self, host: IpAddr, item: T) -> Result<(), T> {
        let mut state = lock(&self.state);
        let Some(sub) = state.sub_of(host) else {
            if self.grace.is_zero()
                || state.pending.len() + self.lanes.parks_reserved.load(Ordering::Relaxed)
                    >= PENDING_MAX
            {
                if let Some(stats) = &self.stats {
                    stats.reset_no_call.fetch_add(1, Ordering::Relaxed);
                }
                return Err(item);
            }
            state.pending.push_back((Instant::now(), host, item));
            self.lanes
                .pending_len
                .store(state.pending.len(), Ordering::Relaxed);
            return Ok(());
        };
        match sub.tx.try_send((Instant::now(), host, item)) {
            Ok(()) => {
                if let Some(stats) = &self.stats {
                    stats.routed.fetch_add(1, Ordering::Relaxed);
                    stats.depth(sub.tx.max_capacity() - sub.tx.capacity());
                }
                Ok(())
            }
            Err(e) => {
                if let Some(stats) = &self.stats {
                    stats.reset_queue_full.fetch_add(1, Ordering::Relaxed);
                    stats.depth(sub.tx.max_capacity() - sub.tx.capacity());
                }
                Err(e.into_inner().2)
            }
        }
    }

    /// Takes the parked sessions whose grace is over, and returns them with the
    /// time that the next one expires, if any.
    fn expire(&self, now: Instant) -> (Vec<T>, Option<Instant>) {
        let mut state = lock(&self.state);
        let mut expired = Vec::new();
        // The queue is in arrival order, so the expired ones are at the front.
        while state
            .pending
            .front()
            .is_some_and(|(at, _, _)| now.saturating_duration_since(*at) >= self.grace)
        {
            if let Some((_, _, item)) = state.pending.pop_front() {
                expired.push(item);
            }
        }
        let next = state.pending.front().map(|(at, _, _)| *at + self.grace);
        self.lanes
            .pending_len
            .store(state.pending.len(), Ordering::Relaxed);
        if let Some(stats) = &self.stats {
            stats
                .reset_no_call
                .fetch_add(expired.len() as u64, Ordering::Relaxed);
        }
        (expired, next)
    }

    /// Drops every call, which makes their `accept` fail. The task of the hub
    /// calls it when it ends.
    fn clear(&self) {
        // What is dropped may be a session, whose drop takes the lock of a
        // stack, which a lane thread holds while it asks this port for room:
        // so it is dropped after the lock of the port is let go (TRN-46).
        let (subs, pending, senders) = {
            let mut state = lock(&self.state);
            state.by_host.clear();
            state.dead = true;
            self.lanes.pending_len.store(0, Ordering::Relaxed);
            (
                std::mem::take(&mut state.subs),
                std::mem::take(&mut state.pending),
                std::mem::take(&mut *write(&self.lanes.senders)),
            )
        };
        drop((subs, pending, senders));
    }

    /// Asks for room for a session that arrived at `host`, which a lane thread
    /// does with the lock of its stack held (TRN-46). It takes the read side of
    /// the senders, which no other lane's reserve holds against it, for one
    /// hash lookup and a clone of the sender, and let go of it before it
    /// asks the queue. The depth figure and the park figures are atomics. Only
    /// a session that no call holds takes the mutex of the port, at the
    /// delivery, and never while a session is dropped.
    fn reserve(&self, host: IpAddr) -> Slot<T> {
        let sender = read(&self.lanes.senders).get(&host).cloned();
        if let Some((tx, open)) = sender {
            let depth = tx.max_capacity() - tx.capacity() + 1;
            match tx.try_reserve_owned() {
                Ok(permit) => {
                    if let Some(stats) = &self.stats {
                        stats.depth(depth);
                    }
                    return Slot::Call(permit, open);
                }
                // The session stays in the accept queue of its lane, which is
                // the difference from the reset of the hub.
                Err(TrySendError::Full(_)) => return Slot::Full,
                // The call is gone: its hosts are free for the next call.
                Err(TrySendError::Closed(_)) => {}
            }
        }
        // Takes a place of the park, which the figures of the port count as
        // `pending` and the places that are reserved.
        let reserved = self.lanes.parks_reserved.fetch_add(1, Ordering::AcqRel);
        if self.grace.is_zero()
            || self.lanes.pending_len.load(Ordering::Acquire) + reserved >= PENDING_MAX
        {
            self.lanes.parks_reserved.fetch_sub(1, Ordering::AcqRel);
            if let Some(stats) = &self.stats {
                stats.reset_no_call.fetch_add(1, Ordering::Relaxed);
            }
            return Slot::Refuse;
        }
        Slot::Park
    }

    /// Hands the session to the room that [`Port::reserve`] kept. It runs on
    /// the lane thread with no lock of a stack held.
    fn deliver(&self, host: IpAddr, slot: Slot<T>, item: T) {
        let at = Instant::now();
        match slot {
            Slot::Call(permit, open) => {
                let open = read(&open);
                if *open {
                    drop(permit.send((at, host, item)));
                    if let Some(stats) = &self.stats {
                        stats.routed.fetch_add(1, Ordering::Relaxed);
                    }
                } else {
                    // The call was dropped after the lane got its room.
                    drop(open);
                    drop(permit);
                    self.hold(at, host, item);
                }
            }
            Slot::Park => self.park(host, item),
            // Only a permit that room was kept for is delivered through.
            Slot::Full | Slot::Refuse => drop(item),
        }
    }

    /// Parks a session into the place that [`Port::reserve`] kept for it.
    fn park(&self, host: IpAddr, item: T) {
        // One place less, never below zero; a loop of compare and exchange
        // builds on every toolchain.
        let reserved = &self.lanes.parks_reserved;
        let mut now = reserved.load(Ordering::Acquire);
        while now > 0 {
            match reserved.compare_exchange(now, now - 1, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => break,
                Err(seen) => now = seen,
            }
        }
        self.hold(Instant::now(), host, item);
    }

    /// Takes a session that no call held when the lane asked. A call may hold
    /// its host by now, and takes it then; a session that its queue cannot take
    /// is parked, and is reset after the grace.
    fn hold(&self, at: Instant, host: IpAddr, item: T) {
        let (ended, refused) = {
            let mut state = lock(&self.state);
            let mut item = Some(item);
            if let Some(sub) = state.sub_of(host) {
                if let Some(i) = item.take() {
                    match sub.tx.try_send((at, host, i)) {
                        Ok(()) => {
                            if let Some(stats) = &self.stats {
                                stats.routed.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(e) => item = Some(e.into_inner().2),
                    }
                }
            }
            match item {
                Some(i) if state.dead => (Some(i), None),
                Some(i) => (None, self.insert_parked(&mut state, at, host, i)),
                None => (None, None),
            }
        };
        // Sessions are dropped with no lock of the port held.
        drop(ended);
        if let Some(lost) = refused {
            (self.reset)(lost);
        }
        // The task of the hub arms the timer of the grace.
        self.parked.notify_one();
    }

    /// Puts a session into the park at the place of its arrival time. When the
    /// park then holds more than `PENDING_MAX`, with the reserved places, the
    /// session that arrived last is returned to be reset.
    fn insert_parked(
        &self,
        state: &mut PortState<T>,
        at: Instant,
        host: IpAddr,
        item: T,
    ) -> Option<T> {
        let place = state.pending.partition_point(|(t, _, _)| *t <= at);
        state.pending.insert(place, (at, host, item));
        let room = PENDING_MAX.saturating_sub(self.lanes.parks_reserved.load(Ordering::Acquire));
        let over = if state.pending.len() > room {
            state.pending.pop_back()
        } else {
            None
        };
        self.lanes
            .pending_len
            .store(state.pending.len(), Ordering::Release);
        if over.is_some() {
            if let Some(stats) = &self.stats {
                stats.reset_no_call.fetch_add(1, Ordering::Relaxed);
            }
        }
        over.map(|(_, _, item)| item)
    }
}

/// Room that [`Port::reserve`] kept for one session.
enum Slot<T> {
    /// Room in the queue of the call that holds the host.
    Call(mpsc::OwnedPermit<(Instant, IpAddr, T)>, Gate),
    /// A place in the park of sessions that no call holds yet.
    Park,
    /// The queue of the call that holds the host is full: the session waits
    /// in the accept queue of its lane.
    Full,
    /// No call holds the host and the park has no place: the session is reset.
    Refuse,
}

/// One call to `listen`: the addresses, and the queue of the sessions that
/// arrive at them. Dropping it ends the call.
struct Subscription<T> {
    port: Arc<Port<T>>,
    id: u64,
    addresses: Vec<SocketAddr>,
    rx: mpsc::Receiver<(Instant, IpAddr, T)>,
}

impl<T> Subscription<T> {
    async fn recv(&mut self) -> io::Result<T> {
        self.rx
            .recv()
            .await
            .map(|(_, _, item)| item)
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "the datapath listener ended"))
    }
}

impl<T> Drop for Subscription<T> {
    fn drop(&mut self) {
        let (last, refused) = {
            let mut state = lock(&self.port.state);
            let gone = state.subs.iter().position(|s| s.id == self.id);
            let gone = gone.map(|i| state.subs.remove(i));
            state.reindex(&self.port.lanes);
            let last = self.port.ephemeral && state.subs.is_empty() && !state.dead;
            if last {
                state.dead = true;
            }
            // Park what is queued (bug #807). The gate closes first, which
            // waits for the lanes that are sending, and the mutex of the port
            // keeps the next call out until the sessions are parked.
            let mut refused = Vec::new();
            if let Some(gone) = gone {
                *write(&gone.open) = false;
                if !state.dead && !self.port.grace.is_zero() {
                    while let Ok((at, host, item)) = self.rx.try_recv() {
                        refused.extend(self.port.insert_parked(&mut state, at, host, item));
                    }
                }
            }
            (last, refused)
        };
        for lost in refused {
            (self.port.reset)(lost);
        }
        self.port.parked.notify_one();
        if last {
            if let Some(registry) = self.port.registry.upgrade() {
                let mut ports = lock(&registry.ports);
                if ports
                    .get(&self.port.number)
                    .is_some_and(|p| Arc::ptr_eq(p, &self.port))
                {
                    ports.remove(&self.port.number);
                }
            }
            // The task of the hub drops the datapath listener, which frees the
            // port.
            self.port.close.notify_one();
        }
    }
}

/// Clears the calls of a port when its task ends, however it ends, so a call
/// that waits in `accept` fails instead of waiting for ever.
struct EndGuard<T>(Arc<Port<T>>);

impl<T> Drop for EndGuard<T> {
    fn drop(&mut self) {
        self.0.clear();
    }
}

/// Resets the parked sessions of `port` whose grace is over and returns the
/// time that the next one expires.
fn reap(port: &Port<StreamSession>) -> Option<Instant> {
    let (expired, next) = port.expire(Instant::now());
    for mut lost in expired {
        lost.abort();
    }
    next
}

/// Serves a TCP port for the run: holds its datapath listener and resets the
/// parked sessions whose grace is over.
///
/// The sessions do not pass here (TRN-46): the thread of each lane hands them
/// to the calls through the [`TcpSink`] of the port. The task ends when the
/// port closes, which drops the listener and frees the port on every lane.
///
/// The guard is made before the future exists, so it also runs when the hub
/// drops a task that never ran.
fn serve_tcp(
    listener: SinkListener,
    port: Arc<Port<StreamSession>>,
) -> impl std::future::Future<Output = ()> {
    let end = EndGuard(Arc::clone(&port));
    async move {
        let _end = end;
        let _listener = listener;
        let mut next_expiry: Option<Instant> = None;
        loop {
            tokio::select! {
                () = port.close.notified() => return,
                () = async {
                    match next_expiry {
                        Some(at) => tokio::time::sleep_until(at.into()).await,
                        None => std::future::pending().await,
                    }
                } => {}
                // A lane parked a session, and its grace needs a deadline.
                () = port.parked.notified() => {}
            }
            // A session that no call took within the grace is reset.
            next_expiry = reap(&port);
        }
    }
}

/// The sink that the lanes of the datapath offer the sessions of a TCP port
/// to (TRN-46).
struct TcpSink(Arc<Port<StreamSession>>);

/// The room that the port kept for one session.
struct TcpPermit {
    port: Arc<Port<StreamSession>>,
    slot: Slot<StreamSession>,
    local: SocketAddr,
}

impl AcceptSink for TcpSink {
    fn reserve(&self, local: SocketAddr, _peer: SocketAddr) -> Reserve {
        match self.0.reserve(local.ip()) {
            Slot::Full => Reserve::Full,
            Slot::Refuse => Reserve::Refuse,
            slot => Reserve::Room(Box::new(TcpPermit {
                port: Arc::clone(&self.0),
                slot,
                local,
            })),
        }
    }
}

impl AcceptPermit for TcpPermit {
    fn send(self: Box<Self>, session: DatapathSession, peer: SocketAddr) {
        let this = *self;
        let routed = StreamSession::new(session, Some(this.local), Some(peer));
        this.port.deliver(this.local.ip(), this.slot, routed);
    }
}

/// Takes the sessions of a UDP port and routes each to its call.
fn serve_udp(
    mut listener: UdpListener,
    port: Arc<Port<DatagramSession>>,
) -> impl std::future::Future<Output = ()> {
    let end = EndGuard(Arc::clone(&port));
    async move {
        let _end = end;
        loop {
            let accepted = tokio::select! {
                () = port.close.notified() => return,
                accepted = listener.accept() => accepted,
            };
            match accepted {
                Ok((session, peer)) => {
                    let local = session.local_addr();
                    // A session that no call takes is dropped, which closes it.
                    let _ = port.route(local.ip(), DatagramSession::new(session, local, peer));
                }
                Err(_) => tokio::task::yield_now().await,
            }
        }
    }
}

// ---------------------------------------------------------------------------
// The hub: a runtime on a thread of its own
// ---------------------------------------------------------------------------

/// The name of the hub thread, which the agent finds in `/proc/self/task`.
pub const HUB_THREAD: &str = "fps-dp-hub";

struct Hub {
    stop: Option<oneshot::Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Hub {
    /// Starts the hub thread and, on its runtime, the task that measures the
    /// lag of its timer into `stats`.
    fn start(stats: Arc<HubStats>) -> io::Result<(Handle, Self)> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let handle = runtime.handle().clone();
        let (stop, stopped) = oneshot::channel::<()>();
        let thread = std::thread::Builder::new()
            .name(HUB_THREAD.to_owned())
            .spawn(move || {
                runtime.block_on(async {
                    tokio::spawn(measure_lag(stats));
                    let _ = stopped.await;
                });
                // Dropping the runtime drops the tasks, so every datapath
                // listener leaves its port here.
            })?;
        Ok((
            handle,
            Self {
                stop: Some(stop),
                thread: Some(thread),
            },
        ))
    }

    fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

// ---------------------------------------------------------------------------
// The leased sources of a client pool that leases (AGT-23)
// ---------------------------------------------------------------------------

/// What the transport reads of a lease board: the hosts it covers and the
/// address that a host holds now. [`LeaseBoard`] is the implementation of a
/// run, and a test supplies one that changes its answer.
pub trait LeaseLookup: Send + Sync {
    /// The pool indexes that the board covers.
    fn range(&self) -> HostRange;
    /// The address that host `index` of the pool holds now.
    fn addr_of(&self, index: u32) -> Option<Ipv4Addr>;
}

impl LeaseLookup for LeaseBoard {
    fn range(&self) -> HostRange {
        LeaseBoard::range(self)
    }

    fn addr_of(&self, index: u32) -> Option<Ipv4Addr> {
        LeaseBoard::addr_of(self, index)
    }
}

/// Turns the source of a session of a client pool that leases into the address
/// that its host holds on the live lease board.
///
/// The workers of such a pool pick a host index, and the runtime turns it into
/// a source with the virtual pool of [`crate::assemble`], which only encodes
/// the index in 240.0.0.0/4. The transport holds a `LeaseMap` exactly when the
/// client pool of the run leases, so the mapping follows from the pool and
/// never from a test of the address. The board is read at every connect, so a
/// host that renewed onto another address connects from it.
///
/// A host without a lease fails its session before any frame is sent. The
/// virtual address does not appear in an error: the text names `dhcp4`, the
/// pool, and the host index.
#[derive(Clone)]
pub struct LeaseMap {
    pool: String,
    virtual_pool: HostPool,
    boards: Vec<Arc<dyn LeaseLookup>>,
}

impl fmt::Debug for LeaseMap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LeaseMap")
            .field("pool", &self.pool)
            .field("boards", &self.boards.len())
            .finish()
    }
}

impl LeaseMap {
    /// A map for the client pool `pool` whose workers use `virtual_pool`, over
    /// the boards of the lanes.
    #[must_use]
    pub fn new(virtual_pool: HostPool, boards: Vec<Arc<dyn LeaseLookup>>) -> Self {
        Self {
            pool: virtual_pool.name().to_owned(),
            virtual_pool,
            boards,
        }
    }

    /// The address that the host named by the virtual `source` holds now.
    ///
    /// # Errors
    ///
    /// `AddrNotAvailable` when the host holds no lease, and `InvalidInput`
    /// when the source names no host of the pool. Both texts name dhcp4 and
    /// the pool.
    pub fn source_of(&self, source: IpAddr) -> io::Result<IpAddr> {
        let index = match source {
            IpAddr::V4(a) => self.virtual_pool.index_of_ipv4(a),
            IpAddr::V6(_) => None,
        }
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!(
                    "dhcp4: a session of host pool {} names no host of the pool",
                    self.pool
                ),
            )
        })?;
        self.boards
            .iter()
            .find(|b| {
                let r = b.range();
                index >= r.offset && index - r.offset < r.count
            })
            .and_then(|b| b.addr_of(index))
            .map(IpAddr::V4)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::AddrNotAvailable,
                    format!(
                        "dhcp4: host {index} of host pool {} holds no lease, so it opens no session",
                        self.pool
                    ),
                )
            })
    }
}

// ---------------------------------------------------------------------------
// The transport
// ---------------------------------------------------------------------------

struct Inner {
    connector: Connector,
    datapath: Mutex<Option<Arc<Datapath>>>,
    hub: Mutex<Option<Hub>>,
    handle: Handle,
    tcp: Arc<Registry<StreamSession>>,
    udp: Arc<Registry<DatagramSession>>,
    ids: AtomicU64,
    ephemeral: AtomicU32,
    leases: Option<LeaseMap>,
    stats: Arc<HubStats>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(hub) = lock(&self.hub).as_mut() {
            hub.stop();
        }
    }
}

/// The datapath as a [`Transport`]. Clones share one hub and one set of
/// ports, so every worker of a run takes the same value.
#[derive(Clone)]
pub struct DatapathTransport {
    inner: Arc<Inner>,
}

impl fmt::Debug for DatapathTransport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DatapathTransport")
            .field("tcp_ports", &lock(&self.inner.tcp.ports).len())
            .field("udp_ports", &lock(&self.inner.udp.ports).len())
            .finish_non_exhaustive()
    }
}

impl DatapathTransport {
    /// Returns a transport over `datapath` and starts its hub.
    ///
    /// # Errors
    ///
    /// Returns the error of the operating system when the hub thread or its
    /// runtime does not start.
    pub fn new(datapath: Arc<Datapath>) -> io::Result<Self> {
        Self::build(datapath, None)
    }

    /// Like [`DatapathTransport::new`] for a run whose client pool leases its
    /// addresses: every source of a session goes through `leases` (AGT-23).
    ///
    /// # Errors
    ///
    /// As [`DatapathTransport::new`].
    pub fn with_leases(datapath: Arc<Datapath>, leases: LeaseMap) -> io::Result<Self> {
        Self::build(datapath, Some(leases))
    }

    fn build(datapath: Arc<Datapath>, leases: Option<LeaseMap>) -> io::Result<Self> {
        let stats = Arc::new(HubStats::default());
        let (handle, hub) = Hub::start(Arc::clone(&stats))?;
        Ok(Self {
            inner: Arc::new(Inner {
                connector: datapath.connector(),
                datapath: Mutex::new(Some(datapath)),
                hub: Mutex::new(Some(hub)),
                handle,
                tcp: Arc::new(Registry {
                    ports: Mutex::new(HashMap::new()),
                }),
                udp: Arc::new(Registry {
                    ports: Mutex::new(HashMap::new()),
                }),
                ids: AtomicU64::new(0),
                ephemeral: AtomicU32::new(0),
                leases,
                stats,
            }),
        })
    }

    /// Stops the hub, which closes every port, and lets go of the datapath.
    /// Later `listen` calls fail with `ConnectionAborted`, the `accept` of a
    /// listener that exists fails, and a `connect` waits until it times out,
    /// because no lane runs any more. Calling it again changes nothing.
    pub fn shutdown(&self) {
        if let Some(hub) = lock(&self.inner.hub).as_mut() {
            hub.stop();
        }
        lock(&self.inner.datapath).take();
        lock(&self.inner.tcp.ports).clear();
        lock(&self.inner.udp.ports).clear();
    }

    /// The number of ports that the hub serves for TCP and for UDP.
    #[must_use]
    pub fn open_ports(&self) -> (usize, usize) {
        (
            lock(&self.inner.tcp.ports).len(),
            lock(&self.inner.udp.ports).len(),
        )
    }

    /// The figures of the hub (AGT-32): the totals since the start, the
    /// busy time of the hub runtime, and the two maxima and the first long
    /// delay of the second that ended now. Each call starts a new second for the maxima, so one caller
    /// reads it once a second.
    #[must_use]
    pub fn take_hub_figures(&self) -> HubFigures {
        let stats = &self.inner.stats;
        let (queue_depth_max, lag_max_us, first_lag_us) = stats.take();
        HubFigures {
            routed: stats.routed.load(Ordering::Relaxed),
            reset_queue_full: stats.reset_queue_full.load(Ordering::Relaxed),
            reset_no_call: stats.reset_no_call.load(Ordering::Relaxed),
            queue_depth_max,
            lag_max_us,
            first_lag_us,
            busy_ns: u64::try_from(
                self.inner
                    .handle
                    .metrics()
                    .worker_total_busy_duration(0)
                    .as_nanos(),
            )
            .unwrap_or(u64::MAX),
        }
    }

    /// The address that a session opens from: the source that the worker
    /// picked, or for a run whose client pool leases the address that the
    /// host holds now.
    fn source(&self, source: IpAddr) -> io::Result<IpAddr> {
        match &self.inner.leases {
            Some(map) => map.source_of(source),
            None => Ok(source),
        }
    }

    fn datapath(&self) -> io::Result<Arc<Datapath>> {
        lock(&self.inner.datapath).clone().ok_or_else(stopped)
    }

    /// Returns the TCP port, started on the datapath when no call holds it.
    fn tcp_port(&self, number: u16, ephemeral: bool) -> io::Result<Arc<Port<StreamSession>>> {
        let mut ports = lock(&self.inner.tcp.ports);
        if let Some(port) = ports.get(&number) {
            return Ok(Arc::clone(port));
        }
        let datapath = self.datapath()?;
        let port = self.new_port(
            number,
            ephemeral,
            PENDING_GRACE,
            &self.inner.tcp,
            Some(Arc::clone(&self.inner.stats)),
            |mut lost: StreamSession| lost.abort(),
        );
        // The lanes offer their sessions to the port: no accept task runs
        // (TRN-46).
        let listener = datapath
            .listen_sink(number, Arc::new(TcpSink(Arc::clone(&port))))
            .map_err(to_io)?;
        self.inner
            .handle
            .spawn(serve_tcp(listener, Arc::clone(&port)));
        ports.insert(number, Arc::clone(&port));
        Ok(port)
    }

    /// Starts the hub of each TCP port in `ports` now, so a client that dials
    /// before any call listens on the port reaches the stack's listener, and the
    /// hub parks the session for `PENDING_GRACE` until a call subscribes
    /// (bug #689). A port that is open already is left alone.
    ///
    /// # Errors
    ///
    /// Returns the error of the first port that cannot start.
    pub fn prelisten_tcp(&self, ports: &[u16]) -> io::Result<()> {
        for &number in ports {
            self.tcp_port(number, false)?;
        }
        Ok(())
    }

    /// Returns the UDP port, started on the datapath when no call holds it.
    fn udp_port(&self, number: u16, ephemeral: bool) -> io::Result<Arc<Port<DatagramSession>>> {
        let mut ports = lock(&self.inner.udp.ports);
        if let Some(port) = ports.get(&number) {
            return Ok(Arc::clone(port));
        }
        let datapath = self.datapath()?;
        let listener = datapath.listen_udp(number).map_err(to_io)?;
        let port = self.new_port(
            number,
            ephemeral,
            Duration::ZERO,
            &self.inner.udp,
            None,
            drop,
        );
        self.inner
            .handle
            .spawn(serve_udp(listener, Arc::clone(&port)));
        ports.insert(number, Arc::clone(&port));
        Ok(port)
    }

    fn new_port<T>(
        &self,
        number: u16,
        ephemeral: bool,
        grace: Duration,
        registry: &Arc<Registry<T>>,
        stats: Option<Arc<HubStats>>,
        reset: fn(T),
    ) -> Arc<Port<T>> {
        Arc::new(Port {
            number,
            grace,
            ephemeral,
            reset,
            state: Mutex::new(PortState::default()),
            lanes: LaneView::default(),
            close: Notify::new(),
            parked: Notify::new(),
            registry: Arc::downgrade(registry),
            stats,
        })
    }

    fn next_ephemeral(&self) -> u16 {
        let n = self.inner.ephemeral.fetch_add(1, Ordering::Relaxed);
        // Below 61 000, so it always fits.
        u16::try_from(EPHEMERAL_FIRST + n % EPHEMERAL_COUNT).unwrap_or(u16::MAX)
    }

    /// Adds a call for `addresses` on a port that `open` returns.
    ///
    /// A port 0 takes a port of the transport's choice: a free one that no call
    /// and no other listener of the datapath holds.
    fn subscribe<T>(
        &self,
        addresses: &[SocketAddr],
        open: impl Fn(u16, bool) -> io::Result<Arc<Port<T>>>,
    ) -> io::Result<Subscription<T>> {
        let Some(first) = addresses.first() else {
            return Err(invalid("listen needs at least one address"));
        };
        let number = first.port();
        if addresses.iter().any(|a| a.port() != number) {
            return Err(invalid("the addresses of one listen call share one port"));
        }
        if number != 0 {
            return open(number, false)?.subscribe(&self.inner.ids, addresses);
        }
        for _ in 0..EPHEMERAL_COUNT {
            let candidate = self.next_ephemeral();
            let named: Vec<SocketAddr> = addresses
                .iter()
                .map(|a| SocketAddr::new(a.ip(), candidate))
                .collect();
            let attempt = open(candidate, true).and_then(|p| p.subscribe(&self.inner.ids, &named));
            match attempt {
                Ok(sub) => return Ok(sub),
                Err(e) if e.kind() == io::ErrorKind::AddrInUse => {}
                Err(e) => return Err(e),
            }
        }
        Err(io::Error::new(
            io::ErrorKind::AddrInUse,
            "the datapath has no free port for a listen on port 0",
        ))
    }
}

impl Transport for DatapathTransport {
    fn connect(
        &self,
        source: IpAddr,
        destination: SocketAddr,
    ) -> BoxFuture<'_, io::Result<StreamSession>> {
        let connector = self.inner.connector.clone();
        let source = self.source(source);
        Box::pin(async move {
            let source = source?;
            let session = connector
                .connect(source, destination)
                .await
                .map_err(to_io)?;
            let (local, peer) = (session.local_addr().ok(), session.peer_addr().ok());
            Ok(StreamSession::new(session, local, peer))
        })
    }

    fn listen(&self, addresses: &[SocketAddr]) -> io::Result<Box<dyn StreamListener>> {
        let sub = self.subscribe(addresses, |n, e| self.tcp_port(n, e))?;
        Ok(Box::new(HubStreamListener { sub }))
    }

    fn connect_datagram(
        &self,
        source: IpAddr,
        destination: SocketAddr,
    ) -> io::Result<DatagramSession> {
        let source = self.source(source)?;
        let session = self
            .inner
            .connector
            .connect_udp(source, destination)
            .map_err(to_io)?;
        let (local, peer) = (session.local_addr(), session.peer_addr());
        Ok(DatagramSession::new(session, local, peer))
    }

    fn listen_datagram(&self, addresses: &[SocketAddr]) -> io::Result<Box<dyn DatagramListener>> {
        let sub = self.subscribe(addresses, |n, e| self.udp_port(n, e))?;
        Ok(Box::new(HubDatagramListener { sub }))
    }
}

struct HubStreamListener {
    sub: Subscription<StreamSession>,
}

impl StreamListener for HubStreamListener {
    // The stack completes a handshake whatever a call does, and the port parks
    // what is queued for a call that goes (bug #807).
    fn keeps_queue(&self) -> bool {
        true
    }

    fn local_addrs(&self) -> Vec<SocketAddr> {
        self.sub.addresses.clone()
    }

    fn accept(&mut self) -> BoxFuture<'_, io::Result<StreamSession>> {
        Box::pin(self.sub.recv())
    }
}

struct HubDatagramListener {
    sub: Subscription<DatagramSession>,
}

impl DatagramListener for HubDatagramListener {
    fn local_addrs(&self) -> Vec<SocketAddr> {
        self.sub.addresses.clone()
    }

    fn accept(&mut self) -> BoxFuture<'_, io::Result<DatagramSession>> {
        Box::pin(self.sub.recv())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addr(last: u8, port: u16) -> SocketAddr {
        SocketAddr::from(([10, 2, 0, last], port))
    }

    /// A port with no datapath behind it, to test the routing alone.
    fn port(ephemeral: bool) -> (Arc<Registry<u32>>, Arc<Port<u32>>) {
        let (registry, port, _) = port_with_stats(ephemeral, true);
        (registry, port)
    }

    /// As [`port`], and the figures that the hub keeps for it, when `counted`.
    fn port_with_stats(
        ephemeral: bool,
        counted: bool,
    ) -> (Arc<Registry<u32>>, Arc<Port<u32>>, Arc<HubStats>) {
        let stats = Arc::new(HubStats::default());
        let registry = Arc::new(Registry {
            ports: Mutex::new(HashMap::new()),
        });
        let port = Arc::new(Port {
            number: 80,
            grace: PENDING_GRACE,
            ephemeral,
            reset: drop,
            state: Mutex::new(PortState::default()),
            lanes: LaneView::default(),
            close: Notify::new(),
            parked: Notify::new(),
            registry: Arc::downgrade(&registry),
            stats: counted.then(|| Arc::clone(&stats)),
        });
        lock(&registry.ports).insert(80, Arc::clone(&port));
        (registry, port, stats)
    }

    #[test]
    fn a_session_goes_to_the_call_that_holds_its_host() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        let mut a = port.subscribe(&ids, &[addr(1, 80), addr(2, 80)]).unwrap();
        let mut b = port.subscribe(&ids, &[addr(3, 80)]).unwrap();
        assert!(port.route(addr(2, 80).ip(), 7).is_ok());
        assert!(port.route(addr(3, 80).ip(), 8).is_ok());
        assert_eq!(a.rx.try_recv().unwrap().2, 7);
        assert_eq!(b.rx.try_recv().unwrap().2, 8);
        assert!(a.rx.try_recv().is_err());
        // A host that no call holds is kept for the grace, not refused.
        assert!(port.route(addr(9, 80).ip(), 9).is_ok());
        assert_eq!(lock(&port.state).pending.len(), 1);
    }

    #[test]
    fn a_session_that_came_first_goes_to_the_next_call_that_holds_its_host() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        for i in 0..33 {
            assert!(port.route(addr(1, 80).ip(), i).is_ok());
        }
        assert!(port.route(addr(2, 80).ip(), 99).is_ok());
        let mut a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        // All 33 arrive in order; the session of another host stays parked.
        for i in 0..33 {
            assert_eq!(a.rx.try_recv().unwrap().2, i);
        }
        assert!(a.rx.try_recv().is_err());
        assert_eq!(lock(&port.state).pending.len(), 1);
    }

    #[test]
    fn a_parked_session_is_given_back_when_its_grace_is_over() {
        let (_registry, port) = port(false);
        assert!(port.route(addr(1, 80).ip(), 1).is_ok());
        let now = Instant::now();
        let (expired, next) = port.expire(now);
        assert!(expired.is_empty());
        assert!(next.is_some_and(|t| t > now));
        let (expired, next) = port.expire(now + PENDING_GRACE);
        assert_eq!(expired, [1]);
        assert!(next.is_none());
    }

    #[test]
    fn a_port_without_grace_or_with_a_full_park_refuses_at_once() {
        let (_registry, mut_port) = port(false);
        let none: Port<u32> = Port {
            number: 80,
            grace: Duration::ZERO,
            ephemeral: false,
            reset: drop,
            state: Mutex::new(PortState::default()),
            lanes: LaneView::default(),
            close: Notify::new(),
            parked: Notify::new(),
            registry: Weak::new(),
            stats: None,
        };
        assert_eq!(none.route(addr(1, 80).ip(), 4), Err(4));
        for i in 0..PENDING_MAX {
            assert!(mut_port
                .route(addr(1, 80).ip(), u32::try_from(i).unwrap())
                .is_ok());
        }
        assert_eq!(mut_port.route(addr(1, 80).ip(), 5), Err(5));
    }

    #[test]
    fn two_calls_cannot_hold_one_host_and_a_dropped_call_frees_its_hosts() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        let a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        let e = port
            .subscribe(&ids, &[addr(2, 80), addr(1, 80)])
            .err()
            .unwrap();
        assert_eq!(e.kind(), io::ErrorKind::AddrInUse);
        drop(a);
        port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        // A port that was asked for by number stays open.
        assert!(!lock(&port.state).dead);
    }

    #[test]
    fn a_full_queue_gives_the_session_back() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        let _a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        for i in 0..QUEUE {
            assert!(port
                .route(addr(1, 80).ip(), u32::try_from(i).unwrap())
                .is_ok());
        }
        assert_eq!(port.route(addr(1, 80).ip(), 5), Err(5));
    }

    #[test]
    fn the_last_call_of_a_port_of_our_choice_closes_it() {
        let (registry, port) = port(true);
        let ids = AtomicU64::new(0);
        let a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        let b = port.subscribe(&ids, &[addr(2, 80)]).unwrap();
        drop(a);
        assert!(!lock(&port.state).dead, "one call is left");
        drop(b);
        assert!(lock(&port.state).dead);
        assert!(lock(&registry.ports).is_empty());
        let e = port.subscribe(&ids, &[addr(1, 80)]).err().unwrap();
        assert_eq!(e.kind(), io::ErrorKind::AddrInUse);
    }

    #[tokio::test]
    async fn the_end_of_a_port_makes_its_accept_fail() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        let mut a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        drop(EndGuard(Arc::clone(&port)));
        let e = a.recv().await.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
    }

    /// A board whose addresses the test changes between two connects.
    struct Board {
        range: HostRange,
        addrs: Mutex<HashMap<u32, Ipv4Addr>>,
    }

    impl LeaseLookup for Board {
        fn range(&self) -> HostRange {
            self.range
        }

        fn addr_of(&self, index: u32) -> Option<Ipv4Addr> {
            lock(&self.addrs).get(&index).copied()
        }
    }

    fn map(boards: Vec<Arc<dyn LeaseLookup>>) -> (LeaseMap, HostPool) {
        let slice = crate::plan::HostPoolSlice {
            name: "clients".into(),
            pool_count: 8,
            ..crate::plan::HostPoolSlice::default()
        };
        let virtual_pool = crate::assemble::virtual_pool(&slice).unwrap();
        (LeaseMap::new(virtual_pool.clone(), boards), virtual_pool)
    }

    fn virt(pool: &HostPool, index: u32) -> IpAddr {
        IpAddr::V4(pool.ipv4_addr(index).unwrap().unwrap())
    }

    #[test]
    fn the_mapping_reads_the_board_at_each_connect() {
        let board = Arc::new(Board {
            range: HostRange::new(0, 8),
            addrs: Mutex::new(HashMap::from([(3, Ipv4Addr::new(10, 201, 0, 103))])),
        });
        let (map, pool) = map(vec![board.clone()]);
        let source = virt(&pool, 3);
        assert_eq!(
            map.source_of(source).unwrap(),
            IpAddr::from([10, 201, 0, 103])
        );
        // The host renews onto another address, and the next connect takes it.
        lock(&board.addrs).insert(3, Ipv4Addr::new(10, 201, 0, 150));
        assert_eq!(
            map.source_of(source).unwrap(),
            IpAddr::from([10, 201, 0, 150])
        );
    }

    #[test]
    fn a_host_picks_the_board_of_its_lane_by_the_absolute_index() {
        let low = Arc::new(Board {
            range: HostRange::new(0, 4),
            addrs: Mutex::new(HashMap::from([(1, Ipv4Addr::new(10, 201, 0, 101))])),
        });
        let high = Arc::new(Board {
            range: HostRange::new(4, 4),
            addrs: Mutex::new(HashMap::from([(5, Ipv4Addr::new(10, 201, 0, 105))])),
        });
        let (map, pool) = map(vec![low, high]);
        assert_eq!(
            map.source_of(virt(&pool, 5)).unwrap(),
            IpAddr::from([10, 201, 0, 105])
        );
        assert_eq!(
            map.source_of(virt(&pool, 1)).unwrap(),
            IpAddr::from([10, 201, 0, 101])
        );
    }

    #[test]
    fn a_host_without_a_lease_fails_naming_dhcp4_the_pool_and_the_index_and_not_the_virtual_address(
    ) {
        let board = Arc::new(Board {
            range: HostRange::new(0, 8),
            addrs: Mutex::new(HashMap::new()),
        });
        let (map, pool) = map(vec![board]);
        let source = virt(&pool, 6);
        let e = map.source_of(source).unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::AddrNotAvailable);
        let text = e.to_string();
        assert!(
            text.contains("dhcp4") && text.contains("clients") && text.contains("host 6"),
            "{text}"
        );
        assert!(!text.contains(&source.to_string()), "{text}");
        assert!(!text.contains("240."), "{text}");
    }

    #[test]
    fn a_source_that_names_no_host_of_the_pool_fails_without_a_frame() {
        let (map, _) = map(Vec::new());
        let e = map.source_of(IpAddr::from([10, 201, 0, 100])).unwrap_err();
        assert!(e.to_string().contains("dhcp4"), "{e}");
        assert!(!e.to_string().contains("10.201.0.100"), "{e}");
    }

    // ---- AGT-32: the figures of the hub ----

    fn figures(stats: &HubStats) -> (u64, u64, u64, u64) {
        (
            stats.routed.load(Ordering::Relaxed),
            stats.reset_queue_full.load(Ordering::Relaxed),
            stats.reset_no_call.load(Ordering::Relaxed),
            stats.queue_depth_max.load(Ordering::Relaxed),
        )
    }

    /// TRN-41 round 4: the first timer delay above 10 ms of the hub is noted
    /// once in a second, on the clock of the stacks' first event times. The
    /// delays are given, so no sleep decides the edge.
    #[test]
    fn the_first_hub_timer_delay_above_10_ms_is_noted_once_in_a_second() {
        assert_eq!(FIRST_LAG_US, 10_000);
        let stats = HubStats::default();
        stats.lag(9_999);
        stats.lag(10_000);
        assert_eq!(stats.take().2, 0, "10 ms is not above");
        let before = fps_datapath::monotonic_us();
        stats.lag(10_001);
        let after = fps_datapath::monotonic_us();
        std::thread::sleep(Duration::from_millis(2));
        stats.lag(90_000);
        assert_eq!(stats.lag_max_us.load(Ordering::Relaxed), 90_000);
        let (_, lag_max, first) = stats.take();
        assert_eq!(lag_max, 90_000);
        assert!(
            (before..=after).contains(&first),
            "the first delay sets it, the later one does not: {before} {first} {after}"
        );
    }

    /// The first delay resets each second: one of second 1 is reported by the
    /// read that ends it and not by the next, and one of second 2 is reported
    /// by the read of second 2.
    #[test]
    fn the_first_hub_delay_resets_each_second() {
        let stats = HubStats::default();
        stats.lag(20_000);
        let (_, _, one) = stats.take();
        assert!(one > 0);
        stats.lag(3_000);
        assert_eq!(stats.take().2, 0, "second 1's delay is not in second 2");
        stats.lag(30_000);
        let (_, lag, two) = stats.take();
        assert!(two >= one);
        assert_eq!(lag, 30_000);
        assert_eq!(stats.take(), (0, 0, 0));
    }

    /// The same through the task that measures it: a task that blocks the
    /// thread of the hub runtime for 40 ms delays its timer by about 39 ms. The
    /// test asserts what a block must cause, and not that nothing was late
    /// before it, which a loaded machine could break.
    #[test]
    fn a_task_that_blocks_the_hub_thread_sets_the_first_delay() {
        let stats = Arc::new(HubStats::default());
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let before = fps_datapath::monotonic_us();
        rt.block_on(async {
            tokio::spawn(measure_lag(Arc::clone(&stats)));
            tokio::time::sleep(Duration::from_millis(20)).await;
            std::thread::sleep(Duration::from_millis(40));
            tokio::time::sleep(Duration::from_millis(20)).await;
        });
        let (_, lag_max, first) = stats.take();
        assert!(first >= before, "{first} {before}");
        assert!(lag_max >= 20_000, "{lag_max}");
    }

    /// What a lane does with a session: asks for room, and delivers it when the
    /// port kept some. `false` when the port answered that it has no room.
    fn lane_offers(port: &Port<u32>, host: IpAddr, item: u32) -> bool {
        match port.reserve(host) {
            Slot::Full | Slot::Refuse => false,
            slot => {
                port.deliver(host, slot, item);
                true
            }
        }
    }

    /// TRN-46 (a): the 1,025th session for a call that takes none is not reset.
    /// It stays with its lane, and arrives after the call took one, in order,
    /// with `reset_queue_full` 0.
    #[test]
    fn the_1025th_session_for_a_call_that_takes_none_is_not_reset_and_arrives_after_room() {
        let (_registry, port, stats) = port_with_stats(false, true);
        let ids = AtomicU64::new(0);
        let mut a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        let host = addr(1, 80).ip();
        for i in 0..QUEUE {
            assert!(lane_offers(&port, host, u32::try_from(i).unwrap()));
        }
        // 1,024 are routed and queued, and nothing was reset.
        assert_eq!(figures(&stats), (1024, 0, 0, 1024));
        // The 1,025th finds the queue full: the port has no room, and the
        // session stays with its lane. Offered again, it is still not taken
        // and still not reset.
        assert!(!lane_offers(&port, host, 1024));
        assert!(!lane_offers(&port, host, 1024));
        assert_eq!(figures(&stats), (1024, 0, 0, 1024));
        // The call takes one: the lane's next offer is taken.
        assert_eq!(a.rx.try_recv().unwrap().2, 0);
        assert!(lane_offers(&port, host, 1024));
        assert_eq!(figures(&stats), (1025, 0, 0, 1024));
        // All of them arrive, in the order that they were delivered.
        for i in 1..=1024 {
            assert_eq!(a.rx.try_recv().unwrap().2, i);
        }
        assert!(a.rx.try_recv().is_err());
        // The deepest queue is a figure of the second: taken, it starts again.
        assert_eq!(stats.take().0, 1024);
        assert_eq!(stats.take().0, 0);
    }

    /// A call whose queue is full has no room for its own hosts only: another
    /// call of the port takes its sessions.
    #[test]
    fn a_full_call_has_no_room_for_its_own_hosts_only() {
        let (_registry, port, _stats) = port_with_stats(false, true);
        let ids = AtomicU64::new(0);
        let _slow = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        let mut fast = port.subscribe(&ids, &[addr(2, 80)]).unwrap();
        for i in 0..QUEUE {
            assert!(lane_offers(
                &port,
                addr(1, 80).ip(),
                u32::try_from(i).unwrap()
            ));
        }
        assert!(!lane_offers(&port, addr(1, 80).ip(), 9));
        assert!(lane_offers(&port, addr(2, 80).ip(), 7));
        assert_eq!(fast.rx.try_recv().unwrap().2, 7);
    }

    /// A session that no call holds is parked by the lane, as before (bug
    /// #688), and the call that subscribes later gets it; a call that
    /// subscribed between the offer and the delivery gets it at once.
    #[test]
    fn a_lane_parks_a_session_that_no_call_holds_and_the_next_call_takes_it() {
        let (_registry, port, stats) = port_with_stats(false, true);
        let ids = AtomicU64::new(0);
        let host = addr(1, 80).ip();
        assert!(lane_offers(&port, host, 1));
        // A place that was reserved and not filled counts against the park.
        let reserved = port.reserve(host);
        assert!(matches!(reserved, Slot::Park));
        assert_eq!(lock(&port.state).pending.len(), 1);
        assert_eq!(port.lanes.parks_reserved.load(Ordering::Relaxed), 1);
        let mut a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        assert_eq!(a.rx.try_recv().unwrap().2, 1);
        port.deliver(host, reserved, 2);
        assert_eq!(a.rx.try_recv().unwrap().2, 2, "the call holds it now");
        assert_eq!(port.lanes.parks_reserved.load(Ordering::Relaxed), 0);
        assert_eq!(figures(&stats), (2, 0, 0, 0));
    }

    /// The park has `PENDING_MAX` places, reserved ones included, and a port
    /// without grace has none: the session is refused, which resets it.
    #[test]
    fn a_session_that_cannot_be_parked_is_refused_and_counted() {
        let (_registry, port, stats) = port_with_stats(false, true);
        let host = addr(1, 80).ip();
        for i in 0..PENDING_MAX {
            assert!(lane_offers(&port, host, u32::try_from(i).unwrap()));
        }
        assert!(matches!(port.reserve(host), Slot::Refuse));
        assert_eq!(figures(&stats), (0, 0, 1, 0));
        let none: Port<u32> = Port {
            number: 80,
            grace: Duration::ZERO,
            ephemeral: false,
            reset: drop,
            state: Mutex::new(PortState::default()),
            lanes: LaneView::default(),
            close: Notify::new(),
            parked: Notify::new(),
            registry: Weak::new(),
            stats: None,
        };
        assert!(matches!(none.reserve(host), Slot::Refuse));
    }

    /// TRN-46 (revision of 2026-12-20): the reserve of a lane waits for no lock
    /// that another lane's reserve can hold. The mutex of the port is held
    /// here, as the reserve of another lane held it before, and the read side
    /// of the senders is held too, as a lane in its reserve holds it: a
    /// reserve for a host that a call holds, and one for a host that none
    /// holds, both finish.
    #[test]
    fn a_reserve_waits_for_no_lock_that_another_reserve_holds() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        let mut call = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        let (done, answers) = std::sync::mpsc::channel();
        let held = lock(&port.state);
        let reading = read(&port.lanes.senders);
        let outcome = std::thread::scope(|scope| {
            for host in [addr(1, 80).ip(), addr(2, 80).ip()] {
                let (port, done) = (&port, done.clone());
                scope.spawn(move || {
                    let _ = done.send(port.reserve(host));
                });
            }
            let mut slots = Vec::new();
            for _ in 0..2 {
                slots.push(answers.recv_timeout(Duration::from_secs(2)));
            }
            // Let go before the scope joins, so that a failure shows as the
            // assertion below and not as a hang.
            drop(reading);
            drop(held);
            slots
        });
        let slots: Vec<Slot<u32>> = outcome
            .into_iter()
            .map(|s| s.expect("the reserve finished while the locks were held"))
            .collect();
        assert_eq!(
            slots.iter().filter(|s| matches!(s, Slot::Call(..))).count(),
            1
        );
        assert_eq!(slots.iter().filter(|s| matches!(s, Slot::Park)).count(), 1);
        for slot in slots {
            if let Slot::Call(permit, _) = slot {
                drop(permit.send((Instant::now(), addr(1, 80).ip(), 5)));
            }
        }
        assert_eq!(call.rx.try_recv().unwrap().2, 5);
    }

    #[test]
    fn the_host_index_follows_the_calls_that_come_and_go() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        let a = port.subscribe(&ids, &[addr(1, 80), addr(2, 80)]).unwrap();
        let mut b = port.subscribe(&ids, &[addr(3, 80)]).unwrap();
        drop(a);
        // The index of b moved from 1 to 0.
        assert!(lane_offers(&port, addr(3, 80).ip(), 3));
        assert_eq!(b.rx.try_recv().unwrap().2, 3);
        assert!(matches!(port.reserve(addr(1, 80).ip()), Slot::Park));
    }

    #[test]
    fn a_session_that_no_call_takes_is_counted_after_the_grace() {
        let (_registry, port, stats) = port_with_stats(false, true);
        assert!(port.route(addr(1, 80).ip(), 1).is_ok());
        assert!(port.route(addr(1, 80).ip(), 2).is_ok());
        // Parked, and neither routed nor reset.
        assert_eq!(figures(&stats), (0, 0, 0, 0));
        let now = Instant::now();
        let (expired, _) = port.expire(now);
        assert!(expired.is_empty());
        assert_eq!(figures(&stats), (0, 0, 0, 0), "the grace is not over");
        let (expired, _) = port.expire(now + PENDING_GRACE);
        assert_eq!(expired.len(), 2);
        assert_eq!(figures(&stats), (0, 0, 2, 0));
    }

    #[test]
    fn a_session_that_the_port_cannot_park_is_counted_as_no_call() {
        let (_registry, port, stats) = port_with_stats(false, true);
        for i in 0..PENDING_MAX {
            assert!(port
                .route(addr(1, 80).ip(), u32::try_from(i).unwrap())
                .is_ok());
        }
        assert_eq!(port.route(addr(1, 80).ip(), 5), Err(5));
        assert_eq!(figures(&stats), (0, 0, 1, 0));
    }

    #[test]
    fn a_parked_session_that_a_call_takes_is_routed_when_it_is_given() {
        let (_registry, port, stats) = port_with_stats(false, true);
        let ids = AtomicU64::new(0);
        for i in 0..3 {
            assert!(port.route(addr(1, 80).ip(), i).is_ok());
        }
        let _a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        assert_eq!(figures(&stats), (3, 0, 0, 0));
        // A route to a call that holds the host counts its depth.
        assert!(port.route(addr(1, 80).ip(), 9).is_ok());
        assert_eq!(figures(&stats), (4, 0, 0, 4));
    }

    #[test]
    fn a_port_without_figures_counts_nothing() {
        let (_registry, port, stats) = port_with_stats(false, false);
        let ids = AtomicU64::new(0);
        let _a = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        assert!(port.route(addr(1, 80).ip(), 1).is_ok());
        assert_eq!(figures(&stats), (0, 0, 0, 0));
    }

    /// A task that blocks the hub thread for 50 ms shows as a lag of the
    /// timer of at least 40 ms in that second, and the next second is quiet.
    #[test]
    fn a_task_that_blocks_the_hub_thread_for_50_ms_shows_a_lag_of_40_ms() {
        let stats = Arc::new(HubStats::default());
        let (handle, mut hub) = Hub::start(Arc::clone(&stats)).unwrap();
        // The timer runs: with an idle hub the lag stays far below 40 ms.
        std::thread::sleep(Duration::from_millis(100));
        assert!(stats.take().1 < 40_000, "an idle hub lags");
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        handle.spawn(async move {
            std::thread::sleep(Duration::from_millis(50));
            let _ = done_tx.send(());
        });
        done_rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the task ran");
        // Let the timer task run once after the stall.
        std::thread::sleep(Duration::from_millis(50));
        let (_, lag_us, _) = stats.take();
        assert!(lag_us >= 40_000, "lag {lag_us} us after a 50 ms stall");
        assert!(lag_us < 2_000_000, "lag {lag_us} us");
        std::thread::sleep(Duration::from_millis(100));
        assert!(stats.take().1 < 40_000, "the second after is quiet");
        hub.stop();
    }

    #[test]
    fn the_hub_thread_has_the_name_that_the_agent_reads() {
        let stats = Arc::new(HubStats::default());
        let (handle, mut hub) = Hub::start(stats).unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        handle.spawn(async move {
            let _ = tx.send(std::thread::current().name().map(str::to_owned));
        });
        let name = rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(name.as_deref(), Some(HUB_THREAD));
        // The busy time of the runtime counts the task above. The runtime adds
        // it when the thread parks, so it shows a moment after the task.
        let busy = || handle.metrics().worker_total_busy_duration(0);
        let until = Instant::now() + Duration::from_secs(5);
        while busy() == Duration::ZERO && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(busy() > Duration::ZERO);
        hub.stop();
    }

    // ---- Bug #807: a call that is dropped with sessions in its queue ----

    fn parked(port: &Port<u32>) -> Vec<(Instant, IpAddr, u32)> {
        lock(&port.state).pending.iter().copied().collect()
    }

    #[test]
    fn a_dropped_call_parks_what_is_queued_in_order_with_the_time_of_arrival() {
        let (_registry, port, stats) = port_with_stats(false, true);
        let ids = AtomicU64::new(0);
        let (one, two) = (addr(1, 80).ip(), addr(2, 80).ip());
        let call = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        assert!(lane_offers(&port, one, 1));
        // A session of another host, which no call holds, arrives between.
        assert!(lane_offers(&port, two, 2));
        assert!(lane_offers(&port, one, 3));
        let before = Instant::now();
        drop(call);
        let held = parked(&port);
        assert_eq!(held.iter().map(|p| p.2).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(held.iter().all(|p| p.0 <= before), "the grace runs on");
        assert_eq!(port.lanes.pending_len.load(Ordering::Relaxed), 3);
        assert_eq!(figures(&stats).0, 2, "the two that the call held");
        // The grace of the first counts from its arrival, not from the drop.
        let (expired, _) = port.expire(held[0].0 + PENDING_GRACE);
        assert_eq!(expired, [1]);
        let mut next = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        assert_eq!(next.rx.try_recv().unwrap().2, 3);
        assert_eq!(figures(&stats).0, 3, "a session given again counts again");
    }

    #[test]
    fn a_lane_that_got_room_before_the_call_was_dropped_parks_the_session() {
        let (_registry, port) = port(false);
        let ids = AtomicU64::new(0);
        let host = addr(1, 80).ip();
        let call = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        let room = port.reserve(host);
        assert!(matches!(room, Slot::Call(..)));
        drop(call);
        port.deliver(host, room, 7);
        assert_eq!(parked(&port).iter().map(|p| p.2).collect::<Vec<_>>(), [7]);
        let mut next = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        assert_eq!(next.rx.try_recv().unwrap().2, 7);
    }

    #[test]
    fn a_dropped_call_parks_no_more_than_the_park_holds() {
        let (_registry, port, stats) = port_with_stats(false, true);
        let ids = AtomicU64::new(0);
        let host = addr(1, 80).ip();
        let call = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        for i in 0..PENDING_MAX + 3 {
            assert!(lane_offers(&port, host, u32::try_from(i).unwrap()));
        }
        // A place that a lane reserved counts against the park.
        let other = port.reserve(addr(2, 80).ip());
        assert!(matches!(other, Slot::Park));
        drop(call);
        let held = parked(&port);
        assert_eq!(held.len(), PENDING_MAX - 1);
        // The ones that arrived last are reset.
        assert_eq!(
            held.last().unwrap().2,
            u32::try_from(PENDING_MAX - 2).unwrap()
        );
        assert_eq!(figures(&stats).2, 4);
        port.deliver(addr(2, 80).ip(), other, 999);
        assert_eq!(parked(&port).len(), PENDING_MAX);
    }

    #[test]
    fn a_port_that_closes_with_its_last_call_parks_nothing() {
        let (_registry, port) = port(true);
        let ids = AtomicU64::new(0);
        let call = port.subscribe(&ids, &[addr(1, 80)]).unwrap();
        assert!(lane_offers(&port, addr(1, 80).ip(), 1));
        drop(call);
        assert!(parked(&port).is_empty());
    }
}
