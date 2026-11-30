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
        "fps-agent: stack settings lane_spin_passes 256 lane_idle_sleep_us 30 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0"
    );
    // It comes before the first stack line.
    let at = |needle: &str| log.find(needle).unwrap();
    assert!(at("stack settings") < at("stack second"));

    let mut opts = options("settings-flags.json", &plan);
    opts.tuning = Tuning {
        lane_spin_passes: 32,
        tcp_rto_ms: 1000,
        ..Tuning::default()
    };
    let log = run_on_memory(&opts).expect("the run with flags");
    assert!(
        log.contains(
            "fps-agent: stack settings lane_spin_passes 32 lane_idle_sleep_us 30 tcp_backlog 4096 tcp_rto_ms 1000 lanes 0 diagnostic 1"
        ),
        "{log}"
    );
}

#[test]
fn a_flag_on_the_kernel_backend_is_refused() {
    let plan = plan_json(1, "BACKEND_KERNEL");
    let mut opts = options("kernel-flags.json", &plan);
    opts.tuning.lane_spin_passes = 32;
    let e = run_on_memory(&opts).expect_err("a flag on the kernel backend");
    assert!(e.to_string().contains("AF_XDP backend"), "{e}");
}
