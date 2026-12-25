// SPDX-License-Identifier: GPL-3.0-only
//! A test with the clients on one agent and the servers on another (AGT-39,
//! CON-41).
//!
//! The plans are the two examples `split_client.json` and `split_server.json`
//! of the contracts. The tests that carry traffic move the server pool to
//! loopback addresses, which one host serves and dials, and use ports that
//! need no privilege. `tests/netns_split.sh` runs the two examples unchanged.

use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::thread;
use std::time::Duration;

use fps_agent::assemble::{assemble, Sides};
use fps_agent::backend::BackendError;
use fps_agent::fdlimit::{needed, HEADROOM};
use fps_agent::modules::{self, sha256_digest};
use fps_agent::plan::Plan;
use fps_agent::run::{prepare_selected, run, Outcome, Prepared, RunError, RunOptions, RunSummary};
use fps_agent::tls::KeyTap;
use fps_agent::trust::ModulePolicy;
use fps_backend_afxdp::BackendKind;
use fps_runtime::{Role, WorkerConfig};
use fps_stats::metric;
use serde_json::{json, Value as Json};

mod common;
use common::{contracts, served_plan};

fn example(name: &str) -> Json {
    let path = contracts().join("examples/plans").join(name);
    let text = std::fs::read_to_string(path).expect("example plan");
    serde_json::from_str(&text).expect("example plan JSON")
}

fn modules_dir() -> PathBuf {
    contracts().join("examples/modules")
}

fn parse(plan: &Json) -> Plan {
    Plan::parse(&plan.to_string()).expect("the plan parses")
}

fn assembled(plan: &Json, sides: Sides) -> Result<fps_agent::assemble::Assembly, Box<RunError>> {
    let plan = parse(plan);
    let loaded = modules::load(&plan, &modules_dir(), &ModulePolicy::default())
        .map_err(|e| Box::new(RunError::from(e)))?;
    assemble(&plan, &loaded, sides, BackendKind::Kernel).map_err(Box::new)
}

fn destinations(w: &WorkerConfig) -> Vec<IpAddr> {
    match &w.role {
        Role::Client(c) => c.servers.clone(),
        Role::Server(_) => panic!("a server worker"),
    }
}

fn prepare(plan: &Json, sides: Sides, forced: bool) -> Result<Prepared, Box<RunError>> {
    prepare_selected(
        parse(plan),
        &modules_dir(),
        sides,
        &ModulePolicy::default(),
        &KeyTap::new(),
        Some(BackendKind::AfXdp),
        !forced,
        &[],
    )
    .map_err(Box::new)
}

fn on_af_xdp(mut plan: Json) -> Json {
    plan["backend"] = "BACKEND_AF_XDP".into();
    plan
}

#[test]
fn a_slice_of_count_0_gives_the_clients_the_whole_pool_and_no_server() {
    let mut plan = example("split_client.json");
    plan["hostPools"][1]["poolCount"] = 5.into();
    let a = assembled(&plan, Sides::Both).expect("the client plan assembles");
    assert!(!a.has_servers(), "no server for a slice of count 0");
    let want: Vec<IpAddr> = (1..=5)
        .map(|h| IpAddr::V4(Ipv4Addr::new(198, 19, 1, h)))
        .collect();
    let clients: Vec<&WorkerConfig> = a.tcp_clients.iter().chain(&a.udp_clients).collect();
    assert_eq!(clients.len(), 4, "two workers with two rates each");
    for w in clients {
        assert_eq!(destinations(w), want);
    }
}

#[test]
fn a_plan_with_servers_only_gives_servers_without_a_side() {
    let a = assembled(&example("split_server.json"), Sides::Both).expect("assembles");
    assert!(a.has_servers() && !a.has_clients());
}

#[test]
fn the_plan_tells_which_sides_it_has() {
    let client = parse(&example("split_client.json"));
    let server = parse(&example("split_server.json"));
    let both = parse(&served_plan());
    assert!(client.dials_only() && !client.serves_only());
    assert!(server.serves_only() && !server.dials_only());
    assert!(!both.serves_only() && !both.dials_only());
}

#[test]
fn a_side_that_contradicts_the_plan_is_refused() {
    for (file, sides, flag) in [
        ("split_server.json", Sides::Client, "--side client"),
        ("split_client.json", Sides::Server, "--side server"),
    ] {
        let e = assembled(&example(file), sides)
            .expect_err("the side has nothing to run")
            .to_string();
        assert!(
            e.contains(flag)
                && e.contains("contradicts the plan")
                && e.contains("leave --side out"),
            "{e}"
        );
    }
    // The side that the plan has still runs under its flag.
    assembled(&example("split_server.json"), Sides::Server).expect("--side server");
    assembled(&example("split_client.json"), Sides::Client).expect("--side client");
}

#[test]
fn a_forced_agent_refuses_a_split_plan_and_says_why() {
    for file in ["split_client.json", "split_server.json"] {
        let e = prepare(&on_af_xdp(example(file)), Sides::Both, true)
            .expect_err("a forced agent refuses");
        assert!(
            matches!(&*e, RunError::Backend(BackendError::Unsupported(_))),
            "{file}: {e}"
        );
        let text = e.to_string();
        for part in ["another agent", "one process", "without --backend af_xdp"] {
            assert!(text.contains(part), "{file}: no {part:?} in {text}");
        }
    }
}

#[test]
fn a_client_slice_of_count_0_gives_af_xdp_no_clients() {
    // The plan of the servers holds the client pool that dials them, without a
    // host, so AF_XDP still refuses it for the side that it lacks (bug #1006).
    let e = prepare(&on_af_xdp(example("split_server.json")), Sides::Both, true)
        .expect_err("a forced agent refuses")
        .to_string();
    assert!(
        e.contains("because the clients run on another agent"),
        "{e}"
    );
}

#[test]
fn an_unforced_agent_runs_a_split_plan_on_the_kernel_backend() {
    for file in ["split_client.json", "split_server.json"] {
        let p = prepare(&on_af_xdp(example(file)), Sides::Both, false)
            .unwrap_or_else(|e| panic!("{file}: {e}"));
        assert_eq!(p.backend(), BackendKind::Kernel, "{file}");
        let cause = p.fallback().expect("the cause of the fallback");
        assert!(cause.contains("another agent"), "{file}: {cause}");
    }
}

/// The two examples with the server pool on `127.net.0.0/24`, TCP on `port`,
/// the HTTP entry alone, and one second of load.
fn loopback_pair(net: u8, port: u16) -> (Json, Json) {
    let adapt = |mut plan: Json| {
        for s in plan["scenarios"].as_array_mut().expect("scenarios") {
            let source = s["source"]
                .as_str()
                .expect("source")
                .replace("server_port: 8080", &format!("server_port: {port}"));
            s["digest"] = sha256_digest(source.as_bytes()).into();
            s["source"] = source.into();
        }
        for p in plan["hostPools"].as_array_mut().expect("pools") {
            if p["role"] == "HOST_ROLE_SERVER" {
                p["ipv4Prefix"] = format!("127.{net}.0.0/24").into();
            } else {
                p["ipv4Prefix"] = format!("127.{}.0.0/24", net + 1).into();
            }
        }
        plan["mix"].as_array_mut().expect("mix").truncate(1);
        for w in plan["workers"].as_array_mut().expect("workers") {
            if let Some(rates) = w.get_mut("rates").and_then(Json::as_array_mut) {
                rates.truncate(1);
                rates[0]["sessionsPerSecond"] = 20.into();
            }
        }
        plan["load"]["phases"] = json!([{ "name": "steady", "duration": "1s",
            "shape": "PHASE_SHAPE_HOLD", "startFraction": 1, "endFraction": 1 }]);
        plan["warmup"] = "0s".into();
        plan
    };
    (
        adapt(example("split_client.json")),
        adapt(example("split_server.json")),
    )
}

fn run_plan(name: &str, plan: &Json, linger: Duration) -> (RunSummary, String) {
    let file = std::env::temp_dir().join(format!("fps-split-{}-{name}.json", std::process::id()));
    std::fs::write(&file, plan.to_string()).expect("write the plan");
    let mut opts = RunOptions::new(file.clone(), modules_dir());
    opts.linger = linger;
    let (mut out, mut log) = (Vec::new(), Vec::new());
    let summary = run(&opts, &mut out, &mut log);
    let _ = std::fs::remove_file(file);
    let log = String::from_utf8(log).expect("UTF-8");
    let summary = summary.unwrap_or_else(|e| panic!("{name}: {e}\n{log}"));
    (summary, log)
}

#[test]
fn the_clients_of_one_run_reach_the_servers_of_another() {
    let (client, server) = loopback_pair(101, 18901);
    let serving = thread::spawn(move || run_plan("pair-s", &server, Duration::from_secs(3)));
    thread::sleep(Duration::from_secs(1));
    let (c, c_log) = run_plan("pair-c", &client, Duration::from_secs(1));
    let (s, s_log) = serving.join().expect("the server run");
    let total = |r: &RunSummary, side: &str, m| {
        let snap = if side == "client" {
            &r.client
        } else {
            &r.server
        };
        snap.as_ref().expect("totals").counter_total(m)
    };
    let started = total(&c, "client", metric::SESSIONS_ATTEMPTED);
    assert!(started > 0, "{c_log}");
    assert_eq!(
        total(&c, "client", metric::SESSIONS_SUCCEEDED),
        started,
        "{c_log}"
    );
    assert_eq!(
        total(&s, "server", metric::SESSIONS_ATTEMPTED),
        started,
        "{s_log}"
    );
    assert_eq!(
        total(&s, "server", metric::SESSIONS_SUCCEEDED),
        started,
        "{s_log}"
    );
    assert!(c.server.is_none() && s.client.is_none());
    assert_eq!(c.outcome, Outcome::Pass, "{c_log}");
    assert_eq!(s.outcome, Outcome::Pass, "{s_log}");
}

#[test]
fn an_agent_with_servers_only_judges_no_criterion_of_the_client_side() {
    let (_, mut server) = loopback_pair(103, 18902);
    server["criteria"] = json!([
        // No side label: the clients count it, and this agent has none. No
        // session ran, so judged on the server side both would fail.
        { "metric": "sessions.failed_ratio", "op": "CRITERION_OP_LT", "value": 0.001 },
        { "metric": "sessions.succeeded", "op": "CRITERION_OP_GT", "value": 0,
          "labels": { "side": "client" } },
        // Its own numbers, which it does judge.
        { "metric": "sessions.attempted", "op": "CRITERION_OP_LE", "value": 0,
          "labels": { "side": "server" } },
    ]);
    let (s, log) = run_plan("criteria", &server, Duration::from_millis(100));
    assert_eq!(s.outcome, Outcome::Pass, "{log}");
    let judged: Vec<&str> = s.criteria.iter().map(|c| c.metric.as_str()).collect();
    assert_eq!(judged, ["sessions.attempted"], "{log}");
    assert_eq!(log.matches("not evaluated").count(), 2, "{log}");
}

#[test]
fn the_agent_of_the_clients_holds_one_descriptor_for_a_session() {
    // Bug 839: two for a process that holds both sides.
    let mut plan = example("split_client.json");
    for w in plan["workers"].as_array_mut().expect("workers") {
        w["rates"] = json!([{ "mixEntry": "web_get", "concurrentSessions": 1000 }]);
    }
    assert_eq!(
        needed(&parse(&plan), Sides::Both, BackendKind::Kernel),
        2000 + HEADROOM
    );
}

#[test]
fn only_a_plan_of_both_directions_serves_clients_elsewhere() {
    for file in ["split_client.json", "split_server.json"] {
        assert!(!parse(&example(file)).serves_remote(), "{file}");
    }
    assert!(!parse(&served_plan()).serves_remote());
    // Clients of one entry, and the servers of an entry without a client pool
    // and without a rate.
    let mut plan = served_plan();
    let mut served = plan["mix"][0].clone();
    served["id"] = "elsewhere".into();
    served["clientPool"] = "".into();
    plan["mix"].as_array_mut().expect("mix").push(served);
    assert!(parse(&plan).serves_remote());
    // An empty name with a rate is the default client pool, not a remote one.
    plan["workers"][0]["rates"]
        .as_array_mut()
        .expect("rates")
        .push(json!({ "mixEntry": "elsewhere", "sessionsPerSecond": 1 }));
    assert!(!parse(&plan).serves_remote());
}
