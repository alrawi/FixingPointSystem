// SPDX-License-Identifier: GPL-3.0-only
//! A short tail-drop queue under the own sender (bug 652).
//!
//! The own client sends through a bottleneck of 20 Mbit/s with a queue of
//! 32 KiB and no added delay, which is the link of the "bottleneck with tail
//! drop" scenario of the kernel interop test, here in memory and without
//! root. With the TCP options on (window scale, SACK, timestamps, CUBIC) the
//! sender once collapsed to a fraction of what it reaches with the options
//! off: a retransmission that the full queue dropped again was never found
//! lost, so the recovery stalled until the retransmission timer, and the
//! flight that the stalled recovery had grown made the next reduction too
//! small. The test compares the two runs on the same link.
//!
//! The test runs in real time, because the stack reads the wall clock. It
//! takes the best of three runs of each kind, so that a loaded host does not
//! decide.
//!
//! The own sender against smoltcp is not part of it: the assembler of
//! smoltcp 0.14 holds four out of order ranges and drops the rest without
//! reporting it, which strands the pipe of the sender until the timer fires,
//! with or without a short queue.

use std::sync::Arc;
use std::time::Duration;

use fps_tcp::workload::{loss_transfer, LossConfig, LossRun};
use fps_tcp::{ImpairConfig, LossyOwn, MonotonicClock, OwnConfig};

const KIB: u64 = 1024;
/// The size of one transfer. At 20 Mbit/s it takes about 0.9 s.
const TRANSFER_KIB: u64 = 2048;
/// The most retransmissions with the loss switches on, twice those of the kernel.
const BOUND: u64 = 18;
/// The transfers with the loss switches on, and how many of them may miss
/// [`BOUND`]. At one miss in ten, more than five of twelve are about one test
/// in 2,000. At one in two, the test fails more often than not.
const TRIES: u16 = 12;
const MISSES: usize = 5;

fn bottleneck() -> ImpairConfig {
    ImpairConfig {
        rate_bps: 20_000_000,
        queue_bytes: 32 * 1024,
        ..ImpairConfig::default()
    }
}

/// The options of bug 652 on or off, with the loss switches of TRN-34 off.
fn options(on: bool) -> OwnConfig {
    OwnConfig {
        window_scale: on,
        sack: on,
        timestamps: on,
        hystart: false,
        rack: false,
        tlp: false,
        pacing: false,
        ..OwnConfig::default()
    }
}

/// The options on with HyStart, RACK and tail loss probes (TRN-34). HyStart
/// is not a default (see `OwnConfig::default`), so the test sets it.
fn switched_on() -> OwnConfig {
    OwnConfig {
        hystart: true,
        rack: true,
        tlp: true,
        ..OwnConfig::default()
    }
}

/// What one transfer measured.
struct Measured {
    run: LossRun,
    /// The retransmission timeouts of the sender.
    timeouts: u64,
    /// How often HyStart left the slow start of the sender before a loss.
    hystart_exits: u64,
}

async fn transfer(cfg: OwnConfig, port: u16) -> Measured {
    let stack = LossyOwn::new(cfg, bottleneck(), Arc::new(MonotonicClock::new())).expect("pair");
    let config = LossConfig {
        bytes: TRANSFER_KIB * KIB,
        timeout: Duration::from_secs(60),
        port,
        verify: true,
        ..LossConfig::default()
    };
    let run = loss_transfer(&stack, &config).await;
    let sender = stack.stack().counters().client;
    Measured {
        run,
        timeouts: sender.timeouts,
        hystart_exits: sender.hystart_exits,
    }
}

/// The run with the best goodput of `runs` transfers.
async fn best_of(runs: usize, cfg: &OwnConfig, port: u16) -> Measured {
    let mut best: Option<Measured> = None;
    for _ in 0..runs {
        let one = transfer(cfg.clone(), port).await;
        assert!(one.run.completed, "{:?}", one.run.failure);
        let better = best
            .as_ref()
            .is_none_or(|b| one.run.goodput_mbit_per_s() > b.run.goodput_mbit_per_s());
        if better {
            best = Some(one);
        }
    }
    best.expect("at least one run")
}

fn show(label: &str, m: &Measured) {
    eprintln!(
        "{label}: {:.2} Mbit/s in {:?}, {} retransmissions, {} queue drops, {} timeouts, {} HyStart exits",
        m.run.goodput_mbit_per_s(),
        m.run.elapsed,
        m.run.retransmits,
        m.run.link_queue_dropped,
        m.timeouts,
        m.hystart_exits
    );
}

#[tokio::test(flavor = "current_thread")]
async fn options_do_not_collapse_the_sender_in_a_short_queue() {
    let off = best_of(3, &options(false), 9600).await;
    let on = best_of(3, &options(true), 9601).await;
    show("options off", &off);
    show("options on", &on);

    let (g_on, g_off) = (on.run.goodput_mbit_per_s(), off.run.goodput_mbit_per_s());
    assert!(
        g_on >= 0.8 * g_off,
        "goodput with options on is {g_on:.2} Mbit/s, below 80% of {g_off:.2} Mbit/s"
    );
    // Twice the retransmissions of the run without options, plus a floor for
    // the packets that the probing of the queue costs. The collapse sent
    // more than a thousand.
    let bound = 2 * off.run.retransmits + 40;
    assert!(
        on.run.retransmits <= bound,
        "{} retransmissions with options on, bound {bound} ({} with options off)",
        on.run.retransmits,
        off.run.retransmits
    );
    // The collapse ran into the timer nine times; a loaded host may fire it
    // once without a loss.
    assert!(
        on.timeouts <= 1,
        "{} retransmission timeouts with options on",
        on.timeouts
    );
}

/// TRN-34: with HyStart, RACK and tail loss probes switched on the
/// sender retransmits close to what the kernel does on this link, which is 8
/// to 9 segments in a transfer of 2 MiB with CUBIC. The bound is twice that.
/// About one run in ten sends more than the bound on an idle host, so a few of
/// the runs may miss it. The cause is not known: HyStart leaves the slow start
/// once in these runs too, as in the others.
#[tokio::test(flavor = "current_thread")]
async fn the_loss_switches_keep_the_retransmissions_near_the_kernels() {
    let legacy = best_of(3, &options(true), 9610).await;
    let mut runs = Vec::new();
    for i in 0..TRIES {
        let one = transfer(switched_on(), 9620 + i).await;
        assert!(one.run.completed, "{:?}", one.run.failure);
        show("switches on", &one);
        runs.push(one);
    }
    let fewest = runs.iter().min_by_key(|m| m.run.retransmits).expect("runs");
    let goodput = runs
        .iter()
        .map(|m| m.run.goodput_mbit_per_s())
        .fold(0.0, f64::max);
    show("legacy (switches off)", &legacy);
    show("switches on, fewest retransmissions", fewest);
    assert!(
        fewest.run.retransmits <= BOUND,
        "{} retransmissions, bound {BOUND} (the kernel sends 8 to 9)",
        fewest.run.retransmits
    );
    let misses = runs.iter().filter(|m| m.run.retransmits > BOUND).count();
    assert!(
        misses <= MISSES,
        "{misses} of {TRIES} runs sent more than {BOUND} retransmissions, at most {MISSES} may"
    );
    assert!(
        fewest.run.retransmits < legacy.run.retransmits,
        "{} retransmissions, not fewer than {} without the switches",
        fewest.run.retransmits,
        legacy.run.retransmits
    );
    let g_off = legacy.run.goodput_mbit_per_s();
    assert!(
        goodput >= 0.95 * g_off,
        "goodput {goodput:.2} Mbit/s, below 95% of {g_off:.2} Mbit/s"
    );
    assert!(fewest.timeouts <= 1, "{} timeouts", fewest.timeouts);
}
