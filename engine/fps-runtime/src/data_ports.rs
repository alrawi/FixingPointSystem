// SPDX-License-Identifier: GPL-3.0-only
//! The data ports that the TCP flows of the instances of one worker share
//! (ENG-26).
//!
//! A server flow that is not the entry flow binds the port that its program
//! renders and accepts one connection. Two concurrent instances that draw the
//! same port used to bind in turn, but the client of the second instance
//! already learned the port and connected to the listener of the first, which
//! accepted one connection and reset the other (AGT-18).
//!
//! One listener now serves a port for as long as any instance waits on it.
//! Every connection goes to the waiter that expects the address it came from,
//! see [`crate::rendezvous`], so a connection that reaches the listener
//! before its own instance has bound still finds that instance. The listener
//! closes, and the port is free, when its last waiter has its connection or
//! gives up and nothing waits for anybody.
//!
//! A listener of the kernel resets what is in its backlog when it closes, also
//! the connection of a flow that binds a moment later (bug #914), and a
//! handshake that is half open at the close, which no accept can take before it
//! ends (bug #1009). A port without a waiter therefore stays open and goes on
//! accepting for [`LINGER`], which covers a round trip of the path. Before the
//! close, the task of the port takes what is queued. What it accepted without a
//! waiter it holds, at most [`HELD_MAX`] sessions and at most [`HOLD`] after
//! the last waiter left; then it resets what nobody took.
//!
//! [`LINGER`] is much shorter than [`HOLD`] on purpose. The listeners do not
//! share a port (no `SO_REUSEPORT`), so while a port lingers, another worker or
//! process cannot bind it, and a client of theirs that dials meets this
//! listener. Another worker of this process asks for the port when its bind
//! fails, and a lingering port closes at once; another process waits at most
//! [`LINGER`]. A port that is used once and never again holds one descriptor
//! for [`LINGER`], and at most [`LINGER_MAX`] ports of the process linger; one
//! more closes the oldest.
//!
//! Both bounds are for a port that holds no session. A connection that is
//! accepted while the port lingers is held: the port then stays bound until
//! [`HOLD`] after the last waiter left, and `ask_to_close` does not reach it.
//! Another worker or process that draws the same address and port within
//! [`LINGER`], and whose client dials before its bind, has that client reset,
//! where before it was refused and tried again.
//!
//! A connection of a stranger, or of a flow that nobody will accept, that
//! arrives while a port lingers completes its handshake and is reset within
//! [`HOLD`], where a closed port refused it. What remains of the window: a
//! handshake that is half open when the port closes, more than [`LINGER`] less
//! one round trip after the last waiter left, and a flow that binds later
//! still. A transport whose listener keeps its queue when it is dropped, the
//! datapath of the agent, needs none of this and does not linger. The UDP ports
//! (`datagram`) were not examined.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use fps_io::SessionIo;
use tokio::sync::Notify;
use tokio::time::{sleep, sleep_until, Instant};

use crate::instance::{OPEN_GRACE, RETRY_FIRST, RETRY_MAX};
use crate::rendezvous::Rendezvous;
use crate::transport::{StreamListener, StreamSession, Transport as NetTransport};

/// The most sessions that a port without a waiter holds, the bound of the
/// datapath transport of the agent too.
const HELD_MAX: usize = 256;

/// How long a port holds sessions after its last waiter left. A bind of another
/// process retries for [`OPEN_GRACE`] and gives up one step before it ends, so
/// the port is free two of the longest steps earlier.
const HOLD: Duration = OPEN_GRACE.saturating_sub(RETRY_MAX.saturating_mul(2));

/// How long a port without a waiter and without a held session stays open
/// after its last waiter left. It is above the 200 ms for which Linux delays an
/// acknowledgement at most.
const LINGER: Duration = Duration::from_millis(250);

/// The most ports of the process that linger at once, which bounds their
/// descriptors. It is half of the headroom that the agent keeps beside its
/// sessions (`fps-agent`, `fdlimit`).
const LINGER_MAX: usize = 256;

/// The lingering ports of the process, the oldest first: the address of each,
/// and the signal that asks it to close. Only the data ports take this lock.
static LINGERING: Mutex<VecDeque<(SocketAddr, Arc<Notify>)>> = Mutex::new(VecDeque::new());

fn lingering() -> MutexGuard<'static, VecDeque<(SocketAddr, Arc<Notify>)>> {
    // The critical sections only push, remove, and read whole entries.
    LINGERING.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The place of one port among the lingering ones, which its drop gives back,
/// also when the run stops and drops the task of the port.
struct Linger {
    close: Arc<Notify>,
}

impl Linger {
    fn new(addr: SocketAddr) -> Self {
        Self {
            close: enter(&mut lingering(), addr),
        }
    }
}

/// Adds a port to `list`, asks the oldest one to close when the list is full,
/// and returns the signal of the new one.
fn enter(list: &mut VecDeque<(SocketAddr, Arc<Notify>)>, addr: SocketAddr) -> Arc<Notify> {
    if list.len() >= LINGER_MAX {
        if let Some((_, oldest)) = list.pop_front() {
            oldest.notify_one();
        }
    }
    let close = Arc::new(Notify::new());
    list.push_back((addr, Arc::clone(&close)));
    close
}

impl Drop for Linger {
    fn drop(&mut self) {
        lingering().retain(|(_, close)| !Arc::ptr_eq(close, &self.close));
    }
}

/// Asks the ports that linger on `addr`, of any worker, to close now.
fn ask_to_close(addr: SocketAddr) {
    for (_, close) in lingering().iter().filter(|(a, _)| *a == addr) {
        close.notify_one();
    }
}

/// The listeners of the data ports of one worker.
#[derive(Clone)]
pub(crate) struct DataPorts {
    inner: Rc<Inner>,
}

struct Inner {
    transport: Arc<dyn NetTransport>,
    ports: RefCell<HashMap<SocketAddr, Rc<Port>>>,
}

struct Port {
    waiting: RefCell<Rendezvous<StreamSession>>,
    /// Wakes the task of the port when a waiter came or went.
    changed: Notify,
}

/// Removes a waiter when its `accept` ends, however it ends.
struct Registered<'a> {
    port: &'a Port,
    id: u64,
}

impl Drop for Registered<'_> {
    fn drop(&mut self) {
        self.port.waiting.borrow_mut().cancel(self.id);
        self.port.changed.notify_one();
    }
}

impl DataPorts {
    /// Returns the ports of a worker, which listen through `transport`.
    pub(crate) fn new(transport: Arc<dyn NetTransport>) -> Self {
        Self {
            inner: Rc::new(Inner {
                transport,
                ports: RefCell::new(HashMap::new()),
            }),
        }
    }

    /// Returns the connection that `expect` dials to `addr`, or any
    /// connection when `expect` is `None`.
    ///
    /// The call binds the port when no instance of the worker holds it, and
    /// retries a bind that finds the port in use for [`OPEN_GRACE`], because
    /// a socket of another process or of the previous run may still hold it.
    pub(crate) async fn accept(
        &self,
        addr: SocketAddr,
        expect: Option<IpAddr>,
    ) -> io::Result<StreamSession> {
        let deadline = Instant::now() + OPEN_GRACE;
        let mut wait = RETRY_FIRST;
        let (port, id, rx) = loop {
            let shared = self.inner.ports.borrow().get(&addr).map(Rc::clone);
            if let Some(port) = shared {
                let (id, rx) = port.waiting.borrow_mut().register(expect);
                break (port, id, rx);
            }
            match self.inner.transport.listen(&[addr]) {
                Ok(listener) => {
                    let port = Rc::new(Port {
                        waiting: RefCell::new(Rendezvous::new()),
                        changed: Notify::new(),
                    });
                    let (id, rx) = port.waiting.borrow_mut().register(expect);
                    self.inner.ports.borrow_mut().insert(addr, Rc::clone(&port));
                    tokio::task::spawn_local(serve(
                        Rc::clone(&self.inner),
                        addr,
                        Rc::clone(&port),
                        listener,
                    ));
                    break (port, id, rx);
                }
                Err(e)
                    if e.kind() == io::ErrorKind::AddrInUse && Instant::now() + wait < deadline =>
                {
                    // Another worker may keep the port without a use for it.
                    ask_to_close(addr);
                    sleep(wait).await;
                    wait = (wait * 2).min(RETRY_MAX);
                }
                Err(e) => return Err(e),
            }
        };
        // A connection that already waited completes the receiver now.
        port.changed.notify_one();
        let _registered = Registered { port: &port, id };
        rx.await
            .map_err(|_| io::Error::new(io::ErrorKind::ConnectionAborted, "the data port closed"))
    }
}

/// Returns the address that dialed. A session without one cannot match a waiter
/// that expects a host, so it goes to one that expects none.
fn source(session: &StreamSession) -> IpAddr {
    session
        .peer_addr()
        .map_or(IpAddr::from([0, 0, 0, 0]), |a| a.ip())
}

/// Takes what is queued on `listener`, up to [`HELD_MAX`] held sessions. It
/// returns false when an accept failed, which ends the drain for the port.
fn drain(
    listener: &mut dyn StreamListener,
    waiting: &mut Rendezvous<StreamSession>,
    now: Instant,
) -> bool {
    while waiting.held() < HELD_MAX {
        match listener.try_accept() {
            Some(Ok(session)) => waiting.offer(source(&session), session, now),
            Some(Err(_)) => return false,
            None => break,
        }
    }
    true
}

/// Accepts the connections of one port and hands them to the waiters, until
/// nobody waits, no connection waits for anybody, and the port has lingered.
async fn serve(
    inner: Rc<Inner>,
    addr: SocketAddr,
    port: Rc<Port>,
    mut listener: Box<dyn StreamListener>,
) {
    let mut drains = addr.port() != 0;
    let lingers = drains && !listener.keeps_queue();
    // The place among the lingering ports, and whether the port was asked to
    // give it up.
    let mut linger: Option<Linger> = None;
    let mut close_now = false;
    loop {
        let (deadline, accepts) = {
            let mut waiting = port.waiting.borrow_mut();
            let now = Instant::now();
            let until = waiting.settle(now, HOLD);
            for mut lost in waiting.expire(now) {
                lost.abort();
            }
            // A port without a waiter lingers for the handshakes that are
            // still on their way (bug #1009).
            let open_until = until
                .map(|u| u - (HOLD - LINGER))
                .filter(|end| lingers && !close_now && now < *end);
            if waiting.is_idle() && open_until.is_none() {
                if drains && until.is_none_or(|u| now < u) {
                    drains = drain(listener.as_mut(), &mut waiting, now);
                    if !waiting.is_idle() {
                        continue;
                    }
                }
                // Removing the entry and dropping the listener happen in one
                // step, so a later waiter binds the port again.
                inner.ports.borrow_mut().remove(&addr);
                return;
            }
            let idle = waiting.is_idle();
            if idle {
                linger.get_or_insert_with(|| Linger::new(addr));
            } else {
                linger = None;
                close_now = false;
            }
            // A full port without a waiter leaves the rest in the backlog.
            let accepts = waiting.has_waiters() || waiting.held() < HELD_MAX;
            let deadline = if idle {
                open_until
            } else {
                waiting.next_deadline()
            };
            (deadline, accepts)
        };
        tokio::select! {
            accepted = listener.accept(), if accepts => match accepted {
                Ok(session) => {
                    let from = source(&session);
                    port.waiting.borrow_mut().offer(from, session, Instant::now());
                }
                // One failed accept, such as EMFILE, leaves the listener usable.
                // A port that only lingers gives its descriptor back.
                Err(_) => {
                    close_now = linger.is_some();
                    sleep(RETRY_FIRST).await;
                }
            },
            () = async {
                match &linger {
                    Some(l) => l.close.notified().await,
                    None => std::future::pending().await,
                }
            } => close_now = true,
            () = port.changed.notified() => {}
            () = async {
                match deadline {
                    Some(d) => sleep_until(d).await,
                    None => std::future::pending().await,
                }
            } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpSocket, TcpStream};
    use tokio::task::LocalSet;

    use super::*;
    use crate::KernelTransport;

    async fn dial(from: u8, to: SocketAddr) -> TcpStream {
        let socket = TcpSocket::new_v4().expect("a socket");
        socket
            .bind(SocketAddr::from(([127, 0, 0, from], 0)))
            .expect("a source address");
        socket.connect(to).await.expect("the port accepts")
    }

    fn free_port() -> SocketAddr {
        let l = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a free port");
        l.local_addr().expect("an address")
    }

    /// The tests tell the connections apart by the address that dialed.
    fn peer_ip(stream: &StreamSession) -> IpAddr {
        stream.peer_addr().expect("a peer").ip()
    }

    /// Waits until no port is left, at most 2 s past the time that it lingers.
    async fn until_no_port(ports: &DataPorts) {
        let limit = Instant::now() + LINGER + Duration::from_secs(2);
        while !ports.inner.ports.borrow().is_empty() {
            assert!(Instant::now() < limit, "the port is still held");
            tokio::time::sleep(RETRY_FIRST).await;
        }
    }

    #[tokio::test(flavor = "current_thread")]
    async fn two_waiters_on_one_port_each_get_their_own_connection() {
        LocalSet::new()
            .run_until(async {
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let addr = free_port();
                let one = tokio::task::spawn_local({
                    let ports = ports.clone();
                    async move { ports.accept(addr, Some(IpAddr::from([127, 0, 0, 2]))).await }
                });
                let two = tokio::task::spawn_local({
                    let ports = ports.clone();
                    async move { ports.accept(addr, Some(IpAddr::from([127, 0, 0, 3]))).await }
                });
                tokio::task::yield_now().await;
                // The second host dials first, to the listener of the first waiter.
                let _b = dial(3, addr).await;
                let _a = dial(2, addr).await;
                let (one, two) = (one.await.expect("task"), two.await.expect("task"));
                assert_eq!(peer_ip(&one.expect("first")), IpAddr::from([127, 0, 0, 2]));
                assert_eq!(peer_ip(&two.expect("second")), IpAddr::from([127, 0, 0, 3]));
                // Both are served, so the port is free again after it lingered.
                until_no_port(&ports).await;
                std::net::TcpListener::bind(addr).expect("the port is free");
            })
            .await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_connection_that_comes_before_its_waiter_waits_for_it() {
        LocalSet::new()
            .run_until(async {
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let addr = free_port();
                let first = tokio::task::spawn_local({
                    let ports = ports.clone();
                    async move { ports.accept(addr, Some(IpAddr::from([127, 0, 0, 2]))).await }
                });
                tokio::task::yield_now().await;
                // The host of a second instance dials before that instance
                // waits, and the first waiter must not take the connection.
                let mut early = dial(3, addr).await;
                tokio::time::sleep(Duration::from_millis(20)).await;
                assert!(!first.is_finished());
                let late = ports
                    .accept(addr, Some(IpAddr::from([127, 0, 0, 3])))
                    .await
                    .expect("the early connection");
                assert_eq!(peer_ip(&late), IpAddr::from([127, 0, 0, 3]));
                let _a = dial(2, addr).await;
                assert_eq!(
                    peer_ip(&first.await.expect("task").expect("first")),
                    IpAddr::from([127, 0, 0, 2])
                );
                // The early connection was never reset.
                early.write_all(b"x").await.expect("still open");
                let mut buf = [0u8; 1];
                let read = tokio::time::timeout(Duration::from_millis(20), early.read(&mut buf));
                assert!(read.await.is_err(), "no reset or close arrived");
            })
            .await;
    }

    /// Dials `to` from each address of `from` while this thread waits, so that
    /// the connections lie in the backlog, in this order, before the port
    /// takes the first one.
    fn dial_at_once<const N: usize>(from: [u8; N], to: SocketAddr) -> [TcpStream; N] {
        let dialed = std::thread::spawn(move || {
            let dialer = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("a runtime");
            dialer.block_on(async {
                let mut streams = Vec::new();
                for ip in from {
                    let stream = dial(ip, to).await;
                    streams.push(stream.into_std().expect("a socket"));
                }
                streams
            })
        })
        .join()
        .expect("the dialer");
        let streams: Vec<_> = dialed
            .into_iter()
            .map(|s| TcpStream::from_std(s).expect("a socket"))
            .collect();
        streams.try_into().expect("one stream per address")
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_queued_connection_outlives_the_last_waiter() {
        LocalSet::new()
            .run_until(async {
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let addr = free_port();
                let first = tokio::task::spawn_local({
                    let ports = ports.clone();
                    async move { ports.accept(addr, Some(IpAddr::from([127, 0, 0, 2]))).await }
                });
                tokio::task::yield_now().await;
                // The connection of the next flow is queued when the only
                // waiter is served (bug #914).
                let [_a, mut b] = dial_at_once([2, 3], addr);
                first.await.expect("task").expect("first");
                tokio::time::sleep(Duration::from_millis(10)).await;
                let second = ports.accept(addr, Some(IpAddr::from([127, 0, 0, 3])));
                let mut second = tokio::time::timeout(Duration::from_secs(1), second)
                    .await
                    .expect("the queued connection was kept")
                    .expect("second");
                assert_eq!(
                    second.peer_addr().expect("a peer"),
                    b.local_addr().expect("an address")
                );
                let mut buf = [0u8; 1];
                b.write_all(b"x").await.expect("write");
                second.read_exact(&mut buf).await.expect("read");
                assert_eq!(&buf, b"x");
                second.write_all(b"y").await.expect("write");
                b.read_exact(&mut buf).await.expect("read");
                assert_eq!(&buf, b"y");
                until_no_port(&ports).await;
            })
            .await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_queued_connection_that_nobody_takes_is_reset_and_frees_the_port() {
        LocalSet::new()
            .run_until(async {
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let addr = free_port();
                let first = tokio::task::spawn_local({
                    let ports = ports.clone();
                    async move { ports.accept(addr, Some(IpAddr::from([127, 0, 0, 2]))).await }
                });
                tokio::task::yield_now().await;
                let [_a, mut b] = dial_at_once([2, 3], addr);
                let left = Instant::now();
                first.await.expect("task").expect("first");
                // A bind of another process retries this long.
                while std::net::TcpListener::bind(addr).is_err() {
                    assert!(left.elapsed() < OPEN_GRACE, "the port is still held");
                    tokio::time::sleep(RETRY_FIRST).await;
                }
                assert!(left.elapsed() >= HOLD, "the connection was not held");
                let mut buf = [0u8; 1];
                let read = tokio::time::timeout(Duration::from_secs(1), b.read(&mut buf))
                    .await
                    .expect("the connection ended")
                    .expect_err("a reset");
                assert_eq!(read.kind(), io::ErrorKind::ConnectionReset);
                assert!(ports.inner.ports.borrow().is_empty());
            })
            .await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_waiter_that_gives_up_frees_the_port() {
        LocalSet::new()
            .run_until(async {
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let addr = free_port();
                let waiting = tokio::time::timeout(
                    Duration::from_millis(20),
                    ports.accept(addr, Some(IpAddr::from([127, 0, 0, 2]))),
                )
                .await;
                assert!(waiting.is_err());
                until_no_port(&ports).await;
                std::net::TcpListener::bind(addr).expect("the port is free");
            })
            .await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_bind_waits_for_a_port_that_another_process_holds() {
        LocalSet::new()
            .run_until(async {
                let holder = std::net::TcpListener::bind(("127.0.0.1", 0)).expect("a holder");
                let addr = holder.local_addr().expect("an address");
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let accept = tokio::task::spawn_local({
                    let ports = ports.clone();
                    async move { ports.accept(addr, None).await }
                });
                tokio::time::sleep(Duration::from_millis(40)).await;
                drop(holder);
                let mut dialed = None;
                for _ in 0..200 {
                    if let Ok(s) = TcpStream::connect(addr).await {
                        dialed = Some(s);
                        break;
                    }
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                assert!(dialed.is_some(), "the port came free");
                assert!(accept.await.expect("task").is_ok());
            })
            .await;
    }

    /// Dials `to` and keeps back the last packet of the handshake: the client
    /// is connected, and the listener holds a half open handshake until the
    /// client writes, or for the 200 ms of a delayed acknowledgement.
    async fn dial_half_open(from: u8, to: SocketAddr) -> TcpStream {
        let socket = TcpSocket::new_v4().expect("a socket");
        socket2::SockRef::from(&socket)
            .set_tcp_quickack(false)
            .expect("delayed acknowledgements");
        socket
            .bind(SocketAddr::from(([127, 0, 0, from], 0)))
            .expect("a source address");
        socket.connect(to).await.expect("the port answers")
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_handshake_that_ends_after_the_last_waiter_left_reaches_the_next_one() {
        LocalSet::new()
            .run_until(async {
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let addr = free_port();
                let first = tokio::task::spawn_local({
                    let ports = ports.clone();
                    async move { ports.accept(addr, Some(IpAddr::from([127, 0, 0, 2]))).await }
                });
                tokio::task::yield_now().await;
                let _a = dial(2, addr).await;
                let mut b = dial_half_open(3, addr).await;
                first.await.expect("task").expect("first");
                // The last waiter left, and its port has done what it does then.
                tokio::time::sleep(Duration::from_millis(5)).await;
                // The handshake ends now (bug #1009).
                b.write_all(b"x").await.expect("write");
                tokio::time::sleep(Duration::from_millis(5)).await;
                let second = ports.accept(addr, Some(IpAddr::from([127, 0, 0, 3])));
                let mut second = tokio::time::timeout(Duration::from_secs(1), second)
                    .await
                    .expect("the connection was not lost")
                    .expect("second");
                let mut buf = [0u8; 1];
                second.read_exact(&mut buf).await.expect("read");
                assert_eq!(&buf, b"x");
            })
            .await;
    }

    /// Serves one waiter on `addr`, so that the port is left lingering.
    async fn use_once(ports: &DataPorts, addr: SocketAddr) {
        let first = tokio::task::spawn_local({
            let ports = ports.clone();
            async move { ports.accept(addr, None).await }
        });
        tokio::task::yield_now().await;
        let _client = dial(2, addr).await;
        first.await.expect("task").expect("first");
        tokio::task::yield_now().await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn another_worker_gets_a_lingering_port_at_once() {
        LocalSet::new()
            .run_until(async {
                let transport: Arc<dyn NetTransport> = Arc::new(KernelTransport::default());
                let (one, two) = (
                    DataPorts::new(Arc::clone(&transport)),
                    DataPorts::new(transport),
                );
                let addr = free_port();
                use_once(&one, addr).await;
                assert!(!one.inner.ports.borrow().is_empty(), "the port lingers");
                let asked = Instant::now();
                let second = tokio::task::spawn_local({
                    let two = two.clone();
                    async move { two.accept(addr, None).await }
                });
                while two.inner.ports.borrow().is_empty() {
                    tokio::time::sleep(RETRY_FIRST).await;
                }
                assert!(asked.elapsed() < LINGER, "{:?}", asked.elapsed());
                assert!(one.inner.ports.borrow().is_empty());
                let _client = dial(3, addr).await;
                second.await.expect("task").expect("second");
            })
            .await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn a_stranger_on_a_lingering_port_is_reset_and_the_port_is_freed() {
        LocalSet::new()
            .run_until(async {
                let ports = DataPorts::new(Arc::new(KernelTransport::default()));
                let addr = free_port();
                use_once(&ports, addr).await;
                let left = Instant::now();
                let mut stranger = dial(3, addr).await;
                let mut buf = [0u8; 1];
                let limit = HOLD + Duration::from_secs(2);
                let read = tokio::time::timeout(limit, stranger.read(&mut buf))
                    .await
                    .expect("the connection ended")
                    .expect_err("a reset");
                assert_eq!(read.kind(), io::ErrorKind::ConnectionReset);
                assert!(left.elapsed() < limit);
                until_no_port(&ports).await;
                std::net::TcpListener::bind(addr).expect("the port is free");
            })
            .await;
    }

    #[tokio::test(flavor = "current_thread")]
    async fn the_oldest_port_closes_when_too_many_linger() {
        // A list of its own, so that the ports of the other tests stay.
        let mut list = VecDeque::new();
        let addr = SocketAddr::from(([192, 0, 2, 1], 9));
        let places: Vec<_> = (0..=LINGER_MAX).map(|_| enter(&mut list, addr)).collect();
        assert_eq!(list.len(), LINGER_MAX);
        let oldest = places.first().expect("a place");
        tokio::time::timeout(Duration::ZERO, oldest.notified())
            .await
            .expect("the oldest was asked to close");
    }
}
