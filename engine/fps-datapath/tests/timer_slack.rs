// SPDX-License-Identifier: GPL-3.0-only
//! The timer slack of a lane thread (TRN-41 round 4, step 4; the default is 1
//! since TRN-45): each lane thread sets its timer slack to
//! `DatapathConfig::lane_timer_slack_ns` when it starts, 1 ns by default, and
//! with 0 it sets nothing and keeps the slack of the thread that started it. No root: the lane runs on memory ports, and the lane thread
//! reads its own slack back (`PR_GET_TIMERSLACK`) into
//! `LoopStats::timer_slack_ns`. A thread may read its own
//! `/proc/<tid>/timerslack_ns`; the file of another thread needs
//! `CAP_SYS_NICE`, so the tests read it only where it is readable, as a cross
//! check of the read back.
//!
//! The tests of this file run in one process, each on a thread of its own, so
//! each sets the slack of its own thread to `START_SLACK_NS`, a value that is
//! neither the default of 50,000 nor 1, before it starts the lane. A lane that
//! sets no slack with the default, or one with 0, would show.

#![allow(unsafe_code)]

use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::frame_pair;
use fps_datapath::{Datapath, DatapathConfig, Lane};
use fps_tcp_own::Pools;

fn idle_lane() -> Lane {
    let (client, server) = frame_pair(64, 1600);
    Lane {
        client: Box::new(client),
        server: Box::new(server),
        pools: Pools::counts(2, 2, None).unwrap(),
    }
}

/// The thread id of the thread of this process called `name`, from one listing
/// of `/proc/self/task`. A listing can miss a thread that lives: the kernel
/// loses its place in the list when the thread it stands on exits, and the
/// tests of this file start and end threads at the same time (bug #851).
fn thread_id(name: &str) -> Option<String> {
    std::fs::read_dir("/proc/self/task")
        .ok()?
        .filter_map(Result::ok)
        .find(|task| {
            std::fs::read_to_string(task.path().join("comm")).is_ok_and(|comm| comm.trim() == name)
        })
        .map(|task| task.file_name().to_string_lossy().into_owned())
}

/// The timer slack of the thread `tid` of this process, in nanoseconds, or
/// `None` where the file cannot be read (another thread without
/// `CAP_SYS_NICE`).
fn slack_of(tid: &str) -> Option<u64> {
    std::fs::read_to_string(format!("/proc/{tid}/timerslack_ns"))
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Starts one idle lane whose thread is called `name0` and waits until it has
/// slept `sleeps` times. The name is unique per test, because the tests of
/// this file run in one process.
fn idle(config: DatapathConfig, sleeps: u64) -> (Datapath, String) {
    let name = format!("{}0", config.name);
    let dp = Datapath::start(vec![idle_lane()], config).unwrap();
    let began = Instant::now();
    while dp.stats()[0].lane_loop.sleeps < sleeps {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "the idle lane did not sleep {sleeps} times: {:?}",
            dp.stats()[0].lane_loop
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    // The lane slept, so its thread lives. One listing can still miss it (see
    // `thread_id`), so list again.
    let began = Instant::now();
    let tid = loop {
        if let Some(tid) = thread_id(&name) {
            break tid;
        }
        assert!(
            began.elapsed() < Duration::from_secs(5),
            "no thread called {name}"
        );
        std::thread::sleep(Duration::from_millis(1));
    };
    (dp, tid)
}

/// The slack that the thread that starts a lane has: not the 50,000 that a
/// thread has by default, and not 1.
const START_SLACK_NS: u64 = 70_000;

/// Sets the timer slack of the calling thread with `prctl`, in the test and
/// not through the crate under test.
fn set_own_slack(ns: u64) {
    // SAFETY: `PR_SET_TIMERSLACK` takes one `unsigned long` by value and
    // changes only the calling thread; the unused arguments are 0.
    let r = unsafe { libc::prctl(libc::PR_SET_TIMERSLACK, ns as libc::c_ulong, 0, 0, 0) };
    assert_eq!(r, 0, "prctl(PR_SET_TIMERSLACK, {ns}) failed");
    assert_eq!(
        slack_of(&thread_id_of_self()),
        Some(ns),
        "the slack of the starting thread"
    );
}

#[test]
fn with_the_default_the_lane_thread_reads_back_a_slack_of_1_ns() {
    set_own_slack(START_SLACK_NS);
    let config = DatapathConfig {
        name: "slack-dflt".to_owned(),
        ..DatapathConfig::default()
    };
    let (dp, tid) = idle(config, 5);
    let slack = slack_of(&tid);
    let reports = dp.stop();
    assert!(reports.iter().all(|r| !r.panicked));
    let l = reports[0].stats.lane_loop;
    assert_eq!(l.timer_slack_ns, 1, "{l:?}");
    if let Some(slack) = slack {
        assert_eq!(slack, 1, "the timer slack of the lane thread in /proc");
    }
}

#[test]
fn with_a_slack_of_0_the_lane_thread_reads_back_the_slack_of_the_thread_that_started_it() {
    set_own_slack(START_SLACK_NS);
    let config = DatapathConfig {
        name: "slack-zero".to_owned(),
        lane_timer_slack_ns: 0,
        ..DatapathConfig::default()
    };
    let (dp, tid) = idle(config, 20);
    let slack = slack_of(&tid);
    let reports = dp.stop();
    assert!(reports.iter().all(|r| !r.panicked));
    let l = reports[0].stats.lane_loop;
    assert_eq!(
        l.timer_slack_ns, START_SLACK_NS,
        "the lane read back the slack of the thread that started it: {l:?}"
    );
    if let Some(slack) = slack {
        assert_eq!(slack, START_SLACK_NS, "the timer slack in /proc");
    }
    // Each sleep lasts at least `idle_sleep`, and the lane measured them all.
    assert!(l.sleeps >= 20, "{l:?}");
    assert!(l.sleep_ns >= l.sleeps * 30_000, "{l:?}");
}

#[test]
fn the_default_slack_is_1_ns() {
    assert_eq!(DatapathConfig::default().lane_timer_slack_ns, 1);
}

#[test]
fn a_slack_of_1_ns_is_the_slack_of_the_lane_thread() {
    set_own_slack(START_SLACK_NS);
    let config = DatapathConfig {
        name: "slack-one".to_owned(),
        lane_timer_slack_ns: 1,
        ..DatapathConfig::default()
    };
    let (dp, tid) = idle(config, 5);
    let slack = slack_of(&tid);
    let reports = dp.stop();
    assert!(reports.iter().all(|r| !r.panicked));
    let l = reports[0].stats.lane_loop;
    assert_eq!(l.timer_slack_ns, 1, "{l:?}");
    if let Some(slack) = slack {
        assert_eq!(slack, 1, "the timer slack of the lane thread in /proc");
    }
}

#[test]
fn a_set_slack_is_the_slack_of_the_lane_thread() {
    set_own_slack(START_SLACK_NS);
    let config = DatapathConfig {
        name: "slack-set".to_owned(),
        lane_timer_slack_ns: 2_500,
        ..DatapathConfig::default()
    };
    let (dp, tid) = idle(config, 5);
    let slack = slack_of(&tid);
    let reports = dp.stop();
    assert_eq!(reports[0].stats.lane_loop.timer_slack_ns, 2_500);
    if let Some(slack) = slack {
        assert_eq!(slack, 2_500);
    }
}

/// The thread id of the calling thread.
fn thread_id_of_self() -> String {
    std::fs::read_link("/proc/thread-self")
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}
