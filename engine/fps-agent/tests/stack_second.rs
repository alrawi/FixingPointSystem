// SPDX-License-Identifier: GPL-3.0-only
//! The `stack second` line of a forced AF_XDP run, on in memory ports (AGT-32).
//!
//! `fps-agent run` on the AF_XDP backend writes one line for every second of
//! the run. These tests run the whole loop of the command (`run_with_backend`)
//! on the datapath of `fps_backend_afxdp::memory` ports, without root, and read
//! the lines from the log. They cover the number of lines, the fields of each
//! line, the settings line at the start, the flags, and the refusal of a flag on
//! the kernel backend.

use std::path::{Path, PathBuf};
use std::time::Duration;

use fps_agent::backend::{start_on_queues_tuned, StartedBackend, Tuning};
use fps_agent::run::{run_with_backend, RunError, RunOptions};
use fps_backend_afxdp::memory::frame_pair;
use fps_backend_afxdp::FrameIo;
use fps_datapath::RxOnly;
use serde_json::Value as Json;

fn contracts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts")
}

/// The example plan on the two ports of a datapath, `seconds` of load.
fn plan_json(seconds: u32, backend: &str) -> Json {
    let text = std::fs::read_to_string(contracts().join("examples/plans/http_dns_smoke.json"))
        .expect("example plan");
    let mut plan: Json = serde_json::from_str(&text).expect("example plan JSON");
    plan["backend"] = backend.into();
    for w in plan["workers"].as_array_mut().expect("workers") {
        w["rates"][0]["sessionsPerSecond"] = 20.into();
        w["rates"][1]["sessionsPerSecond"] = 10.into();
    }
    plan["load"]["phases"] = serde_json::json!([
        { "name": "steady", "duration": format!("{seconds}s"), "shape": "PHASE_SHAPE_HOLD",
          "startFraction": 1, "endFraction": 1 }
    ]);
    plan["warmup"] = "0s".into();
    plan
}

fn options(name: &str, plan: &Json) -> RunOptions {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fps-agent-stack-second");
    std::fs::create_dir_all(&dir).expect("plan dir");
    let path = dir.join(name);
    std::fs::write(&path, serde_json::to_string_pretty(plan).expect("text")).expect("write");
    let mut opts = RunOptions::new(path, contracts().join("examples/modules"));
    opts.linger = Duration::from_secs(1);
    opts
}

/// The run of `opts` on one in memory lane. Returns the log. `RunError` is the
/// error type of the API, which `run_with_backend` takes in its closure.
#[allow(clippy::result_large_err)]
fn run_on_memory(opts: &RunOptions) -> Result<String, RunError> {
    let tuning = opts.tuning.clone();
    let mut out = Vec::new();
    let mut log = Vec::new();
    run_with_backend(opts, &mut out, &mut log, |prepared| {
        let (client, server) = frame_pair(2048, 1600);
        let queues: Vec<(Box<dyn FrameIo>, Box<dyn FrameIo>)> =
            vec![(Box::new(client), Box::new(server))];
        let backend = start_on_queues_tuned(
            prepared.plan(),
            fps_agent::assemble::Sides::Both,
            queues,
            RxOnly::default(),
            &tuning,
        )?;
        Ok(StartedBackend::AfXdp(Box::new(backend)))
    })?;
    Ok(String::from_utf8(log).expect("the log is text"))
}

fn stack_lines(log: &str) -> Vec<&str> {
    log.lines()
        .filter(|l| l.starts_with("fps-agent: stack second "))
        .collect()
}

/// The `k v` pairs of a stack line, with the second first.
fn pairs(line: &str) -> (f64, Vec<(String, f64)>) {
    let rest = line
        .strip_prefix("fps-agent: stack second ")
        .expect("a stack line");
    let mut words = rest.split_whitespace();
    let second: f64 = words.next().expect("a second").parse().expect("a number");
    let mut out = Vec::new();
    while let Some(k) = words.next() {
        let v: f64 = words
            .next()
            .unwrap_or_else(|| panic!("{k} has no value in {line}"))
            .parse()
            .unwrap_or_else(|_| panic!("{k} is not a number in {line}"));
        out.push((k.to_owned(), v));
    }
    (second, out)
}

/// The fields that AGT-32 adds, in the order of the line.
const NEW_FIELDS: &[&str] = &[
    "passes",
    "hub_threads",
    "hub_cpu_ns",
    "hub_runq_wait_ns",
    "hub_slices",
    "sworker_threads",
    "sworker_cpu_ns",
    "sworker_runq_wait_ns",
    "sworker_slices",
    "cworker_threads",
    "cworker_cpu_ns",
    "cworker_runq_wait_ns",
    "cworker_slices",
    "hub_routed",
    "hub_reset_queue_full",
    "hub_reset_no_call",
    "hub_queue_depth_max",
    "hub_lag_max_us",
    "hub_busy_ns",
];

/// The fields that the line had before this package. A key that goes away
/// breaks a reader of the log.
const OLD_FIELDS: &[&str] = &[
    "lanes",
    "busy_passes",
    "sleeps",
    "pass_max_us",
    "slow_passes",
    "lane_cpu_ns",
    "lane_runq_wait_ns",
    "syn_retransmits",
    "lock_wait_ns",
    "handoff_dropped",
    "client_live",
    "server_accept_queued",
    "rss_kib",
];

#[test]
fn a_run_of_n_seconds_prints_n_stack_second_lines_and_each_carries_the_new_fields() {
    const N: usize = 3;
    let plan = plan_json(N as u32, "BACKEND_AF_XDP");
    let log = run_on_memory(&options("n-seconds.json", &plan)).expect("the run");
    let all = stack_lines(&log);
    // One line for each second of the load, at the seconds 0 to N - 1. A run
    // whose clients are still finishing when the load ends adds lines for
    // those seconds, which come after second N.
    let lines: Vec<&str> = all
        .iter()
        .copied()
        .filter(|l| pairs(l).0 < N as f64)
        .collect();
    assert_eq!(lines.len(), N, "{log}");
    assert!(all.len() <= N + 2, "{log}");
    let mut previous = None;
    for line in &lines {
        let (second, kv) = pairs(line);
        let keys: Vec<&str> = kv.iter().map(|(k, _)| k.as_str()).collect();
        for k in NEW_FIELDS.iter().chain(OLD_FIELDS) {
            assert!(keys.contains(k), "{k} is missing in {line}");
        }
        // No key twice.
        let mut sorted = keys.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), keys.len(), "{line}");
        // One lane ran, and its empty passes are `passes` minus `busy_passes`.
        let get = |k: &str| kv.iter().find(|(n, _)| n == k).map(|(_, v)| *v).unwrap();
        assert_eq!(get("lanes"), 1.0);
        assert!(get("passes") >= get("busy_passes"), "{line}");
        if let Some(p) = previous {
            // The schedule advances by one second from its own value.
            let gap = second - p;
            assert!((0.9..=1.1).contains(&gap), "{gap} s between two lines");
        }
        previous = Some(second);
    }
    // The second line is after a second of the run: the lane ran and the
    // hub and the workers took sessions.
    let (_, last) = pairs(lines[N - 1]);
    let get = |k: &str| last.iter().find(|(n, _)| n == k).map(|(_, v)| *v).unwrap();
    assert!(get("passes") > 0.0);
    assert!(get("hub_routed") > 0.0, "{}", lines[N - 1]);
    assert!(get("hub_threads") >= 1.0);
    assert!(get("sworker_threads") >= 1.0);
    assert!(get("cworker_threads") >= 1.0);
    assert_eq!(get("hub_reset_queue_full"), 0.0);
    if Path::new("/proc/thread-self/schedstat").exists() {
        assert!(get("hub_cpu_ns") > 0.0, "{}", lines[N - 1]);
        assert!(get("sworker_cpu_ns") > 0.0);
        assert!(get("cworker_cpu_ns") > 0.0);
    }
    assert!(get("hub_busy_ns") > 0.0);
}

/// The kinds of caller of the stack lock, and the figures of each (TRN-41).
const LOCK_KINDS: &[&str] = &["pass", "accept", "connect", "session", "monitor"];
const LOCK_FIGURES: &[&str] = &[
    "calls",
    "contended",
    "wait_ns",
    "holds",
    "hold_ns",
    "wait_max_ns",
    "hold_max_ns",
];

/// The `lk_*` keys, the two figures of the pass and the four send figures
/// (TRN-41 round 4) that the stack second line carries for all lanes, and each
/// `stack lock lane` line for its lane.
fn lock_keys() -> Vec<String> {
    let mut keys = vec!["pass_max_second_us".to_owned(), "lane_busy_ns".to_owned()];
    for send in ["send_calls", "send_frames", "send_ns", "send_max_ns"] {
        keys.push(send.to_owned());
    }
    for kind in LOCK_KINDS {
        for figure in LOCK_FIGURES {
            keys.push(format!("lk_{kind}_{figure}"));
        }
    }
    for bucket in 0..16 {
        keys.push(format!("lk_pass_hold_b{bucket}"));
    }
    keys
}

/// The keys that only a `stack lock lane` line carries (TRN-41 round 4, step
/// 1): the first event times of the stack in the second of the line, in
/// microseconds of CLOCK_MONOTONIC with 0 for none in that second (they reset
/// each second, as the lk_*_max figures do), and the CPU time, run queue wait,
/// and slices of its lane thread. The CPU, run queue wait, and slices are
/// totals and not first event times.
fn first_event_keys() -> Vec<String> {
    let mut keys: Vec<String> = ["first_pass_us", "first_pass_hold_us"]
        .iter()
        .map(|k| (*k).to_owned())
        .collect();
    for kind in LOCK_KINDS {
        keys.push(format!("first_wait_{kind}_us"));
    }
    for k in [
        "first_accept_queue_us",
        "lane_cpu_ns",
        "lane_runq_wait_ns",
        "lane_slices",
        "lane_sleeps",
        "lane_sleep_ns",
        "lane_timer_slack_ns",
    ] {
        keys.push(k.to_owned());
    }
    keys
}

/// The `k v` pairs of a `stack lock lane N second T` line: the lane, the
/// second, and the figures.
type LaneLine = (u32, f64, Vec<(String, f64)>);

fn lane_pairs(line: &str) -> LaneLine {
    let rest = line
        .strip_prefix("fps-agent: stack lock lane ")
        .expect("a lane lock line");
    let mut words = rest.split_whitespace();
    let lane: u32 = words
        .next()
        .expect("a lane")
        .parse()
        .expect("a lane number");
    assert_eq!(words.next(), Some("second"), "{line}");
    let second: f64 = words.next().expect("a second").parse().expect("a number");
    let mut out = Vec::new();
    while let Some(k) = words.next() {
        let v: f64 = words
            .next()
            .unwrap_or_else(|| panic!("{k} has no value in {line}"))
            .parse()
            .unwrap_or_else(|_| panic!("{k} is not a number in {line}"));
        out.push((k.to_owned(), v));
    }
    (lane, second, out)
}

#[test]
fn the_stack_second_line_carries_the_lock_figures_and_each_lane_has_one_lock_line_a_second() {
    const N: usize = 3;
    let plan = plan_json(N as u32, "BACKEND_AF_XDP");
    let log = run_on_memory(&options("lock-figures.json", &plan)).expect("the run");
    let keys = lock_keys();
    let lines = stack_lines(&log);
    assert!(lines.len() >= N, "{log}");
    for line in &lines {
        let (_, kv) = pairs(line);
        for k in &keys {
            assert!(kv.iter().any(|(n, _)| n == k), "{k} is missing in {line}");
        }
        assert!(
            kv.iter().any(|(n, _)| n == "hub_first_lag_us"),
            "the time of the first hub delay is missing in {line}"
        );
    }
    let lane_lines: Vec<&str> = log
        .lines()
        .filter(|l| l.starts_with("fps-agent: stack lock lane "))
        .collect();
    // One lane ran, so exactly one lane line for each stack second line,
    // at the same second, and no second twice.
    assert_eq!(lane_lines.len(), lines.len(), "{log}");
    // A first event time is of its own second: a value that two lines share
    // would be a time that latched and was not reset, so the nonzero values
    // of one key rise from line to line.
    let mut last_time: std::collections::HashMap<String, f64> = std::collections::HashMap::new();
    let mut last_hub = 0.0;
    for line in &lines {
        let (second, kv) = pairs(line);
        if let Some((_, t)) = kv.iter().find(|(n, _)| n == "hub_first_lag_us") {
            if *t > 0.0 {
                assert!(
                    *t > last_hub,
                    "hub_first_lag_us did not reset: {last_hub} {t}"
                );
                last_hub = *t;
            }
        }
        let lanes = kv.iter().find(|(n, _)| n == "lanes").map(|(_, v)| *v);
        assert_eq!(lanes, Some(1.0), "{line}");
        let of_second: Vec<LaneLine> = lane_lines
            .iter()
            .map(|l| lane_pairs(l))
            .filter(|(_, s, _)| (*s - second).abs() < 0.0005)
            .collect();
        assert_eq!(
            of_second.len(),
            1,
            "lane lines at second {second}: {}",
            of_second.len()
        );
        let (lane, _, lane_kv) = &of_second[0];
        assert_eq!(*lane, 0);
        for k in &keys {
            assert!(
                lane_kv.iter().any(|(n, _)| n == k),
                "{k} is missing in the lane line at second {second}"
            );
        }
        for k in first_event_keys() {
            let v = lane_kv.iter().find(|(n, _)| *n == k);
            assert!(v.is_some(), "{k} is missing in the lane line at {second}");
            // A first event time is 0 (none in the second) or a time on the
            // clock. Whether a run on a loaded machine had a long event in a
            // second is not asserted.
            assert!(v.is_some_and(|(_, v)| *v >= 0.0), "{k}: {lane_kv:?}");
            if k.starts_with("first_") {
                let t = v.map_or(0.0, |(_, v)| *v);
                if t > 0.0 {
                    let before = last_time.insert(k.clone(), t).unwrap_or(0.0);
                    assert!(t > before, "{k} did not reset: {before} then {t}");
                }
            }
        }
        // No key twice on the lane line.
        let mut names: Vec<&str> = lane_kv.iter().map(|(n, _)| n.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), lane_kv.len());
    }
    // The lane ran passes, so the lane pass was called, and a stack lock lane
    // line does not match the stack second pattern.
    let (_, last) = pairs(lines[lines.len() - 1]);
    let get = |k: &str| last.iter().find(|(n, _)| n == k).map(|(_, v)| *v).unwrap();
    assert!(get("lk_pass_calls") > 0.0, "{}", lines[lines.len() - 1]);
}

/// TRN-41 round 4, step 4: the stack second line carries the measured time of
/// the lane sleeps, each lane line the sleeps of its lane, their time and the
/// timer slack its thread read back (1 ns by default, the flag sets it, 0 keeps the inherited
/// slack), and
/// the lane line at the end of the run the same two.
#[test]
fn the_lines_carry_the_measured_sleep_and_the_timer_slack_of_the_lane() {
    const N: usize = 2;
    let plan = plan_json(N as u32, "BACKEND_AF_XDP");
    for (name, slack) in [
        ("slack-default.json", None),
        ("slack-flag.json", Some(2_500u32)),
        ("slack-inherited.json", Some(0u32)),
    ] {
        let mut opts = options(name, &plan);
        if let Some(ns) = slack {
            opts.tuning = Tuning {
                lane_timer_slack_ns: u64::from(ns),
                ..Tuning::default()
            };
        }
        // With 0 the lane threads keep the slack of the thread that starts them,
        // which is a thread of this process that has the slack of this one.
        let inherited = fps_backend_afxdp::timer_slack_ns().expect("the own slack") as f64;
        let want = match slack {
            None => 1.0,
            Some(0) => inherited,
            Some(ns) => f64::from(ns),
        };
        let log = run_on_memory(&opts).expect("the run");
        let lines = stack_lines(&log);
        assert!(lines.len() >= N, "{log}");
        let (_, last) = pairs(lines[lines.len() - 1]);
        let get = |k: &str| {
            last.iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| *v)
                .unwrap_or_else(|| panic!("{k} is missing in {}", lines[lines.len() - 1]))
        };
        // Each sleep lasts at least the idle sleep of 30 µs.
        assert!(get("sleeps") > 0.0, "{}", lines[lines.len() - 1]);
        assert!(get("sleep_ns") >= get("sleeps") * 30_000.0);
        let lane_line = log
            .lines()
            .rev()
            .find(|l| l.starts_with("fps-agent: stack lock lane 0 "))
            .unwrap_or_else(|| panic!("no lane line in {log}"));
        let (_, _, lane_kv) = lane_pairs(lane_line);
        let lane = |k: &str| {
            lane_kv
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| *v)
                .unwrap_or_else(|| panic!("{k} is missing in {lane_line}"))
        };
        assert!(lane("lane_sleeps") > 0.0, "{lane_line}");
        assert!(lane("lane_sleep_ns") >= lane("lane_sleeps") * 30_000.0);
        assert_eq!(lane("lane_timer_slack_ns"), want, "{lane_line}");
        let end = log
            .lines()
            .find(|l| l.starts_with("fps-agent: stack lane 0 "))
            .unwrap_or_else(|| panic!("no lane line at the end in {log}"));
        let want_end = format!(" timer_slack_ns {want} ");
        assert!(end.contains(&want_end), "{end}");
        assert!(end.contains(" sleep_ns "), "{end}");
    }
}

#[test]
fn the_log_names_the_settings_in_force_at_the_start() {
    let plan = plan_json(1, "BACKEND_AF_XDP");
    let log = run_on_memory(&options("settings-default.json", &plan)).expect("the run");
    let line = log
        .lines()
        .find(|l| l.starts_with("fps-agent: stack settings "))
        .unwrap_or_else(|| panic!("no settings line in {log}"));
    assert_eq!(
        line,
        "fps-agent: stack settings lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 1 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0"
    );
    // It comes before the first stack line.
    let at = |needle: &str| log.find(needle).unwrap();
    assert!(at("stack settings") < at("stack second"));

    let mut opts = options("settings-flags.json", &plan);
    opts.tuning = Tuning {
        lane_spin_passes: 128,
        tcp_rto_ms: 1000,
        ..Tuning::default()
    };
    let log = run_on_memory(&opts).expect("the run with flags");
    assert!(
        log.contains(
            "fps-agent: stack settings lane_spin_passes 128 lane_idle_sleep_us 30 lane_timer_slack_ns 1 tcp_backlog 4096 tcp_rto_ms 1000 lanes 0 diagnostic 1"
        ),
        "{log}"
    );

    // 0 keeps the inherited slack and is the diagnostic value (TRN-45).
    let mut opts = options("settings-slack-0.json", &plan);
    opts.tuning = Tuning {
        lane_timer_slack_ns: 0,
        ..Tuning::default()
    };
    let log = run_on_memory(&opts).expect("the run with slack 0");
    assert!(
        log.contains(
            "fps-agent: stack settings lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 1"
        ),
        "{log}"
    );
}

#[test]
fn a_flag_on_the_kernel_backend_is_refused() {
    let plan = plan_json(1, "BACKEND_KERNEL");
    let mut opts = options("kernel-flags.json", &plan);
    opts.tuning.lane_spin_passes = 128;
    let e = run_on_memory(&opts).expect_err("a flag on the kernel backend");
    assert!(e.to_string().contains("AF_XDP backend"), "{e}");
}

/// TRN-46: the stack second line and each `stack lock lane` line end with the
/// sessions that the lanes handed to the calls and the sessions that waited in
/// an accept queue for a call with room, as totals, and no field before them
/// was renamed or moved.
#[test]
fn the_lines_end_with_the_sessions_handed_over_and_the_offers_at_a_full_queue() {
    const N: usize = 2;
    let plan = plan_json(N as u32, "BACKEND_AF_XDP");
    let log = run_on_memory(&options("accept-figures.json", &plan)).expect("the run");
    let lines = stack_lines(&log);
    assert!(lines.len() >= N, "{log}");
    for line in &lines {
        let (_, kv) = pairs(line);
        let tail: Vec<&str> = kv.iter().rev().take(2).map(|(k, _)| k.as_str()).collect();
        assert_eq!(tail, ["accept_full", "accept_handed"], "{line}");
        let at = |k: &str| kv.iter().rev().find(|(n, _)| n == k).map(|(_, v)| *v);
        // `rss_kib` was the last field before this package: it is the one
        // before the new two.
        assert_eq!(kv[kv.len() - 3].0, "rss_kib", "{line}");
        assert!(at("accept_full").is_some_and(|v| v >= 0.0));
    }
    let lane_lines: Vec<&str> = log
        .lines()
        .filter(|l| l.starts_with("fps-agent: stack lock lane "))
        .collect();
    assert!(!lane_lines.is_empty());
    for line in &lane_lines {
        let (_, _, kv) = lane_pairs(line);
        let tail: Vec<&str> = kv.iter().rev().take(2).map(|(k, _)| k.as_str()).collect();
        assert_eq!(tail, ["accept_full", "accept_handed"], "{line}");
        assert_eq!(kv[kv.len() - 3].0, "lk_pass_hold_b15", "{line}");
    }
    // The sessions of the run reached their calls through the lane threads.
    let (_, last) = pairs(lines[lines.len() - 1]);
    let handed = last
        .iter()
        .find(|(k, _)| k == "accept_handed")
        .map(|(_, v)| *v)
        .unwrap();
    let routed = last
        .iter()
        .find(|(k, _)| k == "hub_routed")
        .map(|(_, v)| *v)
        .unwrap();
    assert!(handed > 0.0, "{}", lines[lines.len() - 1]);
    // A session that a lane handed over and the port parked is routed later.
    assert!(
        handed >= routed,
        "every routed session was handed by a lane"
    );
}
