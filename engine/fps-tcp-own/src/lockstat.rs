// SPDX-License-Identifier: GPL-3.0-only
//! Who waits for the lock of a stack and who holds it (TRN-41).
//!
//! The lane thread, the session tasks of the workers, the accept tasks of the
//! hub, and the reads of the monitor share one lock per stack, and a `std`
//! mutex is not fair. The first counters (contended calls and their wait, for
//! all callers together) could not say whether the hub waits for a long pass
//! of the lane or for a short pass that happens often, nor how long a holder
//! kept the lock. This module keeps, for each kind of caller, the calls, the
//! contended ones, the time waited, the time held, a histogram of the hold,
//! and the longest wait and hold of the second.
//!
//! The figures are plain integers inside the stack, updated by the holder
//! while it still holds the lock, so a call adds no atomic operation and no
//! shared cache line beyond the lock's own. A reader that holds the lock reads
//! them. The hold of a call that found no work to do (an empty pass of the
//! lane) is not timed: that would add a clock read to the 9 million empty
//! passes a second of a stack, and an empty pass holds the lock for well under
//! a microsecond.

use std::time::Instant;

/// A hold of the lock by a pass of the lane longer than this many microseconds
/// is the first long hold of its second (TRN-41, round 4, follow-up to step 1).
pub const FIRST_PASS_HOLD_US: u64 = 4_000;

/// A wait for the lock longer than this many microseconds is the first long
/// wait of its kind of caller in its second. It is one constant for every kind
/// of caller, so that the coordinator can change it in one place when it sets
/// it from the raw logs (2 ms stands until it does).
pub const FIRST_WAIT_US: u64 = 2_000;

/// An accept queue of one listener longer than this many connections is the
/// first long queue of its second (TRN-41, round 4, follow-up to step 1).
pub const FIRST_ACCEPT_QUEUE: usize = 256;

/// The time now in microseconds of `CLOCK_MONOTONIC`, never 0 (0 means "none
/// in this second" in the first event times). The eight stacks and the hub of
/// an agent read the same clock, so their times compare. It calls
/// `clock_gettime` through `fps-backend-afxdp`, the one crate of the engine that
/// has `unsafe` code for system calls, because this crate forbids it. It is
/// called when a first event happens, not on a hot path.
#[must_use]
pub fn monotonic_us() -> u64 {
    #[cfg(all(target_os = "linux", target_pointer_width = "64"))]
    {
        fps_backend_afxdp::monotonic_us()
    }
    #[cfg(not(all(target_os = "linux", target_pointer_width = "64")))]
    {
        // Where the crate has no system module there is no `CLOCK_MONOTONIC`
        // to read: the time since the first call is a clock that compares in
        // one process.
        static BASE: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        let at = BASE.get_or_init(Instant::now);
        u64::try_from(at.elapsed().as_micros())
            .unwrap_or(u64::MAX)
            .saturating_add(1)
    }
}

/// Sets a first event time of a second once: a slot that holds a time keeps it
/// until the reader of the second takes it.
pub(crate) fn note_first(slot: &mut u64) {
    if *slot == 0 {
        *slot = monotonic_us();
    }
}

/// The kinds of caller that take the lock of a stack.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LockCaller {
    /// A pass of the lane thread (`pump`, and the driver task of tests).
    Pass = 0,
    /// The accept path and the listener: `accept`, `listen`, `unlisten`, and
    /// the cancel of an accept that was dropped. This is the hub thread. The
    /// address calls of a session were part of it until they stopped taking
    /// the lock.
    Accept = 1,
    /// The client connect path: opening the connection and polling it until
    /// the handshake finished.
    Connect = 2,
    /// The calls of an open session: read, write, shutdown, abort, and drop.
    Session = 3,
    /// The reads of the monitor: counters, statistics, and the states.
    Monitor = 4,
}

/// The number of kinds of caller.
pub const LOCK_CALLERS: usize = 5;

/// The kinds of caller, in the order of [`LockBook::by_caller`].
pub const LOCK_CALLER_ALL: [LockCaller; LOCK_CALLERS] = [
    LockCaller::Pass,
    LockCaller::Accept,
    LockCaller::Connect,
    LockCaller::Session,
    LockCaller::Monitor,
];

impl LockCaller {
    /// A short name for a log line.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pass => "pass",
            Self::Accept => "accept",
            Self::Connect => "connect",
            Self::Session => "session",
            Self::Monitor => "monitor",
        }
    }
}

/// The buckets of the histogram of the hold. Bucket 0 holds the calls that
/// held the lock for less than 1 microsecond, bucket `k` from 1 to 14 holds
/// from 2^(k-1) to less than 2^k microseconds, and bucket 15 holds 16,384
/// microseconds or more (bucket 14 is 8,192 to less than 16,384).
pub const HOLD_BUCKETS: usize = 16;

/// The bucket of a hold of `ns` nanoseconds.
#[must_use]
pub const fn hold_bucket(ns: u64) -> usize {
    let us = ns / 1_000;
    if us == 0 {
        return 0;
    }
    let k = (u64::BITS - us.leading_zeros()) as usize; // 1 for 1 us, 2 for 2 and 3 us
    if k >= HOLD_BUCKETS {
        HOLD_BUCKETS - 1
    } else {
        k
    }
}

/// What one kind of caller did with the lock, since the stack began.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LockStats {
    /// Calls that took the lock.
    pub calls: u64,
    /// Calls that found it taken and waited.
    pub contended: u64,
    /// The time that those calls waited, in nanoseconds of the wall clock.
    pub wait_ns: u64,
    /// The longest wait since the stack began.
    pub wait_max_ns: u64,
    /// Calls whose hold was timed. Every call is, except the empty passes of
    /// the lane.
    pub holds: u64,
    /// The time that the timed calls held the lock, in nanoseconds.
    pub hold_ns: u64,
    /// The longest hold since the stack began.
    pub hold_max_ns: u64,
    /// The timed holds by length, see [`HOLD_BUCKETS`].
    pub hold_hist: [u64; HOLD_BUCKETS],
}

/// The longest wait and hold of one kind of caller since the last read of the
/// maxima, which is the second that an agent line covers, and the times of the
/// first long events of that second.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LockMax {
    /// The longest wait, in nanoseconds.
    pub wait_ns: u64,
    /// The longest hold, in nanoseconds.
    pub hold_ns: u64,
    /// The time, in microseconds of `CLOCK_MONOTONIC` ([`monotonic_us`]), of
    /// the first wait above [`FIRST_WAIT_US`] in the second; 0 means none in
    /// it.
    pub first_wait_us: u64,
    /// The time of the first hold above [`FIRST_PASS_HOLD_US`] in the second;
    /// 0 means none in it. Only a pass of the lane sets it, so it is 0 for the
    /// other kinds of caller.
    pub first_hold_us: u64,
}

/// The lock figures of a stack, by kind of caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LockBook {
    /// Indexed by `LockCaller as usize`, see [`LOCK_CALLER_ALL`].
    pub by_caller: [LockStats; LOCK_CALLERS],
}

impl LockBook {
    /// The figures of one kind of caller.
    #[must_use]
    pub fn of(&self, caller: LockCaller) -> &LockStats {
        &self.by_caller[caller as usize]
    }

    /// The calls of all kinds that found the lock taken.
    #[must_use]
    pub fn contended(&self) -> u64 {
        self.by_caller.iter().map(|s| s.contended).sum()
    }

    /// The time that all kinds waited, in nanoseconds.
    #[must_use]
    pub fn wait_ns(&self) -> u64 {
        self.by_caller.iter().map(|s| s.wait_ns).sum()
    }

    /// The longest wait of any kind since the stack began.
    #[must_use]
    pub fn wait_max_ns(&self) -> u64 {
        self.by_caller
            .iter()
            .map(|s| s.wait_max_ns)
            .max()
            .unwrap_or(0)
    }
}

/// The figures that the stack keeps under its own lock.
#[derive(Debug, Default)]
pub(crate) struct LockLedger {
    book: LockBook,
    second: [LockMax; LOCK_CALLERS],
}

impl LockLedger {
    pub fn book(&self) -> LockBook {
        self.book
    }

    /// Notes a call that took the lock, after `wait_ns` nanoseconds when it
    /// found the lock taken (`contended`).
    pub fn acquired(&mut self, caller: LockCaller, contended: bool, wait_ns: u64) {
        let i = caller as usize;
        let s = &mut self.book.by_caller[i];
        s.calls += 1;
        if contended {
            s.contended += 1;
            s.wait_ns += wait_ns;
            s.wait_max_ns = s.wait_max_ns.max(wait_ns);
            let m = &mut self.second[i];
            m.wait_ns = m.wait_ns.max(wait_ns);
            if wait_ns > FIRST_WAIT_US * 1_000 {
                note_first(&mut m.first_wait_us);
            }
        }
    }

    /// Notes the hold of a call, in nanoseconds.
    pub fn held(&mut self, caller: LockCaller, hold_ns: u64) {
        let i = caller as usize;
        let s = &mut self.book.by_caller[i];
        s.holds += 1;
        s.hold_ns += hold_ns;
        s.hold_max_ns = s.hold_max_ns.max(hold_ns);
        s.hold_hist[hold_bucket(hold_ns)] += 1;
        let m = &mut self.second[i];
        m.hold_ns = m.hold_ns.max(hold_ns);
        if caller == LockCaller::Pass && hold_ns > FIRST_PASS_HOLD_US * 1_000 {
            note_first(&mut m.first_hold_us);
        }
    }

    /// The maxima and the first event times since the last call, which it
    /// resets.
    pub fn take_second(&mut self) -> [LockMax; LOCK_CALLERS] {
        std::mem::take(&mut self.second)
    }
}

/// The nanoseconds between two instants, saturating.
pub(crate) fn ns_since(began: Instant) -> u64 {
    u64::try_from(began.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hold_buckets_are_powers_of_two_of_microseconds() {
        assert_eq!(hold_bucket(0), 0);
        assert_eq!(hold_bucket(999), 0);
        assert_eq!(hold_bucket(1_000), 1);
        assert_eq!(hold_bucket(1_999), 1);
        assert_eq!(hold_bucket(2_000), 2);
        assert_eq!(hold_bucket(3_999), 2);
        assert_eq!(hold_bucket(4_000), 3);
        assert_eq!(hold_bucket(8_191_999), 13);
        assert_eq!(hold_bucket(8_192_000), 14);
        assert_eq!(hold_bucket(16_384_000), 15);
        assert_eq!(hold_bucket(u64::MAX), HOLD_BUCKETS - 1);
    }

    /// The clock is the one of `fps-backend-afxdp` (its own test checks the
    /// units against `Instant`): not 0, not going back, and in microseconds.
    #[test]
    fn the_monotonic_clock_is_nonzero_and_does_not_go_back() {
        let began = Instant::now();
        let a = monotonic_us();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let b = monotonic_us();
        let window = u64::try_from(began.elapsed().as_micros()).unwrap_or(u64::MAX);
        assert!(a > 0 && b >= a + 5_000, "{a} {b}");
        assert!(
            b - a <= window + 1_000,
            "{} us in a window of {window}",
            b - a
        );
    }

    #[test]
    fn the_thresholds_have_their_values() {
        assert_eq!(FIRST_PASS_HOLD_US, 4_000);
        assert_eq!(FIRST_WAIT_US, 2_000);
        assert_eq!(FIRST_ACCEPT_QUEUE, 256);
    }

    /// The thresholds are strict ("above"), the pass hold is 4 ms and the wait
    /// 2 ms, and only a pass sets the time of a hold. The figures are given in
    /// nanoseconds, so no sleep and no scheduler is involved.
    #[test]
    fn a_hold_above_4_ms_and_a_wait_above_2_ms_note_their_time() {
        let mut l = LockLedger::default();
        l.held(LockCaller::Pass, 4_000_000);
        l.held(LockCaller::Pass, 3_999_000);
        l.held(LockCaller::Accept, 90_000_000);
        l.acquired(LockCaller::Session, true, 2_000_000);
        l.acquired(LockCaller::Session, true, 1_999_000);
        assert_eq!(
            l.take_second().map(|m| (m.first_hold_us, m.first_wait_us)),
            [(0, 0); LOCK_CALLERS]
        );
        l.held(LockCaller::Pass, 4_001_000);
        l.acquired(LockCaller::Connect, true, 2_001_000);
        let m = l.take_second();
        assert!(m[LockCaller::Pass as usize].first_hold_us > 0);
        assert_eq!(m[LockCaller::Pass as usize].first_wait_us, 0);
        assert!(m[LockCaller::Connect as usize].first_wait_us > 0);
        assert_eq!(m[LockCaller::Connect as usize].first_hold_us, 0);
        assert_eq!(
            m[LockCaller::Accept as usize],
            LockMax::default(),
            "no event"
        );
        assert_eq!(
            m[LockCaller::Session as usize],
            LockMax::default(),
            "no event"
        );
    }

    #[test]
    fn a_first_event_time_is_set_once_in_a_second() {
        let mut l = LockLedger::default();
        l.held(LockCaller::Pass, 4_001_000);
        let first = l.second[LockCaller::Pass as usize].first_hold_us;
        assert!(first > 0);
        // A later, longer hold does not move it, whatever the clock says.
        std::thread::sleep(std::time::Duration::from_millis(2));
        l.held(LockCaller::Pass, 50_000_000);
        assert_eq!(l.second[LockCaller::Pass as usize].first_hold_us, first);
        assert_eq!(
            l.take_second()[LockCaller::Pass as usize].hold_ns,
            50_000_000
        );
    }

    /// The first event times reset each second, as the maxima do: an event of
    /// second 1 is reported by the read that ends second 1 and not by the next,
    /// and a new event of second 2 is reported by the read of second 2.
    #[test]
    fn the_first_event_times_reset_each_second() {
        let mut l = LockLedger::default();
        let (pass, connect) = (LockCaller::Pass as usize, LockCaller::Connect as usize);
        l.held(LockCaller::Pass, 5_000_000);
        l.acquired(LockCaller::Connect, true, 3_000_000);
        let one = l.take_second();
        let (hold1, wait1) = (one[pass].first_hold_us, one[connect].first_wait_us);
        assert!(hold1 > 0 && wait1 > 0);
        // Second 2 has short events only.
        l.held(LockCaller::Pass, 1_000_000);
        l.acquired(LockCaller::Connect, true, 1_000_000);
        let two = l.take_second();
        assert_eq!(two[pass].first_hold_us, 0, "second 1's event is not in 2");
        assert_eq!(two[connect].first_wait_us, 0);
        assert_eq!(two[pass].hold_ns, 1_000_000, "the maxima are of second 2");
        // Second 3 has new events: they are reported, on the same clock.
        l.held(LockCaller::Pass, 6_000_000);
        l.acquired(LockCaller::Connect, true, 2_500_000);
        let three = l.take_second();
        assert!(three[pass].first_hold_us >= hold1);
        assert!(three[connect].first_wait_us >= wait1);
        assert_eq!(l.take_second(), [LockMax::default(); LOCK_CALLERS]);
    }

    #[test]
    fn the_maxima_of_a_second_reset_when_read_and_the_totals_do_not() {
        let mut l = LockLedger::default();
        l.acquired(LockCaller::Accept, true, 5_000);
        l.held(LockCaller::Pass, 9_000);
        let first = l.take_second();
        assert_eq!(first[LockCaller::Accept as usize].wait_ns, 5_000);
        assert_eq!(first[LockCaller::Pass as usize].hold_ns, 9_000);
        l.acquired(LockCaller::Accept, true, 2_000);
        let second = l.take_second();
        assert_eq!(second[LockCaller::Accept as usize].wait_ns, 2_000);
        assert_eq!(second[LockCaller::Pass as usize].hold_ns, 0);
        let book = l.book();
        assert_eq!(book.of(LockCaller::Accept).wait_max_ns, 5_000);
        assert_eq!(book.of(LockCaller::Accept).wait_ns, 7_000);
        assert_eq!(book.of(LockCaller::Pass).hold_hist[hold_bucket(9_000)], 1);
    }
}
