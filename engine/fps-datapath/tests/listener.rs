// SPDX-License-Identifier: GPL-3.0-only
//! The listener of the datapath (TRN-33): `accept` returns the peer address,
//! the session knows both ends, and a port is free again when its listener is
//! dropped. The second half is the sink of `Datapath::listen_sink` (TRN-46).

use std::collections::HashMap;
use std::io::ErrorKind;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::frame_pair;
use fps_datapath::{
    split_pools, AcceptPermit, AcceptSink, Datapath, DatapathConfig, DatapathError,
    DatapathSession, Lane, LockCaller, Reserve,
};
use fps_tcp_own::Pools;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const FRAME: usize = 1600;

fn v4(addr: u32) -> IpAddr {
    IpAddr::V4(Ipv4Addr::from(addr))
}

fn looped_lane(pools: Pools) -> Lane {
    let (client, server) = frame_pair(512, FRAME);
    Lane {
        client: Box::new(client),
        server: Box::new(server),
        pools,
    }
}

#[tokio::test(flavor = "current_thread")]
async fn accept_returns_the_peer_and_the_session_knows_both_ends() {
    let pools = Pools::counts(3, 3, None).unwrap();
    let source = v4(pools.client.address(2).unwrap());
    let destination = SocketAddr::new(v4(pools.server.address(1).unwrap()), 9100);
    let dp = Datapath::start(vec![looped_lane(pools)], DatapathConfig::default()).unwrap();
    let mut listener = dp.listen(9100).unwrap();
    let connector = dp.connector();
    let (accepted, client) =
        tokio::join!(listener.accept(), connector.connect(source, destination));
    let ((server, peer), client) = (accepted.unwrap(), client.unwrap());
    assert_eq!(peer.ip(), source, "the peer is the client host");
    assert_eq!(client.local_addr().unwrap(), peer);
    assert_eq!(client.peer_addr().unwrap(), destination);
    assert_eq!(server.local_addr().unwrap(), destination);
    assert_eq!(server.peer_addr().unwrap(), peer);
    drop((server, client, listener));
    assert!(dp.stop().iter().all(|r| !r.panicked));
}

#[tokio::test(flavor = "current_thread")]
async fn a_port_is_free_again_when_its_listener_is_dropped() {
    let pools = Pools::counts(2, 2, None).unwrap();
    let source = v4(pools.client.address(0).unwrap());
    let destination = SocketAddr::new(v4(pools.server.address(0).unwrap()), 9101);
    let lanes = split_pools(&pools, 2)
        .unwrap()
        .into_iter()
        .map(looped_lane)
        .collect();
    let dp = Datapath::start(lanes, DatapathConfig::default()).unwrap();
    let connector = dp.connector();
    for round in 0..3 {
        let mut listener = dp.listen(9101).unwrap();
        match dp.listen(9101) {
            Err(DatapathError::Stack { op: "listen", .. }) => {}
            other => panic!("round {round}: a second listener on the port: {other:?}"),
        }
        let (accepted, client) =
            tokio::join!(listener.accept(), connector.connect(source, destination));
        let ((mut server, _), mut client) = (accepted.unwrap(), client.unwrap());
        client.write_all(b"ping").await.unwrap();
        let mut buf = [0u8; 4];
        server.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"ping", "round {round}");
        // The session that was accepted outlives its listener.
        drop(listener);
        server.write_all(b"pong").await.unwrap();
        client.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"pong", "round {round}");
        // Nobody listens now: the connection is refused.
        let refused = connector.connect(source, destination).await;
        match refused {
            Err(DatapathError::Stack {
                op: "connect",
                source,
            }) if source.kind() == ErrorKind::ConnectionRefused => {}
            other => panic!("round {round}: expected a refusal, got {other:?}"),
        }
    }
    assert!(dp.stop().iter().all(|r| !r.panicked));
}

#[tokio::test(flavor = "current_thread")]
async fn a_second_listener_fails_and_leaves_the_first_one_its_port() {
    let pools = Pools::counts(2, 2, None).unwrap();
    let lanes = split_pools(&pools, 2)
        .unwrap()
        .into_iter()
        .map(looped_lane)
        .collect();
    let dp = Datapath::start(lanes, DatapathConfig::default()).unwrap();
    let first = dp.listen(9102).unwrap();
    // The second listen fails on the first lane, so it has nothing to undo;
    // the first listener must keep its port.
    assert!(dp.listen(9102).is_err());
    drop(first);
    // Both lanes are free again.
    let again = dp.listen(9102).unwrap();
    drop(again);
    assert!(dp.stop().iter().all(|r| !r.panicked));
}

// ---------------------------------------------------------------------------
// TRN-46: the sink
// ---------------------------------------------------------------------------

/// What a sink got for one host: the sessions, with the thread that delivered
/// each and whether that thread ran inside a Tokio runtime.
struct HostBox {
    cap: usize,
    /// Reserved or delivered, not yet taken by the consumer.
    used: AtomicUsize,
    got: Mutex<Vec<(DatapathSession, SocketAddr, String, bool)>>,
}

impl HostBox {
    fn new(cap: usize) -> Arc<Self> {
        Arc::new(Self {
            cap,
            used: AtomicUsize::new(0),
            got: Mutex::new(Vec::new()),
        })
    }

    fn delivered(&self) -> usize {
        self.got.lock().unwrap().len()
    }

    /// The consumer takes `n` sessions and makes room for as many.
    fn consume(&self, n: usize) -> Vec<(DatapathSession, SocketAddr)> {
        let mut got = self.got.lock().unwrap();
        let n = n.min(got.len());
        let taken: Vec<_> = got.drain(..n).map(|(s, p, _, _)| (s, p)).collect();
        self.used.fetch_sub(n, Ordering::AcqRel);
        taken
    }
}

/// A sink with one box per server host. A host that has no box is refused.
struct BoxSink {
    hosts: HashMap<IpAddr, Arc<HostBox>>,
}

struct BoxPermit(Arc<HostBox>);

impl AcceptPermit for BoxPermit {
    fn send(self: Box<Self>, session: DatapathSession, peer: SocketAddr) {
        let thread = std::thread::current().name().unwrap_or("").to_owned();
        let runtime = tokio::runtime::Handle::try_current().is_ok();
        self.0
            .got
            .lock()
            .unwrap()
            .push((session, peer, thread, runtime));
    }
}

impl AcceptSink for BoxSink {
    fn reserve(&self, local: SocketAddr, _peer: SocketAddr) -> Reserve {
        let Some(b) = self.hosts.get(&local.ip()) else {
            return Reserve::Refuse;
        };
        let used = b.used.load(Ordering::Acquire);
        if used >= b.cap {
            return Reserve::Full;
        }
        b.used.fetch_add(1, Ordering::AcqRel);
        Reserve::Room(Box::new(BoxPermit(Arc::clone(b))))
    }
}

fn wait_for(what: &str, limit: Duration, mut done: impl FnMut() -> bool) -> Duration {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < limit, "{what}: not done after {limit:?}");
        std::thread::sleep(Duration::from_micros(200));
    }
    began.elapsed()
}

/// (b) Sessions on two lanes reach the sink on the thread of their lane,
/// where no Tokio runtime runs, and the stacks' accept path takes no lock.
#[tokio::test(flavor = "current_thread")]
async fn sessions_on_two_lanes_reach_the_sink_on_the_thread_of_their_lane() {
    let pools = Pools::counts(2, 2, None).unwrap();
    let hosts: Vec<(IpAddr, IpAddr)> = (0..2)
        .map(|i| {
            (
                v4(pools.client.address(i).unwrap()),
                v4(pools.server.address(i).unwrap()),
            )
        })
        .collect();
    let lanes = split_pools(&pools, 2)
        .unwrap()
        .into_iter()
        .map(looped_lane)
        .collect();
    let dp = Datapath::start(lanes, DatapathConfig::default()).unwrap();
    let boxes: Vec<_> = (0..2).map(|_| HostBox::new(16)).collect();
    let sink = BoxSink {
        hosts: hosts
            .iter()
            .zip(&boxes)
            .map(|((_, server), b)| (*server, Arc::clone(b)))
            .collect(),
    };
    let listener = dp.listen_sink(9200, Arc::new(sink)).unwrap();
    assert_eq!(listener.port(), 9200);
    let accept_calls = |dp: &Datapath| -> Vec<u64> {
        dp.stats()
            .iter()
            .map(|s| s.stack.locks.of(LockCaller::Accept).calls)
            .collect()
    };
    let before = accept_calls(&dp);
    let connector = dp.connector();
    let mut clients = Vec::new();
    for (client, server) in &hosts {
        clients.push(
            connector
                .connect(*client, SocketAddr::new(*server, 9200))
                .await
                .unwrap(),
        );
    }
    wait_for("both sessions delivered", Duration::from_secs(5), || {
        boxes.iter().all(|b| b.delivered() == 1)
    });
    for (n, b) in boxes.iter().enumerate() {
        let got = b.got.lock().unwrap();
        let (session, peer, thread, runtime) = &got[0];
        assert_eq!(thread, &format!("fps-dp{n}"), "the lane thread delivered");
        assert!(!runtime, "no Tokio runtime on the lane thread");
        assert_eq!(peer.ip(), hosts[n].0);
        assert_eq!(session.local_addr().unwrap().ip(), hosts[n].1);
        assert_eq!(session.peer_addr().unwrap(), *peer);
    }
    assert_eq!(
        accept_calls(&dp),
        before,
        "no accept task took the lock of a stack"
    );
    let handed: u64 = dp.stats().iter().map(|s| s.server_host.accept_handed).sum();
    assert_eq!(handed, 2);
    // Dropping the listener frees the port on both lanes.
    drop(listener);
    assert!(dp
        .listen_sink(
            9200,
            Arc::new(BoxSink {
                hosts: HashMap::new()
            })
        )
        .is_ok());
    drop(clients);
    assert!(dp.stop().iter().all(|r| !r.panicked));
}

/// (c) Two calls on one lane, one that takes none and one that takes all:
/// every session of the second completes and is delivered while the first
/// holds its 1,024, and the sessions held back arrive in order when room
/// appears.
#[tokio::test(flavor = "current_thread")]
async fn a_host_without_room_does_not_hold_back_another_host_of_its_lane() {
    let pools = Pools::counts(1, 2, None).unwrap();
    let client = v4(pools.client.address(0).unwrap());
    let (slow, fast) = (
        v4(pools.server.address(0).unwrap()),
        v4(pools.server.address(1).unwrap()),
    );
    let dp = Datapath::start(vec![looped_lane(pools)], DatapathConfig::default()).unwrap();
    let (slow_box, fast_box) = (HostBox::new(1024), HostBox::new(usize::MAX));
    let sink = BoxSink {
        hosts: HashMap::from([(slow, Arc::clone(&slow_box)), (fast, Arc::clone(&fast_box))]),
    };
    let _listener = dp.listen_sink(9201, Arc::new(sink)).unwrap();
    let connector = dp.connector();
    let mut slow_clients = Vec::new();
    for _ in 0..1100 {
        slow_clients.push(
            connector
                .connect(client, SocketAddr::new(slow, 9201))
                .await
                .unwrap(),
        );
    }
    let mut fast_clients = Vec::new();
    for _ in 0..200 {
        fast_clients.push(
            connector
                .connect(client, SocketAddr::new(fast, 9201))
                .await
                .unwrap(),
        );
    }
    wait_for("the fast host", Duration::from_secs(10), || {
        fast_box.delivered() == 200
    });
    assert_eq!(slow_box.delivered(), 1024, "the slow host holds 1,024");
    let stats = dp.stats();
    assert_eq!(stats[0].server_host.accept_full, 76, "76 waited, once each");
    let sizes = dp.states()[0].server.sizes;
    assert_eq!(sizes.accept_queued, 76, "the held ones are in the queue");
    assert_eq!(sizes.backlog_pending, 76, "and count in the backlog");
    // Room for 10: the 10 oldest held ones follow the delivered 1,024.
    let _first = slow_box.consume(10);
    wait_for("room is used", Duration::from_secs(5), || {
        slow_box.delivered() == 1024
    });
    let ports: Vec<u16> = slow_box
        .got
        .lock()
        .unwrap()
        .iter()
        .map(|(_, peer, _, _)| peer.port())
        .collect();
    let sent: Vec<u16> = slow_clients
        .iter()
        .map(|c| c.local_addr().unwrap().port())
        .collect();
    assert_eq!(ports, sent[10..1034], "in the order of arrival");
    drop((slow_clients, fast_clients));
    assert!(dp.stop().iter().all(|r| !r.panicked));
}

/// (d) A lane that holds sessions at a full call adds no busy pass while
/// nothing is handed over, and hands the next one over soon after room.
#[tokio::test(flavor = "current_thread")]
async fn a_lane_that_holds_sessions_is_idle_and_hands_over_when_room_appears() {
    let pools = Pools::counts(1, 1, None).unwrap();
    let client = v4(pools.client.address(0).unwrap());
    let server = v4(pools.server.address(0).unwrap());
    let dp = Datapath::start(vec![looped_lane(pools)], DatapathConfig::default()).unwrap();
    let b = HostBox::new(1);
    let sink = BoxSink {
        hosts: HashMap::from([(server, Arc::clone(&b))]),
    };
    let _listener = dp.listen_sink(9202, Arc::new(sink)).unwrap();
    let connector = dp.connector();
    let mut clients = Vec::new();
    for _ in 0..4 {
        clients.push(
            connector
                .connect(client, SocketAddr::new(server, 9202))
                .await
                .unwrap(),
        );
    }
    wait_for("one delivered", Duration::from_secs(5), || {
        b.delivered() == 1
    });
    // Let the handshakes and the last acknowledgments settle.
    std::thread::sleep(Duration::from_millis(100));
    let lane = |dp: &Datapath| dp.stats()[0].lane_loop;
    let before = lane(&dp);
    std::thread::sleep(Duration::from_millis(200));
    let after = lane(&dp);
    assert_eq!(
        after.busy_passes, before.busy_passes,
        "three held sessions add no busy pass"
    );
    assert!(after.sleeps > before.sleeps, "the lane sleeps");
    assert_eq!(dp.states()[0].server.sizes.accept_queued, 3);
    // Room appears: the next one arrives within 10 ms. The lane polls on its
    // own sleep, so the best of three is read against the bound (a loaded
    // machine can delay one thread by more than 10 ms) and each must arrive.
    let mut best = Duration::MAX;
    for n in 2..=4 {
        drop(b.consume(1));
        let took = wait_for("the next session", Duration::from_secs(5), || {
            b.delivered() == 1
        });
        best = best.min(took);
        assert_eq!(
            b.got.lock().unwrap()[0].1.port(),
            clients[n - 1].local_addr().unwrap().port(),
            "in order"
        );
    }
    assert!(best < Duration::from_millis(10), "best {best:?}");
    drop(clients);
    assert!(dp.stop().iter().all(|r| !r.panicked));
}

/// TRN-33 for a sink: dropping the listener frees the port and resets the
/// connections that were not handed over, held ones included. A session that
/// was handed over keeps running.
#[tokio::test(flavor = "current_thread")]
async fn dropping_a_sink_listener_resets_the_connections_that_it_holds() {
    let pools = Pools::counts(1, 1, None).unwrap();
    let client = v4(pools.client.address(0).unwrap());
    let server = v4(pools.server.address(0).unwrap());
    let dp = Datapath::start(vec![looped_lane(pools)], DatapathConfig::default()).unwrap();
    let b = HostBox::new(1);
    let sink = BoxSink {
        hosts: HashMap::from([(server, Arc::clone(&b))]),
    };
    let listener = dp.listen_sink(9203, Arc::new(sink)).unwrap();
    let connector = dp.connector();
    let mut clients = Vec::new();
    for _ in 0..3 {
        clients.push(
            connector
                .connect(client, SocketAddr::new(server, 9203))
                .await
                .unwrap(),
        );
    }
    wait_for("one delivered", Duration::from_secs(5), || {
        b.delivered() == 1
    });
    wait_for("two held", Duration::from_secs(5), || {
        dp.states()[0].server.sizes.accept_queued == 2
    });
    drop(listener);
    let state = dp.states()[0].server.sizes;
    assert_eq!((state.accept_queued, state.backlog_pending), (0, 0));
    // The two held ones were reset, the delivered one was not.
    for held in &mut clients[1..] {
        let mut buf = [0u8; 1];
        let read = tokio::time::timeout(Duration::from_secs(5), held.read(&mut buf))
            .await
            .expect("the reset reaches the client");
        assert!(matches!(read, Err(_) | Ok(0)), "{read:?}");
    }
    let mut delivered = b.consume(1);
    let (server_side, _) = delivered.pop().unwrap();
    let (mut server_side, mut first) = (server_side, clients.remove(0));
    first.write_all(b"x").await.unwrap();
    let mut buf = [0u8; 1];
    server_side.read_exact(&mut buf).await.unwrap();
    assert_eq!(&buf, b"x", "the handed over session keeps running");
    // The port is free again.
    assert!(dp
        .listen_sink(
            9203,
            Arc::new(BoxSink {
                hosts: HashMap::new()
            })
        )
        .is_ok());
    drop((first, server_side, clients));
    assert!(dp.stop().iter().all(|r| !r.panicked));
}

/// A host that the sink refuses is reset by the pass, as a closed port resets
/// it, and the sink keeps nothing.
#[tokio::test(flavor = "current_thread")]
async fn a_host_that_the_sink_refuses_is_reset() {
    let pools = Pools::counts(1, 2, None).unwrap();
    let client = v4(pools.client.address(0).unwrap());
    let (taken, refused) = (
        v4(pools.server.address(0).unwrap()),
        v4(pools.server.address(1).unwrap()),
    );
    let dp = Datapath::start(vec![looped_lane(pools)], DatapathConfig::default()).unwrap();
    let b = HostBox::new(8);
    let sink = BoxSink {
        hosts: HashMap::from([(taken, Arc::clone(&b))]),
    };
    let _listener = dp.listen_sink(9204, Arc::new(sink)).unwrap();
    let connector = dp.connector();
    let mut other = connector
        .connect(client, SocketAddr::new(refused, 9204))
        .await;
    if let Ok(session) = other.as_mut() {
        let mut buf = [0u8; 1];
        let read = tokio::time::timeout(Duration::from_secs(5), session.read(&mut buf))
            .await
            .expect("the reset reaches the client");
        assert!(matches!(read, Err(_) | Ok(0)), "{read:?}");
    }
    let _kept = connector
        .connect(client, SocketAddr::new(taken, 9204))
        .await
        .unwrap();
    wait_for("the other host", Duration::from_secs(5), || {
        b.delivered() == 1
    });
    let state = dp.states()[0].server.sizes;
    assert_eq!((state.accept_queued, state.backlog_pending), (0, 0));
    assert!(dp.stats()[0].server_host.resets_sent >= 1);
    assert!(dp.stop().iter().all(|r| !r.panicked));
}
