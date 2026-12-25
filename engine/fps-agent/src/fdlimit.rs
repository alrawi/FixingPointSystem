// SPDX-License-Identifier: GPL-3.0-only
//! The open file limit of a run (bug 839).
//!
//! A kernel backend session holds one socket, so one file descriptor, in the
//! process that runs its side, and the process that runs both sides holds two.
//! The QA-06 concurrency run stopped at 524,224 live sessions on a 16 vCPU guest
//! with a memory guard that refused nothing: two sides of 524,288 sessions are
//! 1,048,576 descriptors, which is the `NOFILE` that the runner of `bench/qa06`
//! set (2^20) and, on that guest, the size at which every further `socket` or
//! `accept` failed with `EMFILE` or `ENFILE`, and the schedule counted each
//! failure as a failed session. The T1 target of 2,000,000 held sessions needs
//! 4,000,000 descriptors on one host, 2,000,000 in each process of the kernel
//! arm.
//!
//! The ports do not bound it. The kernel takes the source port of a session at
//! `connect` from `net.ipv4.ip_local_port_range` (28,232 ports by default) for
//! each source address and destination, and the plan of QA-06 has 2,048 source
//! addresses, so the kernel backend offers 2,048 x 28,232 = 57,819,136 tuples
//! per server address and port. The own stack of the AF_XDP backend takes ports
//! 10,000 to 65,535 per local host, remote host, and remote port: 2,048 x 55,536
//! = 113,737,728 tuples. [`tuples`] writes that arithmetic down for the tests.
//!
//! Before a run starts, [`ensure`] reads the descriptors that the plan needs
//! ([`needed`]), raises the soft limit of the process as far as the hard limit
//! allows (and the hard limit as far as `fs.nr_open` allows, when the process
//! may), and refuses the plan with the numbers when the limit stays too low, so
//! a limit of the host is a clear error and not a silent ceiling.

use fps_backend_afxdp::BackendKind;
use fps_backend_kernel::{nofile_limit, set_nofile_limit, NofileLimit};

use crate::assemble::Sides;
use crate::plan::{Plan, Topology};
use crate::run::RunError;

/// Descriptors of a process beside its sessions: the listeners, the epoll and
/// event descriptors of the runtimes, the plan and module files, the controller
/// connection, and the logs.
pub const HEADROOM: u64 = 512;

/// The sessions that the plan holds open at once, summed over its workers.
pub fn concurrent_sessions(plan: &Plan) -> u64 {
    plan.workers
        .iter()
        .flat_map(|w| &w.rates)
        .filter_map(|r| r.concurrent_sessions)
        .map(u64::from)
        .sum()
}

/// The descriptors that this process needs for the plan, or 0 when the backend
/// holds no descriptor per session.
///
/// The kernel backend holds one socket per session side. A process that runs
/// both sides of an application simulation holds two per session, and a process
/// of one side, or a client simulation against real servers, holds one.
pub fn needed(plan: &Plan, sides: Sides, backend: BackendKind) -> u64 {
    if backend != BackendKind::Kernel {
        return 0;
    }
    let sessions = concurrent_sessions(plan);
    if sessions == 0 {
        return 0;
    }
    let both = sides == Sides::Both && !plan.dials_only();
    let per_session = if both && plan.topology != Topology::ClientSim {
        2
    } else {
        1
    };
    sessions
        .saturating_mul(per_session)
        .saturating_add(HEADROOM)
}

/// What [`decide`] asks the caller to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// The soft limit already covers the need.
    Keep,
    /// Set these limits. The hard limit is the current one when only the soft
    /// limit changes.
    Set(NofileLimit),
    /// The limits cannot reach the need. `reachable` is the most that a raise
    /// can give: the hard limit, or `nr_open` when the process may raise it.
    Short {
        /// The most descriptors that the process can get.
        reachable: u64,
    },
}

/// Decides how to meet `need` with the limits `now`, the ceiling `nr_open` of
/// `fs.nr_open` (`None` when unreadable), and whether the process may raise its
/// hard limit.
pub fn decide(need: u64, now: NofileLimit, nr_open: Option<u64>, privileged: bool) -> Action {
    if need <= now.soft {
        return Action::Keep;
    }
    if need <= now.hard {
        return Action::Set(NofileLimit {
            soft: need,
            hard: now.hard,
        });
    }
    // A privileged process raises the hard limit up to `fs.nr_open`. An
    // unreadable `nr_open` is tried at the need, and the kernel decides.
    let ceiling = if privileged {
        nr_open.unwrap_or(need).max(now.hard)
    } else {
        now.hard
    };
    if need <= ceiling {
        Action::Set(NofileLimit {
            soft: need,
            hard: need.max(now.hard),
        })
    } else {
        Action::Short { reachable: ceiling }
    }
}

/// The error text of a plan that the limits of the host cannot carry.
pub fn short_message(need: u64, sessions: u64, now: NofileLimit, reachable: u64) -> String {
    format!(
        "the plan holds {sessions} concurrent sessions and needs {need} open file descriptors \
         on the kernel backend (one per session side, {HEADROOM} for the process), but this \
         process may open at most {reachable} (RLIMIT_NOFILE soft {} hard {}). Raise \
         LimitNOFILE or `ulimit -n` and fs.nr_open, and fs.file-max for the host, to at \
         least {need}",
        now.soft, now.hard
    )
}

fn read_nr_open() -> Option<u64> {
    std::fs::read_to_string("/proc/sys/fs/nr_open")
        .ok()?
        .trim()
        .parse()
        .ok()
}

/// Raises the open file limit of this process for `plan`, or refuses the plan
/// with the numbers when the host cannot give enough descriptors.
///
/// # Errors
///
/// Returns a plan rule error when the process may not hold the descriptors that
/// the plan needs.
pub fn ensure(plan: &Plan, sides: Sides, backend: BackendKind) -> Result<(), RunError> {
    // The plan of an agent with servers only does not say how many sessions
    // the clients of other agents hold, so it takes every descriptor that the
    // process may have, and no plan is refused.
    if backend == BackendKind::Kernel && plan.serves_only() {
        raise_to_hard();
        return Ok(());
    }
    // A plan of both directions also serves sessions that its rates do not
    // count, so it starts from every descriptor that the process may have.
    if backend == BackendKind::Kernel && plan.serves_remote() {
        raise_to_hard();
    }
    let need = needed(plan, sides, backend);
    if need == 0 {
        return Ok(());
    }
    // A host that cannot report its limits (not Linux) has nothing to check.
    let Ok(now) = nofile_limit() else {
        return Ok(());
    };
    let nr_open = read_nr_open();
    // Whether the process may raise its hard limit is known only by trying, so
    // the first attempt assumes it may, and a refusal falls back to the hard
    // limit that it has.
    let mut action = decide(need, now, nr_open, true);
    if let Action::Set(limit) = action {
        if set_nofile_limit(limit).is_ok() {
            return Ok(());
        }
        action = decide(need, now, nr_open, false);
        if let Action::Set(limit) = action {
            if set_nofile_limit(limit).is_ok() {
                return Ok(());
            }
        }
    }
    match action {
        Action::Keep => Ok(()),
        Action::Set(_) => Err(RunError::rule(short_message(
            need,
            concurrent_sessions(plan),
            now,
            now.hard,
        ))),
        Action::Short { reachable } => Err(RunError::rule(short_message(
            need,
            concurrent_sessions(plan),
            now,
            reachable,
        ))),
    }
}

/// Raises the soft open file limit to the hard limit, as far as the host
/// allows.
fn raise_to_hard() {
    if let Ok(now) = nofile_limit() {
        if now.soft < now.hard {
            // A refusal leaves the limit as it was.
            let _ = set_nofile_limit(NofileLimit {
                soft: now.hard,
                hard: now.hard,
            });
        }
    }
}

/// The number of distinct TCP 4-tuples that `source_hosts` source addresses can
/// open toward one server address and port when each source address has
/// `ports_per_source` ports for that destination. The kernel backend takes the
/// ports of `net.ipv4.ip_local_port_range`, 28,232 by default, and the own
/// stack of the AF_XDP backend takes 10,000 to 65,535.
pub fn tuples(source_hosts: u64, ports_per_source: u64) -> u64 {
    source_hosts.saturating_mul(ports_per_source)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{WorkerPlan, WorkerRate};

    /// The plan of `bench/qa06` for the concurrency benchmark: 16 workers that
    /// share `level` sessions, an application simulation.
    fn qa06_plan(level: u32, workers: u32) -> Plan {
        let share = level / workers;
        let rest = level % workers;
        Plan {
            topology: Topology::AppSim,
            workers: (0..workers)
                .map(|i| WorkerPlan {
                    worker_id: i,
                    rates: vec![WorkerRate {
                        mix_entry: "concurrency".into(),
                        concurrent_sessions: Some(share + u32::from(i < rest)),
                        ..WorkerRate::default()
                    }],
                    ..WorkerPlan::default()
                })
                .collect(),
            ..Plan::default()
        }
    }

    const RUNNER_NOFILE: u64 = 1_048_576;

    #[test]
    fn two_sides_of_524_288_sessions_fill_the_old_runner_limit() {
        // The arithmetic of bug 839: 2 sides x 524,288 sessions = 2^20.
        let plan = qa06_plan(524_288, 16);
        assert_eq!(concurrent_sessions(&plan), 524_288);
        let need = needed(&plan, Sides::Both, BackendKind::Kernel);
        assert_eq!(need, 2 * 524_288 + HEADROOM);
        assert!(need > RUNNER_NOFILE);
        assert_eq!(2 * 524_288, RUNNER_NOFILE);
    }

    #[test]
    fn a_two_million_session_plan_needs_more_than_the_old_limit_in_every_arm() {
        let plan = qa06_plan(2_000_000, 16);
        let both = needed(&plan, Sides::Both, BackendKind::Kernel);
        let client = needed(&plan, Sides::Client, BackendKind::Kernel);
        let server = needed(&plan, Sides::Server, BackendKind::Kernel);
        assert_eq!(both, 4_000_000 + HEADROOM);
        assert_eq!(client, 2_000_000 + HEADROOM);
        assert_eq!(server, client);
        assert!(client > RUNNER_NOFILE, "even one side passes 2^20");
        // The limits of the image (4,194,304) carry the whole host.
        assert!(both <= 4_194_304);
    }

    #[test]
    fn the_afxdp_backend_and_rate_plans_need_no_descriptors() {
        let plan = qa06_plan(2_000_000, 16);
        assert_eq!(needed(&plan, Sides::Both, BackendKind::AfXdp), 0);
        let mut rate = qa06_plan(100, 1);
        rate.workers[0].rates[0].concurrent_sessions = None;
        assert_eq!(needed(&rate, Sides::Both, BackendKind::Kernel), 0);
    }

    #[test]
    fn a_client_simulation_holds_one_socket_per_session() {
        let mut plan = qa06_plan(1_000, 2);
        plan.topology = Topology::ClientSim;
        assert_eq!(
            needed(&plan, Sides::Both, BackendKind::Kernel),
            1_000 + HEADROOM
        );
    }

    fn lim(soft: u64, hard: u64) -> NofileLimit {
        NofileLimit { soft, hard }
    }

    #[test]
    fn decide_keeps_raises_the_soft_limit_or_the_hard_limit() {
        assert_eq!(decide(1_000, lim(1_024, 4_096), None, false), Action::Keep);
        assert_eq!(
            decide(3_000, lim(1_024, 4_096), None, false),
            Action::Set(lim(3_000, 4_096))
        );
        // Above the hard limit, only a privileged process raises it, up to nr_open.
        assert_eq!(
            decide(2_000_512, lim(1_024, 1_048_576), Some(2_147_483_584), true),
            Action::Set(lim(2_000_512, 2_000_512))
        );
        assert_eq!(
            decide(2_000_512, lim(1_024, 1_048_576), Some(2_147_483_584), false),
            Action::Short {
                reachable: 1_048_576
            }
        );
        // The stock nr_open of 2^20 stops a privileged process too.
        assert_eq!(
            decide(2_000_512, lim(1_024, 1_048_576), Some(1_048_576), true),
            Action::Short {
                reachable: 1_048_576
            }
        );
    }

    #[test]
    fn the_short_message_names_the_numbers_and_what_to_raise() {
        let m = short_message(4_000_512, 2_000_000, lim(1_048_576, 1_048_576), 1_048_576);
        for want in ["2000000", "4000512", "1048576", "fs.nr_open", "fs.file-max"] {
            assert!(m.contains(want), "{want} missing from {m}");
        }
    }

    #[test]
    fn the_address_space_of_the_qa06_plan_holds_two_million_sessions_with_headroom() {
        // 2,048 source addresses x the 28,232 ports of 32768-60999.
        let kernel = tuples(2_048, 28_232);
        assert_eq!(kernel, 57_819_136);
        assert!(kernel >= 2 * 2_000_000);
        // The own stack: ports 10,000 to 65,535.
        let own = tuples(2_048, 65_535 - 10_000 + 1);
        assert_eq!(own, 113_737_728);
        assert!(own >= 2 * 2_000_000);
        // Per worker: 128 source addresses carry a 2M/16 share of 125,000.
        assert!(tuples(128, 28_232) >= 125_000 * 2);
    }
}
