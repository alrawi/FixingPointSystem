// SPDX-License-Identifier: GPL-3.0-only
//! An open loop of short sessions on in memory ports for longer than the
//! horizon at which the guest run of 2026-11-29 fell (TRN-41), and a check
//! that the completed rate and the state of the stack are flat over the
//! second half of the run.
//!
//! The clock is a `ManualClock` that the test moves, and the test drives the
//! stack itself from one thread, so the run is the same on every machine and
//! needs no root. The load has the shape of one lane of `session_rate` of
//! bench/qa06: 256 client hosts that take turns, one server host, a 64 byte
//! request and a 64 byte response, and the server closes first.
//!
//! What this test shows: the own stack alone holds its state and its rate for
//! 5 times the horizon at which the guest fell (about 9 s), the port counter
//! wraps without a collision, and after a stall of the lane it returns to the
//! offered rate. The guest run fell for a reason that this loop does not
//! have, see `docs/handoff/TRN-41.md`. The ignored test `long_run` runs the
//! same loop at the rate of the guest and for 130 s, with a line per second.

use std::net::IpAddr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use fps_tcp_own::clock::{Clock, ManualClock};
use fps_tcp_own::host::HostCounters;
use fps_tcp_own::{OwnConfig, OwnStack, OwnState, Pools};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const PORT: u16 = 9102;
/// The step of the manual clock: the lane thread of the guest polls about
/// every 100 microseconds when it is busy.
const STEP_US: i64 = 100;

#[derive(Default)]
struct Tally {
    started: AtomicU64,
    completed: AtomicU64,
    failed: AtomicU64,
}

/// One second of the run.
#[derive(Clone, Debug)]
struct Sample {
    second: u64,
    started: u64,
    completed: u64,
    failed: u64,
    state: OwnState,
    client: HostCounters,
    server: HostCounters,
}

struct Load {
    /// Sessions per second that one lane offers.
    rate: u64,
    seconds: u64,
    hosts: u32,
    /// A stall of the lane: no pass of the stack from `second` for `ms`.
    stall: Option<(u64, u64)>,
    /// A stall of the application side (TRN-41 round 2): no `accept` call
    /// from `second` for `ms`, while the lane keeps completing handshakes.
    accept_stall: Option<(u64, u64)>,
    /// The sessions per second that the application side can take after
    /// that, which models a hub and workers with little headroom. `None` is
    /// unbounded.
    accept_cap: Option<u64>,
}

fn run(load: &Load) -> Vec<Sample> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .build()
        .expect("a runtime");
    rt.block_on(async {
        let clock = Arc::new(ManualClock::new());
        let pools = Pools::sized("16.0.0.0/20", load.hosts, "48.0.0.0/24", 1, None).expect("pools");
        let stack = OwnStack::with_pools(OwnConfig::default(), pools.clone(), clock.clone())
            .expect("a stack");
        stack.listen(PORT).expect("listen");
        let tally = Arc::new(Tally::default());
        // The application side takes `accept_budget` sessions each step.
        let accept_budget = Arc::new(AtomicU64::new(0));
        let accept_open = Arc::new(AtomicU64::new(1));
        let acceptor = {
            let stack = stack.clone();
            let (budget, open) = (accept_budget.clone(), accept_open.clone());
            let capped = load.accept_cap.is_some();
            tokio::spawn(async move {
                loop {
                    // Wait for the stall to end and for budget.
                    while open.load(Ordering::Relaxed) == 0
                        || (capped && budget.load(Ordering::Relaxed) == 0)
                    {
                        tokio::task::yield_now().await;
                    }
                    let Ok(mut s) = stack.accept(PORT).await else {
                        break;
                    };
                    if capped {
                        budget.fetch_sub(1, Ordering::Relaxed);
                    }
                    tokio::spawn(async move {
                        let mut buf = [0u8; 64];
                        if s.read_exact(&mut buf).await.is_err() || s.write_all(&buf).await.is_err()
                        {
                            return;
                        }
                        let _ = s.shutdown().await;
                    });
                }
            })
        };
        let sources: Vec<IpAddr> = (0..load.hosts)
            .map(|i| pools.client.ip(i).expect("a client host"))
            .collect();
        let dest = pools.server.ip(0).expect("a server host");
        let per_step = load.rate as f64 * STEP_US as f64 / 1e6;
        let cap_per_step = load.accept_cap.map(|c| c as f64 * STEP_US as f64 / 1e6);
        let mut cap_owed = 0.0f64;
        let mut owed = 0.0f64;
        let mut next = 0usize;
        let mut last = (0u64, 0u64, 0u64);
        let mut samples = Vec::new();
        for second in 0..load.seconds {
            for _ in 0..(1_000_000 / STEP_US) {
                clock.advance_micros(STEP_US);
                if let Some(c) = cap_per_step {
                    // Unused budget does not pile up beyond one step.
                    cap_owed += c;
                    let whole = cap_owed.floor();
                    cap_owed -= whole;
                    let have = accept_budget.load(Ordering::Relaxed);
                    accept_budget.store(have.min(1) + whole as u64, Ordering::Relaxed);
                }
                let closed = load.accept_stall.is_some_and(|(at, ms)| {
                    second == at && (clock.now_micros() % 1_000_000) < (ms * 1000) as i64
                });
                accept_open.store(u64::from(!closed), Ordering::Relaxed);
                owed += per_step;
                while owed >= 1.0 {
                    owed -= 1.0;
                    let src = sources[next % sources.len()];
                    next += 1;
                    let (stack, tally) = (stack.clone(), tally.clone());
                    tally.started.fetch_add(1, Ordering::Relaxed);
                    tokio::spawn(async move {
                        let outcome = async {
                            let mut s = stack.connect_addrs(src, dest, PORT).await?;
                            s.write_all(&[7u8; 64]).await?;
                            let mut buf = [0u8; 64];
                            s.read_exact(&mut buf).await?;
                            s.shutdown().await?;
                            Ok::<_, std::io::Error>(())
                        }
                        .await;
                        let counter = if outcome.is_ok() {
                            &tally.completed
                        } else {
                            &tally.failed
                        };
                        counter.fetch_add(1, Ordering::Relaxed);
                    });
                }
                let stalled = load.stall.is_some_and(|(at, ms)| {
                    second == at && (clock.now_micros() % 1_000_000) < (ms * 1000) as i64
                });
                if !stalled {
                    stack.pump();
                }
                tokio::task::yield_now().await;
                if !stalled {
                    stack.pump();
                    tokio::task::yield_now().await;
                }
            }
            let now = (
                tally.started.load(Ordering::Relaxed),
                tally.completed.load(Ordering::Relaxed),
                tally.failed.load(Ordering::Relaxed),
            );
            let counters = stack.counters();
            samples.push(Sample {
                second,
                started: now.0 - last.0,
                completed: now.1 - last.1,
                failed: now.2 - last.2,
                state: stack.state(),
                client: counters.client,
                server: counters.server,
            });
            last = now;
        }
        acceptor.abort();
        samples
    })
}

fn line(s: &Sample) -> String {
    format!(
        "t={:3} started={} completed={} failed={} | client live={} table={} heap={} slots={} wraps={} conflicts={} | server live={} table={} heap={} slots={} states={:?} backlog={} | syn_rtx={} synack_rtx={} syn_dropped={} stale_timers={} resets={}",
        s.second,
        s.started,
        s.completed,
        s.failed,
        s.state.client.sizes.live,
        s.state.client.sizes.table,
        s.state.client.sizes.timer_heap,
        s.state.client.sizes.slots,
        s.client.port_wraps,
        s.client.port_conflicts,
        s.state.server.sizes.live,
        s.state.server.sizes.table,
        s.state.server.sizes.timer_heap,
        s.state.server.sizes.slots,
        s.state.server.by_state,
        s.state.server.sizes.backlog_pending,
        s.client.syn_retransmits,
        s.server.synack_retransmits,
        s.server.syn_dropped_backlog,
        s.client.timers_stale + s.server.timers_stale,
        s.client.resets_sent + s.server.resets_sent,
    )
}

/// The largest value of a size over the samples.
fn peak(samples: &[Sample], of: impl Fn(&Sample) -> u64) -> u64 {
    samples.iter().map(of).max().unwrap_or(0)
}

/// A size is flat when it does not grow: the largest value of the last
/// quarter of the half is at most the largest of its first quarter, with a
/// slack of 5% and 16 entries for the arrival of batches.
fn assert_flat(name: &str, half: &[Sample], of: impl Fn(&Sample) -> u64 + Copy) {
    let quarter = half.len() / 2;
    let early = peak(&half[..quarter], of);
    let late = peak(&half[quarter..], of);
    assert!(
        late <= early + early / 20 + 16,
        "{name} grows over the second half: {early} in its first quarter, {late} in its last"
    );
}

fn assert_stable(samples: &[Sample], rate: u64) {
    let half = &samples[samples.len() / 2..];
    for s in half {
        assert_eq!(s.failed, 0, "a session failed: {}", line(s));
        let (lo, hi) = (rate - rate / 50, rate + rate / 50);
        assert!(
            (lo..=hi).contains(&s.completed),
            "the completed rate is not flat at {rate}: {}",
            line(s)
        );
    }
    assert_flat("client table", half, |s| s.state.client.sizes.table);
    assert_flat("client live", half, |s| s.state.client.sizes.live);
    assert_flat("server table", half, |s| s.state.server.sizes.table);
    assert_flat("server live", half, |s| s.state.server.sizes.live);
    assert_flat("server timer heap", half, |s| {
        s.state.server.sizes.timer_heap
    });
    assert_flat("client timer heap", half, |s| {
        s.state.client.sizes.timer_heap
    });
    assert_flat("connection slots", half, |s| {
        s.state.client.sizes.slots + s.state.server.sizes.slots
    });
}

#[test]
fn the_rate_and_the_state_are_flat_over_the_second_half() {
    // 45 s is 5 times the 9 s after which the guest fell, and 4.5 times the
    // 10 s of FIN-WAIT-2. 4,000 sessions per second wrap the 55,536 ports of
    // the counter three times.
    let load = Load {
        rate: 4_000,
        seconds: 45,
        hosts: 256,
        stall: None,
        accept_stall: None,
        accept_cap: None,
    };
    let samples = run(&load);
    let last = &samples[samples.len() - 1];
    assert!(last.client.port_wraps >= 3, "{}", line(last));
    assert_eq!(last.server.syn_dropped_backlog, 0, "{}", line(last));
    assert_eq!(last.client.syn_retransmits, 0, "{}", line(last));
    assert_eq!(last.client.port_exhausted, 0, "{}", line(last));
    assert_eq!(last.client.port_conflicts, 0, "{}", line(last));
    assert_stable(&samples, load.rate);
}

#[test]
fn the_stack_returns_to_the_offered_rate_after_a_stall_of_the_lane() {
    // The guest fell and did not return for 47 s. At the rate of one lane of
    // the guest, a pause of a second fills the backlog of 4,096 and makes SYN
    // retransmissions; the stack must drain them and run flat again.
    let load = Load {
        rate: 12_000,
        seconds: 22,
        hosts: 256,
        stall: Some((4, 1_000)),
        accept_stall: None,
        accept_cap: None,
    };
    let samples = run(&load);
    let hit = &samples[4..9];
    assert!(
        hit.iter()
            .any(|s| s.client.syn_retransmits > 0 || s.client.timeouts > 0 || s.failed > 0),
        "the stall left no trace: {}",
        line(&samples[7])
    );
    assert_stable(&samples[10..], load.rate);
}

#[test]
fn a_stall_of_the_accept_path_drains_at_the_rate_of_the_headroom_and_fails_no_session() {
    // Repeat 3 of 2026-11-29 (guest, 90,000 per second): the server accept
    // queue went from 6 to 27,402 in about a second while the lane kept
    // completing handshakes. At one lane's 12,000 per second with an
    // application side that takes 13,000 (the guest has about 8% headroom), a
    // stall of 400 ms of the accept path fills the backlog of 4,096 and drops
    // SYNs. The stack must hold what it has, take the retransmitted SYNs,
    // and return to the offered rate in about 1 s of backlog per 1,000 of
    // headroom, with no failed session. A longer stall or a smaller headroom
    // fails sessions after the connect timeout, which is the guest event:
    // run `accept_stall_probe`.
    let load = Load {
        rate: 12_000,
        seconds: 16,
        hosts: 256,
        stall: None,
        accept_stall: Some((3, 400)),
        accept_cap: Some(13_000),
    };
    let samples = run(&load);
    let hit = &samples[3..9];
    assert!(
        hit.iter()
            .any(|s| s.state.server.sizes.backlog_pending >= 4_000),
        "the stall did not fill the backlog: {}",
        line(&samples[4])
    );
    assert!(
        samples[3..].iter().all(|s| s.failed == 0),
        "a session failed after a stall of 400 ms: {}",
        line(&samples[samples.len() - 1])
    );
    assert_stable(&samples[11..], load.rate);
}

#[test]
#[ignore = "a probe of 130 s at the rate of one lane of the guest; run it with --release --nocapture"]
fn long_run() {
    let rate = std::env::var("RATE").ok().and_then(|v| v.parse().ok());
    let samples = run(&Load {
        rate: rate.unwrap_or(11_250),
        seconds: 130,
        hosts: 256,
        stall: None,
        accept_stall: None,
        accept_cap: None,
    });
    for s in &samples {
        println!("{}", line(s));
    }
}

/// The accept path stalls while the lane keeps completing handshakes, as the
/// guest did in repeat 3 of 2026-11-29 at t = 121 s (TRN-41 round 2). The
/// application side then takes `CAP` sessions per second, a little above the
/// offered rate. Run: `RATE=12000 CAP=13000 STALL_MS=400 SECONDS=30 cargo test
/// --release -p fps-tcp-own --test steady_rate accept_stall_probe -- --ignored
/// --nocapture`.
#[test]
#[ignore = "a probe with a line per second; run it with --release --nocapture"]
fn accept_stall_probe() {
    let env = |k: &str, d: u64| {
        std::env::var(k)
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(d)
    };
    let samples = run(&Load {
        rate: env("RATE", 12_000),
        seconds: env("SECONDS", 30),
        hosts: 256,
        stall: None,
        accept_stall: Some((5, env("STALL_MS", 400))),
        accept_cap: match env("CAP", 13_000) {
            0 => None,
            c => Some(c),
        },
    });
    for s in &samples {
        println!("{}", line(s));
    }
}

/// What an empty pass of a lane costs on memory ports: the lock, four clock
/// reads, and the receive and transmit calls with nothing to do (346 ns in the
/// sandbox of TRN-41 round 2). A lane thread spins `spin_passes` of them (64 by
/// default since TRN-41 round 4, step 2; 256 before) after a busy pass before it
/// sleeps, so one idle episode costs up to about 22 microseconds of CPU. On AF_XDP the receive call also reads the ring, so
/// this is a lower bound. Run: `cargo test --release -p fps-tcp-own --test
/// steady_rate empty_pass_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a probe; run it with --release --nocapture"]
fn empty_pass_cost() {
    let pools = Pools::sized("16.0.0.0/20", 256, "48.0.0.0/24", 1, None).expect("pools");
    let stack = OwnStack::with_pools(
        OwnConfig::default(),
        pools,
        Arc::new(fps_tcp_own::clock::MonotonicClock::new()),
    )
    .expect("a stack");
    stack.listen(PORT).expect("listen");
    let n = 5_000_000u32;
    let began = std::time::Instant::now();
    let mut moved = 0u32;
    for _ in 0..n {
        moved += u32::from(stack.pump());
    }
    let per = began.elapsed().as_nanos() as f64 / f64::from(n);
    println!("empty pass: {per:.0} ns each, {moved} moved");
}
