// SPDX-License-Identifier: GPL-3.0-only
//! Ports without a driver name (bridge, bond, VLAN, veth end), bug #823.
//!
//! Boot selection skips such a port, and prepare judges the ports that the
//! plan names. The fake system roots `testdata/ice-docker`,
//! `testdata/veth-only`, and `testdata/bridge-host` stand for the hosts, so no
//! test here needs root, a network card, or an AF_XDP socket.

use std::path::Path;

use fps_agent::assemble::Sides;
use fps_agent::capabilities::{read_ports, DetectedPort};
use fps_agent::plan::Plan;
use fps_agent::run::{prepare_on, prepare_selected, Prepared, RunError};
use fps_agent::select::select;
use fps_agent::tls::KeyTap;
use fps_agent::trust::ModulePolicy;
use fps_agent::{detect, SystemRoot};
use fps_backend_afxdp::{BackendKind, SelectionReason, Unavailable};

mod common;
use common::{contracts, served_plan};

fn root(name: &str) -> SystemRoot {
    SystemRoot::new(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("testdata")
            .join(name),
    )
}

fn ports(name: &str) -> Vec<DetectedPort> {
    read_ports(&root(name)).expect("the ports")
}

/// The example plan with its client arm on `client` and its server arm on
/// `server`.
fn plan_on(client: &str, server: &str) -> Plan {
    let mut plan = served_plan();
    plan["ports"][0]["interfaceName"] = client.into();
    plan["ports"][1]["interfaceName"] = server.into();
    Plan::parse(&plan.to_string()).expect("the plan parses")
}

/// Prepares as `fps-agent connect` does after it selected AF_XDP on
/// `testdata/bridge-host`.
fn prepare(plan: Plan, fall_back: bool) -> Result<Prepared, Box<RunError>> {
    prepare_selected(
        plan,
        &contracts().join("examples/modules"),
        Sides::Both,
        &ModulePolicy::default(),
        &KeyTap::new(),
        Some(BackendKind::AfXdp),
        fall_back,
        &ports("bridge-host"),
    )
    .map_err(Box::new)
}

#[test]
fn a_host_with_an_ice_port_and_docker0_selects_af_xdp() {
    let host = detect(&root("ice-docker")).unwrap();
    let docker = host.ports.iter().find(|p| p.info.name == "docker0");
    assert_eq!(docker.expect("docker0 is detected").info.driver, "");
    let s = select(&host, None).unwrap();
    assert_eq!(s.backend, BackendKind::AfXdp);
    assert_eq!(s.reason, SelectionReason::Fastest);
}

#[test]
fn a_veth_only_host_stays_on_the_kernel_and_accepts_a_forced_af_xdp() {
    let host = detect(&root("veth-only")).unwrap();
    let s = select(&host, None).unwrap();
    assert_eq!(s.backend, BackendKind::Kernel);
    assert_eq!(s.reason, SelectionReason::Default(Unavailable::GenericOnly));
    let forced = select(&host, Some(BackendKind::AfXdp)).unwrap();
    assert_eq!(forced.backend, BackendKind::AfXdp);
}

#[test]
fn a_plan_on_a_bridge_falls_back_unforced_and_is_refused_forced() {
    let p = prepare(plan_on("br0", "br1"), true).unwrap();
    assert_eq!(p.backend(), BackendKind::Kernel);
    let cause = p.fallback().expect("the cause");
    assert!(
        cause.contains("port client0 (interface br0) has no driver name")
            && cause.contains("generic mode"),
        "{cause}"
    );
    // One arm is enough.
    let p = prepare(plan_on("eth0", "br1"), true).unwrap();
    let cause = p.fallback().expect("the cause");
    assert!(cause.contains("port server0 (interface br1)"), "{cause}");

    let e = prepare(plan_on("br0", "br1"), false)
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("backend af_xdp: port client0 (interface br0) has no driver name")
            && e.contains("generic mode"),
        "{e}"
    );
}

#[test]
fn a_generic_only_driver_is_refused_by_the_rules_and_not_by_force() {
    let p = prepare(plan_on("eth1", "eth2"), true).unwrap();
    assert_eq!(p.backend(), BackendKind::Kernel);
    let cause = p.fallback().expect("the cause");
    assert!(cause.contains("e1000e"), "{cause}");
    // Forced e1000e runs as it did before.
    let p = prepare(plan_on("eth1", "eth2"), false).unwrap();
    assert_eq!(p.backend(), BackendKind::AfXdp);
    assert_eq!(p.fallback(), None);
}

#[test]
fn the_standalone_mode_checks_no_port() {
    // `fps-agent run` selects no backend: a plan on ports without a driver
    // name starts AF_XDP as the plan asks. `afxdp_veth.rs` runs it on a real
    // veth pair.
    let p = prepare_on(
        plan_on("br0", "br1"),
        &contracts().join("examples/modules"),
        Sides::Both,
        &ModulePolicy::default(),
        &KeyTap::new(),
        None,
    )
    .unwrap();
    assert_eq!(p.backend(), BackendKind::AfXdp);
    assert_eq!(p.fallback(), None);
}
