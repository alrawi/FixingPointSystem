// SPDX-License-Identifier: GPL-3.0-only
//! Bug 772: the memory of an open loop client that outruns its server.
//!
//! A kernel loopback server that listens and never accepts stalls every
//! session of the client: the first ones sit in the accept queue, and the
//! connects after them wait for a SYN that is dropped. The client schedule
//! keeps starting sessions at its rate, so the offered load outruns what the
//! process completes (nothing). The process memory must stay within a bound
//! that does not grow with the rate, and the guard must say why it refused.
//!
//! This file holds one test, because it reads the resident size of the whole
//! test process.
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
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;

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

fn rss_bytes() -> u64 {
    let text = std::fs::read_to_string("/proc/self/statm").expect("/proc/self/statm");
    let pages: u64 = text
        .split_whitespace()
        .nth(1)
        .expect("resident")
        .parse()
        .expect("pages");
    pages * 4096
}

/// An open loop at 40,000 sessions/s against a server that never accepts, with
/// a budget of 8 MiB. Before the fix the process grew with the rate (30 MiB at
/// 5,000 sessions/s, 53 MiB at 20,000 and 90 MiB at 40,000, debug build), because every refused start kept its task and session state while it
/// slept out the refusal pause, and the guard counts none of them as live. Now at
/// most 256 wait, and the worker defers the starts beyond its share of the
/// ceiling.
#[test]
fn an_open_loop_that_outruns_a_stalled_server_stays_within_its_memory_bound() {
    let mut plan = loopback_plan(81, 82, 18_085, 15_358);
    for w in plan["workers"].as_array_mut().expect("workers") {
        w["rates"][0]["sessionsPerSecond"] = 40_000.into();
        w["rates"][1]["sessionsPerSecond"] = 1.into();
    }
    // The two server hosts of the plan listen and never accept.
    let stalled: Vec<_> = ["127.82.0.1:18085", "127.82.0.2:18085"]
        .iter()
        .map(|a| std::net::TcpListener::bind(a).expect("a stalled server"))
        .collect();
    let path = write_plan("stalled.json", &plan);
    let mut opts = options(&path);
    opts.sides = fps_agent::assemble::Sides::Client;
    opts.memory = MemorySetting::Limit(8 << 20);

    let base = rss_bytes();
    let peak = Arc::new(AtomicU64::new(base));
    let stop = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (peak, stop) = (Arc::clone(&peak), Arc::clone(&stop));
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                peak.fetch_max(rss_bytes(), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(5));
            }
        })
    };
    let (mut out, mut log) = (Vec::new(), Vec::new());
    let summary = run(&opts, &mut out, &mut log).expect("the run ends with a summary");
    stop.store(true, Ordering::Relaxed);
    sampler.join().expect("sampler");
    drop(stalled);
    let log = String::from_utf8(log).unwrap();

    let growth = peak.load(Ordering::Relaxed) - base;
    let memory = summary.memory.expect("a guarded run reports");
    assert_eq!(summary.outcome, Outcome::Fail, "{log}");
    assert!(memory.refused() > 0, "{memory:?}\n{log}");
    // 8 MiB of budget plus the sessions that wait out a refusal plus the
    // allocator: under the 90 MiB of the unbounded growth, and flat in the rate.
    assert!(
        growth < 64 << 20,
        "the process grew by {} MiB for a budget of 8 MiB\n{log}",
        growth >> 20
    );
    assert!(log.contains("fps-agent: memory guard: refused "), "{log}");
}
