// SPDX-License-Identifier: GPL-3.0-only
//! A probe of the threaded datapath on in memory links (TRN-41): lane threads
//! with the wall clock, a multi thread runtime for the sessions, and one hub
//! thread that accepts and routes, as the agent does. It prints a line per
//! second with the completed rate and the contention of the stack lock. It is
//! ignored because its rate depends on the machine; run it with `--release
//! --nocapture` and RATE, SECS, LANES in the environment.

use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::frame_pair;
use fps_datapath::{split_pools, Datapath, DatapathConfig, Lane};
use fps_tcp_own::Pools;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn env(name: &str, default: u64) -> u64 {
    std::env::var(name)
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

#[test]
#[ignore = "a probe"]
fn probe() {
    let rate = env("RATE", 20_000);
    let secs = env("SECS", 30);
    let lanes_n = env("LANES", 2) as usize;
    let pools = Pools::sized(
        "16.0.0.0/20",
        256 * lanes_n as u32,
        "48.0.0.0/24",
        lanes_n as u32,
        None,
    )
    .unwrap();
    let lanes: Vec<Lane> = split_pools(&pools, lanes_n)
        .unwrap()
        .into_iter()
        .map(|p| {
            let (client, server) = frame_pair(4096, 1600);
            Lane {
                client: Box::new(client),
                server: Box::new(server),
                pools: p,
            }
        })
        .collect();
    let slices = split_pools(&pools, lanes_n).unwrap();
    // SPIN and SLEEP_US set the idle policy of the lane threads (TRN-41
    // round 2): the empty passes that a lane spins before it sleeps.
    let config = DatapathConfig {
        spin_passes: u32::try_from(env("SPIN", 256)).unwrap_or(256),
        idle_sleep: Duration::from_micros(env("SLEEP_US", 30)),
        ..DatapathConfig::default()
    };
    let dp = Datapath::start(lanes, config).unwrap();
    let hub = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    // One runtime per worker thread, as the agent runs its workers.
    let worker_handles: Vec<tokio::runtime::Handle> = (0..env("WORKERS", 2))
        .map(|_| {
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let rt = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                tx.send(rt.handle().clone()).unwrap();
                rt.block_on(std::future::pending::<()>());
            });
            rx.recv().unwrap()
        })
        .collect();
    let done = Arc::new(AtomicU64::new(0));
    let failed = Arc::new(AtomicU64::new(0));
    // The hub: accepts on every lane and hands sessions to the workers.
    let handles = worker_handles.clone();
    let mut listener = {
        let _g = hub.enter();
        dp.listen(9102).unwrap()
    };
    hub.spawn(async move {
        let mut n = 0usize;
        while let Ok((mut s, _)) = listener.accept().await {
            n += 1;
            handles[n % handles.len()].spawn(async move {
                let mut b = [0u8; 64];
                if s.read_exact(&mut b).await.is_ok() {
                    let _ = s.write_all(&b).await;
                    let _ = s.shutdown().await;
                }
            });
        }
    });
    let hub_thread = std::thread::spawn(move || {
        hub.block_on(std::future::pending::<()>());
    });
    let connector = dp.connector();
    let sources: Vec<(IpAddr, IpAddr)> = slices
        .iter()
        .flat_map(|p| {
            let dst = p.server.ip(0).unwrap();
            (0..p.client.hosts()).map(move |i| (p.client.ip(i).unwrap(), dst))
        })
        .collect();
    let monitor = dp.monitor();
    let begin = Instant::now();
    let mut owed = 0.0f64;
    let mut next = 0usize;
    let mut last = (0u64, 0u64, 0u64, 0u64);
    let mut started = 0u64;
    let mut tick = Instant::now();
    for sec in 0..secs {
        while begin.elapsed() < Duration::from_secs(sec + 1) {
            let dt = tick.elapsed().as_secs_f64();
            tick = Instant::now();
            owed += rate as f64 * dt;
            while owed >= 1.0 {
                owed -= 1.0;
                let (src, dst) = sources[next % sources.len()];
                next += 1;
                started += 1;
                let (c, done, failed) = (connector.clone(), done.clone(), failed.clone());
                worker_handles[next % worker_handles.len()].spawn(async move {
                    let r = async {
                        let mut s = c
                            .connect(src, SocketAddr::new(dst, 9102))
                            .await
                            .map_err(|_| ())?;
                        s.write_all(&[7u8; 64]).await.map_err(|_| ())?;
                        let mut b = [0u8; 64];
                        s.read_exact(&mut b).await.map_err(|_| ())?;
                        s.shutdown().await.map_err(|_| ())?;
                        Ok::<_, ()>(())
                    }
                    .await;
                    if r.is_ok() {
                        done.fetch_add(1, Ordering::Relaxed);
                    } else {
                        failed.fetch_add(1, Ordering::Relaxed);
                    }
                });
            }
            std::thread::sleep(Duration::from_micros(200));
        }
        let st = monitor.stats();
        let (cont, wait, wmax) = st.iter().fold((0, 0, 0), |a, s| {
            (
                a.0 + s.stack.lock_contended,
                a.1 + s.stack.lock_wait_ns,
                a.2.max(s.stack.lock_wait_max_ns),
            )
        });
        let busy: u64 = st.iter().map(|s| s.lane_loop.busy_passes).sum();
        let pmax = st
            .iter()
            .map(|s| s.lane_loop.pass_max_us)
            .max()
            .unwrap_or(0);
        let cpu: u64 = st.iter().map(|s| s.lane_loop.thread.cpu_ns).sum();
        let (passes, sleeps) = st.iter().fold((0, 0), |a, s| {
            (a.0 + s.lane_loop.passes, a.1 + s.lane_loop.sleeps)
        });
        let d = done.load(Ordering::Relaxed);
        let f = failed.load(Ordering::Relaxed);
        println!(
            "t={sec:3} started={} done={} failed={} | lock_contended={} wait_ms={} wait_max_ms={} busy_passes={} pass_max_us={} lane_cpu_ms={} passes={} sleeps={} sockets={}",
            started - last.0, d - last.1, f - last.2, cont - last.3,
            (wait / 1_000_000), wmax / 1_000_000, busy, pmax, cpu / 1_000_000, passes, sleeps, monitor.sockets_open(),
        );
        last = (started, d, f, cont);
    }
    drop(dp);
    let _ = hub_thread;
}
