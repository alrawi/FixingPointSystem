// SPDX-License-Identifier: GPL-3.0-only
//! Host test of TRN-19: the frame rate of `fps-backend-afxdp` between two real
//! ports, with no TCP stack above it.
//!
//! ```text
//! frame_rate [--sender eth1] [--receiver eth2] [--combined N] [--seconds 5]
//!            [--tx-queues 1,4] [--frames 64,1500] [--rings 2048,4096]
//!            [--idle busy,sleep] [--window 1024] [--flows 256]
//!            [--spin-passes 256] [--idle-sleep-us 30] [--batch 32]
//! frame_rate --memory [same row options]      # no root, no device
//! ```
//!
//! Every row opens both ports again with [`open_port`] (one socket on every
//! receive queue of the receiver after the attach, as TRN-38 does), sends
//! IPv4/UDP frames of one length from `--tx-queues` sender threads for
//! `--seconds`, receives them on one thread per receive queue of the receiver,
//! and then waits until the last frame has arrived or 500 ms pass without one.
//! Every frame that a sender queued must be received or sit in a named drop
//! counter: the kernel counters of every receive socket (TRN-39), the frames of
//! a failed send, and the device counters of the two ports. A row with frames
//! that no counter explains fails and the exit status is 1.
//!
//! `--window W` keeps at most W frames in flight (the senders wait for the
//! receivers, so no device queue is overrun and the rate is the rate the
//! receivers sustain). `--window 0` sends flat out, which overruns the
//! receivers and puts the loss into the drop counters.
//!
//! The example touches only the two named ports, and refuses other names
//! unless `--allow-ports` is given (veth pairs in CI). It runs
//! `ethtool -L <port> combined N` with `--combined`, and puts the channel
//! counts and the link state of both ports back at the end. Needs root.
//!
//! Output lines start with `trn19 `: `host`, `s3`, `ports` (before), `queues`
//! (the queue counts and bound modes of each port of a row), `row`, `account`,
//! `rxq`, `table`, `recommend`, and `restore`.

use std::collections::BTreeMap;
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::{spread_pair, SpreadConfig};
use fps_backend_afxdp::{
    open_port, AfXdpQueue, BindMode, FrameIo, KernelCounters, PortConfig, QueueConfig,
};

/// The frames per second that 10 Gbps of 1,500 byte frames needs.
const TARGET_FPS: f64 = 813_000.0;
const ETH_LEN: usize = 14;
const IP_LEN: usize = 20;
const UDP_LEN: usize = 8;
/// Offset of the payload: magic (4 bytes), run id (4), sequence (8).
const PAYLOAD: usize = ETH_LEN + IP_LEN + UDP_LEN;
const MAGIC: [u8; 4] = *b"T19\x01";
const MIN_FRAME: usize = PAYLOAD + 16;
/// The rows of spike S3, compiled in so the table cannot drift from the file.
const S3_RESULTS: &str = include_str!("../../../spikes/s3-afxdp/RESULTS.md");

fn say(msg: &str) {
    println!("trn19 {msg}");
}

fn arg(args: &[String], key: &str) -> Option<String> {
    args.iter()
        .position(|a| a == key)
        .and_then(|i| args.get(i + 1))
        .cloned()
}

fn list<T: std::str::FromStr + Clone>(
    args: &[String],
    key: &str,
    default: &[T],
) -> Result<Vec<T>, String> {
    match arg(args, key) {
        None => Ok(default.to_vec()),
        Some(v) => v
            .split(',')
            .map(|x| {
                x.trim()
                    .parse()
                    .map_err(|_| format!("{key}: bad value {x:?}"))
            })
            .collect(),
    }
}

// ---------------------------------------------------------------- frames

/// How a thread waits when a pass moved nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IdleMode {
    /// Pass again at once: busy polling.
    Busy,
    /// What a datapath lane does: `spin` empty passes, then a sleep.
    Sleep { spin: u32, sleep: Duration },
}

impl IdleMode {
    fn name(self) -> &'static str {
        match self {
            Self::Busy => "busy",
            Self::Sleep { .. } => "sleep",
        }
    }
}

struct Idler {
    mode: IdleMode,
    empty: u32,
}

impl Idler {
    fn new(mode: IdleMode) -> Self {
        Self { mode, empty: 0 }
    }
    fn moved(&mut self) {
        self.empty = 0;
    }
    fn idle(&mut self) {
        match self.mode {
            IdleMode::Busy => std::hint::spin_loop(),
            IdleMode::Sleep { spin, sleep } => {
                if self.empty < spin {
                    self.empty += 1;
                    std::hint::spin_loop();
                } else {
                    std::thread::sleep(sleep);
                }
            }
        }
    }
}

#[derive(Clone, Debug)]
struct Params {
    frame_len: usize,
    duration: Duration,
    quiet: Duration,
    drain_max: Duration,
    /// Frames allowed in flight, 0 for no limit.
    window: u64,
    flows: usize,
    idle: IdleMode,
    run_id: u32,
    src_mac: [u8; 6],
    dst_mac: [u8; 6],
    batch: usize,
}

fn ip_checksum(header: &[u8]) -> u16 {
    let mut sum: u32 = header
        .chunks(2)
        .map(|c| u32::from(u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])))
        .sum();
    while sum > 0xffff {
        sum = (sum & 0xffff) + (sum >> 16);
    }
    !(sum as u16)
}

/// The frame of flow `flow`: UDP from 10.19.0.1:`10000 + flow` to
/// 10.19.0.2:9, so a device that hashes the four tuple spreads the flows over
/// its receive queues. The run id is in the payload, the sequence is left 0.
fn template(p: &Params, flow: usize) -> Vec<u8> {
    let mut f = vec![0u8; p.frame_len];
    f[0..6].copy_from_slice(&p.dst_mac);
    f[6..12].copy_from_slice(&p.src_mac);
    f[12..14].copy_from_slice(&0x0800u16.to_be_bytes());
    let ip = &mut f[ETH_LEN..ETH_LEN + IP_LEN];
    ip[0] = 0x45;
    let total = (p.frame_len - ETH_LEN) as u16;
    ip[2..4].copy_from_slice(&total.to_be_bytes());
    ip[8] = 64;
    ip[9] = 17;
    ip[12..16].copy_from_slice(&[10, 19, 0, 1]);
    ip[16..20].copy_from_slice(&[10, 19, 0, 2]);
    let sum = ip_checksum(ip);
    ip[10..12].copy_from_slice(&sum.to_be_bytes());
    let udp = ETH_LEN + IP_LEN;
    let sport = 10_000 + (flow % 50_000) as u16;
    f[udp..udp + 2].copy_from_slice(&sport.to_be_bytes());
    f[udp + 2..udp + 4].copy_from_slice(&9u16.to_be_bytes());
    let ulen = (p.frame_len - ETH_LEN - IP_LEN) as u16;
    f[udp + 4..udp + 6].copy_from_slice(&ulen.to_be_bytes());
    f[PAYLOAD..PAYLOAD + 4].copy_from_slice(&MAGIC);
    f[PAYLOAD + 4..PAYLOAD + 8].copy_from_slice(&p.run_id.to_be_bytes());
    f
}

#[derive(Debug, PartialEq, Eq)]
enum Seen {
    Ours,
    OtherRun,
    Foreign,
}

fn classify(frame: &[u8], run_id: u32) -> Seen {
    if frame.len() < MIN_FRAME
        || frame[12..14] != [0x08, 0x00]
        || frame[ETH_LEN + 9] != 17
        || frame[PAYLOAD..PAYLOAD + 4] != MAGIC
    {
        return Seen::Foreign;
    }
    if frame[PAYLOAD + 4..PAYLOAD + 8] == run_id.to_be_bytes() {
        Seen::Ours
    } else {
        Seen::OtherRun
    }
}

// ---------------------------------------------------------------- a row

#[derive(Default)]
struct Shared {
    stop_tx: AtomicBool,
    stop_rx: AtomicBool,
    sent: AtomicU64,
    received: AtomicU64,
    /// Senders that have queued their last frame.
    tx_done: std::sync::atomic::AtomicUsize,
}

#[derive(Debug, Default)]
struct TxReport {
    queue_id: u32,
    sent: u64,
    failed_frames: u64,
    send_errors: u64,
    tx_full: u64,
    window_stalls: u64,
    /// Frames still in the transmit ring after the drain: queued, never taken
    /// by the kernel.
    unsent: u64,
    error: Option<String>,
}

#[derive(Debug, Default)]
struct RxReport {
    queue_id: u32,
    matched: u64,
    other_run: u64,
    foreign: u64,
    kernel: Option<KernelCounters>,
    error: Option<String>,
}

/// Sends until `stop_tx`, then keeps flushing the transmit ring while the
/// receivers drain, because frames queued in the last batches wait there until
/// a call hands them to the kernel. Closing the socket first would discard
/// them. `pending` says how many frames the transmit ring still holds.
fn tx_thread<Q: FrameIo>(
    mut q: Q,
    p: &Params,
    sh: &Shared,
    pending: &(dyn Fn(&mut Q) -> u64 + Sync),
) -> TxReport {
    let mut r = tx_send(&mut q, p, sh);
    sh.tx_done.fetch_add(1, Ordering::Release);
    while !sh.stop_rx.load(Ordering::Acquire) {
        let _ = q.flush();
        std::thread::sleep(Duration::from_millis(1));
    }
    let _ = q.flush();
    r.unsent = pending(&mut q);
    r
}

fn tx_send<Q: FrameIo>(q: &mut Q, p: &Params, sh: &Shared) -> TxReport {
    let mut r = TxReport {
        queue_id: q.queue_id(),
        ..TxReport::default()
    };
    if q.max_frame_len() < p.frame_len {
        r.error = Some(format!(
            "queue {} carries {} bytes, below the frame length {}",
            r.queue_id,
            q.max_frame_len(),
            p.frame_len
        ));
        return r;
    }
    let templates: Vec<Vec<u8>> = (0..p.flows).map(|f| template(p, f)).collect();
    let mut idler = Idler::new(p.idle);
    let mut seq = 0u64;
    while !sh.stop_tx.load(Ordering::Acquire) {
        if p.window > 0 {
            let stalled = Instant::now();
            while sh
                .sent
                .load(Ordering::Relaxed)
                .saturating_sub(sh.received.load(Ordering::Relaxed))
                >= p.window
            {
                if sh.stop_tx.load(Ordering::Acquire) {
                    return r;
                }
                if stalled.elapsed() > Duration::from_millis(100) {
                    // A frame was lost, so the window never opens. Go on and
                    // let the accounting show it.
                    r.window_stalls += 1;
                    break;
                }
                idler.idle();
            }
        }
        let flows = p.flows as u64;
        let base = seq;
        let queued = q.send_batch_with(p.batch, &mut |i, buf| {
            let n = base + i as u64;
            let t = &templates[(n % flows) as usize];
            buf[..t.len()].copy_from_slice(t);
            buf[PAYLOAD + 8..PAYLOAD + 16].copy_from_slice(&n.to_be_bytes());
            t.len()
        });
        match queued {
            Ok(0) => {
                r.tx_full += 1;
                if let Err(e) = q.flush() {
                    r.send_errors += 1;
                    r.error = Some(e.to_string());
                }
                idler.idle();
            }
            Ok(n) => {
                idler.moved();
                seq += n as u64;
                r.sent += n as u64;
                sh.sent.fetch_add(n as u64, Ordering::Relaxed);
            }
            Err(e) => {
                r.send_errors += 1;
                r.failed_frames += p.batch as u64;
                r.error = Some(e.to_string());
                if r.send_errors > 1_000 {
                    return r;
                }
                idler.idle();
            }
        }
    }
    let _ = q.flush();
    r
}

fn rx_thread<Q: FrameIo>(mut q: Q, p: &Params, sh: &Shared) -> RxReport {
    let mut r = RxReport {
        queue_id: q.queue_id(),
        ..RxReport::default()
    };
    let mut idler = Idler::new(p.idle);
    while !sh.stop_rx.load(Ordering::Acquire) {
        let (mut ours, mut other, mut foreign) = (0u64, 0u64, 0u64);
        let got = q.recv_batch(64, &mut |f| match classify(f, p.run_id) {
            Seen::Ours => ours += 1,
            Seen::OtherRun => other += 1,
            Seen::Foreign => foreign += 1,
        });
        match got {
            Ok(0) => idler.idle(),
            Ok(_) => {
                idler.moved();
                r.matched += ours;
                r.other_run += other;
                r.foreign += foreign;
                if ours > 0 {
                    sh.received.fetch_add(ours, Ordering::Relaxed);
                }
            }
            Err(e) => {
                r.error = Some(e.to_string());
                break;
            }
        }
    }
    r.kernel = q.kernel_counters();
    r
}

/// What one row measured, before the device counters join in.
#[derive(Debug, Default)]
struct RowCore {
    attempted: u64,
    sent: u64,
    failed_frames: u64,
    send_errors: u64,
    tx_full: u64,
    window_stalls: u64,
    unsent: u64,
    received: u64,
    other_run: u64,
    foreign: u64,
    per_queue: Vec<(u32, u64)>,
    kernel: KernelCounters,
    send_secs: f64,
    /// Seconds from the first send to the last received frame.
    rx_secs: f64,
    errors: Vec<String>,
}

fn run_row<S, R>(
    senders: Vec<S>,
    receivers: Vec<R>,
    p: &Params,
    pending: &(dyn Fn(&mut S) -> u64 + Sync),
) -> RowCore
where
    S: FrameIo + 'static,
    R: FrameIo + 'static,
{
    let sh = Shared::default();
    let sh = &sh;
    std::thread::scope(|s| {
        let rx: Vec<_> = receivers
            .into_iter()
            .map(|q| s.spawn(move || rx_thread(q, p, sh)))
            .collect();
        std::thread::sleep(Duration::from_millis(200));
        let start = Instant::now();
        let tx: Vec<_> = senders
            .into_iter()
            .map(|q| s.spawn(move || tx_thread(q, p, sh, pending)))
            .collect();
        std::thread::sleep(p.duration);
        sh.stop_tx.store(true, Ordering::Release);
        // Count nothing as in flight until every sender has queued its last
        // frame: a sender inside its last batch adds to `sent` after the
        // frames are already on the wire.
        let until = Instant::now() + Duration::from_secs(5);
        while sh.tx_done.load(Ordering::Acquire) < tx.len() && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(1));
        }
        let send_secs = start.elapsed().as_secs_f64();
        // Drain: until everything arrived, or nothing new came for `quiet`.
        let (mut last, mut last_change) = (sh.received.load(Ordering::Relaxed), Instant::now());
        let drain_start = Instant::now();
        loop {
            std::thread::sleep(Duration::from_millis(5));
            let now = sh.received.load(Ordering::Relaxed);
            if now != last {
                (last, last_change) = (now, Instant::now());
            }
            let sent = sh.sent.load(Ordering::Relaxed);
            if now >= sent
                || last_change.elapsed() >= p.quiet
                || drain_start.elapsed() >= p.drain_max
            {
                break;
            }
        }
        let rx_secs = last_change
            .duration_since(start)
            .as_secs_f64()
            .max(send_secs.min(1e-3));
        sh.stop_rx.store(true, Ordering::Release);
        let tx: Vec<TxReport> = tx
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect();
        let rx: Vec<RxReport> = rx
            .into_iter()
            .map(|h| h.join().unwrap_or_default())
            .collect();
        let mut core = RowCore {
            send_secs,
            rx_secs,
            ..RowCore::default()
        };
        for t in &tx {
            core.sent += t.sent;
            core.failed_frames += t.failed_frames;
            core.send_errors += t.send_errors;
            core.tx_full += t.tx_full;
            core.window_stalls += t.window_stalls;
            core.unsent += t.unsent;
            core.errors.extend(t.error.iter().cloned());
        }
        core.attempted = core.sent + core.failed_frames;
        for r in &rx {
            core.received += r.matched;
            core.other_run += r.other_run;
            core.foreign += r.foreign;
            core.per_queue.push((r.queue_id, r.matched));
            core.errors.extend(r.error.iter().cloned());
            if let Some(k) = r.kernel {
                core.kernel.rx_dropped += k.rx_dropped;
                core.kernel.rx_ring_full += k.rx_ring_full;
                core.kernel.rx_fill_ring_empty_descs += k.rx_fill_ring_empty_descs;
                core.kernel.rx_invalid_descs += k.rx_invalid_descs;
            }
        }
        core
    })
}

// ------------------------------------------------------------ accounting

#[derive(Debug, PartialEq, Eq)]
struct Account {
    attempted: u64,
    received: u64,
    /// `(name, frames)` of every named drop counter.
    named: Vec<(String, u64)>,
    named_total: u64,
    /// Frames that no counter explains (negative: the counters overlap).
    residual: i128,
    ok: bool,
}

/// Every frame attempted is received, in a named counter, or unexplained.
fn account(core: &RowCore, extra: &[(String, u64)]) -> Account {
    let mut named: Vec<(String, u64)> = vec![
        ("send_failed".into(), core.failed_frames),
        ("tx_unsent_at_end".into(), core.unsent),
        ("kernel_rx_dropped".into(), core.kernel.rx_dropped),
        ("kernel_rx_ring_full".into(), core.kernel.rx_ring_full),
        (
            "kernel_rx_fill_ring_empty".into(),
            core.kernel.rx_fill_ring_empty_descs,
        ),
        ("kernel_rx_invalid".into(), core.kernel.rx_invalid_descs),
    ];
    named.extend(extra.iter().cloned());
    // The kernel socket counters and the device counters are views of the same
    // receive drops (a frame that finds the fill ring empty is counted by the
    // socket in two counters and by the device once), so the receive loss is
    // the largest view and not the sum. Everything else adds up.
    let get = |name: &str| {
        named
            .iter()
            .filter(|(k, _)| k == name)
            .map(|(_, v)| *v)
            .sum::<u64>()
    };
    let view_socket = get("kernel_rx_dropped") + get("kernel_rx_ring_full");
    let view_fill = get("kernel_rx_fill_ring_empty");
    let view_device: u64 = named
        .iter()
        .filter(|(k, _)| k.starts_with("device_rx_"))
        .map(|(_, v)| v)
        .sum();
    let overlapping: u64 = named
        .iter()
        .filter(|(k, _)| {
            matches!(
                k.as_str(),
                "kernel_rx_dropped" | "kernel_rx_ring_full" | "kernel_rx_fill_ring_empty"
            ) || k.starts_with("device_rx_")
        })
        .map(|(_, v)| v)
        .sum();
    let all: u64 = named.iter().map(|(_, v)| v).sum();
    let named_total = all - overlapping + view_socket.max(view_fill).max(view_device);
    let residual = i128::from(core.attempted) - i128::from(core.received) - i128::from(named_total);
    Account {
        attempted: core.attempted,
        received: core.received,
        named,
        named_total,
        residual,
        ok: residual <= 0 && core.attempted > 0,
    }
}

// --------------------------------------------------------------- readings

fn tool(args: &[&str]) -> String {
    Command::new(args[0])
        .args(&args[1..])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn combined(port: &str) -> Option<u32> {
    let out = tool(&["ethtool", "-l", port]);
    let current = out.split("Current hardware settings").nth(1)?;
    current
        .lines()
        .find_map(|l| l.trim().strip_prefix("Combined:"))
        .and_then(|v| v.trim().parse().ok())
}

fn link_up(port: &str) -> Option<bool> {
    let flags = std::fs::read_to_string(format!("/sys/class/net/{port}/flags")).ok()?;
    let v = u32::from_str_radix(flags.trim().trim_start_matches("0x"), 16).ok()?;
    Some(v & 1 == 1)
}

fn operstate(port: &str) -> String {
    std::fs::read_to_string(format!("/sys/class/net/{port}/operstate"))
        .map(|s| s.trim().to_owned())
        .unwrap_or_else(|_| "?".into())
}

fn mac(port: &str) -> Option<[u8; 6]> {
    let s = std::fs::read_to_string(format!("/sys/class/net/{port}/address")).ok()?;
    let mut out = [0u8; 6];
    let mut parts = s.trim().split(':');
    for b in &mut out {
        *b = u8::from_str_radix(parts.next()?, 16).ok()?;
    }
    Some(out)
}

fn netdev_stat(port: &str, name: &str) -> u64 {
    std::fs::read_to_string(format!("/sys/class/net/{port}/statistics/{name}"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

/// The sum of the `ethtool -S` counters of `port` whose name contains `needle`.
fn ethtool_sum(port: &str, needle: &str) -> u64 {
    tool(&["ethtool", "-S", port])
        .lines()
        .filter_map(|l| l.trim().split_once(':'))
        .filter(|(k, _)| k.contains(needle))
        .filter_map(|(_, v)| v.trim().parse::<u64>().ok())
        .sum()
}

/// Device counters that name a drop, read before and after a row.
#[derive(Clone, Copy, Debug, Default)]
struct DeviceSnap {
    rx_dropped: u64,
    rx_errors: u64,
    rx_xdp_drops: u64,
    tx_dropped: u64,
    tx_errors: u64,
}

fn device_snap(sender: &str, receiver: &str) -> DeviceSnap {
    DeviceSnap {
        rx_dropped: netdev_stat(receiver, "rx_dropped"),
        rx_errors: netdev_stat(receiver, "rx_errors"),
        rx_xdp_drops: ethtool_sum(receiver, "xdp_drops"),
        tx_dropped: netdev_stat(sender, "tx_dropped"),
        tx_errors: netdev_stat(sender, "tx_errors"),
    }
}

fn device_named(before: DeviceSnap, after: DeviceSnap) -> Vec<(String, u64)> {
    let d = |a: u64, b: u64| b.saturating_sub(a);
    vec![
        (
            "device_rx_dropped".into(),
            d(before.rx_dropped, after.rx_dropped),
        ),
        (
            "device_rx_errors".into(),
            d(before.rx_errors, after.rx_errors),
        ),
        (
            "device_rx_xdp_drops".into(),
            d(before.rx_xdp_drops, after.rx_xdp_drops),
        ),
        (
            "device_tx_dropped".into(),
            d(before.tx_dropped, after.tx_dropped),
        ),
        (
            "device_tx_errors".into(),
            d(before.tx_errors, after.tx_errors),
        ),
    ]
}

/// `(total, steal)` jiffies of the first line of `/proc/stat`.
fn parse_cpu_line(stat: &str) -> Option<(u64, u64)> {
    let line = stat.lines().find(|l| l.starts_with("cpu "))?;
    let v: Vec<u64> = line
        .split_whitespace()
        .skip(1)
        .filter_map(|x| x.parse().ok())
        .collect();
    // user nice system idle iowait irq softirq steal; guest is inside user.
    (v.len() >= 8).then(|| (v[..8].iter().sum(), v[7]))
}

fn cpu_times() -> (u64, u64) {
    std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|s| parse_cpu_line(&s))
        .unwrap_or((0, 0))
}

/// utime + stime of this process in clock ticks, from `/proc/self/stat`.
fn parse_proc_ticks(stat: &str) -> Option<u64> {
    let rest = stat.rsplit_once(')')?.1;
    let f: Vec<&str> = rest.split_whitespace().collect();
    Some(f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?)
}

fn proc_ticks() -> u64 {
    std::fs::read_to_string("/proc/self/stat")
        .ok()
        .and_then(|s| parse_proc_ticks(&s))
        .unwrap_or(0)
}

/// Rows of S3 as `(frame bytes, queues, pps)`.
fn parse_s3(text: &str) -> Vec<(usize, u32, u64)> {
    text.lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('|').map(str::trim).collect();
            // "", kernel, mode, frame, queues, vcpu, pps, gbps, zc, ""
            (c.len() >= 9).then_some(())?;
            Some((c[3].parse().ok()?, c[4].parse().ok()?, c[6].parse().ok()?))
        })
        .collect()
}

fn s3_for(rows: &[(usize, u32, u64)], frame: usize, tx: usize) -> String {
    let q = u32::try_from(tx).unwrap_or(u32::MAX);
    let v: Vec<u64> = rows
        .iter()
        .filter(|r| r.0 == frame && r.1 == q)
        .map(|r| r.2)
        .collect();
    match (v.iter().min(), v.iter().max()) {
        (Some(lo), Some(hi)) => format!("{lo}..{hi}"),
        _ => "n/a".into(),
    }
}

// ------------------------------------------------------------- the matrix

#[derive(Debug)]
struct RowOut {
    rep: usize,
    idle: &'static str,
    ring: u32,
    tx: usize,
    frame: usize,
    core: RowCore,
    acct: Account,
    steal_pct: f64,
    cores_used: f64,
    rx_queues_ok: bool,
}

impl RowOut {
    fn fps(&self) -> f64 {
        self.core.received as f64 / self.core.rx_secs.max(1e-9)
    }
}

/// A row as measured: the core, the extra named drop counters, the steal percent,
/// the cores used, and whether every receive queue had a socket.
type RowRun = (RowCore, Vec<(String, u64)>, f64, f64, bool);

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// One comparison of one repeat.
struct Compare {
    ratio: f64,
    pairs: usize,
    change: bool,
    detail: String,
}

fn ring_compare(rows: &[&RowOut], threshold: f64) -> Option<Compare> {
    let key = |r: &RowOut| (r.idle, r.tx, r.frame);
    let by = |ring: u32| -> BTreeMap<_, (f64, u64)> {
        rows.iter()
            .filter(|r| r.ring == ring)
            .map(|r| (key(r), (r.fps(), r.acct.named_total)))
            .collect()
    };
    let (small, large) = (by(2048), by(4096));
    let pairs: Vec<(f64, f64, u64, u64)> = small
        .iter()
        .filter_map(|(k, a)| large.get(k).map(|b| (a.0, b.0, a.1, b.1)))
        .collect();
    if pairs.is_empty() {
        return None;
    }
    let ratio = mean(&pairs.iter().map(|p| p.1 / p.0.max(1.0)).collect::<Vec<_>>());
    let (d_small, d_large): (u64, u64) = (
        pairs.iter().map(|p| p.2).sum(),
        pairs.iter().map(|p| p.3).sum(),
    );
    Some(Compare {
        ratio,
        pairs: pairs.len(),
        change: ratio >= 1.0 + threshold || (d_small > 0 && d_large * 2 < d_small),
        detail: format!("named drops {d_small} at 2048 and {d_large} at 4096"),
    })
}

fn idle_compare(rows: &[&RowOut], threshold: f64) -> Option<Compare> {
    let keyi = |r: &RowOut| (r.ring, r.tx, r.frame);
    let by_idle = |idle: &str| -> BTreeMap<_, (f64, f64)> {
        rows.iter()
            .filter(|r| r.idle == idle)
            .map(|r| (keyi(r), (r.fps(), r.cores_used)))
            .collect()
    };
    let (sleep, busy) = (by_idle("sleep"), by_idle("busy"));
    let pairs: Vec<(f64, f64, f64, f64)> = sleep
        .iter()
        .filter_map(|(k, a)| busy.get(k).map(|b| (a.0, b.0, a.1, b.1)))
        .collect();
    if pairs.is_empty() {
        return None;
    }
    let ratio = mean(&pairs.iter().map(|p| p.1 / p.0.max(1.0)).collect::<Vec<_>>());
    Some(Compare {
        ratio,
        pairs: pairs.len(),
        change: ratio >= 1.0 + threshold,
        detail: format!(
            "cores used {:.2} busy and {:.2} sleeping",
            mean(&pairs.iter().map(|p| p.3).collect::<Vec<_>>()),
            mean(&pairs.iter().map(|p| p.2).collect::<Vec<_>>())
        ),
    })
}

/// Combines the repeats: a default changes only when every repeat says so.
fn combine(
    name: &str,
    what: &str,
    reps: &[Option<Compare>],
    threshold: f64,
    change: &str,
    keep: &str,
) -> String {
    let done: Vec<&Compare> = reps.iter().flatten().collect();
    if done.is_empty() {
        return format!("{name}: rows for both {what} are needed to compare");
    }
    let ratios: Vec<String> = done.iter().map(|c| format!("{:.3}", c.ratio)).collect();
    let changes = done.iter().filter(|c| c.change).count();
    let verdict = if done.len() == 1 {
        format!(
            "INDICATIVE ONLY, one repeat ({}); run with --repeats 3 or more before changing a default",
            if changes == 1 { change } else { keep }
        )
    } else if changes == done.len() {
        change.to_owned()
    } else if changes == 0 {
        keep.to_owned()
    } else {
        format!(
            "INCONCLUSIVE, {changes} of {} repeats say change; {keep}",
            done.len()
        )
    };
    format!(
        "{name}: {what} ratio per repeat {} (mean of {} pairs each), {}, threshold {:.0}%, every repeat must agree: {verdict}",
        ratios.join(" "),
        done[0].pairs,
        done[0].detail,
        threshold * 100.0
    )
}

/// The ring size and the idle behavior that the rows support. A default
/// changes only when every repeat of the matrix agrees.
fn recommend(rows: &[RowOut], threshold: f64) -> Vec<String> {
    let reps: std::collections::BTreeSet<usize> = rows.iter().map(|r| r.rep).collect();
    let of = |rep: usize| -> Vec<&RowOut> { rows.iter().filter(|r| r.rep == rep).collect() };
    let ring: Vec<_> = reps
        .iter()
        .map(|&r| ring_compare(&of(r), threshold))
        .collect();
    let idle: Vec<_> = reps
        .iter()
        .map(|&r| idle_compare(&of(r), threshold))
        .collect();
    vec![
        combine(
            "ring_size",
            "4096 over 2048 frames per second",
            &ring,
            threshold,
            "CHANGE QueueConfig::ring_size to 4096",
            "KEEP QueueConfig::ring_size at 2048",
        ),
        combine(
            "idle",
            "busy polling over the idle sleep frames per second",
            &idle,
            threshold,
            "CHANGE DatapathConfig: raise spin_passes (busy polling pays)",
            "KEEP DatapathConfig spin_passes and idle_sleep",
        ),
    ]
}

struct Matrix {
    tx: Vec<usize>,
    frames: Vec<usize>,
    rings: Vec<u32>,
    idles: Vec<IdleMode>,
}

struct Settings {
    sender: String,
    receiver: String,
    seconds: f64,
    window: u64,
    flows: usize,
    batch: usize,
    repeats: usize,
    quiet_ms: u64,
}

fn params(
    s: &Settings,
    frame: usize,
    idle: IdleMode,
    run: u32,
    macs: ([u8; 6], [u8; 6]),
) -> Params {
    Params {
        frame_len: frame,
        duration: Duration::from_secs_f64(s.seconds),
        quiet: Duration::from_millis(s.quiet_ms),
        drain_max: Duration::from_secs(5),
        window: s.window,
        flows: s.flows,
        idle,
        run_id: run,
        src_mac: macs.0,
        dst_mac: macs.1,
        batch: s.batch,
    }
}

fn print_row(r: &RowOut, s3: &[(usize, u32, u64)]) {
    let c = &r.core;
    say(&format!(
        "row idle={} ring={} tx_queues={} frame={} attempted={} sent={} received={} \
         send_fps={:.0} rx_fps={:.0} pct_of_813k={:.1} s3_pps={} steal_pct={:.2} cores_used={:.2} \
         tx_full={} window_stalls={} foreign={} other_run={}",
        r.idle,
        r.ring,
        r.tx,
        r.frame,
        c.attempted,
        c.sent,
        c.received,
        c.sent as f64 / c.send_secs.max(1e-9),
        r.fps(),
        r.fps() / TARGET_FPS * 100.0,
        s3_for(s3, r.frame, r.tx),
        r.steal_pct,
        r.cores_used,
        c.tx_full,
        c.window_stalls,
        c.foreign,
        c.other_run,
    ));
    let named: Vec<String> = r
        .acct
        .named
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    say(&format!(
        "account idle={} ring={} tx_queues={} frame={} {} named_total={} residual={} \
         receive_sockets_complete={} verdict={}",
        r.idle,
        r.ring,
        r.tx,
        r.frame,
        named.join(" "),
        r.acct.named_total,
        r.acct.residual,
        r.rx_queues_ok,
        if r.acct.ok && r.rx_queues_ok {
            "ok"
        } else {
            "FAIL"
        },
    ));
    let q: Vec<String> = c
        .per_queue
        .iter()
        .map(|(q, n)| format!("q{q}={n}"))
        .collect();
    say(&format!(
        "rxq idle={} ring={} tx_queues={} frame={} {}",
        r.idle,
        r.ring,
        r.tx,
        r.frame,
        q.join(" ")
    ));
    for e in c.errors.iter().take(3) {
        say(&format!(
            "error row={}/{}/{}/{} {e}",
            r.idle, r.ring, r.tx, r.frame
        ));
    }
}

fn print_table(rows: &[RowOut], s3: &[(usize, u32, u64)]) {
    say("table | idle | ring | tx queues | frame | rx fps | % of 813,000 | S3 pps (same frame, same queues) | steal % | residual | verdict");
    for r in rows {
        say(&format!(
            "table | {} | {} | {} | {} | {:.0} | {:.1} | {} | {:.2} | {} | {}",
            r.idle,
            r.ring,
            r.tx,
            r.frame,
            r.fps(),
            r.fps() / TARGET_FPS * 100.0,
            s3_for(s3, r.frame, r.tx),
            r.steal_pct,
            r.acct.residual,
            if r.acct.ok && r.rx_queues_ok {
                "ok"
            } else {
                "FAIL"
            }
        ));
    }
}

/// Puts the channel counts and the link state back.
struct Restore {
    ports: Vec<(String, Option<u32>, Option<bool>)>,
    done: bool,
}

impl Restore {
    fn new(ports: &[&str]) -> Self {
        Self {
            ports: ports
                .iter()
                .map(|p| ((*p).to_owned(), combined(p), link_up(p)))
                .collect(),
            done: false,
        }
    }
    fn finish(&mut self) {
        if std::mem::replace(&mut self.done, true) {
            return;
        }
        for (port, chans, up) in &self.ports {
            if let Some(n) = chans {
                if combined(port) != Some(*n) {
                    let _ = tool(&["ethtool", "-L", port, "combined", &n.to_string()]);
                }
            }
            if let Some(up) = up {
                if link_up(port) != Some(*up) {
                    let _ = tool(&["ip", "link", "set", port, if *up { "up" } else { "down" }]);
                }
            }
            say(&format!(
                "restore port={port} combined_before={} combined_now={} up_before={} up_now={} operstate={}",
                chans.map_or("?".into(), |n| n.to_string()),
                combined(port).map_or("?".into(), |n| n.to_string()),
                up.map_or("?".into(), |n| n.to_string()),
                link_up(port).map_or("?".into(), |n| n.to_string()),
                operstate(port),
            ));
        }
    }
}

impl Drop for Restore {
    fn drop(&mut self) {
        self.finish();
    }
}

fn open_retry(cfg: &PortConfig) -> Result<fps_backend_afxdp::OpenedPort, String> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match open_port(cfg) {
            Ok(p) => return Ok(p),
            Err(e) => {
                let text = format!("{e} {e:?}");
                if Instant::now() < deadline
                    && (text.contains("code: 16")
                        || text.contains("os error 16")
                        || text.contains("busy"))
                {
                    std::thread::sleep(Duration::from_millis(100));
                    continue;
                }
                return Err(format!("opening {}: {e:?} (use --combined N if the device has fewer queues than --tx-queues)", cfg.interface));
            }
        }
    }
}

fn modes(p: &fps_backend_afxdp::OpenedPort) -> String {
    p.info
        .queues
        .iter()
        .map(|q| format!("q{}:{:?}", q.queue_id, q.bound))
        .chain(
            p.info
                .rx_only
                .iter()
                .map(|q| format!("rxonly{}:{:?}", q.queue_id, q.bound)),
        )
        .collect::<Vec<_>>()
        .join(",")
}

#[allow(clippy::too_many_lines)]
fn real_row(s: &Settings, ring: u32, tx: usize, p: &Params) -> Result<RowRun, String> {
    let qc = QueueConfig {
        ring_size: ring,
        batch: s.batch,
        mode: BindMode::Auto,
        ..QueueConfig::default()
    };
    let ids: Vec<u32> = (0..u32::try_from(tx).unwrap_or(1)).collect();
    let mut a = open_retry(&PortConfig {
        interface: s.sender.clone(),
        queues: ids,
        queue: qc.clone(),
        promiscuous: true,
    })?;
    let mut b = open_retry(&PortConfig {
        interface: s.receiver.clone(),
        queues: vec![0],
        queue: qc,
        promiscuous: true,
    })?;
    for (name, role, port) in [(&s.sender, "sender", &a), (&s.receiver, "receiver", &b)] {
        let only: Vec<String> = port
            .info
            .rx_only
            .iter()
            .map(|q| q.queue_id.to_string())
            .collect();
        say(&format!(
            "queues role={role} port={name} ring={ring} xdp={:?} rx_before={} tx_before={} rx_after={} \
             tx_after={} sockets={} rx_only=[{}] combined_now={} modes={}",
            port.info.xdp_mode,
            port.info.rx_queues_before,
            port.info.tx_queues_before,
            port.info.rx_queues_after,
            port.info.tx_queues_after,
            port.queues.len() + port.rx_only.len(),
            only.join(","),
            combined(name).map_or("?".into(), |n| n.to_string()),
            modes(port),
        ));
    }
    let complete = (b.queues.len() + b.rx_only.len()) as u32 == b.info.rx_queues_after
        && b.info.rx_queues_after > 0;
    let senders = std::mem::take(&mut a.queues);
    let mut receivers = std::mem::take(&mut b.queues);
    receivers.append(&mut b.rx_only);
    let before = device_snap(&s.sender, &s.receiver);
    let (cpu0, ticks0, t0) = (cpu_times(), proc_ticks(), Instant::now());
    let core = run_row(senders, receivers, p, &|q: &mut AfXdpQueue| {
        u64::from(ring).saturating_sub(q.tx_frames_free() as u64)
    });
    let (cpu1, ticks1, secs) = (cpu_times(), proc_ticks(), t0.elapsed().as_secs_f64());
    let after = device_snap(&s.sender, &s.receiver);
    let dt = cpu1.0.saturating_sub(cpu0.0).max(1);
    let steal = cpu1.1.saturating_sub(cpu0.1) as f64 / dt as f64 * 100.0;
    let cores = ticks1.saturating_sub(ticks0) as f64 / 100.0 / secs.max(1e-9);
    drop(a);
    drop(b);
    Ok((core, device_named(before, after), steal, cores, complete))
}

fn memory_row(ring: u32, tx: usize, p: &Params) -> (RowCore, Vec<(String, u64)>, f64, f64, bool) {
    let (a, b) = spread_pair(SpreadConfig {
        rx_queues: 8,
        tx_queues: tx,
        depth: ring as usize,
        max_frame_len: 1792,
        seed: 7,
    });
    let counters = b.counters.clone();
    let senders = a.queues;
    let mut receivers = b.queues;
    receivers.extend(b.rx_only);
    let (cpu0, ticks0, t0) = (cpu_times(), proc_ticks(), Instant::now());
    let core = run_row(senders, receivers, p, &|_| 0);
    let (cpu1, ticks1, secs) = (cpu_times(), proc_ticks(), t0.elapsed().as_secs_f64());
    let dropped: u64 = counters.dropped().iter().sum();
    let dt = cpu1.0.saturating_sub(cpu0.0).max(1);
    let steal = cpu1.1.saturating_sub(cpu0.1) as f64 / dt as f64 * 100.0;
    let cores = ticks1.saturating_sub(ticks0) as f64 / 100.0 / secs.max(1e-9);
    (
        core,
        vec![("memory_rx_dropped".into(), dropped)],
        steal,
        cores,
        true,
    )
}

fn run_matrix(
    s: &Settings,
    m: &Matrix,
    memory: bool,
    macs: ([u8; 6], [u8; 6]),
) -> (Vec<RowOut>, Option<String>) {
    let mut rows = Vec::new();
    let mut run = std::process::id();
    for rep in 1..=s.repeats {
        for &idle in &m.idles {
            for &ring in &m.rings {
                for &tx in &m.tx {
                    for &frame in &m.frames {
                        run = run.wrapping_add(1);
                        let p = params(s, frame, idle, run, macs);
                        let (core, extra, steal_pct, cores_used, rx_queues_ok) = if memory {
                            memory_row(ring, tx, &p)
                        } else {
                            match real_row(s, ring, tx, &p) {
                                Ok(r) => r,
                                Err(e) => return (rows, Some(e)),
                            }
                        };
                        let acct = account(&core, &extra);
                        rows.push(RowOut {
                            rep,
                            idle: idle.name(),
                            ring,
                            tx,
                            frame,
                            core,
                            acct,
                            steal_pct,
                            cores_used,
                            rx_queues_ok,
                        });
                        if let Some(r) = rows.last() {
                            print_row(r, &parse_s3(S3_RESULTS));
                        }
                    }
                }
            }
        }
    }
    (rows, None)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match real_main(&args) {
        Ok(code) => std::process::exit(code),
        Err(e) => {
            eprintln!("frame_rate: {e}");
            std::process::exit(2);
        }
    }
}

fn real_main(args: &[String]) -> Result<i32, String> {
    let memory = args.iter().any(|a| a == "--memory");
    let sender = arg(args, "--sender").unwrap_or_else(|| "eth1".into());
    let receiver = arg(args, "--receiver").unwrap_or_else(|| "eth2".into());
    if !memory
        && !args.iter().any(|a| a == "--allow-ports")
        && (sender != "eth1" || receiver != "eth2")
    {
        return Err("this test touches only eth1 and eth2; other names need --allow-ports".into());
    }
    let tx = list(args, "--tx-queues", &[1usize, 4])?;
    let frames = list(args, "--frames", &[64usize, 1500])?;
    let rings = list(args, "--rings", &[2048u32, 4096])?;
    let idle_names = list::<String>(args, "--idle", &["busy".into(), "sleep".into()])?;
    let spin: u32 = arg(args, "--spin-passes")
        .and_then(|v| v.parse().ok())
        .unwrap_or(256);
    let sleep_us: u64 = arg(args, "--idle-sleep-us")
        .and_then(|v| v.parse().ok())
        .unwrap_or(30);
    let mut idles = Vec::new();
    for n in &idle_names {
        idles.push(match n.as_str() {
            "busy" => IdleMode::Busy,
            "sleep" => IdleMode::Sleep {
                spin,
                sleep: Duration::from_micros(sleep_us),
            },
            other => return Err(format!("--idle: {other:?} is not busy or sleep")),
        });
    }
    if frames.iter().any(|f| !(MIN_FRAME..=1792).contains(f)) {
        return Err(format!("--frames: lengths from {MIN_FRAME} to 1792"));
    }
    let settings = Settings {
        sender: sender.clone(),
        receiver: receiver.clone(),
        seconds: arg(args, "--seconds")
            .and_then(|v| v.parse().ok())
            .unwrap_or(5.0),
        window: arg(args, "--window")
            .and_then(|v| v.parse().ok())
            .unwrap_or(1024),
        flows: arg(args, "--flows")
            .and_then(|v| v.parse().ok())
            .unwrap_or(256),
        batch: arg(args, "--batch")
            .and_then(|v| v.parse().ok())
            .unwrap_or(32),
        quiet_ms: arg(args, "--quiet-ms")
            .and_then(|v| v.parse().ok())
            .unwrap_or(500),
        repeats: arg(args, "--repeats")
            .and_then(|v| v.parse().ok())
            .unwrap_or(3)
            .max(1),
    };
    let s3 = parse_s3(S3_RESULTS);
    say(&format!(
        "host kernel={} vcpus={} memory_mode={memory} seconds={} window={} flows={} repeats={} batch={} spin_passes={spin} idle_sleep_us={sleep_us} target_fps={TARGET_FPS}",
        std::fs::read_to_string("/proc/sys/kernel/osrelease").unwrap_or_default().trim(),
        std::thread::available_parallelism().map_or(0, usize::from),
        settings.seconds, settings.window, settings.flows, settings.repeats, settings.batch,
    ));
    say(&format!("s3 rows={} source=spikes/s3-afxdp/RESULTS.md (DPDK testpmd between two guests, 1 and 2 queues, small host, indicative)", s3.len()));
    let matrix = Matrix {
        tx,
        frames,
        rings,
        idles,
    };
    if memory {
        let (rows, err) = run_matrix(
            &settings,
            &matrix,
            true,
            ([2, 0, 0, 0, 0, 1], [2, 0, 0, 0, 0, 2]),
        );
        return Ok(finish(&rows, err, &s3));
    }
    let (Some(src), Some(dst)) = (mac(&sender), mac(&receiver)) else {
        return Err("cannot read the MAC addresses of the two ports".into());
    };
    let ports = [sender.as_str(), receiver.as_str()];
    let mut restore = Restore::new(&ports);
    for p in ports {
        say(&format!(
            "ports port={p} driver={} combined={} up={} operstate={} mac={}",
            tool(&["ethtool", "-i", p])
                .lines()
                .find_map(|l| l.strip_prefix("driver:"))
                .unwrap_or("?")
                .trim(),
            combined(p).map_or("?".into(), |n| n.to_string()),
            link_up(p).map_or("?".into(), |n| n.to_string()),
            operstate(p),
            std::fs::read_to_string(format!("/sys/class/net/{p}/address"))
                .unwrap_or_default()
                .trim(),
        ));
    }
    if let Some(n) = arg(args, "--combined").and_then(|v| v.parse::<u32>().ok()) {
        for p in ports {
            let _ = tool(&["ethtool", "-L", p, "combined", &n.to_string()]);
        }
    }
    let result = run_matrix(&settings, &matrix, false, (src, dst));
    restore.finish();
    Ok(finish(&result.0, result.1, &s3))
}

fn finish(rows: &[RowOut], err: Option<String>, s3: &[(usize, u32, u64)]) -> i32 {
    if let Some(e) = &err {
        say(&format!(
            "error the run stopped after {} rows: {e}",
            rows.len()
        ));
    }
    print_table(rows, s3);
    for line in recommend(rows, 0.10) {
        say(&format!("recommend {line}"));
    }
    i32::from(err.is_some() || rows.iter().any(|r| !(r.acct.ok && r.rx_queues_ok)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quick(frame: usize, idle: IdleMode, window: u64) -> Params {
        Params {
            frame_len: frame,
            duration: Duration::from_millis(300),
            quiet: Duration::from_millis(150),
            drain_max: Duration::from_secs(2),
            window,
            flows: 64,
            idle,
            run_id: 77,
            src_mac: [2, 0, 0, 0, 0, 1],
            dst_mac: [2, 0, 0, 0, 0, 2],
            batch: 32,
        }
    }

    const SLEEP: IdleMode = IdleMode::Sleep {
        spin: 256,
        sleep: Duration::from_micros(30),
    };

    #[test]
    fn frames_have_a_valid_header_and_are_recognized() {
        let p = quick(64, SLEEP, 0);
        let f = template(&p, 5);
        assert_eq!(f.len(), 64);
        // A header that includes its own checksum sums to zero.
        assert_eq!(ip_checksum(&f[ETH_LEN..ETH_LEN + IP_LEN]), 0);
        assert_eq!(classify(&f, 77), Seen::Ours);
        assert_eq!(classify(&f, 78), Seen::OtherRun);
        assert_eq!(classify(&f[..40], 77), Seen::Foreign);
        let mut arp = f.clone();
        arp[12..14].copy_from_slice(&0x0806u16.to_be_bytes());
        assert_eq!(classify(&arp, 77), Seen::Foreign);
        assert_ne!(
            template(&p, 6)[PAYLOAD - 8..PAYLOAD - 6],
            f[PAYLOAD - 8..PAYLOAD - 6]
        );
    }

    #[test]
    fn every_frame_is_received_when_every_queue_has_a_reader() {
        for (tx, frame) in [(1, 64), (4, 1500)] {
            let (a, b) = spread_pair(SpreadConfig {
                rx_queues: 8,
                tx_queues: tx,
                depth: 2048,
                max_frame_len: 1792,
                seed: 3,
            });
            let counters = b.counters.clone();
            let mut rx = b.queues;
            rx.extend(b.rx_only);
            let core = run_row(a.queues, rx, &quick(frame, SLEEP, 512), &|_| 0);
            let acct = account(
                &core,
                &[("memory_rx_dropped".into(), counters.dropped().iter().sum())],
            );
            assert!(core.sent > 1_000, "sent {}", core.sent);
            assert_eq!(core.received, core.sent);
            assert_eq!(acct.residual, 0);
            assert!(acct.ok);
            // The flows spread over the queues, so more than one received.
            assert!(core.per_queue.iter().filter(|q| q.1 > 0).count() > 1);
            assert_eq!(core.per_queue.len(), 8);
        }
    }

    #[test]
    fn frames_to_a_queue_without_a_reader_land_in_a_named_counter() {
        let (a, b) = spread_pair(SpreadConfig {
            rx_queues: 8,
            tx_queues: 4,
            depth: 256,
            max_frame_len: 1792,
            seed: 3,
        });
        let counters = b.counters.clone();
        // Bug 746: the receiver has a socket on its four queues only.
        let core = run_row(a.queues, b.queues, &quick(64, IdleMode::Busy, 0), &|_| 0);
        let dropped: u64 = counters.dropped().iter().sum();
        assert!(dropped > 0);
        assert!(core.received < core.sent);
        let named = [("memory_rx_dropped".to_owned(), dropped)];
        let acct = account(&core, &named);
        // The four queues that nobody reads hold 256 frames each in their
        // rings: those are neither received nor dropped, so the accounting
        // shows them as unexplained, which is how a missing socket looks.
        assert_eq!(acct.residual, 4 * 256, "{acct:?}");
        assert!(!acct.ok);
        // Without the counter the same row has frames that nothing explains.
        let bare = account(&core, &[]);
        assert!(bare.residual > 0 && !bare.ok);
    }

    #[test]
    fn accounting_flags_unexplained_and_tolerates_overlap() {
        let core = RowCore {
            attempted: 100,
            sent: 90,
            failed_frames: 10,
            received: 70,
            kernel: KernelCounters {
                rx_dropped: 20,
                ..KernelCounters::default()
            },
            ..RowCore::default()
        };
        // 100 = 70 received + 10 send_failed + 20 kernel.
        assert_eq!(account(&core, &[]).residual, 0);
        assert_eq!(account(&core, &[("x".into(), 5)]).residual, -5);
        // Two views of the same 20 drops are not 40.
        let views = [
            ("kernel_rx_fill_ring_empty".to_owned(), 20),
            ("device_rx_dropped".to_owned(), 20),
        ];
        assert_eq!(account(&core, &views).residual, 0);
        let lost = RowCore {
            received: 60,
            ..core
        };
        let a = account(&lost, &[]);
        assert_eq!(a.residual, 10);
        assert!(!a.ok);
    }

    #[test]
    fn parses_proc_stat_and_proc_self_stat() {
        let stat = "cpu  100 5 50 1000 20 3 7 11 0 0\ncpu0 1 1 1 1 1 1 1 1 0 0\n";
        assert_eq!(
            parse_cpu_line(stat),
            Some((100 + 5 + 50 + 1000 + 20 + 3 + 7 + 11, 11))
        );
        assert_eq!(parse_cpu_line("intr 1\n"), None);
        let own = "42 (a b) c) S 1 2 3 4 5 6 7 8 9 10 111 222 0 0";
        assert_eq!(parse_proc_ticks(own), Some(333));
    }

    #[test]
    fn the_s3_rows_are_read_from_the_results_file() {
        let rows = parse_s3(S3_RESULTS);
        assert_eq!(rows.len(), 16);
        assert_eq!(s3_for(&rows, 1500, 2), "705670..866294");
        assert_eq!(s3_for(&rows, 64, 1), "900364..929874");
        assert_eq!(s3_for(&rows, 64, 4), "n/a");
    }

    fn row(rep: usize, idle: &'static str, ring: u32, fps: u64, drops: u64, cores: f64) -> RowOut {
        RowOut {
            rep,
            idle,
            ring,
            tx: 1,
            frame: 1500,
            core: RowCore {
                received: fps,
                rx_secs: 1.0,
                attempted: fps + drops,
                ..RowCore::default()
            },
            acct: Account {
                attempted: fps + drops,
                received: fps,
                named: vec![],
                named_total: drops,
                residual: 0,
                ok: true,
            },
            steal_pct: 0.0,
            cores_used: cores,
            rx_queues_ok: true,
        }
    }

    /// Four rows of one repeat: sleep and busy at 2048, sleep and busy at 4096.
    fn rep_rows(rep: usize, v: [u64; 4], drops: [u64; 2]) -> Vec<RowOut> {
        vec![
            row(rep, "sleep", 2048, v[0], drops[0], 2.0),
            row(rep, "sleep", 4096, v[1], drops[1], 2.0),
            row(rep, "busy", 2048, v[2], 0, 6.0),
            row(rep, "busy", 4096, v[3], 0, 6.0),
        ]
    }

    #[test]
    fn recommendations_need_every_repeat_to_agree() {
        let flat: Vec<RowOut> = (1..=3)
            .flat_map(|r| rep_rows(r, [800_000, 810_000, 820_000, 815_000], [0, 0]))
            .collect();
        let r = recommend(&flat, 0.10);
        assert!(
            r[0].contains("KEEP QueueConfig::ring_size at 2048"),
            "{}",
            r[0]
        );
        assert!(r[1].contains("KEEP DatapathConfig"), "{}", r[1]);
        let better: Vec<RowOut> = (1..=3)
            .flat_map(|r| rep_rows(r, [500_000, 600_000, 800_000, 900_000], [0, 0]))
            .collect();
        let r = recommend(&better, 0.10);
        assert!(
            r[0].contains("CHANGE QueueConfig::ring_size to 4096"),
            "{}",
            r[0]
        );
        assert!(!r[0].contains("INCONCLUSIVE"));
        assert!(r[1].contains("CHANGE DatapathConfig"), "{}", r[1]);
        // The two runs of the guest: one repeat says 2.38x, the other 0.985x.
        let mut mixed = rep_rows(1, [500_000, 1_190_000, 800_000, 800_000], [0, 0]);
        mixed.extend(rep_rows(2, [800_000, 788_000, 800_000, 800_000], [0, 0]));
        let r = recommend(&mixed, 0.10);
        assert!(r[0].contains("INCONCLUSIVE, 1 of 2 repeats"), "{}", r[0]);
        assert!(r[0].contains("KEEP QueueConfig::ring_size"), "{}", r[0]);
        // One repeat is indicative only.
        let r = recommend(
            &rep_rows(1, [500_000, 600_000, 800_000, 900_000], [0, 0]),
            0.10,
        );
        assert!(r[0].contains("INDICATIVE ONLY"), "{}", r[0]);
        let drops: Vec<RowOut> = (1..=2)
            .flat_map(|r| rep_rows(r, [800_000, 800_000, 800_000, 800_000], [900, 100]))
            .collect();
        assert!(recommend(&drops, 0.10)[0].contains("CHANGE QueueConfig::ring_size"));
        assert!(recommend(&[], 0.10)[0].contains("are needed"));
    }

    /// A sender that holds its last frames in the ring until flushed twice, as
    /// a transmit ring does when the kernel was busy: the drain must keep
    /// flushing, and a frame that stays is named, not silently lost.
    #[test]
    fn frames_left_in_the_transmit_ring_are_drained_or_named() {
        let (a, b) = spread_pair(SpreadConfig {
            rx_queues: 2,
            tx_queues: 1,
            depth: 256,
            max_frame_len: 1792,
            seed: 1,
        });
        let mut rx = b.queues;
        rx.extend(b.rx_only);
        let core = run_row(a.queues, rx, &quick(64, SLEEP, 128), &|_| 0);
        assert_eq!(core.unsent, 0);
        let stuck = RowCore { unsent: 7, ..core };
        let acct = account(&stuck, &[]);
        assert!(acct
            .named
            .iter()
            .any(|(k, v)| k == "tx_unsent_at_end" && *v == 7));
    }

    #[test]
    fn the_memory_matrix_runs_end_to_end() {
        let s = Settings {
            sender: "eth1".into(),
            receiver: "eth2".into(),
            seconds: 0.2,
            window: 512,
            flows: 64,
            batch: 32,
            repeats: 2,
            quiet_ms: 500,
        };
        let m = Matrix {
            tx: vec![1, 4],
            frames: vec![64, 1500],
            rings: vec![2048, 4096],
            idles: vec![IdleMode::Busy, SLEEP],
        };
        let (rows, err) = run_matrix(&s, &m, true, ([2, 0, 0, 0, 0, 1], [2, 0, 0, 0, 0, 2]));
        assert!(err.is_none());
        assert_eq!(rows.len(), 32);
        assert!(
            rows.iter().all(|r| r.acct.ok && r.rx_queues_ok),
            "{rows:#?}"
        );
        assert_eq!(finish(&rows, None, &parse_s3(S3_RESULTS)), 0);
    }
}
