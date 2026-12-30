// SPDX-License-Identifier: GPL-3.0-only
//! The agents of a run draw streams of their own (bug #875, CON-37): the
//! agent derives the seed of its generators from the run seed and
//! `Plan.agent_index`, and index 0 leaves every stream as it was.

mod common;
#[path = "../../fps-capture/tests/common/mod.rs"]
mod pcapng;

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Duration;

use fps_agent::assemble::{assemble, Sides};
use fps_agent::control::{CaptureSettings, Captures};
use fps_agent::convert::{plan_from_pb, plan_to_pb};
use fps_agent::modules;
use fps_agent::plan::Plan;
use fps_agent::run::prepare_with;
use fps_agent::trust::ModulePolicy;
use fps_backend_afxdp::BackendKind;
use fps_interp::{session_rng, Side};
use fps_runtime::Role;
use fps_sched::{ManualClock, Schedule};
use rand::RngCore;
use serde_json::{json, Value as Json};

/// The starts that the acceptance compares.
const STARTS: usize = 395;

/// The example plan with one steady phase and index `agent_index`, or without
/// the field.
fn example(agent_index: Option<u32>) -> Plan {
    let mut plan = common::served_plan();
    plan["backend"] = "BACKEND_KERNEL".into();
    plan["load"]["phases"] = json!([
        { "name": "steady", "duration": "60s", "shape": "PHASE_SHAPE_HOLD",
          "startFraction": 1, "endFraction": 1 }
    ]);
    if let Some(i) = agent_index {
        plan["agentIndex"] = i.into();
    }
    parse(&plan)
}

fn parse(plan: &Json) -> Plan {
    Plan::parse(&plan.to_string()).expect("plan")
}

/// The first starts of the first client worker of `plan`, and the first draws
/// of the generator of its session 0.
fn starts_and_draws(plan: &Plan) -> (Vec<Duration>, Vec<u64>) {
    let dir = common::contracts().join("examples/modules");
    let loaded = modules::load(plan, &dir, &ModulePolicy::default()).expect("modules");
    let assembly = assemble(plan, &loaded, Sides::Client, BackendKind::Kernel).expect("assemble");
    let Role::Client(client) = &assembly.tcp_clients[0].role else {
        panic!("a client worker");
    };
    let mut schedule = Schedule::new(client.schedule.clone()).expect("schedule");
    let clock = ManualClock::new(Duration::ZERO);
    let mut starts = Vec::with_capacity(STARTS);
    while starts.len() < STARTS {
        clock.set(schedule.next_due(&clock, 0).expect("another start"));
        starts.extend(schedule.drain(&clock, 0).map(|s| s.scheduled_at));
    }
    starts.truncate(STARTS);
    // The worker hands the seed of its schedule to nothing else, so the
    // generator of a session is checked through the seed of the schedule here
    // and through the bytes of a run below.
    let mut rng = session_rng(client.schedule.seed, 0, Side::Client);
    (starts, (0..8).map(|_| rng.next_u64()).collect())
}

#[test]
fn two_agents_of_a_run_draw_different_schedules() {
    let (a, a_draws) = starts_and_draws(&example(Some(0)));
    let (b, b_draws) = starts_and_draws(&example(Some(1)));
    let equal = a.iter().filter(|t| b.binary_search(t).is_ok()).count();
    assert_eq!(equal, 0, "of {STARTS} starts, {equal} are equal");
    let mut distances: Vec<Duration> = a.iter().zip(&b).map(|(x, y)| x.abs_diff(*y)).collect();
    distances.sort();
    let mean_gap = a[STARTS - 1] / STARTS as u32;
    let median = distances[STARTS / 2];
    assert!(
        median >= mean_gap,
        "median {median:?}, mean gap {mean_gap:?}"
    );
    assert_ne!(a_draws, b_draws);
}

#[test]
fn one_plan_gives_the_same_starts_and_draws_every_time() {
    for index in [0, 1] {
        assert_eq!(
            starts_and_draws(&example(Some(index))),
            starts_and_draws(&example(Some(index)))
        );
    }
    // An absent field is index 0.
    assert_eq!(
        starts_and_draws(&example(None)),
        starts_and_draws(&example(Some(0)))
    );
}

/// Runs a short plan of one http1 entry with a capture and returns the TCP
/// payloads that the server sent, one per connection. The response bodies are
/// `fill` output, which the run makes from its seed.
fn server_payloads(name: &str, agent_index: u32, port: u16, client_net: u8) -> BTreeSet<Vec<u8>> {
    let modules_dir = common::contracts().join("examples/modules");
    let mut plan = common::served_plan();
    plan["backend"] = "BACKEND_KERNEL".into();
    plan["agentIndex"] = agent_index.into();
    plan["mix"].as_array_mut().expect("mix").truncate(1);
    plan["mix"][0]["weight"] = 1.into();
    plan["mix"][0]["params"]["server_port"] = port.into();
    plan["mix"][0]["params"]["body_size"] = 256.into();
    plan["mix"][0]["params"]["requests"] = 1.into();
    plan["scenarios"]
        .as_array_mut()
        .expect("scenarios")
        .retain(|s| s["ref"] == "http1/web_get");
    plan["modules"]
        .as_array_mut()
        .expect("modules")
        .retain(|m| m["name"] == "http1");
    plan["hostPools"][0]["ipv4Prefix"] = format!("127.{client_net}.0.0/24").into();
    plan["hostPools"][1]["ipv4Prefix"] = format!("127.{}.0.0/24", client_net + 1).into();
    plan["workers"].as_array_mut().expect("workers").truncate(1);
    plan["workers"][0]["core"] = 0.into();
    plan["workers"][0]["rates"] = json!([{ "mixEntry": "web_get", "sessionsPerSecond": 20 }]);
    plan["load"]["phases"] = json!([
        { "name": "steady", "duration": "1s", "shape": "PHASE_SHAPE_HOLD",
          "startFraction": 1, "endFraction": 1 }
    ]);
    plan["warmup"] = "0s".into();
    plan["criteria"] = json!([]);

    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fps-agent-index-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    let captures = Captures::new(CaptureSettings {
        dir,
        retention: None,
        ..CaptureSettings::default()
    });
    let plan = parse(&plan);
    captures.reset("p");
    let prepared = prepare_with(
        plan,
        &modules_dir,
        Sides::Both,
        &ModulePolicy::default(),
        &captures.key_tap(),
    )
    .expect("prepare");
    // The capture seed only picks the sampled sessions and the header fields.
    let entry = captures
        .start("p", "c", "", "", 0, 0, None, 0, &[], &[], 1, false)
        .expect("start capture");
    let active = prepared
        .start_with(Duration::from_millis(200), captures.cell())
        .expect("start");
    while !active.clients_finished() {
        std::thread::sleep(Duration::from_millis(20));
    }
    active.finish(Duration::from_secs(1)).expect("finish");
    let file = pcapng::read_pcapng(&captures.finish(&entry).expect("capture file").path);
    let packets: Vec<pcapng::Packet> = file
        .packets
        .iter()
        .map(|(ts, frame)| pcapng::parse_frame(*ts, frame))
        .collect();
    pcapng::reassemble(&packets, port)
        .into_values()
        .map(|c| c.to_client)
        .collect()
}

#[test]
fn the_workers_of_a_run_fill_their_bodies_from_the_seed_of_the_agent() {
    let first = server_payloads("first", 0, 18_871, 151);
    let again = server_payloads("again", 0, 18_872, 153);
    let other = server_payloads("other", 1, 18_873, 155);
    assert!(!first.is_empty() && !other.is_empty());
    let shared = |a: &BTreeSet<Vec<u8>>, b: &BTreeSet<Vec<u8>>| a.intersection(b).count();
    assert!(shared(&first, &again) > 0, "one index, one fill");
    assert_eq!(shared(&first, &other), 0, "two indexes share no body");
}

/// Index 0 leaves every seed as it is, so no stream of a run on one agent
/// changes.
#[test]
fn index_0_uses_the_run_seed_for_every_seed() {
    let mut rng = rand_pcg::Pcg64Mcg::new(875);
    let edges = [
        0,
        1,
        42,
        u64::from(u32::MAX),
        1 << 63,
        u64::MAX - 1,
        u64::MAX,
    ];
    let random = std::iter::repeat_with(move || rng.next_u64()).take(100_000);
    let mut plan = Plan::default();
    for seed in edges.into_iter().chain(random) {
        plan.seed = seed;
        assert_eq!(plan.agent_seed(), seed);
    }
}

#[test]
fn the_derivation_of_the_agent_seed_is_pinned() {
    let seed_of = |seed, agent_index| {
        Plan {
            seed,
            agent_index,
            ..Plan::default()
        }
        .agent_seed()
    };
    assert_eq!(seed_of(42, 1), 13_038_729_605_104_734_724);
    assert_eq!(seed_of(7, 1), 5_256_767_998_090_221_085);
    assert_eq!(seed_of(7, 2), 13_721_707_050_189_862_663);
    let all: BTreeSet<u64> = (0..4096).map(|i| seed_of(7, i)).collect();
    assert_eq!(all.len(), 4096);
}

#[test]
fn both_conversions_carry_the_agent_index() {
    let plan = example(Some(3));
    let wire = plan_to_pb(&plan);
    assert_eq!(wire.agent_index, 3);
    assert_eq!(plan_from_pb(&wire).expect("plan").agent_index, 3);
    // A `Plan` of a controller before 0.2.8 has no such field.
    let mut old = wire;
    old.agent_index = 0;
    let bytes = prost::Message::encode_to_vec(&old);
    let decoded: fps_agent::pb::Plan = prost::Message::decode(bytes.as_slice()).expect("decode");
    assert_eq!(plan_from_pb(&decoded).expect("plan").agent_index, 0);
}
