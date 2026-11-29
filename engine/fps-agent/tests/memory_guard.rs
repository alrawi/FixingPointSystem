// SPDX-License-Identifier: GPL-3.0-only
//! The memory guard in the standalone mode (bug 754), over loopback addresses.
//!
//! The helpers repeat those of `standalone.rs`, which derives its plans the same way.
//!
//! The tests derive plans from `contracts/examples/plans/http_dns_smoke.json`.
//! An unprivileged test cannot bind port 53, and the example pools are not
//! local addresses, so the derived plans move the pools into 127.0.0.0/8,
//! move the scenario ports above 1024, recompute the scenario digests, and
//! shorten the load phases. The module trees and their digests stay as the
//! example has them.

use std::path::{Path, PathBuf};
use std::time::Duration;

use fps_agent::memory::MemorySetting;
use fps_agent::modules::sha256_digest;
use fps_agent::{run, Outcome, RunOptions};
use serde_json::Value as Json;

fn contracts() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../contracts")
}

fn example() -> Json {
    let text = std::fs::read_to_string(contracts().join("examples/plans/http_dns_smoke.json"))
        .expect("example plan");
    serde_json::from_str(&text).expect("example plan JSON")
}

/// Returns the example plan on loopback pools `127.<c>.0.0/24` and
/// `127.<s>.0.0/24`, with the given scenario ports and two one second
/// phases at a low rate.
fn loopback_plan(c: u8, s: u8, http_port: u16, dns_port: u16) -> Json {
    let mut plan = example();
    for sc in plan["scenarios"].as_array_mut().expect("scenarios") {
        let src = sc["source"].as_str().expect("source");
        let src = src
            .replace("server_port: 8080", &format!("server_port: {http_port}"))
            .replace("server_port: 53", &format!("server_port: {dns_port}"));
        sc["digest"] = sha256_digest(src.as_bytes()).into();
        sc["source"] = src.into();
    }
    plan["hostPools"][0]["ipv4Prefix"] = format!("127.{c}.0.0/24").into();
    plan["hostPools"][1]["ipv4Prefix"] = format!("127.{s}.0.0/24").into();
    for w in plan["workers"].as_array_mut().expect("workers") {
        w["rates"][0]["sessionsPerSecond"] = 40.into();
        w["rates"][1]["sessionsPerSecond"] = 10.into();
    }
    plan["load"]["phases"] = serde_json::json!([
        { "name": "ramp_up", "duration": "2s", "shape": "PHASE_SHAPE_LINEAR", "endFraction": 1 },
        { "name": "steady", "duration": "1s", "shape": "PHASE_SHAPE_HOLD",
          "startFraction": 1, "endFraction": 1 }
    ]);
    plan["warmup"] = "1s".into();
    plan
}

fn write_plan(name: &str, plan: &Json) -> PathBuf {
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR")).join("fps-agent-standalone");
    std::fs::create_dir_all(&dir).expect("plan dir");
    let path = dir.join(name);
    std::fs::write(
        &path,
        serde_json::to_string_pretty(plan).expect("plan text"),
    )
    .expect("write plan");
    path
}

fn options(plan: &Path) -> RunOptions {
    RunOptions::new(plan.to_path_buf(), contracts().join("examples/modules"))
}

/// An open loop at 50 times the rate of the smoke plan, with a ceiling that
/// holds one session side. The client side takes the one place, so every
/// accept of the server side is refused and the run cannot finish its
/// sessions. The run must still end by itself with the verdict `fail`, hold no
/// more sides than the ceiling, and say what it refused.
#[test]
fn an_overload_is_refused_counted_and_ends_with_a_verdict() {
    let mut plan = loopback_plan(73, 74, 18_081, 15_354);
    for w in plan["workers"].as_array_mut().expect("workers") {
        w["rates"][0]["sessionsPerSecond"] = 2000.into();
        w["rates"][1]["sessionsPerSecond"] = 500.into();
    }
    let path = write_plan("overload.json", &plan);
    let mut opts = options(&path);
    // 1 KiB of budget is under one session side, so the ceiling is one side.
    opts.memory = MemorySetting::Limit(1024);
    let (mut out, mut log) = (Vec::new(), Vec::new());
    let started = std::time::Instant::now();
    let summary = run(&opts, &mut out, &mut log).expect("the run ends with a summary");
    let log = String::from_utf8(log).unwrap();
    assert!(started.elapsed() < Duration::from_secs(60), "{log}");
    assert_eq!(summary.outcome, Outcome::Fail, "{log}");
    let memory = summary.memory.expect("a guarded run reports");
    assert_eq!(memory.limits.ceiling, 1, "{log}");
    assert!(memory.peak_live <= memory.limits.ceiling, "{memory:?}");
    assert!(memory.refused() > 0, "{memory:?}");
    assert!(log.contains("fps-agent: memory guard: ceiling 1 "), "{log}");
    assert!(
        log.contains("; --memory-limit SIZE or off changes it"),
        "the start line: {log}"
    );
    let cause = log
        .find("fps-agent: memory guard: refused ")
        .expect("the cause line");
    assert!(log[cause..].contains("so the verdict is fail whatever the criteria say"));
    assert!(
        log[cause..].contains("at the ceiling of 1 live sides"),
        "the cause line names the reason: {log}"
    );
    assert!(
        cause < log.find("fps-agent: verdict fail").expect("verdict"),
        "{log}"
    );
    // The client side counts the refusals as failed sessions, not silently.
    let client = summary.client.expect("client totals");
    assert!(client.counter_total(fps_stats::metric::SESSIONS_FAILED) > 0);
    assert!(summary.lines > 0, "the run wrote its final snapshot line");
}

/// A budget that carries the load changes nothing: no refusal, the verdict of
/// the criteria.
#[test]
fn a_budget_that_carries_the_load_refuses_nothing() {
    let plan = write_plan("carried.json", &loopback_plan(75, 76, 18_082, 15_355));
    let mut opts = options(&plan);
    opts.memory = MemorySetting::Limit(1 << 30);
    let (mut out, mut log) = (Vec::new(), Vec::new());
    let summary = run(&opts, &mut out, &mut log).expect("run");
    let log = String::from_utf8(log).unwrap();
    assert_eq!(summary.outcome, Outcome::Pass, "{log}");
    let memory = summary.memory.expect("report");
    assert_eq!(memory.refused(), 0, "{memory:?}");
    assert!(memory.peak_live > 0);
}

/// `--memory-limit off` runs without a guard.
#[test]
fn memory_limit_off_has_no_guard() {
    let plan = write_plan("unguarded.json", &loopback_plan(77, 78, 18_083, 15_356));
    let mut opts = options(&plan);
    opts.memory = MemorySetting::Off;
    let (mut out, mut log) = (Vec::new(), Vec::new());
    let summary = run(&opts, &mut out, &mut log).expect("run");
    assert!(summary.memory.is_none());
}

/// A closed loop plan that asks for more held sessions than the ceiling
/// carries is capped before it starts them, because a session that waits to
/// retry still holds its task and buffers. The sessions that were never
/// started are counted, and the verdict is `fail`.
#[test]
fn a_closed_loop_ask_over_the_ceiling_is_capped_and_counted() {
    let mut plan = loopback_plan(79, 80, 18_084, 15_357);
    for w in plan["workers"].as_array_mut().expect("workers") {
        let entry = w["rates"][0]["mixEntry"].clone();
        w["rates"][0] = serde_json::json!({ "mixEntry": entry, "concurrentSessions": 400 });
        w["rates"][1]["sessionsPerSecond"] = 1.into();
    }
    let path = write_plan("closed.json", &plan);
    let mut opts = options(&path);
    // 1 MiB of budget carries 13 sides, so about 6 client sessions.
    opts.memory = MemorySetting::Limit(1 << 20);
    let (mut out, mut log) = (Vec::new(), Vec::new());
    let summary = run(&opts, &mut out, &mut log).expect("the run ends with a summary");
    let log = String::from_utf8(log).unwrap();
    assert_eq!(summary.outcome, Outcome::Fail, "{log}");
    let memory = summary.memory.expect("report");
    assert!(memory.unstarted > 0, "{memory:?}\n{log}");
    assert!(memory.peak_live <= memory.limits.ceiling, "{memory:?}");
    assert!(log.contains("never started"), "{log}");
    assert!(
        log.contains("fps-agent: warning: memory guard: ")
            && log.contains(" held sessions of the plan never start, so the verdict will be fail"),
        "the start warning: {log}"
    );
}
