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

/// A busy pass longer than this many microseconds is the first long pass of
/// its second (TRN-41 round 4, follow-up to step 1).
pub const FIRST_PASS_US: u64 = 16_000;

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
    /// The time of all busy passes together, in nanoseconds: the wait for the
    /// lock of the stack, the hold of it (`OwnStats::locks`, kind `Pass`), and
    /// the rest of the pass.
    pub busy_ns: u64,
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
    pub busy_ns: AtomicU64,
    /// The longest busy pass since the last read of the second.
    pass_max_us_second: AtomicU64,
    /// The time of the first busy pass above [`FIRST_PASS_US`] since the last
    /// read of the second, in microseconds of `CLOCK_MONOTONIC` (0: none).
    first_pass_us: AtomicU64,
    cpu_ns: AtomicU64,
    runq_ns: AtomicU64,
    slices: AtomicU64,
}

impl LoopCounters {
    /// Notes a busy pass that began at `began`.
    pub fn busy_pass(&self, began: Instant) {
        self.busy.fetch_add(1, Ordering::Relaxed);
        self.busy_pass_ns(u64::try_from(began.elapsed().as_nanos()).unwrap_or(u64::MAX));
    }

    /// Notes a busy pass that took `ns` nanoseconds.
    fn busy_pass_ns(&self, ns: u64) {
        let us = ns / 1_000;
        self.pass_max_us.fetch_max(us, Ordering::Relaxed);
        self.pass_max_us_second.fetch_max(us, Ordering::Relaxed);
        self.busy_ns.fetch_add(ns, Ordering::Relaxed);
        if us > SLOW_PASS_US {
            self.slow.fetch_add(1, Ordering::Relaxed);
        }
        if ns > FIRST_PASS_US * 1_000 && self.first_pass_us.load(Ordering::Relaxed) == 0 {
            let _ = self.first_pass_us.compare_exchange(
                0,
                fps_tcp_own::monotonic_us(),
                Ordering::Relaxed,
                Ordering::Relaxed,
            );
        }
    }

    /// The time of the first busy pass above [`FIRST_PASS_US`] since the last
    /// call (0: none), which starts the next second.
    pub fn take_first_pass_second(&self) -> u64 {
        self.first_pass_us.swap(0, Ordering::Relaxed)
    }

    /// The longest busy pass since the last call, in microseconds, which
    /// starts the next second.
    pub fn take_pass_max_second(&self) -> u64 {
        self.pass_max_us_second.swap(0, Ordering::Relaxed)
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
            busy_ns: self.busy_ns.load(Ordering::Relaxed),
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
        assert!(s.busy_ns >= 5_000_000, "the busy time adds up the passes");
    }

    /// The passes are given in nanoseconds, so no sleep and no scheduler is
    /// involved in the edge of the threshold.
    #[test]
    fn the_first_pass_above_16_ms_is_noted_once_in_a_second() {
        assert_eq!(FIRST_PASS_US, 16_000);
        let c = LoopCounters::default();
        c.busy_pass_ns(15_999_000);
        c.busy_pass_ns(16_000_000);
        assert_eq!(c.take_first_pass_second(), 0, "16 ms is not above");
        let before = fps_tcp_own::monotonic_us();
        c.busy_pass_ns(16_001_000);
        let after = fps_tcp_own::monotonic_us();
        std::thread::sleep(std::time::Duration::from_millis(2));
        c.busy_pass_ns(40_000_000);
        let first = c.take_first_pass_second();
        assert!(
            (before..=after).contains(&first),
            "the first pass sets it, the later one does not: {before} {first} {after}"
        );
    }

    /// The time resets each second: a pass of second 1 is reported by the read
    /// that ends second 1 and not by the next, and a new pass of second 2 is
    /// reported by the read that ends second 2.
    #[test]
    fn the_first_long_pass_resets_each_second() {
        let c = LoopCounters::default();
        c.busy_pass_ns(20_000_000);
        let one = c.take_first_pass_second();
        assert!(one > 0);
        c.busy_pass_ns(3_000_000);
        assert_eq!(c.take_first_pass_second(), 0, "not in second 2");
        c.busy_pass_ns(30_000_000);
        assert!(c.take_first_pass_second() >= one);
        assert_eq!(c.take_first_pass_second(), 0);
        // The slow count and the longest pass are not reset by it.
        assert_eq!(c.snapshot(0).slow_passes, 3);
        assert!(c.snapshot(0).pass_max_us >= 30_000);
    }

    #[test]
    fn the_longest_pass_of_a_second_starts_again_when_read() {
        let c = LoopCounters::default();
        c.busy_pass(Instant::now() - std::time::Duration::from_millis(5));
        assert!(c.take_pass_max_second() >= 5_000);
        c.busy_pass(Instant::now());
        let second = c.take_pass_max_second();
        assert!(
            second < 5_000,
            "the earlier pass is not in this second: {second}"
        );
        assert_eq!(c.take_pass_max_second(), 0);
        // The maximum since the start keeps the longest pass.
        assert!(c.snapshot(0).pass_max_us >= 5_000);
    }
}
