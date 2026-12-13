// SPDX-License-Identifier: GPL-3.0-only
//! The timer slack of a lane thread (TRN-41 round 4, step 4): each lane thread
//! sets its timer slack to `DatapathConfig::lane_timer_slack_ns` (1 ns by
//! default) when it starts, so a sleep of `idle_sleep` is not stretched by the
//! default slack of 50 µs. No root: the lane runs on memory ports, and the
//! lane thread reads its own slack back (`PR_GET_TIMERSLACK`) into
//! `LoopStats::timer_slack_ns`. A thread may read its own
//! `/proc/<tid>/timerslack_ns`; the file of another thread needs
//! `CAP_SYS_NICE`, so the tests read it only where it is readable, as a cross
//! check of the read back.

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

/// The thread id of the thread of this process called `name`.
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
    let tid = thread_id(&name).unwrap_or_else(|| panic!("no thread called {name}"));
    (dp, tid)
}

#[test]
fn a_lane_thread_runs_with_a_timer_slack_of_1_ns() {
    let config = DatapathConfig {
        name: "slack-dflt".to_owned(),
        ..DatapathConfig::default()
    };
    let (dp, tid) = idle(config, 5);
    let slack = slack_of(&tid);
    let reports = dp.stop();
    assert!(reports.iter().all(|r| !r.panicked));
    let l = reports[0].stats.lane_loop;
    assert_eq!(
        l.timer_slack_ns, 1,
        "the timer slack of the lane thread: {l:?}"
    );
    if let Some(slack) = slack {
        assert_eq!(slack, 1, "the timer slack of the lane thread in /proc");
    }
}

#[test]
fn the_default_slack_is_1_ns_and_the_lane_reads_it_back() {
    assert_eq!(DatapathConfig::default().lane_timer_slack_ns, 1);
    let config = DatapathConfig {
        name: "slack-back".to_owned(),
        ..DatapathConfig::default()
    };
    let (dp, _) = idle(config, 20);
    let reports = dp.stop();
    let l = reports[0].stats.lane_loop;
    assert_eq!(l.timer_slack_ns, 1, "{l:?}");
    // Each sleep lasts at least `idle_sleep`, and the lane measured them all.
    assert!(l.sleeps >= 20, "{l:?}");
    assert!(l.sleep_ns >= l.sleeps * 30_000, "{l:?}");
}

#[test]
fn a_slack_of_0_leaves_the_thread_as_it_is() {
    // A thread inherits the timer slack of the thread that spawned it, and a
    // thread may read its own file.
    let inherited = slack_of(&thread_id_of_self()).expect("the own slack");
    let config = DatapathConfig {
        name: "slack-zero".to_owned(),
        lane_timer_slack_ns: 0,
        ..DatapathConfig::default()
    };
    let (dp, tid) = idle(config, 5);
    let slack = slack_of(&tid);
    let reports = dp.stop();
    assert_eq!(reports[0].stats.lane_loop.timer_slack_ns, inherited);
    if let Some(slack) = slack {
        assert_eq!(slack, inherited);
    }
}

#[test]
fn a_set_slack_is_the_slack_of_the_lane_thread() {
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
