// SPDX-License-Identifier: GPL-3.0-only
//! What the thread of a lane did with its time (TRN-41): CPU time, time spent
//! waiting for a CPU, passes that moved frames, the sleeps of idle passes,
//! and the longest pass. The timeline of the QA-06 run of 2026-11-29 could
//! not say whether a lane was starved of CPU or slow, because the counters
//! of the stack count frames and not time.
//!
//! The CPU figures come from `/proc/thread-self/schedstat`, which a thread
//! reads about itself with no `unsafe` and no extra dependency. The lane
//! thread reads it every [`SCHEDSTAT_EVERY`] passes, so the cost is a few
//! microseconds a second.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// How many passes of a lane lie between two reads of `schedstat`.
pub const SCHEDSTAT_EVERY: u64 = 4096; // a power of two, which the lane loop tests with a mask
/// A pass that takes longer than this many microseconds counts as slow.
pub const SLOW_PASS_US: u64 = 1_000;

/// The scheduler times of one thread, in nanoseconds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ThreadTimes {
    /// Time on a CPU.
    pub cpu_ns: u64,
    /// Time that the thread was runnable and waited for a CPU. On a guest
    /// this includes the time that the hypervisor kept the vCPU away.
    pub runq_wait_ns: u64,
    /// The times that the thread was put on a CPU.
    pub slices: u64,
}

/// The scheduler times of the calling thread, or `None` where
/// `/proc/thread-self/schedstat` is missing (no `CONFIG_SCHEDSTATS`, or not
/// Linux). The agent reads it for its worker and hub threads too.
#[must_use]
pub fn thread_times() -> Option<ThreadTimes> {
    parse_schedstat(&std::fs::read_to_string("/proc/thread-self/schedstat").ok()?)
}

/// Parses the three fields of a `schedstat` file.
#[must_use]
pub fn parse_schedstat(text: &str) -> Option<ThreadTimes> {
    let mut fields = text.split_whitespace().map(str::parse::<u64>);
    let cpu_ns = fields.next()?.ok()?;
    let runq_wait_ns = fields.next()?.ok()?;
    let slices = fields.next()?.ok()?;
    Some(ThreadTimes {
        cpu_ns,
        runq_wait_ns,
        slices,
    })
}

/// What a lane reports about its thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LoopStats {
    /// Passes in total, empty ones included (the same as
    /// `LaneStats::loop_passes`).
    pub passes: u64,
    /// Passes that moved at least one frame or socket event.
    pub busy_passes: u64,
    /// Sleeps of `idle_sleep` after the spin passes ran out.
    pub sleeps: u64,
    /// The longest busy pass, in microseconds. A pass that holds the lock of
    /// the stack this long stalls every session task of the lane.
    pub pass_max_us: u64,
    /// Busy passes that took longer than [`SLOW_PASS_US`].
    pub slow_passes: u64,
    /// The times of the lane thread at its last read (zero until the first).
    pub thread: ThreadTimes,
}

/// The atomics that the lane thread writes and the monitor reads.
#[derive(Default)]
pub(crate) struct LoopCounters {
    pub busy: AtomicU64,
    pub sleeps: AtomicU64,
    pub pass_max_us: AtomicU64,
    pub slow: AtomicU64,
    cpu_ns: AtomicU64,
    runq_ns: AtomicU64,
    slices: AtomicU64,
}

impl LoopCounters {
    /// Notes a busy pass that began at `began`.
    pub fn busy_pass(&self, began: Instant) {
        self.busy.fetch_add(1, Ordering::Relaxed);
        let us = u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX);
        self.pass_max_us.fetch_max(us, Ordering::Relaxed);
        if us > SLOW_PASS_US {
            self.slow.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Reads the thread times of the calling thread, which is the lane's.
    pub fn read_thread(&self) {
        if let Some(t) = thread_times() {
            self.cpu_ns.store(t.cpu_ns, Ordering::Relaxed);
            self.runq_ns.store(t.runq_wait_ns, Ordering::Relaxed);
            self.slices.store(t.slices, Ordering::Relaxed);
        }
    }

    pub fn snapshot(&self, passes: u64) -> LoopStats {
        LoopStats {
            passes,
            busy_passes: self.busy.load(Ordering::Relaxed),
            sleeps: self.sleeps.load(Ordering::Relaxed),
            pass_max_us: self.pass_max_us.load(Ordering::Relaxed),
            slow_passes: self.slow.load(Ordering::Relaxed),
            thread: ThreadTimes {
                cpu_ns: self.cpu_ns.load(Ordering::Relaxed),
                runq_wait_ns: self.runq_ns.load(Ordering::Relaxed),
                slices: self.slices.load(Ordering::Relaxed),
            },
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn schedstat_parses_three_fields() {
        let t = parse_schedstat("123456 789 42\n").expect("three numbers");
        assert_eq!((t.cpu_ns, t.runq_wait_ns, t.slices), (123_456, 789, 42));
        assert!(parse_schedstat("1 2").is_none());
        assert!(parse_schedstat("a b c").is_none());
    }

    #[test]
    fn a_busy_pass_sets_the_maximum_and_the_slow_count() {
        let c = LoopCounters::default();
        c.busy_pass(Instant::now());
        c.busy_pass(Instant::now() - std::time::Duration::from_millis(5));
        let s = c.snapshot(10);
        assert_eq!((s.passes, s.busy_passes, s.slow_passes), (10, 2, 1));
        assert!(s.pass_max_us >= 5_000);
    }
}
