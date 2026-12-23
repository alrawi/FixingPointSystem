// SPDX-License-Identifier: GPL-3.0-only
//! The datapath as the `Transport` of the workers, on in memory links (AGT-25).
//!
//! No root and no device are needed: the datapath runs the own stack over
//! `fps_backend_afxdp::memory::frame_pair`, whose two ends are its client arm
//! and its server arm, and the hosts are the pools of `Pools::counts`. The
//! tests check what the agent relies on when several server workers listen on
//! one port: one datapath listener per port, sessions sorted to the call
//! whose host they reached, and a port that stays open between two waiters.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::Arc;
use std::time::Duration;

use fps_agent::transport::DatapathTransport;
use fps_backend_afxdp::memory::frame_pair;
use fps_datapath::{Datapath, DatapathConfig, Lane};
use fps_io::{DatagramIo, DatagramIoExt};
use fps_runtime::transport::Transport;
use fps_tcp_own::Pools;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

struct Rig {
    transport: DatapathTransport,
    datapath: Arc<Datapath>,
    clients: Vec<IpAddr>,
    servers: Vec<IpAddr>,
}

fn rig() -> Rig {
    let pools = Pools::counts(4, 4, None).expect("pools");
    let ip = |a: Option<u32>| IpAddr::V4(Ipv4Addr::from(a.expect("a host")));
    let clients = (0..4).map(|i| ip(pools.client.address(i))).collect();
    let servers = (0..4).map(|i| ip(pools.server.address(i))).collect();
    let (client, server) = frame_pair(512, 1600);
    let lane = Lane {
        client: Box::new(client),
        server: Box::new(server),
        pools,
    };
    let datapath = Arc::new(Datapath::start(vec![lane], DatapathConfig::default()).expect("start"));
    let transport = DatapathTransport::new(Arc::clone(&datapath)).expect("transport");
    Rig {
        transport,
        datapath,
        clients,
        servers,
    }
}

fn at(ip: IpAddr, port: u16) -> SocketAddr {
    SocketAddr::new(ip, port)
}

async fn within<T>(what: &str, f: impl std::future::Future<Output = T>) -> T {
    tokio::time::timeout(Duration::from_secs(5), f)
        .await
        .unwrap_or_else(|_| panic!("{what} took longer than 5 seconds"))
}

#[tokio::test(flavor = "current_thread")]
async fn two_workers_listen_on_one_port_and_each_gets_the_sessions_of_its_hosts() {
    let r = rig();
    let t = &r.transport;
    // Two server workers with one host each, on one port, as the agent starts
    // them for two plan workers.
    let mut first = t.listen(&[at(r.servers[0], 8080)]).expect("first listen");
    let mut second = t.listen(&[at(r.servers[1], 8080)]).expect("second listen");
    assert_eq!(first.local_addrs(), vec![at(r.servers[0], 8080)]);
    assert_eq!(t.open_ports(), (1, 0), "one datapath listener for the port");

    // Client 0 dials the host of the second worker, client 1 the first.
    let (a, b) = tokio::join!(
        t.connect(r.clients[0], at(r.servers[1], 8080)),
        t.connect(r.clients[1], at(r.servers[0], 8080)),
    );
    let (mut a, mut b) = (a.expect("connect a"), b.expect("connect b"));
    assert_eq!(a.local_addr().map(|l| l.ip()), Some(r.clients[0]));
    assert_eq!(b.peer_addr(), Some(at(r.servers[0], 8080)));

    let on_second = within("second accept", second.accept())
        .await
        .expect("accept");
    let on_first = within("first accept", first.accept())
        .await
        .expect("accept");
    assert_eq!(on_second.local_addr(), Some(at(r.servers[1], 8080)));
    assert_eq!(on_second.peer_addr().map(|p| p.ip()), Some(r.clients[0]));
    assert_eq!(on_first.local_addr(), Some(at(r.servers[0], 8080)));
    assert_eq!(on_first.peer_addr().map(|p| p.ip()), Some(r.clients[1]));

    // The sessions carry bytes both ways.
    let (mut on_first, mut on_second) = (on_first, on_second);
    a.write_all(b"to second").await.expect("write");
    b.write_all(b"to first").await.expect("write");
    let mut buf = [0u8; 9];
    within("read", on_second.read_exact(&mut buf))
        .await
        .expect("read");
    assert_eq!(&buf, b"to second");
    let mut buf = [0u8; 8];
    within("read", on_first.read_exact(&mut buf))
        .await
        .expect("read");
    assert_eq!(&buf, b"to first");
    on_first.write_all(b"pong").await.expect("write");
    let mut buf = [0u8; 4];
    within("read", b.read_exact(&mut buf)).await.expect("read");
    assert_eq!(&buf, b"pong");

    // Nothing reached the other call.
    assert!(
        tokio::time::timeout(Duration::from_millis(100), first.accept())
            .await
            .is_err()
    );
    drop((first, second, a, b, on_first, on_second));
    r.transport.shutdown();
}

#[tokio::test(flavor = "current_thread")]
async fn a_call_for_several_hosts_takes_the_sessions_of_all_of_them() {
    let r = rig();
    let t = &r.transport;
    let mut listener = t
        .listen(&[at(r.servers[2], 9000), at(r.servers[3], 9000)])
        .expect("listen");
    for (i, host) in [r.servers[3], r.servers[2]].into_iter().enumerate() {
        let _client = t
            .connect(r.clients[i], at(host, 9000))
            .await
            .expect("connect");
        let s = within("accept", listener.accept()).await.expect("accept");
        assert_eq!(s.local_addr(), Some(at(host, 9000)));
    }
    r.transport.shutdown();
}

/// Bug #688: a client that dials before the server side of its flow listens
/// meets an open port with no call for its host. The session waits for the call
/// and is not reset.
#[tokio::test(flavor = "current_thread")]
async fn a_session_that_arrives_before_its_call_goes_to_the_call_that_comes_next() {
    let r = rig();
    let t = &r.transport;
    let _first = t.listen(&[at(r.servers[0], 8080)]).expect("listen");
    let mut client = t
        .connect(r.clients[0], at(r.servers[1], 8080))
        .await
        .expect("connect before the call");
    let mut late = t.listen(&[at(r.servers[1], 8080)]).expect("late listen");
    let mut server = within("accept", late.accept()).await.expect("accept");
    client.write_all(b"ping").await.expect("write");
    let mut buf = [0u8; 4];
    within("read", server.read_exact(&mut buf))
        .await
        .expect("read");
    assert_eq!(&buf, b"ping");
    r.transport.shutdown();
}

/// Bug #689: the churned children of `strike/conn_churn` dial port 8082 before
/// any spawned server flow has called `listen` there, and the stack refused the
/// first of them. The agent now starts the hub of the spawned flows' ports
/// first (`prelisten_tcp`), so the connect succeeds and the session waits for
/// its call.
#[tokio::test(flavor = "current_thread")]
async fn a_port_that_is_listened_on_ahead_accepts_a_dial_that_comes_before_any_call() {
    let r = rig();
    let t = &r.transport;
    // Without the prelisten the connect is refused: no listener holds 8082.
    let refused = t.connect(r.clients[0], at(r.servers[0], 8082)).await;
    assert!(refused.is_err(), "no listener: the connect is refused");
    t.prelisten_tcp(&[8082]).expect("prelisten");
    t.prelisten_tcp(&[8082]).expect("twice is fine");
    let mut client = t
        .connect(r.clients[0], at(r.servers[0], 8082))
        .await
        .expect("connect before any call");
    let mut call = t.listen(&[at(r.servers[0], 8082)]).expect("listen");
    let mut server = within("accept", call.accept()).await.expect("accept");
    client.write_all(b"ping").await.expect("write");
    let mut buf = [0u8; 4];
    within("read", server.read_exact(&mut buf))
        .await
        .expect("read");
    assert_eq!(&buf, b"ping");
    r.transport.shutdown();
}

/// The shape of `dns/tcp_fallback` 100 times: a client dials right after the
/// previous leg ended, and the server side of the flow binds a moment later.
#[tokio::test(flavor = "current_thread")]
async fn a_hundred_flows_that_dial_before_their_call_all_complete() {
    let r = rig();
    let t = &r.transport;
    let _port = t.listen(&[at(r.servers[0], 53)]).expect("listen");
    for i in 0..100u16 {
        let mut client = t
            .connect(r.clients[0], at(r.servers[1], 53))
            .await
            .unwrap_or_else(|e| panic!("flow {i}: {e}"));
        tokio::task::yield_now().await;
        let mut call = t.listen(&[at(r.servers[1], 53)]).expect("listen");
        let mut server = within("accept", call.accept())
            .await
            .unwrap_or_else(|e| panic!("flow {i}: {e}"));
        client.write_all(b"q").await.expect("write");
        let mut buf = [0u8; 1];
        within("read", server.read_exact(&mut buf))
            .await
            .unwrap_or_else(|e| panic!("flow {i}: {e}"));
        server.write_all(b"a").await.expect("answer");
        within("read", client.read_exact(&mut buf))
            .await
            .unwrap_or_else(|e| panic!("flow {i}: {e}"));
        assert_eq!(&buf, b"a");
    }
    r.transport.shutdown();
}

/// Bug #807: the data ports of an instance drop their listener when no
/// instance waits, and the lane may have queued more sessions for it by then.
/// The next call for the host gets them.
#[tokio::test(flavor = "current_thread")]
async fn a_session_that_is_queued_for_a_dropped_call_goes_to_the_next_call() {
    let r = rig();
    let t = &r.transport;
    let at_server = at(r.servers[0], 8082);
    let mut first = t.listen(&[at_server]).expect("listen");
    let one = within("first connect", t.connect(r.clients[0], at_server))
        .await
        .expect("connect");
    let two = within("second connect", t.connect(r.clients[1], at_server))
        .await
        .expect("connect");
    // Both are in the queue of the call before it takes one.
    within("both to arrive", async {
        while t.take_hub_figures().routed < 2 {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    })
    .await;
    let taken = within("first accept", first.accept())
        .await
        .expect("accept");
    assert_eq!(taken.peer_addr(), one.local_addr());
    drop(first);
    let mut next = t.listen(&[at_server]).expect("listen again");
    let left = within("second accept", next.accept())
        .await
        .expect("accept");
    assert_eq!(left.peer_addr(), two.local_addr());
    let (mut two, mut left) = (two, left);
    two.write_all(b"ping").await.expect("write");
    let mut buf = [0u8; 4];
    within("read", left.read_exact(&mut buf))
        .await
        .expect("read");
    assert_eq!(&buf, b"ping");
    r.transport.shutdown();
}

/// What the kernel backend does with the same two calls, which the runs of
/// Linux show and this crate does not change (bug #807): a connection that
/// waits in the backlog of a listener is reset when the listener closes, and
/// the next listener does not get it. It pins a loss that bug #914 removes;
/// that fix inverts this test. The pick of a free port (bind, release, listen)
/// can race with another process.
#[tokio::test(flavor = "current_thread")]
async fn the_kernel_resets_a_connection_in_the_backlog_of_a_closed_listener() {
    let t = fps_runtime::KernelTransport::default();
    let loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
    // A port that is free now; the listener below takes it by number.
    let port = std::net::TcpListener::bind((loopback, 0))
        .expect("a free port")
        .local_addr()
        .expect("an address");
    let mut first = t.listen(&[port]).expect("listen");
    let mut one = std::net::TcpStream::connect(port).expect("connect");
    let mut two = std::net::TcpStream::connect(port).expect("connect");
    let taken = within("first accept", first.accept())
        .await
        .expect("accept");
    assert_eq!(taken.peer_addr(), Some(one.local_addr().expect("address")));
    drop(first);
    let mut next = t.listen(&[port]).expect("listen again");
    assert!(
        tokio::time::timeout(Duration::from_millis(200), next.accept())
            .await
            .is_err(),
        "the second connection is gone"
    );
    two.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    let e = std::io::Read::read(&mut two, &mut [0u8; 1]).expect_err("a reset");
    assert_eq!(e.kind(), io::ErrorKind::ConnectionReset);
    std::io::Write::write_all(&mut one, b"x").expect("the taken one is open");
}

#[tokio::test(flavor = "current_thread")]
async fn a_session_for_a_host_that_nobody_listens_for_is_reset() {
    let r = rig();
    let t = &r.transport;
    let _first = t.listen(&[at(r.servers[0], 8080)]).expect("listen");
    // The stack finishes the handshake of the port, and the hub then refuses
    // the session, because no call holds its host. The reset can reach the
    // client before it saw the handshake end, so the connect fails, or after,
    // so the first read does.
    match t.connect(r.clients[0], at(r.servers[1], 8080)).await {
        Err(e) => assert_eq!(e.kind(), io::ErrorKind::ConnectionReset, "{e}"),
        Ok(mut client) => {
            let mut buf = [0u8; 1];
            let read = within("read", client.read(&mut buf)).await;
            assert!(
                matches!(read, Err(_) | Ok(0)),
                "the session is reset, got {read:?}"
            );
        }
    }
    r.transport.shutdown();
}

#[tokio::test(flavor = "current_thread")]
async fn a_host_cannot_be_listened_on_twice_and_a_port_stays_open_for_the_next_waiter() {
    let r = rig();
    let t = &r.transport;
    let first = t.listen(&[at(r.servers[0], 8080)]).expect("listen");
    let e = t
        .listen(&[at(r.servers[1], 8080), at(r.servers[0], 8080)])
        .err()
        .expect("a second call for the same host");
    assert_eq!(e.kind(), io::ErrorKind::AddrInUse);
    // The failed call took no host.
    let second = t.listen(&[at(r.servers[1], 8080)]).expect("listen");
    drop((first, second));
    // The last waiter left. A later waiter binds the port again at once, which
    // a second `Datapath::listen` of the port would refuse.
    let mut again = t.listen(&[at(r.servers[0], 8080)]).expect("listen again");
    assert_eq!(t.open_ports(), (1, 0));
    let _client = t
        .connect(r.clients[0], at(r.servers[0], 8080))
        .await
        .expect("connect");
    within("accept", again.accept()).await.expect("accept");
    r.transport.shutdown();
}

#[tokio::test(flavor = "current_thread")]
async fn a_listen_on_port_zero_gets_a_port_that_closes_with_its_call() {
    let r = rig();
    let t = &r.transport;
    let mut listener = t.listen(&[at(r.servers[0], 0)]).expect("listen");
    let bound = listener.local_addrs();
    assert_eq!(bound.len(), 1);
    assert_eq!(bound[0].ip(), r.servers[0]);
    assert_ne!(bound[0].port(), 0, "the transport chose a port");
    assert_eq!(t.open_ports(), (1, 0));

    let _client = t.connect(r.clients[0], bound[0]).await.expect("connect");
    let s = within("accept", listener.accept()).await.expect("accept");
    assert_eq!(s.local_addr(), Some(bound[0]));

    // Two calls with port 0 never share a port.
    let other = t.listen(&[at(r.servers[0], 0)]).expect("listen");
    assert_ne!(other.local_addrs()[0].port(), bound[0].port());
    assert_eq!(t.open_ports(), (2, 0));
    drop((listener, other));
    assert_eq!(t.open_ports(), (0, 0), "a port of our choice closes");
    r.transport.shutdown();
}

#[tokio::test(flavor = "current_thread")]
async fn udp_sessions_are_sorted_to_the_call_of_their_host() {
    let r = rig();
    let t = &r.transport;
    let mut first = t
        .listen_datagram(&[at(r.servers[0], 5300)])
        .expect("first listen");
    let mut second = t
        .listen_datagram(&[at(r.servers[1], 5300)])
        .expect("second listen");
    assert_eq!(t.open_ports(), (0, 1), "one datapath listener for the port");

    let mut client = t
        .connect_datagram(r.clients[2], at(r.servers[1], 5300))
        .expect("connect");
    assert_eq!(client.local_addr().ip(), r.clients[2]);
    assert_eq!(client.peer_addr(), at(r.servers[1], 5300));
    client.send_datagram(b"query").await.expect("send");

    let mut session = within("accept", second.accept()).await.expect("accept");
    assert_eq!(session.local_addr(), at(r.servers[1], 5300));
    assert_eq!(session.peer_addr(), client.local_addr());
    let mut buf = [0u8; 64];
    let n = within("recv", session.recv_datagram(&mut buf))
        .await
        .expect("recv");
    assert_eq!(&buf[..n], b"query");
    session.send_datagram(b"answer").await.expect("send");
    let n = within("recv", client.recv_datagram(&mut buf))
        .await
        .expect("recv");
    assert_eq!(&buf[..n], b"answer");
    assert!(
        tokio::time::timeout(Duration::from_millis(100), first.accept())
            .await
            .is_err(),
        "the other call saw nothing"
    );

    // A datagram for a host that nobody listens for is dropped, and the port
    // stays served.
    let mut stray = t
        .connect_datagram(r.clients[0], at(r.servers[3], 5300))
        .expect("connect");
    stray.send_datagram(b"stray").await.expect("send");
    stray.close();
    let mut again = t
        .connect_datagram(r.clients[0], at(r.servers[0], 5300))
        .expect("connect");
    again.send_datagram(b"next").await.expect("send");
    let s = within("accept", first.accept()).await.expect("accept");
    assert_eq!(s.local_addr(), at(r.servers[0], 5300));
    r.transport.shutdown();
}

#[tokio::test(flavor = "current_thread")]
async fn shutdown_ends_the_listeners_and_refuses_new_ones() {
    let r = rig();
    let t = &r.transport;
    let mut listener = t.listen(&[at(r.servers[0], 8080)]).expect("listen");
    let mut udp = t
        .listen_datagram(&[at(r.servers[0], 5300)])
        .expect("listen");
    r.transport.shutdown();
    let e = within("accept", listener.accept())
        .await
        .expect_err("an error");
    assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
    let e = within("accept", udp.accept()).await.expect_err("an error");
    assert_eq!(e.kind(), io::ErrorKind::BrokenPipe);
    let e = t.listen(&[at(r.servers[1], 80)]).err().expect("refused");
    assert_eq!(e.kind(), io::ErrorKind::ConnectionAborted);
    r.transport.shutdown();
    drop((listener, udp));
    // The datapath is still ours to stop: the transport let go of it.
    let reports = Arc::try_unwrap(r.datapath).expect("no other handle").stop();
    assert!(reports.iter().all(|l| !l.panicked));
}

#[tokio::test(flavor = "current_thread")]
async fn a_call_must_name_one_port_and_at_least_one_address() {
    let r = rig();
    let t = &r.transport;
    let e = t.listen(&[]).err().expect("refused");
    assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
    let e = t
        .listen(&[at(r.servers[0], 80), at(r.servers[1], 81)])
        .err()
        .expect("refused");
    assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
    // A source that is not a client host of the datapath is an input error.
    let e = t
        .connect(
            IpAddr::V4(Ipv4Addr::new(192, 0, 2, 1)),
            at(r.servers[0], 80),
        )
        .await
        .expect_err("refused");
    assert_eq!(e.kind(), io::ErrorKind::InvalidInput);
    r.transport.shutdown();
}

/// TRN-46 (e): a server call that stalls for 200 ms under a rate that fills
/// its queue (1,024 sessions) loses no session. The sessions that the queue
/// has no room for wait in the accept queue of their lane, the stack's
/// backlog holds them, and they reach the call when it takes sessions again.
/// On the hub that reset them (bug #840) the sessions past the 1,024th failed.
#[tokio::test(flavor = "current_thread")]
async fn a_call_that_stalls_for_200_ms_under_a_full_queue_loses_no_session() {
    tokio::task::LocalSet::new()
        .run_until(a_stalled_call_loses_no_session())
        .await;
}

async fn a_stalled_call_loses_no_session() {
    const SESSIONS: usize = 2_500;
    let r = rig();
    let t = &r.transport;
    let mut call = t.listen(&[at(r.servers[0], 8090)]).expect("listen");
    // The clients dial at once, so the call's queue fills while it takes none.
    let mut dials = Vec::new();
    for i in 0..SESSIONS {
        let (t, source) = (t.clone(), r.clients[i % r.clients.len()]);
        let to = at(r.servers[0], 8090);
        dials.push(tokio::task::spawn_local(async move {
            t.connect(source, to).await
        }));
    }
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mut clients = Vec::new();
    let mut failed_connects = 0;
    for d in dials {
        match within("connect", d).await.expect("the task") {
            Ok(c) => clients.push(c),
            Err(_) => failed_connects += 1,
        }
    }
    assert_eq!(failed_connects, 0, "no connect failed");
    // The call takes sessions again: all of them arrive, and each carries a byte.
    let mut servers = Vec::new();
    for n in 0..SESSIONS {
        let s = within("accept", call.accept())
            .await
            .unwrap_or_else(|e| panic!("accept {n}: {e}"));
        servers.push(s);
    }
    let mut failed = 0;
    for (n, (c, s)) in clients.iter_mut().zip(servers.iter_mut()).enumerate() {
        let mut buf = [0u8; 1];
        let ok = async {
            c.write_all(&[7]).await?;
            s.read_exact(&mut buf).await
        };
        match within("one byte", ok).await {
            Ok(_) if buf == [7] => {}
            other => {
                failed += 1;
                eprintln!("session {n}: {other:?}");
            }
        }
    }
    assert_eq!(failed, 0, "no session failed");
    let hub = t.take_hub_figures();
    assert_eq!(hub.reset_queue_full, 0, "{hub:?}");
    assert_eq!(hub.reset_no_call, 0, "{hub:?}");
    assert_eq!(hub.routed, SESSIONS as u64, "{hub:?}");
    let lanes = r.datapath.stats();
    let full: u64 = lanes.iter().map(|l| l.server_host.accept_full).sum();
    let handed: u64 = lanes.iter().map(|l| l.server_host.accept_handed).sum();
    assert!(
        full >= (SESSIONS - 1024) as u64,
        "the queue was full: {full}"
    );
    assert_eq!(handed, SESSIONS as u64);
    assert_eq!(
        lanes.iter().map(|l| l.server_host.resets_sent).sum::<u64>(),
        0,
        "the stack reset nothing"
    );
    drop((clients, servers, call));
    r.transport.shutdown();
}
