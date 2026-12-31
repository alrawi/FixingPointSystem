// SPDX-License-Identifier: GPL-3.0-only
//! The kernel backend applies the `os_profile` of each host pool (bug #1056):
//! the sockets of the clients get the TTL, the MSS, and the window clamp of
//! the client pool, and the listeners those of the server pool.

mod common;

use fps_agent::assemble::{assemble, Assembly, Sides};
use fps_agent::modules;
use fps_agent::plan::Plan;
use fps_agent::trust::ModulePolicy;
use fps_backend_afxdp::BackendKind;
use fps_backend_kernel::{OsProfile, SocketOptions};
use fps_runtime::Role;

/// The workers of the example plan on the kernel backend, with these profiles.
fn workers(client: &str, server: &str) -> Result<Assembly, String> {
    let mut plan = common::served_plan();
    plan["backend"] = "BACKEND_KERNEL".into();
    plan["hostPools"][0]["osProfile"] = client.into();
    plan["hostPools"][1]["osProfile"] = server.into();
    let plan = Plan::parse(&plan.to_string()).expect("plan");
    let dir = common::contracts().join("examples/modules");
    let loaded = modules::load(&plan, &dir, &ModulePolicy::default()).expect("modules");
    assemble(&plan, &loaded, Sides::Both, BackendKind::Kernel).map_err(|e| e.to_string())
}

/// The socket options of every client worker and of every server worker, over
/// TCP and UDP.
fn sockets(a: &Assembly) -> (Vec<SocketOptions>, Vec<SocketOptions>) {
    let (mut clients, mut servers) = (Vec::new(), Vec::new());
    for w in a
        .tcp_clients
        .iter()
        .chain(&a.udp_clients)
        .chain(&a.tcp_servers)
        .chain(&a.udp_servers)
    {
        match &w.role {
            Role::Client(c) => clients.push(c.connect.socket.clone()),
            Role::Server(s) => servers.push(s.config.socket.clone()),
        }
    }
    (clients, servers)
}

fn of(profile: &str) -> SocketOptions {
    OsProfile::builtin(profile)
        .expect("a built in profile")
        .socket_options(SocketOptions::default())
}

#[test]
fn each_side_gets_the_socket_options_of_its_pool() {
    let (clients, servers) = sockets(&workers("windows11", "macos14").expect("assemble"));
    assert!(clients.len() >= 2 && servers.len() >= 2, "http1 and dns");
    assert!(clients.iter().all(|o| *o == of("windows11")), "{clients:?}");
    assert!(servers.iter().all(|o| *o == of("macos14")), "{servers:?}");
    assert_eq!((clients[0].ttl, servers[0].ttl), (Some(128), Some(64)));
}

#[test]
fn a_pool_without_a_profile_keeps_the_defaults_of_the_host() {
    let (clients, servers) = sockets(&workers("", "").expect("assemble"));
    let plain = SocketOptions::default();
    assert!(clients.iter().chain(&servers).all(|o| *o == plain));
}

#[test]
fn an_unknown_profile_is_refused_with_the_names_that_exist() {
    for (client, server) in [("beos", ""), ("", "beos")] {
        let text = workers(client, server).expect_err("refused");
        assert!(
            text.contains("os_profile 'beos'") && text.contains("windows11"),
            "{text}"
        );
    }
}
