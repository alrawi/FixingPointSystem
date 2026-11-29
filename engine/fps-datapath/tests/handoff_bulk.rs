// SPDX-License-Identifier: GPL-3.0-only
//! TRN-39 without KVM and without root: bulk transfers over four lanes and
//! eight receive queues per side while one lane stalls for a few milliseconds
//! at a time (a lane thread that lost its CPU). Every byte is checked, and the
//! frames that the other lanes hand to the stalled lane must not be lost up
//! to the documented burst.

use std::io;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::{spread_pair, SpreadConfig, SpreadQueue};
use fps_backend_afxdp::{FrameIo, KernelCounters, QueueStats};
use fps_datapath::{split_pools, Datapath, DatapathConfig, Lane, LaneStats, RxOnly};
use fps_tcp_own::Pools;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PORT: u16 = 8081;
const LANES: usize = 4;
/// Every case ends within this time or fails with the counters printed.
const DEADLINE: Duration = Duration::from_secs(20);

/// A queue whose receive call sleeps `pause` once every `every`: the lane
/// thread that polls it does not run for that long.
struct Stalling {
    inner: SpreadQueue,
    every: Duration,
    pause: Duration,
    next: Instant,
}

impl FrameIo for Stalling {
    fn queue_id(&self) -> u32 {
        self.inner.queue_id()
    }
    fn max_frame_len(&self) -> usize {
        self.inner.max_frame_len()
    }
    fn recv_batch(&mut self, max: usize, frame: &mut dyn FnMut(&[u8])) -> io::Result<usize> {
        if Instant::now() >= self.next {
            std::thread::sleep(self.pause);
            self.next = Instant::now() + self.every;
        }
        self.inner.recv_batch(max, frame)
    }
    fn send_batch_with(
        &mut self,
        count: usize,
        fill: &mut dyn FnMut(usize, &mut [u8]) -> usize,
    ) -> io::Result<usize> {
        self.inner.send_batch_with(count, fill)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
    fn wait_readable(&mut self, timeout: Duration) -> io::Result<bool> {
        self.inner.wait_readable(timeout)
    }
    fn stats(&self) -> QueueStats {
        self.inner.stats()
    }
    fn kernel_counters(&self) -> Option<KernelCounters> {
        None
    }
}

fn chunk(seed: u8) -> Vec<u8> {
    (0..16_384usize)
        .map(|i| u8::try_from(i % 251).unwrap_or(0) ^ seed)
        .collect()
}

struct Outcome {
    ok: u64,
    failed: u64,
    bad_bytes: u64,
    stats: Vec<LaneStats>,
}

/// `sessions` uploads of `size` bytes, `streams` at a time, over every lane, half of them on lane 0, which stalls.
///
/// With `soft` set the transfers get that long and the case then ends with
/// what is done, however many sessions are still open. Without it every
/// session must finish within [`DEADLINE`], or the case fails with the
/// counters printed.
fn run(
    ring: Option<usize>,
    pause: Duration,
    sessions: u64,
    size: u64,
    streams: usize,
    soft: Option<Duration>,
) -> Outcome {
    let (a, b) = spread_pair(SpreadConfig {
        rx_queues: 8,
        tx_queues: LANES,
        depth: 8192,
        max_frame_len: 1600,
        seed: 0x755,
    });
    let (mut a, mut b) = (a, b);
    let pools = Pools::counts(64, 64, None).unwrap();
    let lane_list: Vec<Lane> = split_pools(&pools, LANES)
        .unwrap()
        .into_iter()
        .enumerate()
        .map(|(n, pools)| {
            let (qa, qb) = (a.queues.remove(0), b.queues.remove(0));
            let (client, server): (Box<dyn FrameIo>, Box<dyn FrameIo>) = if n == 0 {
                let stall = |inner| Stalling {
                    inner,
                    every: Duration::from_millis(25),
                    pause,
                    next: Instant::now() + Duration::from_millis(100),
                };
                (Box::new(stall(qa)), Box::new(stall(qb)))
            } else {
                (Box::new(qa), Box::new(qb))
            };
            Lane {
                client,
                server,
                pools,
            }
        })
        .collect();
    let boxed = |v: Vec<SpreadQueue>| -> Vec<Box<dyn FrameIo>> {
        v.into_iter()
            .map(|q| Box::new(q) as Box<dyn FrameIo>)
            .collect()
    };
    let rx_only = RxOnly {
        client: boxed(std::mem::take(&mut a.rx_only)),
        server: boxed(std::mem::take(&mut b.rx_only)),
    };
    let mut config = DatapathConfig::default();
    if let Some(ring) = ring {
        config.handoff_ring = ring;
    }
    let dp = Datapath::start_on_queues(lane_list, rx_only, config).unwrap();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let (ok, failed, bad) = (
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
                    let mut request = [0u8; 16];
                    if session.read_exact(&mut request).await.is_err() {
                        return;
                    }
                    let size = u64::from_le_bytes(request[8..16].try_into().unwrap());
                    let data = chunk(request[0]);
                    let mut buf = vec![0u8; data.len()];
                    let mut left = size;
                    let mut good = true;
                    while left > 0 {
                        let n = usize::try_from(left.min(data.len() as u64)).unwrap();
                        if session.read_exact(&mut buf[..n]).await.is_err() {
                            return;
                        }
                        good &= buf[..n] == data[..n];
                        left -= n as u64;
                    }
                    let _ = session.write_all(&[u8::from(good)]).await;
                    let mut rest = Vec::new();
                    let _ = session.read_to_end(&mut rest).await;
                });
            }
        });
        let addrs = |s: &fps_tcp_own::HostSlice| -> Vec<IpAddr> {
            (0..s.hosts())
                .filter_map(|i| s.address(i))
                .map(|x| IpAddr::V4(Ipv4Addr::from(x)))
                .collect()
        };
        let (clients, servers) = (addrs(&pools.client), addrs(&pools.server));
        let connector = dp.connector();
        let next = Arc::new(AtomicU64::new(0));
        let finished = runtime.block_on(tokio::time::timeout(soft.unwrap_or(DEADLINE), async {
            let mut workers = Vec::new();
            for _ in 0..streams {
                let (connector, next, ok, failed, bad) = (
                    connector.clone(),
                    Arc::clone(&next),
                    Arc::clone(&ok),
                    Arc::clone(&failed),
                    Arc::clone(&bad),
                );
                let (clients, servers) = (clients.clone(), servers.clone());
                workers.push(tokio::spawn(async move {
                    loop {
                        let n = next.fetch_add(1, Ordering::Relaxed);
                        if n >= sessions {
                            return;
                        }
                        // Half of the sessions run on lane 0, the lane that
                        // stalls, and the rest on the other lanes. A client
                        // host and a server host of the same lane.
                        let lane = if n % 2 == 0 {
                            0
                        } else {
                            1 + usize::try_from(n / 2).unwrap() % (LANES - 1)
                        };
                        let per = clients.len() / LANES;
                        let c = lane * per + usize::try_from(n / 8).unwrap() % per;
                        let sper = servers.len() / LANES;
                        let s = lane * sper + usize::try_from(n / 7).unwrap() % sper;
                        let dst = SocketAddr::new(servers[s], PORT);
                        let Ok(mut session) = connector.connect(clients[c], dst).await else {
                            failed.fetch_add(1, Ordering::Relaxed);
                            continue;
                        };
                        let seed = u8::try_from(n % 200).unwrap() + 1;
                        let mut req = [seed; 16];
                        req[8..16].copy_from_slice(&size.to_le_bytes());
                        let data = chunk(seed);
                        let mut good = session.write_all(&req).await.is_ok();
                        let mut left = size;
                        while good && left > 0 {
                            let m = usize::try_from(left.min(data.len() as u64)).unwrap();
                            good = session.write_all(&data[..m]).await.is_ok();
                            left -= m as u64;
                        }
                        let mut verdict = [0u8; 1];
                        good = good && session.read_exact(&mut verdict).await.is_ok();
                        if !good {
                            failed.fetch_add(1, Ordering::Relaxed);
                        } else if verdict[0] != 1 {
                            bad.fetch_add(1, Ordering::Relaxed);
                        } else {
                            ok.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                }));
            }
            for w in workers {
                w.await.unwrap();
            }
        }));
        if finished.is_err() && soft.is_none() {
            // A hang fails in seconds with the counters, not in 30 minutes.
            let stuck = Outcome {
                ok: ok.load(Ordering::Relaxed),
                failed: failed.load(Ordering::Relaxed),
                bad_bytes: bad.load(Ordering::Relaxed),
                stats: dp.stats(),
            };
            report(&stuck);
            eprintln!("sockets open: {}", dp.sockets_open());
            let (done, failed) = (stuck.ok, stuck.failed);
            // Do not stop the datapath: a wedged lane could block the join.
            std::mem::forget(dp);
            panic!("no progress within {DEADLINE:?}: {done} of {sessions} sessions done, {failed} failed");
        }
    }
    let stats = dp.stop().into_iter().map(|r| r.stats).collect();
    Outcome {
        ok: ok.load(Ordering::Relaxed),
        failed: failed.load(Ordering::Relaxed),
        bad_bytes: bad.load(Ordering::Relaxed),
        stats,
    }
}

fn dropped(o: &Outcome) -> Vec<u64> {
    o.stats
        .iter()
        .map(|s| s.handoff_client.handoff_dropped + s.handoff_server.handoff_dropped)
        .collect()
}

fn report(o: &Outcome) {
    for (n, s) in o.stats.iter().enumerate() {
        eprintln!("lane {n} stack: {:?}", s.stack);
        for (arm, h) in [("client", &s.handoff_client), ("server", &s.handoff_server)] {
            eprintln!(
                "lane {n} {arm}: out={} in={} dropped={} high={:?} by_owner={:?} idle={} age_us={}",
                h.handoff_out,
                h.handoff_in,
                h.handoff_dropped,
                h.ring_high_water,
                h.dropped_by_owner,
                h.dropped_owner_idle,
                h.drop_owner_age_max_us
            );
        }
    }
}

/// The burst that the default handoff absorbs: a lane that does not run for
/// 5 ms while three lanes upload to its hosts at full speed.
#[test]
fn a_stall_within_the_burst_loses_no_frame() {
    let o = run(None, Duration::from_millis(5), 48, 2 << 20, 24, None);
    report(&o);
    assert_eq!((o.ok, o.failed, o.bad_bytes), (48, 0, 0));
    assert_eq!(dropped(&o), vec![0; LANES], "no frame lost");
    assert!(o.stats[0].handoff_server.handoff_in > 0);
}

/// What TRN-39 first claimed for a stall beyond the burst: every transfer
/// still completes, because the stack retransmits. It hangs in about one run
/// in ten until `fps-tcp-own` has a persist timer (bug 764), so it is
/// quarantined by the rule of the Testing page. The pull request of bug 764
/// removes the attribute.
#[test]
#[ignore = "bug 764: fps-tcp-own has no persist timer, so a lost window update leaves a session open for ever"]
fn a_stall_beyond_the_burst_still_completes() {
    let o = run(Some(16), Duration::from_millis(5), 24, 1 << 20, 24, None);
    report(&o);
    assert_eq!((o.ok, o.failed, o.bad_bytes), (24, 0, 0));
}

/// A stall beyond the burst (a ring of 16 frames) is counted and not silent.
///
/// The case does not wait for every transfer to finish. With a ring of 16 the
/// handoff drops a window update now and then, and a sender that sees a zero
/// window with nothing in flight has no persist timer to probe it (bug 764,
/// `fps-tcp-own`), so about one run in ten leaves a session open for good.
/// The case runs the transfers for a fixed time and asserts on the counters
/// and on the bytes that arrived: every session that finished is right, none
/// failed, and every drop is counted and charged to an owner lane.
#[test]
fn a_stall_beyond_the_burst_is_counted() {
    let o = run(
        Some(16),
        Duration::from_millis(5),
        24,
        1 << 20,
        24,
        Some(Duration::from_secs(4)),
    );
    report(&o);
    eprintln!("sessions finished: {} of 24", o.ok);
    assert!(o.ok > 0, "no transfer finished within the window");
    assert_eq!((o.failed, o.bad_bytes), (0, 0));
    assert!(dropped(&o).iter().sum::<u64>() > 0, "the drops are counted");
    let by_owner: u64 = o
        .stats
        .iter()
        .flat_map(|s| [&s.handoff_client, &s.handoff_server])
        .flat_map(|h| h.dropped_by_owner.iter().map(|(_, n)| *n))
        .sum();
    assert_eq!(by_owner, dropped(&o).iter().sum::<u64>());
}
