// SPDX-License-Identifier: GPL-3.0-only
//! Host test of TRN-38 (bug 746): sessions between two real ports through the
//! user space datapath with every receive queue bound.
//!
//! ```text
//! lanes_host --client eth1 --server eth2 --lanes 8 --sessions 10000 [--combined N]
//! lanes_host --client eth1 --server eth2 --lanes 8 --sessions 64 --bulk-mb 64 [--streams 16]
//! ```
//!
//! With `--bulk-mb M` every session moves M MiB, half of them from the server
//! to the client and half the other way, every byte checked, with `--streams`
//! (16 by default) sessions at once, spread over every lane and every client
//! and server host of it, each session from its own source port. Use at
//! least 8 streams per lane, for example `--lanes 8 --streams 64`. This is the bulk load of TRN-39. After
//! the run it prints the handoff ring counters of each lane (`ring_high_water`,
//! `dropped_by_owner`, `dropped_owner_idle`, `drop_owner_age_max_us`), the
//! kernel counters of every socket (`kernel`), and the scheduling of every
//! thread of the process from `/proc` (`sched`: run time and time spent
//! waiting for a CPU, in milliseconds, over the run), which says whether a
//! lane thread was on a CPU when its ring filled.
//!
//! It needs root. The two ports must be on one Ethernet segment, as eth1 and
//! eth2 of the QA-06 guest are. With `--combined N` it runs `ethtool -L <port>
//! combined N` on both ports first and restores the earlier counts at the end.
//!
//! Output (lines start with `trn38 `): `queues` (receive and transmit queue
//! counts before and after the attach, and the receive only queues of each
//! port), `ethtool` (the per queue receive counters from `ethtool -S` and the
//! `ethtool -l` channels, read while the sessions run, because the extra
//! queues vanish when the program detaches), `lane` (the `LaneStats` of each
//! lane), `sched`, and `result`. The exit status is 0 when no session failed.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fps_backend_afxdp::{open_port, AfXdpQueue, BindMode, FrameIo, PortConfig, QueueConfig};
use fps_datapath::{split_pools, Datapath, DatapathConfig, Lane, RxOnly};
use fps_tcp_own::Pools;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn say(msg: &str) {
    println!("trn38 {msg}");
}

fn arg(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn tool(args: &[&str]) -> String {
    Command::new(args[0])
        .args(&args[1..])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// The current `Combined` count from `ethtool -l`.
fn combined(port: &str) -> Option<u32> {
    let out = tool(&["ethtool", "-l", port]);
    let current = out.split("Current hardware settings").nth(1)?;
    current
        .lines()
        .find_map(|l| l.trim().strip_prefix("Combined:"))
        .and_then(|v| v.trim().parse().ok())
}

struct Restore(Vec<(String, u32)>);

impl Drop for Restore {
    fn drop(&mut self) {
        for (port, n) in &self.0 {
            let _ = tool(&["ethtool", "-L", port, "combined", &n.to_string()]);
        }
    }
}

fn answer(seed: u8) -> Vec<u8> {
    (0..1024)
        .map(|i| u8::try_from(i % 251).unwrap_or(0) ^ seed)
        .collect()
}

/// One chunk of the bulk pattern for `seed`: 64 KiB, so every chunk of a
/// transfer is the same and a lost, doubled, or shifted frame shows.
fn chunk(seed: u8) -> Vec<u8> {
    (0..65_536usize)
        .map(|i| u8::try_from(i % 251).unwrap_or(0) ^ seed)
        .collect()
}

/// `(thread name, run ms, wait ms)` of each thread of this process.
fn sched() -> Vec<(String, u64, u64)> {
    let mut out = Vec::new();
    let Ok(dir) = std::fs::read_dir("/proc/self/task") else {
        return out;
    };
    for entry in dir.flatten() {
        let path = entry.path();
        let name = std::fs::read_to_string(path.join("comm"))
            .unwrap_or_default()
            .trim()
            .to_owned();
        let stat = std::fs::read_to_string(path.join("schedstat")).unwrap_or_default();
        let mut f = stat
            .split_whitespace()
            .filter_map(|v| v.parse::<u64>().ok());
        if let (Some(run), Some(wait)) = (f.next(), f.next()) {
            out.push((
                format!("{}:{name}", entry.file_name().to_string_lossy()),
                run / 1_000_000,
                wait / 1_000_000,
            ));
        }
    }
    out.sort();
    out
}

fn show_ethtool(ports: &[&str]) {
    for port in ports {
        let channels = combined(port).map_or("?".to_owned(), |n| n.to_string());
        let stats = tool(&["ethtool", "-S", port]);
        let rx: Vec<String> = stats
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("rx_queue_"))
            .map(|l| l.replace(": ", "=").replace(' ', ""))
            .collect();
        say(&format!(
            "ethtool port={port} combined={channels} {}",
            rx.join(" ")
        ));
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (Some(client), Some(server)) = (arg(&args, "--client"), arg(&args, "--server")) else {
        eprintln!(
            "usage: lanes_host --client IF --server IF [--lanes N] [--sessions N] [--combined N]"
        );
        std::process::exit(2);
    };
    let lanes: usize = arg(&args, "--lanes")
        .and_then(|v| v.parse().ok())
        .unwrap_or(1);
    let bulk: u64 = arg(&args, "--bulk-mb")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let streams: usize = arg(&args, "--streams")
        .and_then(|v| v.parse().ok())
        .unwrap_or(16);
    let sessions: u64 = arg(&args, "--sessions")
        .and_then(|v| v.parse().ok())
        .unwrap_or(10_000);
    let mut restore = Restore(Vec::new());
    if let Some(n) = arg(&args, "--combined").and_then(|v| v.parse::<u32>().ok()) {
        for port in [&client, &server] {
            if let Some(old) = combined(port) {
                restore.0.push((port.clone(), old));
            }
            let _ = tool(&["ethtool", "-L", port, "combined", &n.to_string()]);
        }
    }
    let ids: Vec<u32> = (0..u32::try_from(lanes).unwrap_or(1)).collect();
    let port = |name: &str| {
        open_port(&PortConfig {
            interface: name.to_owned(),
            queues: ids.clone(),
            queue: QueueConfig {
                mode: BindMode::Auto,
                ..QueueConfig::default()
            },
            promiscuous: true,
        })
        .unwrap_or_else(|e| {
            eprintln!("opening {name}: {e:?}");
            std::process::exit(1)
        })
    };
    let (mut a, mut b) = (port(&client), port(&server));
    for (name, p) in [(&client, &a), (&server, &b)] {
        let only: Vec<String> = p
            .info
            .rx_only
            .iter()
            .map(|q| q.queue_id.to_string())
            .collect();
        say(&format!(
            "queues port={name} rx_before={} tx_before={} rx_after={} tx_after={} lane_queues={lanes} rx_only=[{}]",
            p.info.rx_queues_before,
            p.info.tx_queues_before,
            p.info.rx_queues_after,
            p.info.tx_queues_after,
            only.join(",")
        ));
    }
    let pools = Pools::counts(64 * lanes as u32, 64 * lanes as u32, None).expect("pools");
    let lane_list: Vec<Lane> = split_pools(&pools, lanes)
        .expect("split")
        .into_iter()
        .map(|pools| Lane {
            client: Box::new(a.queues.remove(0)),
            server: Box::new(b.queues.remove(0)),
            pools,
        })
        .collect();
    let boxed = |v: Vec<AfXdpQueue>| -> Vec<Box<dyn FrameIo>> {
        v.into_iter()
            .map(|q| Box::new(q) as Box<dyn FrameIo>)
            .collect()
    };
    let rx_only = RxOnly {
        client: boxed(std::mem::take(&mut a.rx_only)),
        server: boxed(std::mem::take(&mut b.rx_only)),
    };
    let dp =
        Datapath::start_on_queues(lane_list, rx_only, DatapathConfig::default()).expect("start");
    let runtime = if bulk > 0 {
        // Worker threads on every lane, as the agent runs its sessions.
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(lanes.max(2))
            .enable_time()
            .build()
    } else {
        tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
    }
    .expect("runtime");
    let _guard = runtime.enter();
    let mut listener = dp.listen(8080).expect("listen");
    runtime.spawn(async move {
        while let Ok((mut session, _)) = listener.accept().await {
            tokio::spawn(async move {
                let mut request = [0u8; 64];
                if session.read_exact(&mut request).await.is_err() {
                    return;
                }
                if request[1] == 0xb1 {
                    // Bulk: bytes 2..10 are the size, byte 10 the direction.
                    let size = u64::from_le_bytes(request[2..10].try_into().unwrap_or([0; 8]));
                    let data = chunk(request[0]);
                    let mut left = size;
                    if request[10] == 0 {
                        while left > 0 {
                            let n = usize::try_from(left.min(data.len() as u64)).unwrap_or(0);
                            if session.write_all(&data[..n]).await.is_err() {
                                return;
                            }
                            left -= n as u64;
                        }
                    } else {
                        let mut buf = vec![0u8; data.len()];
                        let mut ok = true;
                        while left > 0 {
                            let n = usize::try_from(left.min(data.len() as u64)).unwrap_or(0);
                            if session.read_exact(&mut buf[..n]).await.is_err() {
                                return;
                            }
                            ok &= buf[..n] == data[..n];
                            left -= n as u64;
                        }
                        let _ = session.write_all(&[u8::from(ok)]).await;
                    }
                    let mut rest = Vec::new();
                    let _ = session.read_to_end(&mut rest).await;
                    return;
                }
                let _ = session.write_all(&answer(request[0])).await;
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
    let (failed, bad, done) = (
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
        Arc::new(AtomicU64::new(0)),
    );
    let started = Instant::now();
    let sched_before = sched();
    let ports = [client.as_str(), server.as_str()];
    let monitor = {
        let done = Arc::clone(&done);
        let (c, s) = (client.clone(), server.clone());
        std::thread::spawn(move || {
            // Read the queue counters while the program is attached.
            while done.load(Ordering::Relaxed) < sessions / 2
                && done.load(Ordering::Relaxed) < sessions
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            show_ethtool(&[c.as_str(), s.as_str()]);
        })
    };
    runtime.block_on(async {
        let next = Arc::new(AtomicU64::new(0));
        let mut workers = Vec::new();
        for _ in 0..if bulk > 0 { streams } else { 64 } {
            let (connector, next, failed, bad, done) = (
                connector.clone(),
                Arc::clone(&next),
                Arc::clone(&failed),
                Arc::clone(&bad),
                Arc::clone(&done),
            );
            let (clients, servers) = (clients.clone(), servers.clone());
            workers.push(tokio::spawn(async move {
                loop {
                    let n = next.fetch_add(1, Ordering::Relaxed);
                    if n >= sessions {
                        return;
                    }
                    let per = servers.len() / lanes;
                    let (c, lane) = if bulk > 0 {
                        // Spread over every lane and every host of it, so
                        // every lane carries bulk at once, as the agent does.
                        let lane = usize::try_from(n % lanes as u64).unwrap_or(0);
                        let cper = clients.len() / lanes;
                        let k = usize::try_from(n / lanes as u64).unwrap_or(0);
                        (lane * cper + k % cper, lane)
                    } else {
                        let c = usize::try_from(n % clients.len() as u64).unwrap_or(0);
                        (c, c / (clients.len() / lanes))
                    };
                    let s = lane * per + usize::try_from(n / 7).unwrap_or(0) % per;
                    match connector
                        .connect(clients[c], SocketAddr::new(servers[s], 8080))
                        .await
                    {
                        Ok(mut session) => {
                            let seed = u8::try_from(n % 200).unwrap_or(0) + 1;
                            if bulk > 0 {
                                let size = bulk * 1024 * 1024;
                                let mut req = [seed; 64];
                                req[1] = 0xb1;
                                req[2..10].copy_from_slice(&size.to_le_bytes());
                                req[10] = u8::try_from((n / lanes as u64) % 2).unwrap_or(0);
                                let data = chunk(seed);
                                let mut left = size;
                                let mut good = session.write_all(&req).await.is_ok();
                                if good && req[10] == 0 {
                                    let mut buf = vec![0u8; data.len()];
                                    while left > 0 {
                                        let m = usize::try_from(left.min(data.len() as u64))
                                            .unwrap_or(0);
                                        if session.read_exact(&mut buf[..m]).await.is_err() {
                                            good = false;
                                            break;
                                        }
                                        if buf[..m] != data[..m] {
                                            bad.fetch_add(1, Ordering::Relaxed);
                                            break;
                                        }
                                        left -= m as u64;
                                    }
                                } else if good {
                                    while left > 0 {
                                        let m = usize::try_from(left.min(data.len() as u64))
                                            .unwrap_or(0);
                                        if session.write_all(&data[..m]).await.is_err() {
                                            good = false;
                                            break;
                                        }
                                        left -= m as u64;
                                    }
                                    let mut verdict = [0u8; 1];
                                    if good && session.read_exact(&mut verdict).await.is_err() {
                                        good = false;
                                    } else if good && verdict[0] != 1 {
                                        bad.fetch_add(1, Ordering::Relaxed);
                                    }
                                }
                                if !good {
                                    failed.fetch_add(1, Ordering::Relaxed);
                                }
                                done.fetch_add(1, Ordering::Relaxed);
                                continue;
                            }
                            let mut got = vec![0u8; 1024];
                            let fine = session.write_all(&[seed; 64]).await.is_ok()
                                && session.read_exact(&mut got).await.is_ok();
                            if !fine {
                                failed.fetch_add(1, Ordering::Relaxed);
                            } else if got != answer(seed) {
                                bad.fetch_add(1, Ordering::Relaxed);
                            }
                        }
                        Err(_) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    done.fetch_add(1, Ordering::Relaxed);
                }
            }));
        }
        for w in workers {
            let _ = w.await;
        }
    });
    let _ = monitor.join();
    let _ = ports;
    let sched_after = sched();
    let elapsed = started.elapsed();
    let reports = dp.stop();
    for (n, r) in reports.iter().enumerate() {
        say(&format!("lane {n} panicked={}", r.panicked));
    }
    let stats: Vec<fps_datapath::LaneStats> = reports.into_iter().map(|r| r.stats).collect();
    for (n, s) in stats.iter().enumerate() {
        for (arm, h) in [("client", &s.handoff_client), ("server", &s.handoff_server)] {
            let q: Vec<String> = h
                .rx_by_queue
                .iter()
                .map(|(q, f)| format!("{q}:{f}"))
                .collect();
            say(&format!(
                "lane {n} arm={arm} handoff_out={} handoff_in={} handoff_dropped={} unowned={} rx_only_frames={} rx_by_queue={}",
                h.handoff_out, h.handoff_in, h.handoff_dropped, h.unowned, h.rx_only_frames, q.join(",")
            ));
            let pair = |v: &[(usize, u64)]| {
                v.iter()
                    .map(|(o, n)| format!("{o}:{n}"))
                    .collect::<Vec<_>>()
                    .join(",")
            };
            let kernel: Vec<String> = h
                .kernel
                .iter()
                .map(|(q, k)| {
                    format!(
                        "{q}:dropped={}/ring_full={}/fill_empty={}/invalid={}",
                        k.rx_dropped,
                        k.rx_ring_full,
                        k.rx_fill_ring_empty_descs,
                        k.rx_invalid_descs
                    )
                })
                .collect();
            say(&format!(
                "ring lane {n} arm={arm} ring_high_water={} dropped_by_owner={} dropped_owner_idle={} drop_owner_age_max_us={}",
                pair(&h.ring_high_water),
                pair(&h.dropped_by_owner),
                h.dropped_owner_idle,
                h.drop_owner_age_max_us
            ));
            say(&format!("kernel lane {n} arm={arm} {}", kernel.join(" ")));
        }
    }
    for (name, run, wait) in &sched_after {
        let (r0, w0) = sched_before
            .iter()
            .find(|(n, _, _)| n == name)
            .map_or((0, 0), |(_, r, w)| (*r, *w));
        say(&format!(
            "sched thread={name} run_ms={} wait_ms={}",
            run.saturating_sub(r0),
            wait.saturating_sub(w0)
        ));
    }
    let (f, b2) = (failed.load(Ordering::Relaxed), bad.load(Ordering::Relaxed));
    say(&format!(
        "result lanes={lanes} sessions={} failed={f} bad_bytes={b2} elapsed_ms={}",
        done.load(Ordering::Relaxed),
        elapsed.as_millis()
    ));
    drop(restore);
    std::process::exit(i32::from(f + b2 > 0));
}
