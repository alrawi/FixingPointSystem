// SPDX-License-Identifier: GPL-3.0-only
//! TRN-38 (bug 746) without KVM and without root: lanes over an in memory
//! port whose device chooses the receive queue of each frame from a hash, with
//! more receive queues than lanes, as virtio_net does after an XDP program
//! attaches.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

use fps_backend_afxdp::memory::{spread_pair, SpreadConfig};
use fps_backend_afxdp::FrameIo;
use fps_datapath::{split_pools, Datapath, DatapathConfig, DatapathError, Lane, LaneStats, RxOnly};
use fps_tcp_own::Pools;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PORT: u16 = 8080;
const REQUEST: usize = 64;
const ANSWER: usize = 1500;

fn answer(seed: u8) -> Vec<u8> {
    (0..ANSWER)
        .map(|i| u8::try_from(i % 251).unwrap_or(0) ^ seed)
        .collect()
}

struct Outcome {
    ok: u64,
    timeouts: u64,
    other_failures: u64,
    bad_bytes: u64,
    stats: Vec<LaneStats>,
    spread: Vec<u64>,
}

fn run(lanes: usize, rx: usize, handoff: bool, sessions: u64) -> Outcome {
    let (a, b) = spread_pair(SpreadConfig {
        rx_queues: rx,
        tx_queues: lanes,
        depth: 4096,
        max_frame_len: 1600,
        seed: 0x746,
    });
    let spread = Arc::clone(&b.counters);
    let (mut a, mut b) = (a, b);
    let pools = Pools::counts(64, 64, None).unwrap();
    let slices = split_pools(&pools, lanes).unwrap();
    let lane_list: Vec<Lane> = slices
        .into_iter()
        .map(|pools| Lane {
            client: Box::new(a.queues.remove(0)),
            server: Box::new(b.queues.remove(0)),
            pools,
        })
        .collect();
    let boxed = |v: Vec<fps_backend_afxdp::memory::SpreadQueue>| -> Vec<Box<dyn FrameIo>> {
        v.into_iter()
            .map(|q| Box::new(q) as Box<dyn FrameIo>)
            .collect()
    };
    let rx_only = RxOnly {
        client: boxed(std::mem::take(&mut a.rx_only)),
        server: boxed(std::mem::take(&mut b.rx_only)),
    };
    let config = DatapathConfig {
        handoff,
        connect_timeout: Duration::from_millis(400),
        ..DatapathConfig::default()
    };
    let dp = Datapath::start_on_queues(lane_list, rx_only, config).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let (ok, timeouts, other, bad) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
    );
    {
        let _guard = runtime.enter();
        let mut listener = dp.listen(PORT).unwrap();
        runtime.spawn(async move {
            while let Ok((mut session, _)) = listener.accept().await {
                tokio::spawn(async move {
                    let mut request = [0u8; REQUEST];
                    if session.read_exact(&mut request).await.is_err() {
                        return;
                    }
                    let _ = session.write_all(&answer(request[0])).await;
                    let mut rest = Vec::new();
                    let _ = session.read_to_end(&mut rest).await;
                });
            }
        });
        let clients: Vec<IpAddr> = (0..pools.client.hosts())
            .filter_map(|i| pools.client.address(i))
            .map(|a| IpAddr::V4(Ipv4Addr::from(a)))
            .collect();
        let servers: Vec<IpAddr> = (0..pools.server.hosts())
            .filter_map(|i| pools.server.address(i))
            .map(|a| IpAddr::V4(Ipv4Addr::from(a)))
            .collect();
        let connector = dp.connector();
        let next = Arc::new(AtomicU64::new(0));
        runtime.block_on(async {
            let mut workers = Vec::new();
            for _ in 0..64 {
                let (connector, next, ok, timeouts, other, bad) = (
                    connector.clone(),
                    Arc::clone(&next),
                    Arc::clone(&ok),
                    Arc::clone(&timeouts),
                    Arc::clone(&other),
                    Arc::clone(&bad),
                );
                let (clients, servers) = (clients.clone(), servers.clone());
                workers.push(tokio::spawn(async move {
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if n >= sessions {
                            return;
                        }
                        // A client host and the server host of its own lane.
                        let c = usize::try_from(n % clients.len() as u64).unwrap();
                        let lane_hosts = clients.len() / lanes;
                        let lane = c / lane_hosts;
                        let s = lane * (servers.len() / lanes)
                            + usize::try_from(n / 7).unwrap() % (servers.len() / lanes);
                        let dst = SocketAddr::new(servers[s], PORT);
                        match connector.connect(clients[c], dst).await {
                            Ok(mut session) => {
                                let seed = u8::try_from(n % 200).unwrap() + 1;
                                let mut got = vec![0u8; ANSWER];
                                let fine = session.write_all(&[seed; REQUEST]).await.is_ok()
                                    && session.read_exact(&mut got).await.is_ok();
                                if fine && got == answer(seed) {
                                    ok.fetch_add(1, Ordering::Relaxed);
                                } else if fine {
                                    bad.fetch_add(1, Ordering::Relaxed);
                                } else {
                                    other.fetch_add(1, Ordering::Relaxed);
                                }
                            }
                            Err(DatapathError::ConnectTimeout { .. }) => {
                                timeouts.fetch_add(1, Ordering::Relaxed);
                            }
                            Err(_) => {
                                other.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                    }
                }));
            }
            for w in workers {
                w.await.unwrap();
            }
        });
    }
    let stats = dp.stats();
    drop(dp.stop());
    Outcome {
        ok: ok.load(Ordering::Relaxed),
        timeouts: timeouts.load(Ordering::Relaxed),
        other_failures: other.load(Ordering::Relaxed),
        bad_bytes: bad.load(Ordering::Relaxed),
        stats,
        spread: spread.delivered(),
    }
}

#[test]
fn without_the_handoff_most_sessions_time_out() {
    let o = run(4, 8, false, 400);
    eprintln!(
        "off: ok={} timeouts={} spread={:?}",
        o.ok, o.timeouts, o.spread
    );
    assert!(o.timeouts > 200, "ok={} timeouts={}", o.ok, o.timeouts);
    assert!(o.spread.iter().filter(|n| **n > 0).count() > 4);
}

#[test]
fn with_the_handoff_four_lanes_over_eight_queues_complete_every_session() {
    let o = run(4, 8, true, 400);
    eprintln!("on: ok={} spread={:?}", o.ok, o.spread);
    assert_eq!(o.ok, 400);
    assert_eq!((o.timeouts, o.other_failures, o.bad_bytes), (0, 0, 0));
    for (n, s) in o.stats.iter().enumerate() {
        for h in [&s.handoff_client, &s.handoff_server] {
            assert!(h.handoff_in > 0, "lane {n}: {h:?}");
            assert_eq!(h.handoff_dropped, 0, "lane {n}: {h:?}");
        }
    }
    assert!(o.stats.iter().any(|s| s.handoff_client.rx_only_frames > 0));
    let queues = &o.stats[0].handoff_client.rx_by_queue;
    assert_eq!(
        queues.len(),
        2,
        "the lane queue and one receive only queue: {queues:?}"
    );
}

#[test]
fn one_lane_over_nine_queues_completes_every_session() {
    let o = run(1, 9, true, 400);
    assert_eq!(o.ok, 400);
    assert_eq!((o.timeouts, o.other_failures, o.bad_bytes), (0, 0, 0));
    let h = &o.stats[0].handoff_server;
    assert!(h.rx_only_frames > 0, "{h:?}");
    assert_eq!(h.handoff_out + h.handoff_dropped, 0, "{h:?}");
}
