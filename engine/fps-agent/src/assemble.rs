// SPDX-License-Identifier: GPL-3.0-only
//! Turning a plan into worker configurations.
//!
//! Each plan worker becomes several engine workers, because an engine worker
//! runs one side of one flow. For every rate of a plan worker the agent adds
//! a client worker, and for every mix entry whose server pool has a host
//! range on a plan worker the agent adds a server worker. The engine worker id
//! is the plan worker id shifted left by 8 bits, plus the mix index shifted
//! left by 1 bit, plus 1 for the server side, so ids stay unique and every
//! session id still names its plan worker. Every engine worker pins to the
//! core of its plan worker.
//!
//! A client worker takes its source addresses from the worker's range of the
//! client pool and sends to the worker's range of the server pool, so a
//! session stays on its worker. Its schedule draws from the stream of its
//! plan worker and mix index. A server worker listens on every address of the
//! worker's range of the server pool at the port of the scenario's `accept`.
//!
//! Which sides an agent runs follows from its plan: a client for every rate,
//! and a server for every host range of a server pool. A test with its servers
//! on another agent (CON-41) has a server slice of `count` 0 in the plan of the
//! clients, whose workers dial the whole pool, and no rate in the plan of the
//! servers.
//!
//! A scenario with several flows runs as a scenario instance (ENG-23): the
//! workers drive the entry flow, which is the first flow of the scenario, and
//! the flows that it spawns or that follow it through `after` run inside the
//! instance. The L4 protocol, the accept port, and the host ranges of the
//! mix entry are those of the entry flow. The runtime opens datagram flows in
//! instances too (ENG-26), so a scenario with several flows may have UDP flows,
//! and one whose entry flow is UDP runs in the runtime and not in the UDP
//! workers of this crate, which run one flow per session (AGT-20).

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;

use fps_backend_afxdp::BackendKind;
use fps_backend_kernel::{ConnectConfig, ListenConfig, OsProfile, SocketOptions};
use fps_flow::program::{Program, L4};
use fps_flow::Scenario;
use fps_hosts::{HostPool, HostRange, HostSelector, PoolSpec, Selection};
use fps_runtime::{
    ClientConfig, FailureLog, FailureSample, FlowRef, Role, ServerConfig, SourceHosts, WorkerConfig,
};
use fps_sched::{stream_id, LoadProfile, Objective, Phase, ScheduleConfig, Shape};

use crate::modules::{with_params, LoadedModules};
use crate::plan::{HostPoolSlice, HostRole, PhaseShape, Plan, Topology, WorkerPlan, WorkerRate};
use crate::run::RunError;

/// Which sides of the plan this process runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sides {
    /// Client and server workers, as the topology allows.
    Both,
    /// Only client workers.
    Client,
    /// Only server workers.
    Server,
}

impl Sides {
    /// Parses `both`, `client`, or `server`.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "both" => Some(Sides::Both),
            "client" => Some(Sides::Client),
            "server" => Some(Sides::Server),
            _ => None,
        }
    }

    pub(crate) fn client(self) -> bool {
        self != Sides::Server
    }

    pub(crate) fn server(self) -> bool {
        self != Sides::Client
    }
}

/// The engine workers of one plan, split by transport and side.
#[derive(Debug, Default)]
pub struct Assembly {
    /// TCP client workers, for `fps-runtime`.
    pub tcp_clients: Vec<WorkerConfig>,
    /// TCP server workers, for `fps-runtime`.
    pub tcp_servers: Vec<WorkerConfig>,
    /// UDP client workers.
    pub udp_clients: Vec<WorkerConfig>,
    /// UDP server workers.
    pub udp_servers: Vec<WorkerConfig>,
    /// The constant accept ports of the spawned TCP flows of the scenarios that
    /// the server workers run. The datapath listens on them when it starts, so
    /// a child that dials before its server flow binds reaches a listener
    /// (bug #689).
    pub spawned_tcp_ports: Vec<u16>,
    /// What the first failures of each mix entry saw, in mix order (CON-45).
    pub failures: Vec<EntryFailures>,
}

/// The failure log of one mix entry, which its client and server workers fill.
#[derive(Clone, Debug)]
pub struct EntryFailures {
    /// The id of the mix entry.
    pub entry: String,
    /// The scenario ref of the entry.
    pub scenario: String,
    /// The log.
    pub log: Arc<FailureLog>,
}

/// The most failure samples of one plan, which bounds a heartbeat.
pub const MAX_SAMPLES: usize = 24;

/// One kind of failure of one mix entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntrySample {
    /// The id of the mix entry.
    pub entry: String,
    /// The scenario ref of the entry.
    pub scenario: String,
    /// The sample.
    pub sample: FailureSample,
}

/// Returns the samples of `logs`, at most [`MAX_SAMPLES`]. Every entry gives
/// its most frequent kind before one gives its second, so an entry with many
/// kinds hides no other.
pub fn failure_samples(logs: &[EntryFailures]) -> Vec<EntrySample> {
    let all: Vec<(&EntryFailures, Vec<FailureSample>)> =
        logs.iter().map(|e| (e, e.log.samples())).collect();
    let deepest = all.iter().map(|(_, s)| s.len()).max().unwrap_or(0);
    (0..deepest)
        .flat_map(|rank| {
            all.iter()
                .filter_map(move |(e, s)| Some((*e, s.get(rank)?)))
        })
        .take(MAX_SAMPLES)
        .map(|(e, sample)| EntrySample {
            entry: e.entry.clone(),
            scenario: e.scenario.clone(),
            sample: sample.clone(),
        })
        .collect()
}

impl Assembly {
    /// Returns true when the assembly has a client worker.
    pub fn has_clients(&self) -> bool {
        !(self.tcp_clients.is_empty() && self.udp_clients.is_empty())
    }

    /// Returns true when the assembly has a server worker.
    pub fn has_servers(&self) -> bool {
        !(self.tcp_servers.is_empty() && self.udp_servers.is_empty())
    }
}

/// Returns the engine worker id of one side of one mix entry on one plan
/// worker.
pub fn engine_worker_id(plan_worker: u32, mix_index: usize, server: bool) -> Option<u32> {
    if plan_worker >= 256 || mix_index >= 128 {
        return None;
    }
    // Both values are range checked above.
    let mix = u32::try_from(mix_index).ok()?;
    Some(plan_worker << 8 | mix << 1 | u32::from(server))
}

/// Returns the load profile of the plan phases.
pub fn load_profile(plan: &Plan) -> Result<LoadProfile, RunError> {
    let phases = plan
        .load
        .phases
        .iter()
        .map(|p| {
            let shape = match p.shape {
                PhaseShape::Hold => Shape::Hold,
                PhaseShape::Linear => Shape::Linear,
                PhaseShape::Step => Shape::Step { steps: p.steps },
                PhaseShape::Unspecified => {
                    return Err(RunError::rule(format!("phase {} has no shape", p.name)))
                }
            };
            Ok(Phase::new(
                p.name.clone(),
                p.duration,
                shape,
                p.start_fraction,
                p.end_fraction,
            ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    LoadProfile::new(phases).map_err(|e| RunError::rule(format!("load phases: {e}")))
}

/// The prefix of the virtual source pool of a client pool that leases
/// (AGT-23). Class E is never leased, so a source that reaches a frame by a
/// missed mapping fails closed, where a prefix that a lab leases from would
/// connect from the real address of another host.
pub(crate) const VIRTUAL_PREFIX: &str = "240.0.0.0/4";

/// The virtual static pool of a client pool that leases (AGT-23).
///
/// The leases exist only after the datapath started, so `assemble` can give
/// the workers no address of such a pool. The workers pick a host index and
/// the runtime turns it into a source with `HostPool::ipv4_addr`, so this pool
/// only encodes the index as an address. `DatapathTransport` turns the
/// encoded index into the address that the host holds on the live lease
/// board at each connect ([`crate::transport::LeaseMap`]). The address never
/// reaches a frame, a capture, a report, or an error text.
///
/// Known debt: the encoding exists because `SourceHosts` and the transport
/// trait live in `engine/fps-runtime/`, which AGT-23 does not own.
///
/// # Errors
///
/// A rule error that names `dhcp4` when the pool has more hosts than the
/// virtual prefix holds.
pub(crate) fn virtual_pool(slice: &HostPoolSlice) -> Result<HostPool, RunError> {
    let pool = HostPool::parse(&PoolSpec {
        name: &slice.name,
        ipv4: Some(VIRTUAL_PREFIX),
        ipv6: None,
        count: slice.pool_count,
        gateway: None,
        mac_base: None,
    })
    .map_err(|e| {
        RunError::rule(format!(
            "host pool {} (dhcp4): {} hosts do not fit the virtual source pool of the agent: {e}",
            slice.name, slice.pool_count
        ))
    })?;
    Ok(pool)
}

pub(crate) fn pool_of(slice: &HostPoolSlice) -> Result<HostPool, RunError> {
    if slice.dhcp4.is_some() {
        let opt = |s: &str| (!s.is_empty()).then(|| s.to_owned());
        return HostPool::dhcp(
            &slice.name,
            slice.pool_count,
            opt(&slice.mac_base).as_deref(),
        )
        .map_err(|e| RunError::rule(format!("host pool {}: {e}", slice.name)));
    }
    let opt = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    let (v4, v6, gw, mac) = (
        opt(&slice.ipv4_prefix),
        opt(&slice.ipv6_prefix),
        opt(&slice.gateway),
        opt(&slice.mac_base),
    );
    HostPool::parse(&PoolSpec {
        name: &slice.name,
        ipv4: v4.as_deref(),
        ipv6: v6.as_deref(),
        count: slice.pool_count,
        gateway: gw.as_deref(),
        mac_base: mac.as_deref(),
    })
    .map_err(|e| RunError::rule(format!("host pool {}: {e}", slice.name)))
}

/// The parsed host pools of a plan with the slice of this agent.
pub(crate) struct Pools<'p> {
    plan: &'p Plan,
    parsed: HashMap<String, HostPool>,
}

impl<'p> Pools<'p> {
    pub(crate) fn new(plan: &'p Plan) -> Result<Self, RunError> {
        let mut parsed = HashMap::new();
        for p in &plan.host_pools {
            let pool = if p.dhcp4.is_some() {
                virtual_pool(p)?
            } else {
                pool_of(p)?
            };
            parsed.insert(p.name.clone(), pool);
        }
        Ok(Self { plan, parsed })
    }

    pub(crate) fn get(
        &self,
        name: &str,
        role: HostRole,
    ) -> Result<(&'p HostPoolSlice, &HostPool), RunError> {
        let slice = self.plan.pool(name, role)?;
        let pool = self
            .parsed
            .get(&slice.name)
            .ok_or_else(|| RunError::rule(format!("host pool {} is not parsed", slice.name)))?;
        Ok((slice, pool))
    }

    /// The range of `worker` in the pool, or `None` when it owns none.
    pub(crate) fn range(worker: &WorkerPlan, slice: &HostPoolSlice) -> Option<HostRange> {
        worker
            .hosts
            .iter()
            .find(|h| h.pool == slice.name)
            .map(|h| HostRange::new(h.offset, h.count))
    }

    /// The addresses of `range`, IPv4 when the pool has an IPv4 prefix.
    fn addresses(pool: &HostPool, range: HostRange) -> Result<Vec<IpAddr>, RunError> {
        range.indexes().map(|i| Self::address(pool, i)).collect()
    }

    /// The address of the host `index`.
    pub(crate) fn address(pool: &HostPool, index: u32) -> Result<IpAddr, RunError> {
        let a = if pool.ipv4().is_some() {
            pool.ipv4_addr(index).map(|a| a.map(IpAddr::V4))
        } else {
            pool.ipv6_addr(index).map(|a| a.map(IpAddr::V6))
        };
        match a {
            Ok(Some(a)) => Ok(a),
            Ok(None) => Err(RunError::rule(format!(
                "pool {} has no prefix",
                pool.name()
            ))),
            Err(e) => Err(RunError::rule(format!("pool {}: {e}", pool.name()))),
        }
    }
}

/// Builds the engine workers of `plan` for `sides` on `backend`, the backend
/// that the run starts (AGT-24). The agent selected it at boot, or the plan
/// named it in the standalone mode, see [`crate::backend::resolve`]. The
/// backend of the plan is not read here.
///
/// The workers are the same on both backends, and carry no transport: the
/// run gives the workers of the AF_XDP backend the datapath when it starts
/// them (AGT-25, see [`crate::run::Prepared::start_on`]). A plan that the
/// AF_XDP backend cannot serve fails here, before anything binds a queue, see
/// [`crate::backend::check_af_xdp`].
pub fn assemble(
    plan: &Plan,
    loaded: &LoadedModules,
    sides: Sides,
    backend: BackendKind,
) -> Result<Assembly, RunError> {
    if backend == BackendKind::AfXdp {
        crate::backend::check_af_xdp(plan, sides)?;
    } else {
        crate::backend::check_kernel_dhcp(plan, None)?;
    }
    let (clients_allowed, servers_allowed) = match plan.topology {
        Topology::AppSim => (true, true),
        Topology::ClientSim => (true, false),
        Topology::ServerSim => (false, true),
        Topology::Unspecified => return Err(RunError::rule("topology is required".into())),
    };
    let profile = load_profile(plan)?;
    let pools = Pools::new(plan)?;
    let functions = loaded.functions.factory();

    // The compiled scenario of every mix entry, after its parameters.
    let mut flows: Vec<(Arc<Scenario>, L4)> = Vec::with_capacity(plan.mix.len());
    for e in &plan.mix {
        let base = loaded
            .scenarios
            .get(&e.scenario)
            .ok_or_else(|| RunError::rule(format!("scenario {} is not loaded", e.scenario)))?;
        let s = with_params(&e.id, base, &e.params)?;
        check_flows(&e.scenario, &s)?;
        let l4 = s.flows[0].l4;
        flows.push((Arc::new(s), l4));
    }
    let failures: Vec<EntryFailures> = plan
        .mix
        .iter()
        .map(|e| EntryFailures {
            entry: e.id.clone(),
            scenario: e.scenario.clone(),
            log: Arc::default(),
        })
        .collect();
    // `port` is the name of the test port that the side runs on, which labels
    // the tls series of the flow.
    let flow_ref = |i: usize, port: &str| {
        let mut f = FlowRef::new(Arc::clone(&flows[i].0), 0);
        f.functions = Arc::clone(&functions);
        f.extensions = loaded.extensions.clone();
        // UpdateRates names mix entries, and two entries may share a scenario.
        f.entry = Some(plan.mix[i].id.clone());
        f.failures = failures.get(i).map(|e| Arc::clone(&e.log));
        f.port = (!port.is_empty()).then(|| port.to_owned());
        f
    };
    let external: Vec<IpAddr> = plan
        .external_servers
        .iter()
        .map(|s| {
            s.address.parse::<IpAddr>().map_err(|_| {
                RunError::Unimplemented(format!(
                    "external server {} has address {}; the standalone mode needs an IP address",
                    s.name, s.address
                ))
            })
        })
        .collect::<Result<_, _>>()?;
    let external_port = plan
        .external_servers
        .first()
        .and_then(|s| u16::try_from(s.port).ok())
        .filter(|p| *p != 0);

    let mut out = Assembly {
        failures: failures.clone(),
        ..Assembly::default()
    };
    if sides.client() && clients_allowed {
        for w in &plan.workers {
            for rate in &w.rates {
                let (mix_index, cfg) = client_worker(
                    plan,
                    &pools,
                    w,
                    rate,
                    &profile,
                    &external,
                    external_port,
                    &flow_ref,
                )?;
                if udp_worker(&flows[mix_index].0) {
                    out.udp_clients.push(cfg);
                } else {
                    out.tcp_clients.push(cfg);
                }
            }
        }
    }
    if sides.server() && servers_allowed {
        let mut taken: HashMap<(bool, SocketAddr), String> = HashMap::new();
        for w in &plan.workers {
            for (i, e) in plan.mix.iter().enumerate() {
                let (slice, pool) = pools.get(&e.server_pool, HostRole::Server)?;
                let Some(range) = Pools::range(w, slice) else {
                    continue;
                };
                let (scenario, l4) = &flows[i];
                let Some(server) = scenario.flows[0].server.as_ref() else {
                    continue;
                };
                let port = constant_port(server).ok_or_else(|| {
                    RunError::Unimplemented(format!(
                        "mix entry {}: the accept port is not a constant port",
                        e.id
                    ))
                })?;
                let listen: Vec<SocketAddr> = Pools::addresses(pool, range)?
                    .into_iter()
                    .map(|ip| SocketAddr::new(ip, port))
                    .collect();
                for flow in scenario.flows.iter().skip(1) {
                    let spawned_port = flow
                        .server
                        .as_ref()
                        .filter(|_| flow.l4 == L4::Tcp)
                        .and_then(constant_port);
                    if let Some(p) = spawned_port {
                        if !out.spawned_tcp_ports.contains(&p) {
                            out.spawned_tcp_ports.push(p);
                        }
                    }
                }
                let udp = *l4 == L4::Udp;
                for a in &listen {
                    if let Some(other) = taken.insert((udp, *a), e.id.clone()) {
                        return Err(RunError::rule(format!(
                            "mix entries {other} and {} both listen on {} {a}; give one entry its own \
                             `server_port` in its params or its own `server_pool`",
                            e.id,
                            if udp { "udp" } else { "tcp" }
                        )));
                    }
                }
                let id = engine_worker_id(w.worker_id, i, true).ok_or_else(too_many)?;
                let cfg = WorkerConfig {
                    id,
                    core: usize::try_from(w.core).ok(),
                    transport: None,
                    role: Role::Server(ServerConfig {
                        flow: flow_ref(i, &slice.port),
                        listen,
                        config: ListenConfig {
                            socket: socket_options(slice)?,
                            ..ListenConfig::default()
                        },
                    }),
                };
                if udp_worker(scenario) {
                    out.udp_servers.push(cfg);
                } else {
                    out.tcp_servers.push(cfg);
                }
            }
        }
    }
    if !out.has_clients() && !out.has_servers() {
        let none = format!(
            "the plan gives this agent no worker for sides {sides:?} in topology {:?}",
            plan.topology
        );
        return Err(RunError::rule(match sides {
            Sides::Both => none,
            Sides::Client => contradiction("client", &none),
            Sides::Server => contradiction("server", &none),
        }));
    }
    Ok(out)
}

/// The socket options that the `os_profile` of a host pool asks of the kernel
/// backend (bug #1056): the TTL, the MSS, and the window clamp.
///
/// Linux offers no more than these per socket. It writes the options of a SYN
/// in its own order, and SACK, timestamps, and the largest receive buffer are
/// sysctls of the network namespace, so only the own stack of the AF_XDP
/// backend sends the whole SYN of a profile. A pool without a profile keeps the
/// defaults of the host, and an unknown name is an error on both backends. The
/// workers of the AF_XDP backend carry the options and do not read them.
fn socket_options(slice: &HostPoolSlice) -> Result<SocketOptions, RunError> {
    if slice.os_profile.is_empty() {
        return Ok(SocketOptions::default());
    }
    OsProfile::builtin(&slice.os_profile)
        .map(|p| p.socket_options(SocketOptions::default()))
        .map_err(|e| {
            RunError::rule(format!(
                "host pool {}: os_profile '{}': {e}",
                slice.name, slice.os_profile
            ))
        })
}

/// The text for a `--side` that leaves the agent nothing to run.
fn contradiction(side: &str, none: &str) -> String {
    format!(
        "--side {side} contradicts the plan: {none}. The side follows from the plan, so leave \
         --side out"
    )
}

/// Tells whether the UDP workers of this crate run the scenario. They run a
/// scenario of one UDP flow. A scenario with several flows runs in the
/// runtime, whose instance runner opens datagram flows as well as streams.
fn udp_worker(s: &Scenario) -> bool {
    s.flows.len() == 1 && s.flows[0].l4 == L4::Udp
}

/// Returns the port of a program when it is a constant port, which a server
/// needs after the parameters are folded in.
pub(crate) fn constant_port(program: &Program) -> Option<u16> {
    program
        .port
        .as_static()
        .and_then(|b| std::str::from_utf8(b).ok())
        .and_then(|s| s.trim().parse::<u16>().ok())
}

/// Refuses the scenarios that the workers cannot run: one whose entry flow is
/// spawned, because no client can start it. Datagram flows among several are
/// allowed, since the instance runner of the runtime opens them (ENG-26).
pub(crate) fn check_flows(reference: &str, s: &Scenario) -> Result<(), RunError> {
    let Some(entry) = s.flows.first() else {
        return Err(RunError::rule(format!("scenario {reference} has no flow")));
    };
    if entry.spawned {
        return Err(RunError::rule(format!(
            "scenario {reference}: the entry flow {} is spawned, so no client can start it",
            entry.id
        )));
    }
    Ok(())
}

fn too_many() -> RunError {
    RunError::Unimplemented(
        "the standalone mode supports worker ids below 256 and at most 128 mix entries".into(),
    )
}

#[allow(clippy::too_many_arguments)]
fn client_worker(
    plan: &Plan,
    pools: &Pools<'_>,
    w: &WorkerPlan,
    rate: &WorkerRate,
    profile: &LoadProfile,
    external: &[IpAddr],
    external_port: Option<u16>,
    flow_ref: &dyn Fn(usize, &str) -> FlowRef,
) -> Result<(usize, WorkerConfig), RunError> {
    let (mix_index, entry) = plan
        .mix
        .iter()
        .enumerate()
        .find(|(_, e)| e.id == rate.mix_entry)
        .ok_or_else(|| RunError::rule(format!("unknown mix entry {}", rate.mix_entry)))?;
    let (cslice, cpool) = pools.get(&entry.client_pool, HostRole::Client)?;
    let crange = Pools::range(w, cslice).ok_or_else(|| {
        RunError::rule(format!(
            "worker {} has a rate for {} but no range of client pool {}",
            w.worker_id, entry.id, cslice.name
        ))
    })?;
    let (servers, port) = if plan.topology == Topology::ClientSim {
        (external.to_vec(), external_port)
    } else {
        let (sslice, spool) = pools.get(&entry.server_pool, HostRole::Server)?;
        // A slice of count 0 names a pool that other agents serve, and the
        // clients dial all of it (plan rule 5).
        let srange = Pools::range(w, sslice).unwrap_or_else(|| match sslice.count {
            0 => HostRange::new(0, sslice.pool_count),
            count => HostRange::new(sslice.offset, count),
        });
        (Pools::addresses(spool, srange)?, None)
    };
    let objective = match (rate.sessions_per_second, rate.concurrent_sessions) {
        (Some(r), None) => Objective::SessionsPerSecond(r),
        (None, Some(n)) => Objective::ConcurrentSessions(n),
        _ => {
            return Err(RunError::rule(format!(
                "worker {}: rate of {} needs exactly one target",
                w.worker_id, entry.id
            )))
        }
    };
    let mut schedule = ScheduleConfig::new(objective, profile.clone(), plan.agent_seed());
    let mix = u32::try_from(mix_index).map_err(|_| too_many())?;
    schedule.stream = stream_id(w.worker_id, mix);
    let id = engine_worker_id(w.worker_id, mix_index, false).ok_or_else(too_many)?;
    let selector = HostSelector::new(
        &cslice.name,
        crange,
        Selection::RoundRobin,
        plan.agent_seed(),
        id,
    )
    .map_err(|e| RunError::rule(format!("worker {}: {e}", w.worker_id)))?;
    let cfg = WorkerConfig {
        id,
        core: usize::try_from(w.core).ok(),
        transport: None,
        role: Role::Client(Box::new(ClientConfig {
            flow: flow_ref(mix_index, &cslice.port),
            schedule,
            servers,
            port,
            sources: SourceHosts {
                pool: cpool.clone(),
                selector,
                ipv6: cpool.ipv4().is_none(),
            },
            connect: ConnectConfig {
                socket: socket_options(cslice)?,
                ..ConnectConfig::default()
            },
        })),
    };
    Ok((mix_index, cfg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engine_worker_ids_are_unique_and_bounded() {
        assert_eq!(engine_worker_id(0, 0, false), Some(0));
        assert_eq!(engine_worker_id(0, 0, true), Some(1));
        assert_eq!(engine_worker_id(1, 1, false), Some(258));
        assert_eq!(engine_worker_id(255, 127, true), Some(65_535));
        assert_eq!(engine_worker_id(256, 0, false), None);
        assert_eq!(engine_worker_id(0, 128, false), None);
    }

    fn slice(name: &str, prefix: &str, dhcp4: bool) -> HostPoolSlice {
        HostPoolSlice {
            name: name.into(),
            ipv4_prefix: prefix.into(),
            pool_count: 4,
            count: 4,
            dhcp4: dhcp4.then_some(crate::plan::Dhcp4 {}),
            ..HostPoolSlice::default()
        }
    }

    #[test]
    fn a_dhcp_pool_is_a_pool_that_leases() {
        let pool = pool_of(&slice("clients", "", true)).unwrap();
        assert!(pool.is_dhcp());
        assert_eq!(
            pool.ipv4_addr(0).unwrap(),
            None,
            "no address before a lease"
        );
    }

    #[test]
    fn the_workers_of_a_dhcp_pool_get_a_virtual_pool_in_class_e() {
        let pool = virtual_pool(&slice("clients", "", true)).unwrap();
        assert!(!pool.is_dhcp());
        let first = pool.ipv4_addr(0).unwrap().unwrap();
        let last = pool.ipv4_addr(3).unwrap().unwrap();
        for a in [first, last] {
            assert_eq!(a.octets()[0] & 0xf0, 0xf0, "{a} is in 240.0.0.0/4");
        }
        assert_eq!(pool.index_of_ipv4(last), Some(3));
    }

    #[test]
    fn a_dhcp_pool_larger_than_the_virtual_prefix_is_refused_naming_dhcp4() {
        let mut big = slice("clients", "", true);
        big.pool_count = u32::MAX;
        let e = virtual_pool(&big).unwrap_err().to_string();
        assert!(e.contains("dhcp4") && e.contains("clients"), "{e}");
    }

    #[test]
    fn a_plan_with_a_dhcp_pool_builds_its_pools_with_a_virtual_one() {
        let plan = Plan {
            host_pools: vec![
                slice("servers", "10.2.0.0/24", false),
                slice("clients", "", true),
            ],
            ..Plan::default()
        };
        let pools = Pools::new(&plan).unwrap();
        let (_, clients) = pools.get("clients", HostRole::Client).unwrap();
        assert!(clients.ipv4().is_some() && !clients.is_dhcp());
    }

    #[test]
    fn a_static_pool_still_parses() {
        pool_of(&slice("servers", "10.2.0.0/24", false)).unwrap();
    }

    fn parse(text: &str) -> Scenario {
        Scenario::parse_instance(text, None).unwrap()
    }

    const TCP_PAIR: &str = "scenario: pair
flows:
  - id: control
    module: m
    client:
      - connect: { port: 21 }
      - spawn: { flow: data }
      - close: fin
    server:
      - accept: { port: 21 }
      - spawn: { flow: data }
      - close: fin
  - id: data
    module: m
    spawned: true
    client:
      - connect: { port: 22 }
      - close: fin
    server:
      - accept: { port: 22 }
      - close: fin
";

    #[test]
    fn a_scenario_with_several_tcp_flows_passes_the_check() {
        let s = parse(TCP_PAIR);
        assert_eq!(s.flows.len(), 2);
        check_flows("m/pair", &s).unwrap();
    }

    #[test]
    fn a_scenario_with_a_udp_flow_among_several_passes_and_runs_in_the_runtime() {
        let text = TCP_PAIR.replace("    spawned: true\n", "    spawned: true\n    l4: udp\n");
        let s = parse(&text);
        check_flows("m/pair", &s).unwrap();
        assert!(!udp_worker(&s));
    }

    /// A UDP entry flow with a spawned UDP flow, like sip_rtp, runs in the runtime.
    #[test]
    fn a_scenario_with_a_udp_entry_flow_and_several_flows_runs_in_the_runtime() {
        let text = TCP_PAIR.replace("    client:", "    l4: udp\n    client:");
        let s = parse(&text);
        assert_eq!(s.flows[0].l4, L4::Udp);
        check_flows("m/pair", &s).unwrap();
        assert!(!udp_worker(&s));
    }

    #[test]
    fn a_spawned_entry_flow_is_still_refused() {
        let text = TCP_PAIR.replace(
            "  - id: control\n    module: m\n",
            "  - id: control\n    module: m\n    spawned: true\n",
        );
        let e = check_flows("m/pair", &parse(&text))
            .unwrap_err()
            .to_string();
        assert!(e.contains("spawned"), "{e}");
    }

    #[test]
    fn a_scenario_with_one_udp_flow_still_passes() {
        let text = "scenario: dns
flows:
  - id: q
    module: m
    l4: udp
    client:
      - connect: { port: 53 }
      - close: fin
    server:
      - accept: { port: 53 }
      - close: fin
";
        let s = parse(text);
        check_flows("m/dns", &s).unwrap();
        assert!(udp_worker(&s));
    }
}
