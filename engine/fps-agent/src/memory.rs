// SPDX-License-Identifier: GPL-3.0-only
//! The memory guard of a run (bug 754).
//!
//! An open loop schedule starts sessions at its rate whether or not the
//! earlier ones finished, and a closed loop schedule asks for as many held
//! sessions as the plan says. Every live session side costs memory, so a load
//! that the host cannot carry used to grow the agent until the kernel's OOM
//! killer ended it without a verdict (QA-06, 16 GiB guest).
//!
//! The guard sits between the workers and their transport. It counts the live
//! TCP session sides of the process, from the start of `connect` or the return
//! of `accept` until the session value drops, and it refuses a new side in two
//! cases:
//!
//! - **ceiling:** the live sides would pass the ceiling, which is the memory
//!   budget divided by the cost of one session side;
//! - **pressure:** the host's available memory is under a floor, which a
//!   monitor thread checks every [`PROBE_INTERVAL`]. The ceiling rests on a
//!   measured cost, and the pressure brake covers a cost that grew since.
//!
//! A refused `connect` fails with [`io::ErrorKind::OutOfMemory`] after a short
//! pause, so the schedule counts a failed session with the catalog reason
//! `internal`, and a closed loop schedule does not spin. A refused `accept`
//! resets the peer, which then counts a failed session of its own. Every
//! refusal is also counted here. The standalone mode (`run`) logs the counts and
//! ends with the verdict `fail`, and the controller mode (`connect`) logs them
//! through `tracing` at the start and the end of every run, so a refusal is
//! never silent in either mode.
//!
//! # Starts that are not live sides (bug 772)
//!
//! An open loop starts a session at its rate whether or not the earlier ones
//! ended, and a start owns its task and session state before `connect` reaches
//! the guard, and after a refusal while it waits out [`REFUSE_PAUSE`]. Three
//! bounds cover them and the cost that grows under overload: at most
//! [`PAUSE_SLOTS`] refusals of an open loop worker wait at once (a closed loop
//! worker waits with every refusal, so that it does not restart one at once);
//! every open loop worker may have open its rate share of the client share of
//! the ceiling plus [`START_SLACK`] sessions, and the schedule drops the starts
//! beyond that, which the report counts as refused (`held back`, bug 780;
//! [`guard_workers`]); and the monitor thread refuses a side when the resident
//! size of the process grew by the whole budget, whatever the count of live
//! sides says ([`Guard::set_rss`]). The budget of the two processes of the kernel
//! arm is [`shared_budget_of`], which leaves the kernel more than [`budget_of`].
//!
//! # Cost of a session side
//!
//! Measured on the local veth pair with the release build (`heaptrack` is not
//! installed, so `valgrind --tool=massif` gave the allocation sites and
//! `/proc/PID/status` the resident size):
//!
//! | backend | held session | one side |
//! |---|---|---|
//! | kernel | 15.5 KiB RSS per process, about 4 KiB of kernel socket memory | 20 KiB |
//! | AF_XDP | 30.5 KiB for both sides in one process | 15.3 KiB (18 KiB with margin) |
//!
//! These are the figures after bug #759. Before it, a side cost 74 KiB
//! (kernel) and 75 KiB (AF_XDP).
//!
//! Before bug #759, 64 KiB of every side was the discard buffer that
//! `expect bytes` of `fps-interp` zero filled before it waited for the bytes
//! (`DISCARD_CHUNK`). Since then the scratch starts at 4 KiB and widens only
//! when a read fills it.

use std::fs;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::task::{Context, Poll};
use std::time::Duration;

use fps_backend_afxdp::BackendKind;
use fps_backend_kernel::{ConnectConfig, ListenConfig};
use fps_io::SessionIo;
use fps_runtime::transport::{
    BoxFuture, DatagramListener, DatagramSession, StreamListener, StreamSession, Transport,
};
use fps_runtime::{KernelTransport, Role, WorkerConfig};
use fps_sched::{CapPolicy, Objective, ScheduleConfig};
use fps_stats::{metric, Shard, Side, Snapshot, StatsError};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

use crate::assemble::Sides;

/// Bytes of one live session side on the kernel backend, measured after bug
/// #759: 15.5 KiB of RSS plus about 4 KiB of kernel socket memory.
pub const KERNEL_SIDE_BYTES: u64 = 20 * 1024;

/// Bytes of one live session side on the AF_XDP backend, measured after bug
/// #759: 15.3 KiB, plus about 15% for a loaded run.
pub const AF_XDP_SIDE_BYTES: u64 = 18 * 1024;

/// How long a refused `connect` waits before it fails, so that a closed loop
/// schedule that is over the ceiling does not retry without a pause.
pub const REFUSE_PAUSE: Duration = Duration::from_millis(20);

/// How many refused `connect` calls wait out [`REFUSE_PAUSE`] at once. A
/// refused start still owns its task and its session state while it waits, and
/// an open loop schedule refuses at its own rate, so the number that wait would
/// be the rate times the pause (2,800 at 140,000 sessions/s, and more when the
/// thread runs late) and none of them is a live side. Over this many, a refusal
/// fails at once.
pub const PAUSE_SLOTS: u64 = 256;

/// Session starts above the ceiling that an open loop worker may have open:
/// refusals that wait, and starts whose task the thread has not run yet.
/// Neither is a live side, so the ceiling does not count them. Over this, the
/// schedule defers the start and holds no task for it (bug 772).
pub const START_SLACK: u64 = 2048;

/// How often the monitor thread reads the available memory.
pub const PROBE_INTERVAL: Duration = Duration::from_millis(10);

const MIB: u64 = 1024 * 1024;

/// What the operator asked for with `--memory-limit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MemorySetting {
    /// Derive the budget from the available memory of the host or cgroup.
    #[default]
    Auto,
    /// Use this many bytes of budget for this process.
    Limit(u64),
    /// Run without a guard.
    Off,
}

impl MemorySetting {
    /// Parses `auto`, `off`, or a size such as `512MiB`, `12GiB`, `3g`, or a
    /// plain number of bytes.
    pub fn parse(text: &str) -> Option<Self> {
        match text {
            "auto" => Some(Self::Auto),
            "off" => Some(Self::Off),
            _ => parse_size(text).map(Self::Limit),
        }
    }

    /// Builds the guard of a run, or `None` for [`MemorySetting::Off`] and
    /// when the available memory cannot be read in [`MemorySetting::Auto`].
    ///
    /// A process that runs one side only shares its host with the process of
    /// the other side in the QA-06 kernel arm, so it takes half of the budget
    /// of [`shared_budget_of`], which leaves more of the memory to the kernel
    /// than [`budget_of`] does.
    pub fn build(self, backend: BackendKind, sides: Sides) -> Option<Arc<Guard>> {
        let side_bytes = match backend {
            BackendKind::AfXdp => AF_XDP_SIDE_BYTES,
            _ => KERNEL_SIDE_BYTES,
        };
        let (available, budget) = match self {
            Self::Off => return None,
            // No floor exists yet, and this one read may look at the page
            // cache of the cgroup whatever the headroom is (bug 765).
            Self::Limit(bytes) => (available_bytes(u64::MAX).unwrap_or(bytes), bytes),
            Self::Auto => {
                let available = available_bytes(u64::MAX)?;
                let share = if sides == Sides::Both { 1 } else { 2 };
                let budget = if sides == Sides::Both {
                    budget_of(available)
                } else {
                    shared_budget_of(available) / share
                };
                (available, budget)
            }
        };
        let mut limits = Limits::derive(available, budget, side_bytes);
        limits.halved = self == Self::Auto && sides != Sides::Both;
        let guard = Arc::new(Guard::new(limits));
        guard.start_monitor(available_bytes);
        Some(guard)
    }
}

/// The budget for sessions out of the available memory: 7/8 of it less 256
/// MiB. The guest kills of bug 754 came at an anonymous size of 15.67 GB on a
/// 16 GiB guest, 1 GB under the memory, and the measured cost per side is
/// 2 to 20% under what a loaded run took, so a reserve of 1/16 was too thin.
pub fn budget_of(available: u64) -> u64 {
    (available / 8 * 7).saturating_sub(256 * MIB)
}

/// The budget of the two processes of the kernel arm together: 3/4 of the
/// available memory less 256 MiB. The kernel holds the socket of every live
/// side outside the resident size of the process, and under overload the
/// kernel's share was larger than the 4 KiB per side that a held session costs.
/// With [`budget_of`] the two processes were OOM killed at 6.2 to 6.4 GB each
/// of anonymous memory on a guest with 15.3 GB available (bug 772), 12.6 GB of
/// the 13.1 GB that two halves of 7/8 allow.
pub fn shared_budget_of(available: u64) -> u64 {
    (available / 4 * 3).saturating_sub(256 * MIB)
}

/// Parses a size with an optional binary suffix (`k`, `m`, `g` with or
/// without `iB`, any case).
pub fn parse_size(text: &str) -> Option<u64> {
    let t = text.trim().to_ascii_lowercase();
    let t = t.strip_suffix("ib").unwrap_or(&t);
    let t = t.strip_suffix('b').unwrap_or(t);
    let (digits, unit) = match t.chars().last()? {
        'k' => (&t[..t.len() - 1], 1024),
        'm' => (&t[..t.len() - 1], MIB),
        'g' => (&t[..t.len() - 1], 1024 * MIB),
        _ => (t, 1),
    };
    digits
        .trim()
        .parse::<u64>()
        .ok()
        .and_then(|n| n.checked_mul(unit))
        .filter(|n| *n > 0)
}

/// The numbers a guard works from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Available memory when the run started.
    pub available: u64,
    /// Memory that live sessions may take.
    pub budget: u64,
    /// Bytes of one live session side.
    pub side_bytes: u64,
    /// Live session sides that the budget carries, at least one.
    pub ceiling: u64,
    /// Available memory under which the pressure brake refuses.
    pub floor: u64,
    /// The resident size of this process when the guard started, which is not
    /// the cost of any session.
    pub rss_base: u64,
    /// True when the budget is half of the automatic one, because the
    /// process runs one side only.
    pub halved: bool,
}

impl Limits {
    /// Derives the ceiling and the brake floor from a budget.
    pub fn derive(available: u64, budget: u64, side_bytes: u64) -> Self {
        Self {
            available,
            budget,
            side_bytes,
            ceiling: (budget / side_bytes.max(1)).max(1),
            floor: (available / 16).max(256 * MIB).min(available / 4),
            rss_base: rss_bytes().unwrap_or(0),
            halved: false,
        }
    }
}

/// Why a session side was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The live sides would pass the ceiling.
    Ceiling,
    /// The available memory is under the floor.
    Pressure,
    /// The resident size of this process grew by the whole budget, whatever
    /// the count of live sides says.
    Process,
}

/// The live session sides of one process and the refusals so far.
#[derive(Debug)]
pub struct Guard {
    limits: Limits,
    live: AtomicU64,
    peak: AtomicU64,
    refused_ceiling: AtomicU64,
    refused_pressure: AtomicU64,
    refused_process: AtomicU64,
    refused_accepts: AtomicU64,
    low_memory: AtomicBool,
    probes: AtomicU64,
    min_available: AtomicU64,
    unstarted: AtomicU64,
    /// Starts that the open loop cap held back. The schedules count them here
    /// through [`Guard::held_back_sink`].
    held_back: Arc<AtomicU64>,
    rss_growth: AtomicU64,
    peak_rss_growth: AtomicU64,
    parked: AtomicU64,
    peak_parked: AtomicU64,
}

/// One admitted session side. It frees its place when it drops.
#[derive(Debug)]
pub struct Slot {
    guard: Arc<Guard>,
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.guard.live.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Guard {
    /// Returns a guard with the given limits and no monitor thread.
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            live: AtomicU64::new(0),
            peak: AtomicU64::new(0),
            refused_ceiling: AtomicU64::new(0),
            refused_pressure: AtomicU64::new(0),
            refused_process: AtomicU64::new(0),
            refused_accepts: AtomicU64::new(0),
            low_memory: AtomicBool::new(false),
            probes: AtomicU64::new(0),
            min_available: AtomicU64::new(u64::MAX),
            unstarted: AtomicU64::new(0),
            held_back: Arc::new(AtomicU64::new(0)),
            rss_growth: AtomicU64::new(0),
            peak_rss_growth: AtomicU64::new(0),
            parked: AtomicU64::new(0),
            peak_parked: AtomicU64::new(0),
        }
    }

    /// Starts the thread that sets the pressure brake from `probe`, which
    /// gets the floor of the brake and returns the available memory in bytes,
    /// and the process brake from the resident size
    /// of this process. The thread ends when the guard drops.
    pub fn start_monitor(self: &Arc<Self>, probe: fn(u64) -> Option<u64>) {
        let weak: Weak<Guard> = Arc::downgrade(self);
        let spawned = std::thread::Builder::new()
            .name("fps-memory-guard".into())
            .spawn(move || loop {
                std::thread::sleep(PROBE_INTERVAL);
                let Some(guard) = weak.upgrade() else { return };
                if let Some(available) = probe(guard.limits.floor) {
                    guard.set_available(available);
                }
                if let Some(rss) = rss_bytes() {
                    guard.set_rss(rss);
                }
            });
        if let Err(e) = spawned {
            tracing::warn!("the memory guard has no monitor thread, so no pressure brake: {e}");
        }
    }

    /// Sets the pressure brake from the available memory.
    pub fn set_available(&self, available: u64) {
        self.probes.fetch_add(1, Ordering::Relaxed);
        self.min_available.fetch_min(available, Ordering::Relaxed);
        self.low_memory
            .store(available < self.limits.floor, Ordering::Relaxed);
    }

    /// Sets the process brake from the resident size of this process in bytes.
    /// The brake is on when the size grew by the budget since the guard started:
    /// the ceiling rests on a cost per side that was measured on held sessions,
    /// and a session in flight under overload costs more.
    pub fn set_rss(&self, rss: u64) {
        let growth = rss.saturating_sub(self.limits.rss_base);
        self.rss_growth.store(growth, Ordering::Relaxed);
        self.peak_rss_growth.fetch_max(growth, Ordering::Relaxed);
    }

    /// Returns the limits.
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Admits one session side, or says why not. `accept` marks a side that
    /// a listener hands out, which the report counts apart.
    pub fn admit(self: &Arc<Self>, accept: bool) -> Result<Slot, Refusal> {
        let live = self.live.fetch_add(1, Ordering::Relaxed) + 1;
        // With nothing else live the brake lets one side through, so that a
        // process whose freed memory the allocator keeps cannot wedge.
        let refusal = if live > self.limits.ceiling {
            Some((Refusal::Ceiling, &self.refused_ceiling))
        } else if live > 1 && self.low_memory.load(Ordering::Relaxed) {
            Some((Refusal::Pressure, &self.refused_pressure))
        } else if live > 1 && self.rss_growth.load(Ordering::Relaxed) >= self.limits.budget {
            Some((Refusal::Process, &self.refused_process))
        } else {
            None
        };
        if let Some((why, counter)) = refusal {
            self.live.fetch_sub(1, Ordering::Relaxed);
            counter.fetch_add(1, Ordering::Relaxed);
            if accept {
                self.refused_accepts.fetch_add(1, Ordering::Relaxed);
            }
            return Err(why);
        }
        self.peak.fetch_max(live, Ordering::Relaxed);
        Ok(Slot {
            guard: Arc::clone(self),
        })
    }

    /// Returns the counter that open loop schedules add the starts to that the
    /// cap of their worker drops (`ScheduleConfig::skip_sink`). The report
    /// counts them as refused.
    pub fn held_back_sink(&self) -> Arc<AtomicU64> {
        Arc::clone(&self.held_back)
    }

    /// Takes a place for a refused start that waits out [`REFUSE_PAUSE`], or
    /// returns `None` when `limit` others wait already.
    fn park(self: &Arc<Self>, limit: u64) -> Option<Parked> {
        let n = self.parked.fetch_add(1, Ordering::Relaxed) + 1;
        if n > limit {
            self.parked.fetch_sub(1, Ordering::Relaxed);
            return None;
        }
        self.peak_parked.fetch_max(n, Ordering::Relaxed);
        Some(Parked {
            guard: Arc::clone(self),
        })
    }

    /// Returns the sessions.not_started and sessions.accepts_refused counters
    /// of the run as a snapshot, for a process without a guard both 0.
    /// The agent sends them from the first snapshot on, because an absent
    /// series means "not reported" and never 0.
    pub fn counters(guard: Option<&Guard>) -> Result<Snapshot, StatsError> {
        let read = |a: &AtomicU64| a.load(Ordering::Relaxed);
        let not_started = guard.map_or(0, |g| read(&g.unstarted) + read(&g.held_back));
        let refused = guard.map_or(0, |g| read(&g.refused_accepts));
        let mut shard = Shard::new(0);
        for (metric, side, n) in [
            (metric::SESSIONS_NOT_STARTED, Side::Client, not_started),
            (metric::SESSIONS_ACCEPTS_REFUSED, Side::Server, refused),
        ] {
            let id = shard.counter(metric, &[("side", side.as_str())])?;
            shard.add(id, n);
        }
        Ok(shard.snapshot())
    }

    /// Returns the live session sides now.
    pub fn live(&self) -> u64 {
        self.live.load(Ordering::Relaxed)
    }

    /// Returns what the guard did.
    pub fn report(&self) -> MemoryReport {
        MemoryReport {
            limits: self.limits,
            peak_live: self.peak.load(Ordering::Relaxed),
            refused_ceiling: self.refused_ceiling.load(Ordering::Relaxed),
            refused_pressure: self.refused_pressure.load(Ordering::Relaxed),
            refused_process: self.refused_process.load(Ordering::Relaxed),
            refused_accepts: self.refused_accepts.load(Ordering::Relaxed),
            probes: self.probes.load(Ordering::Relaxed),
            min_available: self.min_available.load(Ordering::Relaxed),
            unstarted: self.unstarted.load(Ordering::Relaxed),
            held_back: self.held_back.load(Ordering::Relaxed),
            peak_rss_growth: self.peak_rss_growth.load(Ordering::Relaxed),
            peak_parked: self.peak_parked.load(Ordering::Relaxed),
        }
    }
}

/// A place among the refused starts that wait. It frees the place when it drops.
struct Parked {
    guard: Arc<Guard>,
}

impl Drop for Parked {
    fn drop(&mut self) {
        self.guard.parked.fetch_sub(1, Ordering::Relaxed);
    }
}

/// What a guard did during a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryReport {
    /// The limits of the run.
    pub limits: Limits,
    /// The most live session sides at once.
    pub peak_live: u64,
    /// Sides refused at the ceiling.
    pub refused_ceiling: u64,
    /// Sides refused by the pressure brake of the host.
    pub refused_pressure: u64,
    /// Sides refused because the resident size of the process grew by the
    /// budget.
    pub refused_process: u64,
    /// Of the refused sides, those that a listener handed out.
    pub refused_accepts: u64,
    /// Reads of the available memory by the monitor thread.
    pub probes: u64,
    /// The least available memory that a probe saw, or `u64::MAX` for none.
    pub min_available: u64,
    /// Held sessions of a closed loop plan that the cap never started.
    pub unstarted: u64,
    /// Starts of an open loop plan that the cap of the worker held back and
    /// dropped, so the offered load did not run in full.
    pub held_back: u64,
    /// The most that the resident size of the process grew since the guard
    /// started, as the monitor thread saw it.
    pub peak_rss_growth: u64,
    /// The most refused starts that waited at once.
    pub peak_parked: u64,
}

impl MemoryReport {
    /// Returns every refused side.
    pub fn refused(&self) -> u64 {
        self.refused_ceiling
            + self.refused_pressure
            + self.refused_process
            + self.unstarted
            + self.held_back
    }

    /// Returns the line that a run logs when its guard starts.
    pub fn start_line(&self) -> String {
        let l = &self.limits;
        format!(
            "memory guard: ceiling {} session sides of {} KiB (budget {} MiB of {} MiB available{}); \
             --memory-limit SIZE or off changes it",
            l.ceiling,
            l.side_bytes / 1024,
            l.budget / MIB,
            l.available / MIB,
            if l.halved {
                ", half of the budget because this process runs one side"
            } else {
                ""
            }
        )
    }

    /// Returns the warning of a plan whose held sessions the cap keeps back.
    pub fn unstarted_line(&self) -> Option<String> {
        (self.unstarted > 0).then(|| {
            format!(
                "memory guard: {} held sessions of the plan never start, so the verdict will be fail",
                self.unstarted
            )
        })
    }

    /// Returns the line that names the cause of a `fail` that the guard made.
    pub fn cause_line(&self) -> Option<String> {
        (self.refused() > 0).then(|| {
            format!(
                "memory guard: refused {} session sides ({}), so the verdict is fail whatever the criteria say",
                self.refused(),
                self.reasons()
            )
        })
    }

    /// Names each reason of a refusal with its count and the figure behind it.
    fn reasons(&self) -> String {
        let l = &self.limits;
        let mut parts = Vec::new();
        if self.refused_ceiling > 0 {
            parts.push(format!(
                "{} at the ceiling of {} live sides",
                self.refused_ceiling, l.ceiling
            ));
        }
        if self.refused_pressure > 0 {
            parts.push(format!(
                "{} because the host's available memory fell under {} MiB, to {} MiB",
                self.refused_pressure,
                l.floor / MIB,
                self.min_available.min(u64::MAX / 2) / MIB
            ));
        }
        if self.refused_process > 0 {
            parts.push(format!(
                "{} because the process grew by its budget of {} MiB",
                self.refused_process,
                l.budget / MIB
            ));
        }
        if self.unstarted > 0 {
            parts.push(format!(
                "{} held sessions that the cap never started",
                self.unstarted
            ));
        }
        if self.held_back > 0 {
            parts.push(format!(
                "{} starts that the open loop cap held back",
                self.held_back
            ));
        }
        parts.join(", ")
    }

    /// Returns the operator line of the run.
    pub fn line(&self) -> String {
        let l = &self.limits;
        format!(
            "memory guard: ceiling {} session sides of {} KiB (budget {} MiB of {} MiB available), \
             peak live {}, refused {} (ceiling {}, memory pressure {}, process memory {}, of them accepts {}, never started {}, held back by the open loop cap {}), {} probes, least available {} MiB, \
             process grew {} MiB at most, refusals waiting {} at most",
            l.ceiling,
            l.side_bytes / 1024,
            l.budget / MIB,
            l.available / MIB,
            self.peak_live,
            self.refused(),
            self.refused_ceiling,
            self.refused_pressure,
            self.refused_process,
            self.refused_accepts,
            self.unstarted,
            self.held_back,
            self.probes,
            self.min_available.min(u64::MAX / 2) / MIB,
            self.peak_rss_growth / MIB,
            self.peak_parked
        )
    }
}

fn refusal_error(why: Refusal) -> io::Error {
    let text = match why {
        Refusal::Ceiling => "memory guard: the live sessions reached the ceiling of the budget",
        Refusal::Pressure => "memory guard: the host is out of available memory",
        Refusal::Process => "memory guard: the process grew by the whole budget",
    };
    io::Error::new(io::ErrorKind::OutOfMemory, text)
}

/// A transport that admits every TCP session side through a [`Guard`].
/// Datagram sessions pass through unchanged.
#[derive(Debug)]
pub struct GuardedTransport {
    inner: Arc<dyn Transport>,
    guard: Arc<Guard>,
    pause_limit: u64,
}

impl GuardedTransport {
    /// Wraps `inner`.
    pub fn new(inner: Arc<dyn Transport>, guard: Arc<Guard>) -> Self {
        Self {
            inner,
            guard,
            pause_limit: PAUSE_SLOTS,
        }
    }

    /// Makes every refused `connect` wait out [`REFUSE_PAUSE`], with no limit
    /// on how many wait at once. For the worker of a closed loop schedule: it
    /// owns at most its cap of starts, which is within the ceiling that the
    /// guard budgets, and a refusal that failed at once would be restarted at
    /// once, so the worker would spin.
    pub fn pause_every_refusal(mut self) -> Self {
        self.pause_limit = u64::MAX;
        self
    }
}

impl Transport for GuardedTransport {
    fn connect(
        &self,
        source: std::net::IpAddr,
        destination: std::net::SocketAddr,
    ) -> BoxFuture<'_, io::Result<StreamSession>> {
        Box::pin(async move {
            match self.guard.admit(false) {
                Ok(slot) => {
                    let session = self.inner.connect(source, destination).await?;
                    Ok(wrap(session, slot))
                }
                Err(why) => {
                    // The pause is for a closed loop schedule that would
                    // retry at once, and it holds the task of the start, so
                    // an open loop worker lets only the first PAUSE_SLOTS
                    // refusals wait. A closed loop worker bounds its own
                    // starts and waits with every one of them.
                    if let Some(_place) = self.guard.park(self.pause_limit) {
                        tokio::time::sleep(REFUSE_PAUSE).await;
                    }
                    Err(refusal_error(why))
                }
            }
        })
    }

    fn listen(&self, addresses: &[std::net::SocketAddr]) -> io::Result<Box<dyn StreamListener>> {
        Ok(Box::new(GuardedListener {
            inner: self.inner.listen(addresses)?,
            guard: Arc::clone(&self.guard),
        }))
    }

    fn connect_datagram(
        &self,
        source: std::net::IpAddr,
        destination: std::net::SocketAddr,
    ) -> io::Result<DatagramSession> {
        self.inner.connect_datagram(source, destination)
    }

    fn listen_datagram(
        &self,
        addresses: &[std::net::SocketAddr],
    ) -> io::Result<Box<dyn DatagramListener>> {
        self.inner.listen_datagram(addresses)
    }
}

struct GuardedListener {
    inner: Box<dyn StreamListener>,
    guard: Arc<Guard>,
}

impl StreamListener for GuardedListener {
    fn local_addrs(&self) -> Vec<std::net::SocketAddr> {
        self.inner.local_addrs()
    }

    fn accept(&mut self) -> BoxFuture<'_, io::Result<StreamSession>> {
        Box::pin(async move {
            loop {
                let mut session = self.inner.accept().await?;
                match self.guard.admit(true) {
                    Ok(slot) => return Ok(wrap(session, slot)),
                    // The peer sees a reset and counts a failed session. The
                    // refusal is in the report of this process.
                    Err(_) => session.abort(),
                }
            }
        })
    }

    fn keeps_queue(&self) -> bool {
        self.inner.keeps_queue()
    }

    // A queued session passes the guard as an accepted one does (bug #914).
    fn try_accept(&mut self) -> Option<io::Result<StreamSession>> {
        loop {
            let mut session = match self.inner.try_accept()? {
                Ok(session) => session,
                Err(e) => return Some(Err(e)),
            };
            match self.guard.admit(true) {
                Ok(slot) => return Some(Ok(wrap(session, slot))),
                Err(_) => session.abort(),
            }
        }
    }
}

fn wrap(session: StreamSession, slot: Slot) -> StreamSession {
    let (local, peer) = (session.local_addr(), session.peer_addr());
    StreamSession::new(
        Counted {
            inner: session,
            _slot: slot,
        },
        local,
        peer,
    )
}

/// A session that holds its place in the guard until it drops.
struct Counted {
    inner: StreamSession,
    _slot: Slot,
}

impl AsyncRead for Counted {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_read(cx, buf)
    }
}

impl AsyncWrite for Counted {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write(cx, buf)
    }

    fn poll_write_vectored(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        bufs: &[io::IoSlice<'_>],
    ) -> Poll<io::Result<usize>> {
        Pin::new(&mut self.inner).poll_write_vectored(cx, bufs)
    }

    fn is_write_vectored(&self) -> bool {
        self.inner.is_write_vectored()
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.inner).poll_shutdown(cx)
    }
}

impl SessionIo for Counted {
    fn abort(&mut self) {
        self.inner.abort();
    }
}

/// Caps an open loop schedule at `cap` open starts and has the guard count the
/// starts that this drops. A cap of the plan that is as low or lower binds
/// first: what it drops is not for lack of memory, so the schedule keeps it
/// and its policy.
fn cap_open(schedule: &mut ScheduleConfig, cap: u32, guard: &Guard) {
    if schedule.max_concurrent.is_none_or(|m| m > cap) {
        schedule.max_concurrent = Some(cap);
        schedule.cap_policy = CapPolicy::Skip;
        schedule.skip_sink = Some(guard.held_back_sink());
    }
}

/// Caps a closed loop schedule of `asked` held sessions at `cap`, and returns
/// how many of them never start because of it. Those that a lower cap of the
/// plan keeps back do not count.
fn cap_closed(schedule: &mut ScheduleConfig, asked: u64, cap: u64) -> u64 {
    let plan = schedule
        .max_concurrent
        .map_or(asked, |m| asked.min(u64::from(m)));
    let cap32 = u32::try_from(cap).unwrap_or(u32::MAX);
    schedule.max_concurrent = Some(schedule.max_concurrent.map_or(cap32, |m| m.min(cap32)));
    plan.saturating_sub(cap)
}

/// Puts a guard in front of the stream transport of every TCP worker. A worker
/// without a transport gets the kernel transport that its role names, which is
/// what the runtime would build for it.
///
/// A closed loop client worker also gets a cap on its open sessions. The
/// schedule starts every missing session at once, and a started session that
/// the guard refuses still holds its task and buffers while it waits to retry,
/// so 400,000 asked sessions cost memory before the first connect. The cap is
/// the client share of the ceiling, split over the workers by their asks. The
/// sessions that the cap keeps back are counted as refused and make the
/// verdict `fail`.
pub fn guard_workers(workers: Vec<&mut WorkerConfig>, guard: &Arc<Guard>, sides: Sides) {
    let ask = |w: &WorkerConfig| match &w.role {
        Role::Client(c) => match c.schedule.objective {
            Objective::ConcurrentSessions(n) => u64::from(n),
            Objective::SessionsPerSecond(_) => 0,
        },
        Role::Server(_) => 0,
    };
    let demand: u64 = workers.iter().map(|w| ask(w)).sum();
    let ceiling = guard.limits().ceiling;
    let room = if sides == Sides::Both {
        ceiling / 2
    } else {
        ceiling
    }
    .max(1);
    // An open loop worker starts a session at its rate whether or not the
    // earlier ones ended, and every start owns a task before it reaches the
    // guard. The guard counts live sides, so it cannot bound the starts that
    // wait for the thread or sleep out a refusal. Each worker may have open
    // its share of the client share of the ceiling (`room`, half of it for a
    // process that runs both sides) and the start slack. The schedule drops
    // the starts beyond that and counts each one in the guard as refused: a
    // deferred start would run late and let a level that did not carry its
    // offered load pass (bug 780).
    let rate = |w: &WorkerConfig| match &w.role {
        Role::Client(c) => match c.schedule.objective {
            Objective::SessionsPerSecond(r) if r > 0.0 => r,
            _ => 0.0,
        },
        Role::Server(_) => 0.0,
    };
    let rate_total: f64 = workers.iter().map(|w| rate(w)).sum();
    let open_total = room.saturating_add(START_SLACK);
    for worker in workers {
        let r = rate(worker);
        if r > 0.0 {
            // The share of this worker, rounded up and at least one.
            let share = ((open_total as f64) * r / rate_total).ceil().max(1.0);
            let cap32 = if share >= f64::from(u32::MAX) {
                u32::MAX
            } else {
                share as u32
            };
            if let Role::Client(c) = &mut worker.role {
                cap_open(&mut c.schedule, cap32, guard);
            }
        }
        let n = ask(worker);
        if demand > room && n > 0 {
            let cap = (room * n / demand).max(1);
            if let Role::Client(c) = &mut worker.role {
                let kept = cap_closed(&mut c.schedule, n, cap);
                guard.unstarted.fetch_add(kept, Ordering::Relaxed);
            }
        }
        let inner = worker.transport.take().unwrap_or_else(|| {
            Arc::new(match &worker.role {
                Role::Client(c) => KernelTransport::new(c.connect.clone(), ListenConfig::default()),
                Role::Server(s) => KernelTransport::new(ConnectConfig::default(), s.config.clone()),
            })
        });
        let guarded = GuardedTransport::new(inner, Arc::clone(guard));
        worker.transport = Some(Arc::new(if n > 0 {
            guarded.pause_every_refusal()
        } else {
            guarded
        }));
    }
}

/// Returns the memory that a new allocation can still take: the available
/// memory of the host, less than that when a cgroup limit is closer.
///
/// A cgroup counts the page cache as used. Its headroom leaves the inactive
/// file pages out, which the kernel reclaims before it kills (bug 765), but
/// only for a cgroup whose headroom without that is under `floor`: reading
/// `memory.stat` costs more, and the monitor probes every [`PROBE_INTERVAL`].
/// A result of `floor` or more can therefore be lower than what is free.
pub fn available_bytes(floor: u64) -> Option<u64> {
    let host = parse_meminfo_available(&fs::read_to_string("/proc/meminfo").ok()?)?;
    Some(cgroup_headroom(floor).map_or(host, |h| h.min(host)))
}

/// Returns the resident size of this process in bytes, from `/proc/self/statm`.
pub fn rss_bytes() -> Option<u64> {
    parse_statm_rss(&fs::read_to_string("/proc/self/statm").ok()?)
}

/// Reads the resident pages of `/proc/self/statm` and returns them in bytes,
/// at 4 KiB a page.
pub fn parse_statm_rss(text: &str) -> Option<u64> {
    let pages: u64 = text.split_whitespace().nth(1)?.parse().ok()?;
    pages.checked_mul(4096)
}

/// Reads `MemAvailable` of `/proc/meminfo` in bytes.
pub fn parse_meminfo_available(text: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.starts_with("MemAvailable:"))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kib.checked_mul(1024)
}

/// The limit less the usage, or `None` when the limit is `max` or so large
/// that it is no limit.
pub fn headroom(limit: &str, usage: &str) -> Option<u64> {
    let limit: u64 = limit.trim().parse().ok()?;
    let usage: u64 = usage.trim().parse().ok()?;
    (limit < 1 << 60).then(|| limit.saturating_sub(usage))
}

/// Returns the value of `key` in the text of a cgroup `memory.stat`, in bytes.
/// The key has to match whole: a v1 file has `inactive_file` of the cgroup
/// alone beside `total_inactive_file`, which counts its children too.
pub fn parse_memory_stat(text: &str, key: &str) -> Option<u64> {
    text.lines().find_map(|line| {
        let (name, value) = line.split_once(' ')?;
        (name == key).then(|| value.trim().parse().ok())?
    })
}

/// The headroom of one cgroup: `headroom`, and when that is under `floor`,
/// the same with the inactive file pages of `stat` taken out of the usage.
/// `stat` returns the text of `memory.stat` and is called only then.
fn reclaimable_headroom(
    limit: &str,
    usage: &str,
    floor: u64,
    key: &str,
    stat: impl FnOnce() -> Option<String>,
) -> Option<u64> {
    let raw = headroom(limit, usage)?;
    if raw >= floor {
        return Some(raw);
    }
    let cache = stat().and_then(|text| parse_memory_stat(&text, key));
    let (limit, usage): (u64, u64) = (limit.trim().parse().ok()?, usage.trim().parse().ok()?);
    Some(limit.saturating_sub(usage.saturating_sub(cache.unwrap_or(0))))
}

/// The smallest headroom over the cgroup of this process and its parents, for
/// cgroup v2 (`memory.max`) and v1 (`memory.limit_in_bytes`).
fn cgroup_headroom(floor: u64) -> Option<u64> {
    let own = fs::read_to_string("/proc/self/cgroup").ok()?;
    let mut best: Option<u64> = None;
    for line in own.lines() {
        let mut parts = line.splitn(3, ':');
        let (_, controllers, path) = (parts.next()?, parts.next()?, parts.next()?);
        let (root, limit, usage, key) = if controllers.is_empty() {
            (
                "/sys/fs/cgroup",
                "memory.max",
                "memory.current",
                "inactive_file",
            )
        } else if controllers.split(',').any(|c| c == "memory") {
            (
                "/sys/fs/cgroup/memory",
                "memory.limit_in_bytes",
                "memory.usage_in_bytes",
                "total_inactive_file",
            )
        } else {
            continue;
        };
        let mut dir = path.trim_end_matches('/').to_owned();
        loop {
            let base = format!("{root}{dir}");
            let read = |name: &str| fs::read_to_string(format!("{base}/{name}")).ok();
            if let Some(h) = read(limit)
                .zip(read(usage))
                .and_then(|(l, u)| reclaimable_headroom(&l, &u, floor, key, || read("memory.stat")))
            {
                best = Some(best.map_or(h, |b| b.min(h)));
            }
            match dir.rfind('/') {
                Some(i) => dir.truncate(i),
                None => break,
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guard(ceiling: u64) -> Arc<Guard> {
        let mut l = Limits::derive(1024 * MIB, ceiling * 4096, 4096);
        l.ceiling = ceiling;
        Arc::new(Guard::new(l))
    }

    fn schedule(plan_cap: Option<u32>) -> ScheduleConfig {
        let second = Duration::from_secs(1);
        let hold = fps_sched::Phase::new("steady", second, fps_sched::Shape::Hold, 1.0, 1.0);
        let phases = fps_sched::LoadProfile::new(vec![hold]).expect("one phase");
        let mut s = ScheduleConfig::new(Objective::SessionsPerSecond(1.0), phases, 0);
        s.max_concurrent = plan_cap;
        s
    }

    /// Issue 760: what a lower cap of the plan drops is not for lack of
    /// memory, so the guard must not count it.
    #[test]
    fn a_lower_cap_of_the_plan_is_not_blamed_on_memory() {
        let g = guard(100);
        let mut open = schedule(Some(10));
        cap_open(&mut open, 50, &g);
        assert_eq!(open.max_concurrent, Some(10));
        assert!(open.skip_sink.is_none());
        let mut open = schedule(Some(80));
        cap_open(&mut open, 50, &g);
        assert_eq!(open.max_concurrent, Some(50));
        assert!(open.skip_sink.is_some());

        assert_eq!(cap_closed(&mut schedule(None), 80, 50), 30);
        assert_eq!(cap_closed(&mut schedule(Some(60)), 80, 50), 10);
        assert_eq!(cap_closed(&mut schedule(Some(10)), 80, 50), 0);
    }

    /// A session that counts the aborts of its kind.
    struct Queued(Arc<AtomicU64>);

    impl AsyncRead for Queued {
        fn poll_read(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            _: &mut ReadBuf<'_>,
        ) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    impl AsyncWrite for Queued {
        fn poll_write(
            self: Pin<&mut Self>,
            _: &mut Context<'_>,
            buf: &[u8],
        ) -> Poll<io::Result<usize>> {
            Poll::Ready(Ok(buf.len()))
        }
        fn poll_flush(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
        fn poll_shutdown(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<io::Result<()>> {
            Poll::Ready(Ok(()))
        }
    }

    impl SessionIo for Queued {
        fn abort(&mut self) {
            self.0.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// A listener with `queued` sessions in its backlog.
    struct Backlog {
        queued: u64,
        aborted: Arc<AtomicU64>,
    }

    impl StreamListener for Backlog {
        fn local_addrs(&self) -> Vec<std::net::SocketAddr> {
            Vec::new()
        }
        fn accept(&mut self) -> BoxFuture<'_, io::Result<StreamSession>> {
            Box::pin(std::future::pending())
        }
        fn try_accept(&mut self) -> Option<io::Result<StreamSession>> {
            self.queued = self.queued.checked_sub(1)?;
            let io = Queued(Arc::clone(&self.aborted));
            Some(Ok(StreamSession::new(io, None, None)))
        }
    }

    #[test]
    fn a_queued_session_passes_the_guard_as_an_accepted_one_does() {
        let g = guard(2);
        let aborted = Arc::new(AtomicU64::new(0));
        let mut listener = GuardedListener {
            inner: Box::new(Backlog {
                queued: 4,
                aborted: Arc::clone(&aborted),
            }),
            guard: Arc::clone(&g),
        };
        let one = listener.try_accept().expect("first").expect("admitted");
        let _two = listener.try_accept().expect("second").expect("admitted");
        // The other two pass the ceiling: they are reset and counted.
        assert!(listener.try_accept().is_none());
        assert_eq!(aborted.load(Ordering::Relaxed), 2);
        assert_eq!(g.refused_accepts.load(Ordering::Relaxed), 2);
        assert_eq!(g.live.load(Ordering::Relaxed), 2);
        drop(one);
        assert_eq!(g.live.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn sizes_parse_with_binary_suffixes() {
        assert_eq!(parse_size("4096"), Some(4096));
        assert_eq!(parse_size("512MiB"), Some(512 * MIB));
        assert_eq!(parse_size("12g"), Some(12 * 1024 * MIB));
        assert_eq!(parse_size("3 GiB"), Some(3 * 1024 * MIB));
        assert_eq!(parse_size("0"), None);
        assert_eq!(parse_size("many"), None);
        assert_eq!(MemorySetting::parse("auto"), Some(MemorySetting::Auto));
        assert_eq!(MemorySetting::parse("off"), Some(MemorySetting::Off));
        assert_eq!(
            MemorySetting::parse("1GiB"),
            Some(MemorySetting::Limit(1024 * MIB))
        );
    }

    #[test]
    fn the_budget_keeps_a_reserve() {
        let gib = 1024 * MIB;
        assert_eq!(budget_of(16 * gib), 14 * gib - 256 * MIB);
        assert_eq!(budget_of(2 * gib), 2 * gib / 8 * 7 - 256 * MIB);
        assert_eq!(budget_of(100 * MIB), 0);
    }

    #[test]
    fn a_sixteen_gib_guest_carries_the_measured_levels() {
        // MemAvailable of the 16 GiB guest is about 15.5 GiB.
        let available = 15 * 1024 * MIB + 512 * MIB;
        let afxdp = Limits::derive(available, budget_of(available), AF_XDP_SIDE_BYTES);
        let kernel = Limits::derive(
            available,
            shared_budget_of(available) / 2,
            KERNEL_SIDE_BYTES,
        );
        // AF_XDP holds both sides in one process, so a held session takes two.
        assert!(
            (380_000..395_000).contains(&(afxdp.ceiling / 2)),
            "{afxdp:?}"
        );
        // Each kernel arm process holds one side and takes half of the budget
        // of both together (bug 772, 3/4 less 256 MiB): about 298,000 sides.
        assert!((290_000..305_000).contains(&kernel.ceiling), "{kernel:?}");
    }

    #[test]
    fn memory_stat_parses_by_the_whole_key() {
        let v1 = "cache 9\ninactive_file 4096\ntotal_cache 9\ntotal_inactive_file 8192\n";
        assert_eq!(parse_memory_stat(v1, "total_inactive_file"), Some(8192));
        assert_eq!(parse_memory_stat(v1, "inactive_file"), Some(4096));
        let v2 = "anon 1\nfile 2\ninactive_anon 3\ninactive_file 12288\n";
        assert_eq!(parse_memory_stat(v2, "inactive_file"), Some(12288));
        assert_eq!(parse_memory_stat(v2, "total_inactive_file"), None);
        assert_eq!(
            parse_memory_stat("inactive_file many\n", "inactive_file"),
            None
        );
        assert_eq!(parse_memory_stat("", "inactive_file"), None);
    }

    #[test]
    fn memory_stat_counts_only_under_the_floor() {
        let stat = || Some("inactive_file 600\n".to_owned());
        let at = |usage, floor| reclaimable_headroom("1000", usage, floor, "inactive_file", stat);
        assert_eq!(at("900\n", 200), Some(700));
        // At the floor or above, the file is not read.
        let unread = || -> Option<String> { panic!("memory.stat was read") };
        assert_eq!(
            reclaimable_headroom("1000", "800", 200, "inactive_file", unread),
            Some(200)
        );
        // Without the file the raw figure stands, and the cache never takes
        // the headroom above the limit.
        assert_eq!(
            reclaimable_headroom("1000", "900", 200, "inactive_file", || None),
            Some(100)
        );
        assert_eq!(at("500", u64::MAX), Some(1000));
        assert_eq!(
            reclaimable_headroom("max", "5", 200, "inactive_file", stat),
            None
        );
    }

    #[test]
    fn meminfo_and_cgroup_files_parse() {
        let meminfo = "MemTotal:       16384000 kB\nMemAvailable:    8192000 kB\n";
        assert_eq!(parse_meminfo_available(meminfo), Some(8192000 * 1024));
        assert_eq!(parse_meminfo_available("MemTotal: 1 kB\n"), None);
        assert_eq!(
            headroom("6442450944\n", "29089792\n"),
            Some(6442450944 - 29089792)
        );
        assert_eq!(headroom("max\n", "1\n"), None);
        assert_eq!(headroom("9223372036854771712\n", "1\n"), None);
    }

    #[test]
    fn the_ceiling_refuses_and_a_dropped_slot_frees_its_place() {
        let g = guard(2);
        let a = g.admit(false).unwrap();
        let _b = g.admit(true).unwrap();
        assert_eq!(g.admit(false).unwrap_err(), Refusal::Ceiling);
        assert_eq!(g.admit(true).unwrap_err(), Refusal::Ceiling);
        assert_eq!(g.live(), 2);
        drop(a);
        let _c = g.admit(false).unwrap();
        let r = g.report();
        assert_eq!((r.peak_live, r.refused(), r.refused_accepts), (2, 2, 1));
        assert!(r.line().contains("refused 2"), "{}", r.line());
    }

    #[test]
    fn the_pressure_brake_refuses_but_lets_one_side_through() {
        let g = guard(100);
        g.set_available(0);
        let first = g.admit(false).unwrap();
        assert_eq!(g.admit(false).unwrap_err(), Refusal::Pressure);
        drop(first);
        g.set_available(g.limits().floor);
        let _a = g.admit(false).unwrap();
        let _b = g.admit(false).unwrap();
        assert_eq!(g.report().refused_pressure, 1);
    }

    #[test]
    fn the_process_brake_refuses_on_growth_by_the_budget_and_lets_one_side_through() {
        let mut l = Limits::derive(1024 * MIB, 8 * MIB, 4096);
        l.rss_base = 100 * MIB;
        let g = Arc::new(Guard::new(l));
        g.set_rss(100 * MIB + 8 * MIB - 1);
        let a = g.admit(false).unwrap();
        let _b = g.admit(false).unwrap();
        g.set_rss(100 * MIB + 8 * MIB);
        assert_eq!(g.admit(false).unwrap_err(), Refusal::Process);
        assert_eq!(g.admit(true).unwrap_err(), Refusal::Process);
        drop((a, _b));
        // Nothing else live: one side passes, as under the pressure brake.
        let _c = g.admit(false).unwrap();
        // A size under the start of the guard is no growth.
        g.set_rss(MIB);
        let _d = g.admit(false).unwrap();
        let r = g.report();
        assert_eq!(
            (r.refused_process, r.refused(), r.peak_rss_growth),
            (2, 2, 8 * MIB)
        );
    }

    #[test]
    fn the_cause_line_names_every_reason_with_its_figure() {
        let mut l = Limits::derive(1024 * MIB, 8 * MIB, 4096);
        l.ceiling = 2;
        let g = Arc::new(Guard::new(l));
        let _a = g.admit(false).unwrap();
        let _b = g.admit(false).unwrap();
        assert_eq!(g.admit(false).unwrap_err(), Refusal::Ceiling);
        drop(_b);
        g.set_available(100 * MIB);
        assert_eq!(g.admit(false).unwrap_err(), Refusal::Pressure);
        let r = g.report();
        let cause = r.cause_line().unwrap();
        assert!(cause.contains("refused 2 session sides ("), "{cause}");
        assert!(
            cause.contains("1 at the ceiling of 2 live sides"),
            "{cause}"
        );
        assert!(
            cause.contains("available memory fell under 256 MiB, to 100 MiB"),
            "{cause}"
        );
        assert!(cause.ends_with("so the verdict is fail whatever the criteria say"));
        // The runner of QA-06 reads these parts of the end line.
        let line = r.line();
        assert!(line.contains("peak live 2, refused 2 ("), "{line}");
        assert!(line.contains("least available 100 MiB"), "{line}");
    }

    #[test]
    fn at_most_pause_slots_refusals_wait_at_once() {
        let g = guard(1);
        let places: Vec<_> = (0..PAUSE_SLOTS)
            .map(|_| g.park(PAUSE_SLOTS).unwrap())
            .collect();
        assert!(g.park(PAUSE_SLOTS).is_none());
        drop(places);
        let _again = g.park(PAUSE_SLOTS).unwrap();
        assert_eq!(g.report().peak_parked, PAUSE_SLOTS);
    }

    #[test]
    fn two_processes_of_the_kernel_arm_leave_the_kernel_its_memory() {
        // The guest of bug 772: 15.3 GB available, both processes killed at
        // 6.2 to 6.4 GB each.
        let available = 15 * 1024 * MIB + 300 * MIB;
        let each = shared_budget_of(available) / 2;
        assert!(each < 6200 * MIB, "{each}");
        assert!(2 * each + available / 8 < available);
        assert!(shared_budget_of(available) < budget_of(available));
        assert_eq!(shared_budget_of(100 * MIB), 0);
    }

    #[test]
    fn the_resident_size_reads_from_statm() {
        assert_eq!(
            parse_statm_rss("5000 1234 99 1 0 4000 0\n"),
            Some(1234 * 4096)
        );
        assert_eq!(parse_statm_rss("5000"), None);
        assert!(rss_bytes().unwrap() > 0);
    }

    #[tokio::test]
    async fn a_refused_connect_fails_with_out_of_memory_after_a_pause() {
        use fps_runtime::transport::StreamSession as S;
        use std::net::SocketAddr;

        #[derive(Debug)]
        struct Fake;
        impl Transport for Fake {
            fn connect(&self, _: std::net::IpAddr, _: SocketAddr) -> BoxFuture<'_, io::Result<S>> {
                Box::pin(async {
                    let (a, _b) = fps_io::memory::duplex(64);
                    Ok(S::new(a, None, None))
                })
            }
            fn listen(&self, _: &[SocketAddr]) -> io::Result<Box<dyn StreamListener>> {
                Err(io::ErrorKind::Unsupported.into())
            }
            fn connect_datagram(
                &self,
                _: std::net::IpAddr,
                _: SocketAddr,
            ) -> io::Result<DatagramSession> {
                Err(io::ErrorKind::Unsupported.into())
            }
            fn listen_datagram(&self, _: &[SocketAddr]) -> io::Result<Box<dyn DatagramListener>> {
                Err(io::ErrorKind::Unsupported.into())
            }
        }

        let g = guard(1);
        let t = GuardedTransport::new(Arc::new(Fake), Arc::clone(&g));
        let (src, dst) = ("10.0.0.1".parse().unwrap(), "10.0.0.2:80".parse().unwrap());
        let held = t.connect(src, dst).await.unwrap();
        assert_eq!(g.live(), 1);
        let started = std::time::Instant::now();
        let e = t.connect(src, dst).await.unwrap_err();
        assert_eq!(e.kind(), io::ErrorKind::OutOfMemory);
        assert!(started.elapsed() >= REFUSE_PAUSE);
        assert_eq!(g.report().refused_ceiling, 1);
        drop(held);
        assert_eq!(g.live(), 0, "the session value gave its place back");
        t.connect(src, dst).await.unwrap();
    }

    #[test]
    fn starts_held_back_by_the_open_loop_cap_are_refused_with_their_own_reason() {
        let g = guard(10);
        // The schedules of the open loop workers add the starts that their
        // cap drops to this counter.
        let sink = g.held_back_sink();
        sink.fetch_add(3, Ordering::Relaxed);
        let r = g.report();
        assert_eq!((r.held_back, r.refused()), (3, 3));
        let line = r.line();
        assert!(line.contains("peak live 0, refused 3 ("), "{line}");
        assert!(line.contains("held back by the open loop cap 3)"), "{line}");
        let cause = r.cause_line().unwrap();
        assert!(
            cause.contains("3 starts that the open loop cap held back"),
            "{cause}"
        );
    }

    #[tokio::test]
    async fn a_closed_loop_worker_waits_out_every_refusal_and_does_not_spin() {
        use fps_runtime::transport::StreamSession as S;
        use std::net::SocketAddr;

        #[derive(Debug)]
        struct Fake;
        impl Transport for Fake {
            fn connect(&self, _: std::net::IpAddr, _: SocketAddr) -> BoxFuture<'_, io::Result<S>> {
                Box::pin(async {
                    let (a, _b) = fps_io::memory::duplex(64);
                    Ok(S::new(a, None, None))
                })
            }
            fn listen(&self, _: &[SocketAddr]) -> io::Result<Box<dyn StreamListener>> {
                Err(io::ErrorKind::Unsupported.into())
            }
            fn connect_datagram(
                &self,
                _: std::net::IpAddr,
                _: SocketAddr,
            ) -> io::Result<DatagramSession> {
                Err(io::ErrorKind::Unsupported.into())
            }
            fn listen_datagram(&self, _: &[SocketAddr]) -> io::Result<Box<dyn DatagramListener>> {
                Err(io::ErrorKind::Unsupported.into())
            }
        }

        let (src, dst): (std::net::IpAddr, SocketAddr) =
            ("10.0.0.1".parse().unwrap(), "10.0.0.2:80".parse().unwrap());
        let refused_after = |t: Arc<GuardedTransport>, n: u64| async move {
            let local = tokio::task::LocalSet::new();
            let tasks: Vec<_> = (0..n)
                .map(|_| {
                    let t = Arc::clone(&t);
                    local.spawn_local(async move {
                        let at = std::time::Instant::now();
                        let e = t.connect(src, dst).await.unwrap_err();
                        assert_eq!(e.kind(), io::ErrorKind::OutOfMemory);
                        at.elapsed()
                    })
                })
                .collect();
            local
                .run_until(async move {
                    let mut quick = 0;
                    for task in tasks {
                        quick += u64::from(task.await.unwrap() < REFUSE_PAUSE);
                    }
                    quick
                })
                .await
        };
        let n = PAUSE_SLOTS * 2;
        // An open loop worker fails the refusals past the slots at once.
        let g = guard(1);
        let t = GuardedTransport::new(Arc::new(Fake), Arc::clone(&g));
        let _held = t.connect(src, dst).await.unwrap();
        let open = Arc::new(t);
        assert!(refused_after(Arc::clone(&open), n).await > 0);
        // A closed loop worker waits with every one of them.
        let g = guard(1);
        let t = GuardedTransport::new(Arc::new(Fake), Arc::clone(&g)).pause_every_refusal();
        let _held = t.connect(src, dst).await.unwrap();
        assert_eq!(refused_after(Arc::new(t), n).await, 0);
        assert_eq!(g.report().peak_parked, n);
    }
}
