// SPDX-License-Identifier: GPL-3.0-only
//! Starting the transport backend of a run (AGT-24).
//!
//! The agent selects its backend at boot ([`crate::select`]) and the plan of a
//! run names a backend too. [`resolve`] makes the two agree: the backend that
//! a run starts is the one that the agent selected, and a plan that asks for
//! another one is refused. [`start`] then brings the backend up.
//!
//! * The kernel backend needs nothing before the workers open their sockets.
//! * The AF_XDP backend opens one AF_XDP queue per lane on the port of the
//!   client pool and on the port of the server pool, gives each pair to a
//!   lane of the user space datapath of TRN-27 ([`fps_datapath::Datapath`]),
//!   and starts the lane threads. The own TCP stack then answers ARP and
//!   serves the host pools of the plan on those queues. [`AfXdpBackend`]
//!   keeps the datapath alive and reports, for every port, the mode that the
//!   sockets really bound in ([`BoundPort`]), read back from the kernel and
//!   not taken from the driver table. [`AfXdpBackend::transport`] gives the
//!   workers the datapath as a `fps_runtime::transport::Transport`
//!   ([`crate::transport`]), which `Prepared::start_on` sets on every worker
//!   (AGT-25). The `os_profile` of each host pool becomes the OS profile of
//!   its side in the own stack, one profile for the client side and one for
//!   the server side. When a host pool names a gateway, the datapath resolves
//!   the next hop of its frames with ARP (AGT-26, [`datapath_config`]), so a
//!   peer behind a router needs no neighbor entry.
//!
//! # A plan that the datapath refuses (AGT-29)
//!
//! An agent that nobody forced to a backend may select AF_XDP, and a plan of
//! another shape than the one below still has to run. [`resolve_with_fallback`]
//! runs such a plan on the kernel backend and keeps the cause in
//! [`Resolution::fallback`], which `prepare` logs. An agent that the operator
//! forced to AF_XDP keeps the refusal and its cause, because a silent fallback
//! would make a benchmark measure the wrong backend. The run reports the
//! backend that it started and the mode of each port in `Heartbeat.run_backend`
//! and `Heartbeat.run_ports` (CON-35, [`StartedBackend::run_ports`]).
//!
//! # What a plan has to look like on AF_XDP
//!

//! The datapath is one own stack per lane, and the stack wants two links, so
//! the plan needs both arms:
//!
//! * the topology is `TOPOLOGY_APP_SIM`, and the process runs both sides, so
//!   the plan of one side of a test on two agents (CON-41) is refused,
//! * the mix uses one client pool and one server pool (several entries may
//!   share them),
//! * the two pools sit on two different ports, and each port names an
//!   interface in `PortBinding`,
//! * both pools use the same address family, IPv4 or IPv6 (AGT-28), are
//!   untagged or on the same VLAN, and the server pool uses no DHCP (a client
//!   pool may lease its addresses, AGT-23).
//!
//! * no host pool has both an IPv4 and an IPv6 prefix, because the run would use
//!   IPv4 alone (AGT-29),
//! * no mix entry runs a scenario on the exclusion list of the AF_XDP realism
//!   run (`excluded` in `engine/fps-datapath/realism/profiles.yaml`, TRN-36).
//!   The file is read at build time ([`parse_excluded`]).
//!
//! Anything else is [`BackendError::Unsupported`] with the package that adds
//! it (a DHCP server pool is not served). TCP and UDP flows both run (TRN-29,
//! AGT-25), over IPv4 and over IPv6 (TRN-30, AGT-28). The bound mode is available as soon
//! as [`start`] returns, and [`StartedBackend::report`] writes it into the
//! `xdp_driver_mode` of the matching [`PortInfo`] of a [`Capabilities`].

use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use fps_backend_afxdp::{
    open_port, AfXdpError, BackendKind, BoundMode, FrameIo, OpenedPort, PortConfig, QueueConfig,
    XdpMode as Attach, XdpSupport,
};
use fps_datapath::{
    Datapath, DatapathConfig, DatapathError, DhcpSettings, Lane, LaneReport, NeighborConfig, RxOnly,
};
use fps_hosts::{DhcpConfig, HostRange};
use fps_tcp_own::{HostSlice, LeaseBoard, OsProfile, OwnConfig, Pools};

use crate::assemble::{pool_of, Sides};
use crate::capabilities::DetectedPort;
use crate::lanes::{self, LaneLayout, LaneSpec};
use crate::plan::{Backend, HostPoolSlice, HostRole, Plan, Topology};
use crate::proto::{Capabilities, XdpMode};
use crate::run::RunError;
use crate::select::port_support;
use crate::transport::{DatapathTransport, LeaseLookup, LeaseMap};

/// How long a bind retries while the kernel still releases the queue of a
/// socket that a previous run closed. The release runs in a work queue, so a
/// bind right after a close can meet `EBUSY` for a few milliseconds.
const BUSY_RETRY: Duration = Duration::from_secs(2);

/// Why a backend did not start.
#[derive(Debug, thiserror::Error)]
pub enum BackendError {
    /// The plan names another backend than the one that the agent selected.
    #[error("the plan asks for backend {asked}, and this agent runs {selected}")]
    Mismatch {
        /// The backend of the plan.
        asked: &'static str,
        /// The backend that the agent selected.
        selected: &'static str,
    },
    /// The plan asks for something that the backend does not serve yet.
    #[error("backend af_xdp: {0}")]
    Unsupported(String),
    /// The plan breaks a rule that the backend needs.
    #[error("backend af_xdp: {0}")]
    Plan(String),
    /// A queue could not be opened or bound.
    #[error("backend af_xdp: open port {port} (interface {interface})")]
    Open {
        /// The port name of the plan.
        port: String,
        /// The interface of the port.
        interface: String,
        /// The failure of the backend crate.
        #[source]
        source: AfXdpError,
    },
    /// The datapath did not start.
    #[error("backend af_xdp: start the datapath")]
    Datapath(#[from] DatapathError),
    /// The lease phase ended before every host of a leasing pool held an
    /// address. The text names dhcp4, the pool, and the bound count.
    #[error("backend af_xdp: {0}")]
    Leases(DatapathError),
    /// The thread that serves the listeners of the datapath did not start.
    #[error("backend af_xdp: start the listener thread of the datapath transport")]
    Transport(#[source] std::io::Error),
}

/// Returns the name of a plan backend for messages.
fn plan_backend_name(b: Backend) -> &'static str {
    match b {
        Backend::Unspecified => "unspecified",
        Backend::Kernel => "kernel",
        Backend::AfXdp => "af_xdp",
        Backend::Dpdk => "dpdk",
    }
}

/// Decides which backend a run starts.
///
/// `selected` is the backend that the agent selected at boot, or `None` in
/// the standalone mode, where no selection ran and the plan names the
/// backend. With a selection the plan must name the same backend or leave it
/// unspecified. Without one the plan must name the kernel backend or AF_XDP.
///
/// # Errors
///
/// Returns [`RunError::Unimplemented`] for a backend that the agent cannot
/// start (DPDK, or no backend named in the standalone mode), and
/// [`BackendError::Mismatch`] when the plan and the selection disagree.
pub fn resolve(plan: Backend, selected: Option<BackendKind>) -> Result<BackendKind, RunError> {
    let named = match plan {
        Backend::Kernel => Some(BackendKind::Kernel),
        Backend::AfXdp => Some(BackendKind::AfXdp),
        Backend::Unspecified | Backend::Dpdk => None,
    };
    match (selected, named) {
        (Some(s), Some(n)) if s != n => Err(BackendError::Mismatch {
            asked: n.name(),
            selected: s.name(),
        }
        .into()),
        (Some(s), _) if plan != Backend::Dpdk => Ok(s),
        (None, Some(n)) => Ok(n),
        _ => Err(RunError::Unimplemented(format!(
            "backend {}; the agent starts BACKEND_KERNEL and BACKEND_AF_XDP",
            plan_backend_name(plan)
        ))),
    }
}

/// The mode of one bound port as the sockets report it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundPort {
    /// The port name of the plan.
    pub name: String,
    /// The local interface.
    pub interface: String,
    /// The role of the pool that sits on the port.
    pub role: HostRole,
    /// How the XDP program is attached.
    pub attach: Attach,
    /// The mode of each lane queue, in the order of the lanes.
    pub queues: Vec<BoundMode>,
    /// The queue numbers of the lane queues, in the order of the lanes.
    pub lane_queues: Vec<u32>,
    /// The receive only queues (AGT-31, bug 746): every other receive queue
    /// that the port had after the XDP program attached, as `(queue number,
    /// bound mode)`. They take frames that the device spreads to queues that
    /// no lane serves, and the datapath hands those to the owning lane.
    pub rx_only: Vec<(u32, BoundMode)>,
    /// Whether the port holds the interface in promiscuous mode while it is
    /// open (bug 828), so a physical NIC accepts the MACs of the hosts.
    pub promiscuous: bool,
}

impl BoundPort {
    /// The contract value: generic when the program runs in the generic hook,
    /// else zero copy when every queue bound in zero copy, else native.
    #[must_use]
    pub fn xdp_mode(&self) -> XdpMode {
        mode_of(self.attach, &self.queues)
    }
}

/// Maps the attach mode of a port and the bind modes of its queues to the
/// contract enum. A port with queues in different modes reports the weakest.
#[must_use]
pub fn mode_of(attach: Attach, queues: &[BoundMode]) -> XdpMode {
    match attach {
        Attach::Generic => XdpMode::Generic,
        Attach::Native => {
            if !queues.is_empty() && queues.iter().all(|q| *q == BoundMode::ZeroCopy) {
                XdpMode::ZeroCopy
            } else {
                XdpMode::Native
            }
        }
    }
}

fn mode_name(mode: BoundMode) -> &'static str {
    match mode {
        BoundMode::ZeroCopy => "zerocopy",
        BoundMode::Copy => "copy",
    }
}

impl fmt::Display for BoundPort {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let attach = match self.attach {
            Attach::Native => "native",
            Attach::Generic => "generic",
        };
        let queues: Vec<&str> = self.queues.iter().map(|q| mode_name(*q)).collect();
        let numbers: Vec<String> = self.lane_queues.iter().map(u32::to_string).collect();
        let rx_only: Vec<String> = self
            .rx_only
            .iter()
            .map(|(q, m)| format!("{q}:{}", mode_name(*m)))
            .collect();
        // The first part keeps the form that bench/qa06 parses. The queue
        // numbers and the receive only queues follow `xdp_driver_mode`.
        write!(
            f,
            "port {} interface {} attach {attach} queues {} xdp_driver_mode {} lane_queues {} rx_only {} promiscuous {}",
            self.name,
            self.interface,
            queues.join(","),
            self.xdp_mode().proto_name(),
            if numbers.is_empty() { "none".to_owned() } else { numbers.join(",") },
            if rx_only.is_empty() { "none".to_owned() } else { rx_only.join(",") },
            if self.promiscuous { "yes" } else { "no" }
        )
    }
}

/// The lane and stack settings that `fps-agent run` takes as flags for
/// measurement (AGT-32): the lane spin passes, the lane idle sleep, the lane
/// timer slack (TRN-41 round 4, step 4), the listen
/// backlog, the retransmission timeout of the stack, and the most lanes.
///
/// The default of each field is the value that the agent used before the flags
/// existed. The two stack and two lane fields are read from
/// [`DatapathConfig::default`] and [`OwnConfig::default`], so the default of a
/// field cannot drift from the library. A run with any other value is a
/// diagnostic run, never a published or compared result, see [`Tuning::is_default`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tuning {
    /// Empty passes that a lane thread spins before it sleeps
    /// (`--lane-spin-passes`, `DatapathConfig::spin_passes`).
    pub lane_spin_passes: u32,
    /// How long a lane thread sleeps after the spin, in microseconds
    /// (`--lane-idle-sleep-us`, `DatapathConfig::idle_sleep`).
    pub lane_idle_sleep_us: u64,
    /// The timer slack that each lane thread sets for itself, in nanoseconds;
    /// 0, the default, leaves the thread with the slack it inherits
    /// (`--lane-timer-slack-ns`, `DatapathConfig::lane_timer_slack_ns`).
    pub lane_timer_slack_ns: u64,
    /// The connections of a port that handshake or wait for an accept
    /// (`--tcp-backlog`, `OwnConfig::backlog`).
    pub tcp_backlog: usize,
    /// The retransmission timeout of the stack before the first round trip
    /// sample, in milliseconds (`--tcp-rto-ms`, `OwnConfig::rto_us`). It is the
    /// timeout of a SYN and a SYN-ACK. The smallest timeout of an established
    /// connection (`OwnConfig::min_rto_us`) is not changed.
    pub tcp_rto_ms: u64,
    /// The most lanes (`--lanes`, [`AfXdpSettings::lanes`]). 0 lets the lanes
    /// follow the workers of the plan.
    pub lanes: usize,
}

impl Default for Tuning {
    /// Today's values: the defaults of the datapath and of the stack, and
    /// lanes that follow the workers.
    fn default() -> Self {
        let datapath = DatapathConfig::default();
        let own = OwnConfig::default();
        Self {
            lane_spin_passes: datapath.spin_passes,
            lane_idle_sleep_us: u64::try_from(datapath.idle_sleep.as_micros()).unwrap_or(u64::MAX),
            lane_timer_slack_ns: datapath.lane_timer_slack_ns,
            tcp_backlog: own.backlog,
            tcp_rto_ms: u64::try_from(own.rto_us / 1000).unwrap_or(0),
            lanes: 0,
        }
    }
}

impl Tuning {
    /// Whether every field holds today's value.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The settings of the stack of every lane with the fields of `self`
    /// applied to `own`.
    #[must_use]
    pub fn apply_own(&self, mut own: OwnConfig) -> OwnConfig {
        own.backlog = self.tcp_backlog;
        own.rto_us = i64::try_from(self.tcp_rto_ms.saturating_mul(1000)).unwrap_or(i64::MAX);
        own
    }

    /// `config` with the lane fields of `self` applied.
    #[must_use]
    pub fn apply_datapath(&self, mut config: DatapathConfig) -> DatapathConfig {
        config.spin_passes = self.lane_spin_passes;
        config.idle_sleep = Duration::from_micros(self.lane_idle_sleep_us);
        config.lane_timer_slack_ns = self.lane_timer_slack_ns;
        config
    }

    /// The most lanes as the limit that [`lanes::plan_lanes`] takes.
    fn lane_limit(&self) -> usize {
        if self.lanes == 0 {
            usize::MAX
        } else {
            self.lanes
        }
    }

    /// The values in force as `key value` pairs, the text of the line that
    /// the run writes at its start. `diagnostic` is 0 when every value is the
    /// default.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "stack settings lane_spin_passes {} lane_idle_sleep_us {} lane_timer_slack_ns {} tcp_backlog {} tcp_rto_ms {} lanes {} diagnostic {}",
            self.lane_spin_passes,
            self.lane_idle_sleep_us,
            self.lane_timer_slack_ns,
            self.tcp_backlog,
            self.tcp_rto_ms,
            self.lanes,
            u8::from(!self.is_default())
        )
    }
}

/// The settings of the AF_XDP backend.
#[derive(Debug, Clone)]
pub struct AfXdpSettings {
    /// The most lanes of the datapath, where lane `k` uses queue `k` of each
    /// port. 0 lets the lanes follow the workers of the plan (AGT-30): one
    /// lane per worker that owns hosts, up to the queue count of each port.
    pub lanes: usize,
    /// The queue settings, which also choose the bind mode (the default asks
    /// for zero copy and falls back to copy mode).
    pub queue: QueueConfig,
    /// The lane and stack settings for measurement (AGT-32). Its `lanes`
    /// field is not read here: [`AfXdpSettings::lanes`] is, and
    /// [`AfXdpSettings::from_tuning`] sets both.
    pub tuning: Tuning,
}

impl Default for AfXdpSettings {
    /// Lanes that follow the workers, the default queue settings, and the
    /// default lane and stack settings.
    fn default() -> Self {
        Self::from_tuning(&Tuning::default())
    }
}

impl AfXdpSettings {
    /// The default queue settings with the lane and stack settings `tuning`.
    #[must_use]
    pub fn from_tuning(tuning: &Tuning) -> Self {
        Self {
            lanes: tuning.lanes,
            queue: QueueConfig::default(),
            tuning: tuning.clone(),
        }
    }
}

/// The AF_XDP backend: the datapath on the queues of the plan ports.
#[derive(Debug)]
pub struct AfXdpBackend {
    datapath: Arc<Datapath>,
    transport: DatapathTransport,
    ports: Vec<BoundPort>,
    lanes: LaneLayout,
    /// The live lease boards of the client pool when it leases (AGT-23).
    boards: Vec<(String, Arc<LeaseBoard>)>,
}

impl AfXdpBackend {
    /// The live lease boards of the pools that lease, each with the name of
    /// its pool. They are empty for a run with static pools. The capture
    /// filter of a port reads them (AGT-23).
    #[must_use]
    pub fn lease_boards(&self) -> &[(String, Arc<LeaseBoard>)] {
        &self.boards
    }

    /// What each lane serves: the plan workers and the host ranges of the
    /// lane, in the order of the queues (AGT-30).
    #[must_use]
    pub fn lane_layout(&self) -> &LaneLayout {
        &self.lanes
    }

    /// The datapath, whose [`Datapath::connector`] and [`Datapath::listen`]
    /// open the sessions of the plan hosts. A caller that listens through it
    /// directly and also through [`AfXdpBackend::transport`] cannot use a port
    /// twice, because the datapath serves a port once.
    #[must_use]
    pub fn datapath(&self) -> &Datapath {
        &self.datapath
    }

    /// The datapath as the [`fps_runtime::transport::Transport`] that the
    /// workers of a run open their sessions with (AGT-25). Every call returns
    /// a handle on the same transport.
    #[must_use]
    pub fn transport(&self) -> DatapathTransport {
        self.transport.clone()
    }

    /// The ports with the modes that their sockets bound in.
    #[must_use]
    pub fn ports(&self) -> &[BoundPort] {
        &self.ports
    }

    /// Stops the listeners of the transport and the lane threads, releases the
    /// queues, and returns what each lane did. The workers that opened
    /// sessions through the transport must have ended, or their sessions stop
    /// at once.
    #[must_use]
    pub fn stop(self) -> Vec<LaneReport> {
        self.transport.shutdown();
        match Arc::try_unwrap(self.datapath) {
            Ok(datapath) => datapath.stop(),
            // Nobody else holds the datapath after the shutdown. The drop of
            // the last handle stops the lanes all the same.
            Err(_) => Vec::new(),
        }
    }
}

/// The backend of a run, started.
#[derive(Debug)]
pub enum StartedBackend {
    /// The kernel backend. The workers open kernel sockets themselves.
    Kernel,
    /// The AF_XDP backend with its datapath.
    AfXdp(Box<AfXdpBackend>),
}

impl StartedBackend {
    /// The kind of backend.
    #[must_use]
    pub fn kind(&self) -> BackendKind {
        match self {
            Self::Kernel => BackendKind::Kernel,
            Self::AfXdp(_) => BackendKind::AfXdp,
        }
    }

    /// The live lease boards of the pools that lease, with the name of each
    /// pool. Empty for the kernel backend and for static pools.
    #[must_use]
    pub fn lease_boards(&self) -> Vec<(String, Arc<LeaseBoard>)> {
        match self {
            Self::Kernel => Vec::new(),
            Self::AfXdp(a) => a.boards.clone(),
        }
    }

    /// What each lane serves, empty for the kernel backend (AGT-30).
    #[must_use]
    pub fn lane_specs(&self) -> &[LaneSpec] {
        match self {
            Self::Kernel => &[],
            Self::AfXdp(a) => &a.lanes.lanes,
        }
    }

    /// The bound ports, empty for the kernel backend.
    #[must_use]
    pub fn ports(&self) -> &[BoundPort] {
        match self {
            Self::Kernel => &[],
            Self::AfXdp(a) => a.ports(),
        }
    }

    /// Stops the backend and returns what each lane of the datapath did: no
    /// lane for the kernel backend.
    #[must_use]
    pub fn stop(self) -> Vec<LaneReport> {
        match self {
            Self::Kernel => Vec::new(),
            Self::AfXdp(a) => a.stop(),
        }
    }

    /// Writes the bound mode of every port into `caps`: the `PortInfo` whose
    /// name is the interface of a bound port gets that port's
    /// `xdp_driver_mode`, which replaces the driver table hint. A backend
    /// other than AF_XDP changes nothing, and the contract says that such a
    /// report carries no mode.
    pub fn report(&self, caps: &mut Capabilities) {
        for bound in self.ports() {
            let mode = bound.xdp_mode();
            for info in caps.ports.iter_mut().filter(|p| p.name == bound.interface) {
                info.xdp_driver_mode = mode;
            }
        }
    }
}

/// What a run needs from a plan to start the datapath.
struct Layout<'p> {
    client: &'p HostPoolSlice,
    server: &'p HostPoolSlice,
    client_interface: &'p str,
    server_interface: &'p str,
    vlan: Option<u16>,
}

fn plan_error(text: impl Into<String>) -> BackendError {
    BackendError::Plan(text.into())
}

fn unsupported(text: impl Into<String>) -> BackendError {
    BackendError::Unsupported(text.into())
}

/// Finds the one pool of `role` that the mix uses.
fn mix_pool(plan: &Plan, role: HostRole) -> Result<&HostPoolSlice, BackendError> {
    let names: BTreeSet<&str> = plan
        .mix
        .iter()
        .map(|e| match role {
            HostRole::Server => e.server_pool.as_str(),
            _ => e.client_pool.as_str(),
        })
        .collect();
    let mut found: BTreeSet<&str> = BTreeSet::new();
    let mut slice = None;
    for name in names {
        let s = plan
            .pool(name, role)
            .map_err(|e| plan_error(e.to_string()))?;
        if found.insert(s.name.as_str()) {
            slice = Some(s);
        }
    }
    match (found.len(), slice) {
        (1, Some(s)) => Ok(s),
        (0, _) => Err(plan_error(format!("the mix uses no {role:?} host pool"))),
        (n, _) => Err(unsupported(format!(
            "the mix uses {n} {role:?} host pools, and the datapath serves one per side"
        ))),
    }
}

fn interface_of<'p>(plan: &'p Plan, slice: &HostPoolSlice) -> Result<&'p str, BackendError> {
    plan.ports
        .iter()
        .find(|p| p.name == slice.port)
        .map(|p| p.interface_name.as_str())
        .filter(|i| !i.is_empty())
        .ok_or_else(|| {
            plan_error(format!(
                "host pool {} sits on port '{}', which names no interface",
                slice.name, slice.port
            ))
        })
}

/// The address family of a host pool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Family {
    V4,
    V6,
}

impl fmt::Display for Family {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::V4 => "IPv4",
            Self::V6 => "IPv6",
        })
    }
}

/// The family that the workers of a run use for the hosts of `slice`: IPv4
/// for a pool with an IPv4 prefix only and IPv6 for a pool with an IPv6 prefix
/// only. The datapath finds the lane of a session by the family of its hosts
/// (TRN-30), so the two pools of a lane have to agree.
///
/// A pool with both prefixes is [`BackendError::Unsupported`] (AGT-29): the
/// datapath carries one family per lane, `assemble` would pick the IPv4
/// addresses, and the IPv6 hosts of the pool would stay unused without a word.
/// The kernel backend serves the pool, and an unforced agent falls back to it.
fn family_of(slice: &HostPoolSlice) -> Result<Family, BackendError> {
    // A pool that leases takes IPv4 addresses from DHCPv4 (AGT-23).
    if slice.dhcp4.is_some() && slice.ipv6_prefix.is_empty() {
        return Ok(Family::V4);
    }
    match (slice.ipv4_prefix.is_empty(), slice.ipv6_prefix.is_empty()) {
        (false, true) => Ok(Family::V4),
        (true, false) => Ok(Family::V6),
        (false, false) => Err(unsupported(format!(
            "host pool {} has an IPv4 and an IPv6 prefix, and a lane of the datapath carries one family, \
             so the run would use IPv4 alone",
            slice.name
        ))),
        (true, true) => Err(plan_error(format!(
            "host pool {} has neither an IPv4 nor an IPv6 prefix",
            slice.name
        ))),
    }
}

fn layout(plan: &Plan, sides: Sides) -> Result<Layout<'_>, BackendError> {
    if plan.topology != Topology::AppSim {
        return Err(unsupported(format!(
            "topology {:?}; the datapath needs a client arm and a server arm, so it runs TOPOLOGY_APP_SIM",
            plan.topology
        )));
    }
    if sides != Sides::Both {
        return Err(unsupported(format!(
            "sides {sides:?}; one process runs both arms of the datapath"
        )));
    }
    check_split(plan)?;
    let client = mix_pool(plan, HostRole::Client)?;
    let server = mix_pool(plan, HostRole::Server)?;
    let client_interface = interface_of(plan, client)?;
    let server_interface = interface_of(plan, server)?;
    if client_interface == server_interface {
        return Err(plan_error(format!(
            "host pools {} and {} sit on the same interface {client_interface}, and each arm needs a port of its own",
            client.name, server.name
        )));
    }
    // A client pool may lease (AGT-23). A server pool may not: the clients
    // compute the addresses of the servers from its prefix, and a server
    // listens on an address that it must have before the run starts.
    if server.dhcp4.is_some() {
        return Err(unsupported(format!(
            "host pool {} is a server pool that leases its address through dhcp4, \
             and the datapath leases the addresses of a client pool only",
            server.name
        )));
    }
    let (client_family, server_family) = (family_of(client)?, family_of(server)?);
    if client_family != server_family {
        return Err(plan_error(format!(
            "host pool {} runs over {client_family} and host pool {} over {server_family}, \
             and a lane carries one family",
            client.name, server.name
        )));
    }
    if client.vlan != server.vlan {
        return Err(plan_error(format!(
            "host pools {} and {} name VLAN {} and {}, and the lane has one",
            client.name, server.name, client.vlan, server.vlan
        )));
    }
    let vlan = match client.vlan {
        0 => None,
        v => Some(u16::try_from(v).map_err(|_| plan_error(format!("VLAN {v} is not valid")))?),
    };
    Ok(Layout {
        client,
        server,
        client_interface,
        server_interface,
        vlan,
    })
}

/// Refuses the plan of one side of a test whose clients and servers run on
/// different agents (CON-41, AGT-39). A plan with servers only that still has
/// a client host pool goes on to the checks of its shape.
fn check_split(plan: &Plan) -> Result<(), BackendError> {
    let remote = plan
        .host_pools
        .iter()
        .find(|p| p.role == HostRole::Server && p.count == 0);
    let why = if let Some(pool) = remote {
        format!(
            "host pool {} has no host on this agent (a slice of count 0), because its servers \
             run on another agent",
            pool.name
        )
    } else if plan.serves_only() && !plan.host_pools.iter().any(|p| p.role == HostRole::Client) {
        "no worker of the plan has a rate and it has no client host pool, because the clients \
         run on another agent"
            .to_owned()
    } else {
        return Ok(());
    };
    Err(unsupported(format!(
        "{why}. AF_XDP holds both sides of a session in one process, so run this test on the \
         kernel backend (start the agent without --backend af_xdp, or name BACKEND_KERNEL in a \
         plan file), or put the client port and the server port on one agent"
    )))
}

fn slice_of(slice: &HostPoolSlice) -> Result<HostSlice, BackendError> {
    let pool = pool_of(slice).map_err(|e| plan_error(e.to_string()))?;
    Ok(HostSlice {
        pool,
        range: HostRange::new(slice.offset, slice.count),
    })
}

/// The operating system profile that a host pool names, for the own stack.
///
/// An empty name leaves the side without a profile, which keeps the defaults
/// of the stack. A name that the stack does not know is a plan error, so a
/// typo does not run with the wrong SYN options unseen.
fn profile_of(slice: &HostPoolSlice) -> Result<Option<OsProfile>, BackendError> {
    if slice.os_profile.is_empty() {
        return Ok(None);
    }
    OsProfile::builtin(&slice.os_profile)
        .map(Some)
        .map_err(|e| {
            plan_error(format!(
                "host pool {}: os_profile '{}': {e}",
                slice.name, slice.os_profile
            ))
        })
}

/// The settings of the own stack that the plan decides: one OS profile for
/// the client side and one for the server side, from the host pool of each
/// (TRN-28).
fn own_config(l: &Layout<'_>) -> Result<OwnConfig, BackendError> {
    Ok(OwnConfig {
        client_os_profile: profile_of(l.client)?,
        server_os_profile: profile_of(l.server)?,
        ..OwnConfig::default()
    })
}

/// The datapath settings that the pools decide.
///
/// The neighbor resolution of the datapath (TRN-35) is on when a host pool of
/// the plan carries a gateway, because a peer behind that gateway has no
/// neighbor entry and the pools alone cannot name its MAC address. The
/// datapath then asks for the next hop of each arm (the gateway of the pool
/// of that arm, or the destination itself for an arm whose pool has none),
/// and `OwnConfig::resolve_next_hop` is set for the same sides, so the stack
/// leaves the MAC address of every peer to it. Without a gateway on either
/// side the stack keeps reading its peers from the pools, as before.
///
/// A client pool that leases (AGT-23) turns the DHCP clients of the datapath
/// on, with the seed of the agent. The route and the neighbor table of its arm
/// follow the leases inside the datapath (TRN-37), so the agent builds none,
/// and the router of a leased host is a next hop that the datapath resolves,
/// so a leasing pool turns the resolution on too.
fn datapath_config(
    pools: &Pools,
    mut own: OwnConfig,
    seed: u64,
    tuning: &Tuning,
) -> DatapathConfig {
    let leasing = pools.client.pool.is_dhcp();
    let resolving =
        leasing || pools.client.pool.gateway().is_some() || pools.server.pool.gateway().is_some();
    own.resolve_next_hop = resolving;
    tuning.apply_datapath(DatapathConfig {
        own: tuning.apply_own(own),
        neighbors: resolving.then(NeighborConfig::default),
        dhcp: leasing.then(|| DhcpSettings {
            config: DhcpConfig {
                seed,
                ..DhcpConfig::default()
            },
            ..DhcpSettings::default()
        }),
        ..DatapathConfig::default()
    })
}

/// Opens a port, and again for a short time while the kernel still holds the
/// queue of an earlier socket.
fn open_retrying(config: &PortConfig, port: &str) -> Result<OpenedPort, BackendError> {
    let deadline = Instant::now() + BUSY_RETRY;
    loop {
        match open_port(config) {
            Ok(p) => return Ok(p),
            Err(e) if e.raw_os_error() == Some(16) && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(source) => {
                return Err(BackendError::Open {
                    port: port.to_owned(),
                    interface: config.interface.clone(),
                    source,
                })
            }
        }
    }
}

fn bound(name: &str, role: HostRole, p: &OpenedPort) -> BoundPort {
    BoundPort {
        name: name.to_owned(),
        interface: p.info.interface.clone(),
        role,
        attach: p.info.xdp_mode,
        queues: p.info.queues.iter().map(|q| q.bound).collect(),
        lane_queues: p.info.queues.iter().map(|q| q.queue_id).collect(),
        rx_only: p
            .info
            .rx_only
            .iter()
            .map(|q| (q.queue_id, q.bound))
            .collect(),
        promiscuous: p.info.promiscuous,
    }
}

/// Starts the AF_XDP backend for `plan`: opens the queues, splits the host
/// pools into lanes, and starts the datapath.
///
/// # Errors
///
/// Returns [`BackendError::Unsupported`] or [`BackendError::Plan`] for a plan
/// that the datapath cannot serve, [`BackendError::Open`] when a queue does
/// not open (no privilege, no such interface, an XDP program already on the
/// device), and [`BackendError::Datapath`] when the lanes do not start.
pub fn start_af_xdp(
    plan: &Plan,
    sides: Sides,
    settings: &AfXdpSettings,
) -> Result<AfXdpBackend, BackendError> {
    let l = layout(plan, sides)?;
    // Refused here, before a queue binds, when a pool names an unknown profile.
    own_config(&l)?;
    // One lane per worker, as far as both ports have queues (AGT-30). The
    // sysfs may not show the queues (a container with the sysfs of its host),
    // and then the agent tries the lanes that the plan wants and steps down
    // when a queue does not bind, down to queue 0 alone.
    let sys = std::path::Path::new("/sys/class/net");
    let mut limit = if settings.lanes == 0 {
        usize::MAX
    } else {
        settings.lanes
    };
    for interface in [l.client_interface, l.server_interface] {
        if let Some(n) = lanes::queue_count(sys, interface) {
            limit = limit.min(n);
        }
    }
    let (layout_of_lanes, mut client, mut server) = loop {
        let layout_of_lanes = lanes::plan_lanes(plan, l.client, l.server, limit);
        let n = layout_of_lanes.lanes.len();
        let port_config = |interface: &str| PortConfig {
            interface: interface.to_owned(),
            queues: (0..u32::try_from(n).unwrap_or(u32::MAX)).collect(),
            queue: settings.queue.clone(),
            promiscuous: true,
        };
        let opened =
            open_retrying(&port_config(l.client_interface), &l.client.port).and_then(|c| {
                open_retrying(&port_config(l.server_interface), &l.server.port).map(|s| (c, s))
            });
        match opened {
            Ok((c, s)) => break (layout_of_lanes, c, s),
            // EINVAL is what a bind to a queue that the port lacks returns.
            // Any other error (a busy queue, no privilege) is the caller's.
            Err(BackendError::Open { ref source, .. })
                if n > 1 && source.raw_os_error() == Some(22) =>
            {
                tracing::info!(
                    lanes = n,
                    "a port has fewer queues than lanes, trying fewer lanes"
                );
                limit = n - 1;
            }
            Err(e) => return Err(e),
        }
    };
    let ports = vec![
        bound(&l.client.port, HostRole::Client, &client),
        bound(&l.server.port, HostRole::Server, &server),
    ];
    // Every other receive queue of each port is bound for receive only, so a
    // device that picks the receive queue by flow hash loses no frame (AGT-31,
    // bug 746). The datapath hands those frames to the lane that owns them.
    let boxed = |v: Vec<fps_backend_afxdp::AfXdpQueue>| -> Vec<Box<dyn FrameIo>> {
        v.into_iter()
            .map(|q| Box::new(q) as Box<dyn FrameIo>)
            .collect()
    };
    let rx_only = RxOnly {
        client: boxed(std::mem::take(&mut client.rx_only)),
        server: boxed(std::mem::take(&mut server.rx_only)),
    };
    let queues = client
        .queues
        .into_iter()
        .zip(server.queues)
        .map(|(c, s)| {
            (
                Box::new(c) as Box<dyn FrameIo>,
                Box::new(s) as Box<dyn FrameIo>,
            )
        })
        .collect();
    launch(
        &l,
        layout_of_lanes,
        queues,
        rx_only,
        ports,
        plan.agent_seed(),
        &settings.tuning,
    )
}

/// Starts the datapath of a plan on queues that the caller opened, one pair
/// of a client queue and a server queue for each lane.
///
/// [`start_af_xdp`] opens AF_XDP sockets and calls the same code. This
/// function takes any [`FrameIo`], so the wiring of a run can be tested on
/// in memory links (`fps_backend_afxdp::memory::frame_pair`) without root and
/// without a device. The backend that comes back reports no bound port,
/// because no socket was bound.
///
/// # Errors
///
/// As [`start_af_xdp`], except [`BackendError::Open`]. A list that holds no
/// pair gives [`BackendError::Plan`].
pub fn start_on_queues(
    plan: &Plan,
    sides: Sides,
    queues: Vec<(Box<dyn FrameIo>, Box<dyn FrameIo>)>,
) -> Result<AfXdpBackend, BackendError> {
    start_on_queues_with(plan, sides, queues, RxOnly::default())
}

/// As [`start_on_queues`], with the receive only queues of each port (AGT-31):
/// the queues that a device spreads frames to and that no lane serves.
/// `fps_backend_afxdp::memory::spread_pair` makes such ports in memory. The
/// datapath hands the frames of these queues to the lane that owns them.
///
/// # Errors
///
/// As [`start_on_queues`].
pub fn start_on_queues_with(
    plan: &Plan,
    sides: Sides,
    queues: Vec<(Box<dyn FrameIo>, Box<dyn FrameIo>)>,
    rx_only: RxOnly,
) -> Result<AfXdpBackend, BackendError> {
    start_on_queues_tuned(plan, sides, queues, rx_only, &Tuning::default())
}

/// As [`start_on_queues_with`], with the lane and stack settings `tuning`
/// (AGT-32): the lane count is at most `tuning.lanes` when that is not 0.
///
/// # Errors
///
/// As [`start_on_queues`].
pub fn start_on_queues_tuned(
    plan: &Plan,
    sides: Sides,
    queues: Vec<(Box<dyn FrameIo>, Box<dyn FrameIo>)>,
    rx_only: RxOnly,
    tuning: &Tuning,
) -> Result<AfXdpBackend, BackendError> {
    let l = layout(plan, sides)?;
    let mut queues = queues;
    let limit = queues.len().max(1).min(tuning.lane_limit());
    let layout_of_lanes = lanes::plan_lanes(plan, l.client, l.server, limit);
    // A plan with fewer lanes than queue pairs leaves the last pairs unused.
    queues.truncate(layout_of_lanes.lanes.len());
    launch(
        &l,
        layout_of_lanes,
        queues,
        rx_only,
        Vec::new(),
        plan.agent_seed(),
        tuning,
    )
}

/// Gives each lane of `layout_of_lanes` its slices, pairs each with its queues, and
/// starts the datapath and its transport.
fn launch(
    l: &Layout<'_>,
    layout_of_lanes: LaneLayout,
    queues: Vec<(Box<dyn FrameIo>, Box<dyn FrameIo>)>,
    rx_only: RxOnly,
    ports: Vec<BoundPort>,
    plan_seed: u64,
    tuning: &Tuning,
) -> Result<AfXdpBackend, BackendError> {
    let pools = Pools {
        client: slice_of(l.client)?,
        server: slice_of(l.server)?,
        vlan: l.vlan,
    };
    let own = own_config(l)?;
    if queues.is_empty() {
        return Err(plan_error("a datapath needs at least one lane"));
    }
    if layout_of_lanes.lanes.len() != queues.len() {
        return Err(plan_error("a port opened fewer queues than lanes"));
    }
    let slices: Vec<Pools> = layout_of_lanes
        .lanes
        .iter()
        .map(|spec| Pools {
            client: HostSlice {
                pool: pools.client.pool.clone(),
                range: spec.client,
            },
            server: HostSlice {
                pool: pools.server.pool.clone(),
                range: spec.server,
            },
            vlan: pools.vlan,
        })
        .collect();
    let built: Vec<Lane> = slices
        .into_iter()
        .zip(queues)
        .map(|(pools, (client, server))| Lane {
            client,
            server,
            pools,
        })
        .collect();
    let config = datapath_config(&pools, own, plan_seed, tuning);
    let datapath = Arc::new(Datapath::start_on_queues(built, rx_only, config)?);
    // The lease phase ends before any traffic starts. It returns at once when
    // no pool leases. On a timeout the datapath stops with the error.
    datapath.wait_leases().map_err(BackendError::Leases)?;
    let boards: Vec<(String, Arc<LeaseBoard>)> = datapath
        .leases()
        .boards()
        .into_iter()
        .filter(|b| b.side == fps_datapath::Side::Client)
        .map(|b| (b.board.pool().name().to_owned(), b.board))
        .collect();
    let transport = if pools.client.pool.is_dhcp() {
        let virtual_pool =
            crate::assemble::virtual_pool(l.client).map_err(|e| plan_error(e.to_string()))?;
        let lookups: Vec<Arc<dyn LeaseLookup>> = boards
            .iter()
            .map(|(_, b)| Arc::clone(b) as Arc<dyn LeaseLookup>)
            .collect();
        DatapathTransport::with_leases(Arc::clone(&datapath), LeaseMap::new(virtual_pool, lookups))
    } else {
        DatapathTransport::new(Arc::clone(&datapath))
    }
    .map_err(BackendError::Transport)?;
    Ok(AfXdpBackend {
        datapath,
        transport,
        ports,
        lanes: layout_of_lanes,
        boards,
    })
}

/// Starts `kind` for `plan`.
///
/// # Errors
///
/// Returns the [`BackendError`] of [`start_af_xdp`] for AF_XDP. The kernel
/// backend does not fail here.
pub fn start(
    kind: BackendKind,
    plan: &Plan,
    sides: Sides,
    settings: &AfXdpSettings,
) -> Result<StartedBackend, BackendError> {
    match kind {
        BackendKind::AfXdp => {
            start_af_xdp(plan, sides, settings).map(|b| StartedBackend::AfXdp(Box::new(b)))
        }
        _ => Ok(StartedBackend::Kernel),
    }
}

/// The exclusion list of the AF_XDP realism run (TRN-36): the scenarios that
/// the agent cannot run on AF_XDP yet, each with its reason, under the key
/// `excluded` of each module in `profiles.yaml`. The file is read at build
/// time, so the list cannot drift from the file that the realism job runs.
const REALISM_PROFILES: &str = include_str!("../../fps-datapath/realism/profiles.yaml");

/// One scenario that the datapath does not run yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Excluded {
    /// The scenario ref of a mix entry, `module/scenario`.
    pub scenario: String,
    /// Why the datapath cannot run it, on one line.
    pub reason: String,
}

/// Reads the exclusion list from the text of `profiles.yaml`: for every module
/// the entries of its `excluded` mapping, each a scenario name and a reason.
///
/// # Errors
///
/// Returns the cause when the text is not YAML, or when a module section or an
/// `excluded` entry has another shape than the file documents.
pub fn parse_excluded(yaml: &str) -> Result<Vec<Excluded>, String> {
    use serde_norway::Value;
    let root: Value = serde_norway::from_str(yaml).map_err(|e| e.to_string())?;
    let modules = root
        .as_mapping()
        .ok_or_else(|| "the file is not a mapping of modules".to_owned())?;
    let mut out = Vec::new();
    for (module, section) in modules {
        let module = module
            .as_str()
            .ok_or_else(|| "a module name is not a string".to_owned())?;
        let Some(excluded) = section.get("excluded") else {
            continue;
        };
        let entries = excluded
            .as_mapping()
            .ok_or_else(|| format!("{module}: excluded is not a mapping"))?;
        for (scenario, reason) in entries {
            let (Some(scenario), Some(reason)) = (scenario.as_str(), reason.as_str()) else {
                return Err(format!(
                    "{module}: an excluded entry is not a scenario name with a reason"
                ));
            };
            out.push(Excluded {
                scenario: format!("{module}/{scenario}"),
                reason: reason.split_whitespace().collect::<Vec<_>>().join(" "),
            });
        }
    }
    Ok(out)
}

/// The exclusion list that was built into the agent, or the cause when it
/// does not parse. A plan is refused for AF_XDP in the second case, so a
/// broken list never lets an excluded scenario through.
fn excluded() -> Result<&'static [Excluded], &'static str> {
    static LIST: OnceLock<Result<Vec<Excluded>, String>> = OnceLock::new();
    LIST.get_or_init(|| parse_excluded(REALISM_PROFILES))
        .as_ref()
        .map(Vec::as_slice)
        .map_err(String::as_str)
}

/// Refuses a plan whose mix runs a scenario of the exclusion list.
fn check_excluded(plan: &Plan) -> Result<(), BackendError> {
    let list = excluded().map_err(|cause| {
        plan_error(format!(
            "the exclusion list of the AF_XDP realism run (engine/fps-datapath/realism/profiles.yaml) does not parse: {cause}"
        ))
    })?;
    check_against(list, plan)
}

/// Refuses a plan whose mix runs a scenario of `list`.
fn check_against(list: &[Excluded], plan: &Plan) -> Result<(), BackendError> {
    for entry in &plan.mix {
        if let Some(x) = list.iter().find(|x| x.scenario == entry.scenario) {
            return Err(unsupported(format!(
                "mix entry {} runs scenario {}, which the datapath does not run yet: {} \
                 (exclusion list of the AF_XDP realism run, TRN-36)",
                entry.id, x.scenario, x.reason
            )));
        }
    }
    Ok(())
}

/// Checks that `plan` has the shape that the AF_XDP backend serves, without
/// opening anything. [`crate::run::prepare_on`] calls it, so a plan that the
/// datapath cannot serve fails at `prepare` and not at `start`, or runs on the
/// kernel backend when nobody forced AF_XDP (see [`resolve_with_fallback`]).
///
/// Besides the shape of [`layout`], it refuses a mix entry whose scenario is on
/// the exclusion list of the AF_XDP realism run (TRN-36).
///
/// # Errors
///
/// Returns the [`BackendError`] that [`start_af_xdp`] would return before it
/// opens a queue, and [`BackendError::Unsupported`] for an excluded scenario.
pub fn check_af_xdp(plan: &Plan, sides: Sides) -> Result<(), BackendError> {
    let l = layout(plan, sides)?;
    slice_of(l.client)?;
    slice_of(l.server)?;
    own_config(&l)?;
    check_excluded(plan)
}

/// Refuses a plan that names a port on which AF_XDP would run in generic mode
/// without the operator asking for it (bug #823).
///
/// The selection at boot skips a port without a driver name, so this check is
/// where a bridge, bond, VLAN, or veth port of a plan is caught. A port without
/// a driver name is refused whether the agent was forced or not. A port whose
/// driver offers only generic XDP is refused for an agent that may fall back
/// (`fall_back`), and a forced agent runs it, as the operator asked. A port
/// that `ports` does not list is not judged, and an empty `ports` (the
/// standalone mode) checks nothing.
///
/// # Errors
///
/// Returns [`BackendError::Unsupported`] that names the first such port.
pub fn check_ports(
    plan: &Plan,
    ports: &[DetectedPort],
    fall_back: bool,
) -> Result<(), BackendError> {
    for binding in &plan.ports {
        let Some(port) = ports.iter().find(|p| p.info.name == binding.interface_name) else {
            continue;
        };
        let cause = if port.info.driver.is_empty() {
            "has no driver name, so AF_XDP would run in generic mode there".to_owned()
        } else if fall_back && port_support(port) < XdpSupport::Native {
            format!(
                "has the driver {}, which offers only generic XDP",
                port.info.driver
            )
        } else {
            continue;
        };
        return Err(unsupported(format!(
            "port {} (interface {}) {cause}",
            binding.name, binding.interface_name
        )));
    }
    Ok(())
}

/// The backend that a run starts, and why it is not the one that the agent
/// selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resolution {
    /// The backend that the run starts.
    pub kind: BackendKind,
    /// The cause that the AF_XDP datapath refused the plan, when the run falls
    /// back to the kernel backend, and `None` otherwise.
    pub fallback: Option<String>,
}

/// Like [`resolve`], and an agent that nobody forced to AF_XDP runs a plan that
/// the datapath refuses on the kernel backend (AGT-29).
///
/// `fall_back` is true for an agent whose backend the rules selected and false
/// for one that the operator forced, and for the standalone mode, where the
/// plan names the backend. With it, a selected AF_XDP backend that
/// [`check_af_xdp`] refuses for this plan becomes [`BackendKind::Kernel`], and
/// [`Resolution::fallback`] holds the cause. A forced agent keeps the error: a
/// silent fallback would make a benchmark measure the wrong backend.
///
/// `ports` are the ports of the host, which [`check_ports`] compares with those
/// of the plan when the agent selected AF_XDP. The standalone mode selects no
/// backend and passes none.
///
/// # Errors
///
/// Returns the errors of [`resolve`], the error of [`check_af_xdp`] when the
/// agent may not fall back, and for a forced agent the error of
/// [`check_ports`].
pub fn resolve_with_fallback(
    plan: &Plan,
    sides: Sides,
    selected: Option<BackendKind>,
    fall_back: bool,
    ports: &[DetectedPort],
) -> Result<Resolution, RunError> {
    let kind = resolve(plan.backend, selected)?;
    if kind == BackendKind::AfXdp && selected.is_some() {
        if !fall_back {
            check_ports(plan, ports, false)?;
        } else if let Err(cause) =
            check_af_xdp(plan, sides).and_then(|()| check_ports(plan, ports, true))
        {
            return Ok(Resolution {
                kind: BackendKind::Kernel,
                fallback: Some(cause.to_string()),
            });
        }
    }
    Ok(Resolution {
        kind,
        fallback: None,
    })
}

/// Refuses a plan with a DHCP pool on the kernel backend (AGT-23): the kernel
/// has no DHCP client, and a host pool that leases needs a user space backend.
///
/// `fallback` is the cause that an unforced agent fell back from AF_XDP to the
/// kernel backend, see [`Resolution::fallback`]. The error carries it, so the
/// user sees which shape of the plan kept it off the backend that can lease.
///
/// # Errors
///
/// Returns a [`RunError`] that names `dhcp4` and the pool when any host pool of
/// the plan has `dhcp4`.
pub fn check_kernel_dhcp(plan: &Plan, fallback: Option<&str>) -> Result<(), RunError> {
    let Some(pool) = plan.host_pools.iter().find(|p| p.dhcp4.is_some()) else {
        return Ok(());
    };
    let mut text = format!(
        "host pool {} asks for dhcp4, and the kernel backend leases no address; \
         DHCP runs on a user space backend only",
        pool.name
    );
    if let Some(cause) = fallback {
        text.push_str(&format!(
            ". This agent fell back from AF_XDP to the kernel backend because: {cause}"
        ));
    }
    Err(RunError::rule(text))
}

/// One port of a started plan, as `Heartbeat.run_ports` reports it (CON-35).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunPort {
    /// The port name of the plan, `PortBinding.name`.
    pub name: String,
    /// The local interface of the port.
    pub interface_name: String,
    /// The mode that the sockets of the port bound in, which is
    /// [`XdpMode::Unspecified`] unless the run backend is AF_XDP, and for a
    /// port that no pool of the run uses.
    pub xdp_mode: XdpMode,
}

impl StartedBackend {
    /// The ports of `plan` with the mode that each bound in, one entry for
    /// every port binding in plan order (CON-35). The kernel backend binds no
    /// XDP socket, so its ports carry no mode.
    #[must_use]
    pub fn run_ports(&self, plan: &Plan) -> Vec<RunPort> {
        plan.ports
            .iter()
            .map(|p| RunPort {
                name: p.name.clone(),
                interface_name: p.interface_name.clone(),
                xdp_mode: self
                    .ports()
                    .iter()
                    .find(|b| b.name == p.name)
                    .map_or(XdpMode::Unspecified, BoundPort::xdp_mode),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{MixEntry, PortBinding};
    use std::net::SocketAddr;

    fn slice(name: &str, port: &str, role: HostRole, prefix: &str) -> HostPoolSlice {
        HostPoolSlice {
            name: name.into(),
            port: port.into(),
            role,
            ipv4_prefix: prefix.into(),
            pool_count: 8,
            count: 8,
            ..HostPoolSlice::default()
        }
    }

    fn plan() -> Plan {
        Plan {
            topology: Topology::AppSim,
            backend: Backend::AfXdp,
            ports: vec![
                PortBinding {
                    name: "c".into(),
                    interface_name: "dpa".into(),
                    mtu: 0,
                },
                PortBinding {
                    name: "s".into(),
                    interface_name: "dpb".into(),
                    mtu: 0,
                },
            ],
            host_pools: vec![
                slice("clients", "c", HostRole::Client, "10.1.0.0/24"),
                slice("servers", "s", HostRole::Server, "10.2.0.0/24"),
            ],
            mix: vec![MixEntry {
                id: "web".into(),
                client_pool: "clients".into(),
                server_pool: "servers".into(),
                ..MixEntry::default()
            }],
            ..Plan::default()
        }
    }

    #[test]
    fn the_run_starts_the_selected_backend_and_not_the_plan_backend() {
        use BackendKind::{AfXdp, Kernel};
        // With a selection the plan may leave the backend open.
        assert_eq!(resolve(Backend::Unspecified, Some(AfXdp)).unwrap(), AfXdp);
        assert_eq!(resolve(Backend::Unspecified, Some(Kernel)).unwrap(), Kernel);
        assert_eq!(resolve(Backend::Kernel, Some(Kernel)).unwrap(), Kernel);
        assert_eq!(resolve(Backend::AfXdp, Some(AfXdp)).unwrap(), AfXdp);
        // Without one the plan decides, as the standalone mode always did.
        assert_eq!(resolve(Backend::Kernel, None).unwrap(), Kernel);
        assert_eq!(resolve(Backend::AfXdp, None).unwrap(), AfXdp);
    }

    #[test]
    fn a_plan_for_another_backend_than_the_selected_one_is_refused() {
        let e = resolve(Backend::AfXdp, Some(BackendKind::Kernel)).unwrap_err();
        assert!(
            matches!(e, RunError::Backend(BackendError::Mismatch { .. })),
            "{e}"
        );
        assert_eq!(
            e.to_string(),
            "the plan asks for backend af_xdp, and this agent runs kernel"
        );
        let e = resolve(Backend::Kernel, Some(BackendKind::AfXdp)).unwrap_err();
        assert!(e.to_string().contains("asks for backend kernel"), "{e}");
    }

    #[test]
    fn dpdk_and_an_unnamed_backend_in_the_standalone_mode_are_unimplemented() {
        for (b, s) in [
            (Backend::Dpdk, None),
            (Backend::Dpdk, Some(BackendKind::Kernel)),
            (Backend::Unspecified, None),
        ] {
            let e = resolve(b, s).unwrap_err();
            assert!(matches!(e, RunError::Unimplemented(_)), "{b:?} {s:?}: {e}");
        }
    }

    #[test]
    fn a_plan_in_the_supported_shape_passes_the_check() {
        check_af_xdp(&plan(), Sides::Both).unwrap();
        let p = plan();
        let l = layout(&p, Sides::Both).unwrap();
        assert_eq!((l.client_interface, l.server_interface), ("dpa", "dpb"));
        assert_eq!(l.vlan, None);
    }

    #[test]
    fn a_client_pool_that_leases_is_served_and_turns_the_dhcp_clients_on() {
        let mut p = plan();
        p.host_pools[0].dhcp4 = Some(crate::plan::Dhcp4 {});
        p.host_pools[0].ipv4_prefix.clear();
        check_af_xdp(&p, Sides::Both).unwrap();
        let l = layout(&p, Sides::Both).unwrap();
        let pools = Pools {
            client: slice_of(l.client).unwrap(),
            server: slice_of(l.server).unwrap(),
            vlan: None,
        };
        let config = datapath_config(&pools, own_config(&l).unwrap(), 42, &Tuning::default());
        let dhcp = config.dhcp.expect("the clients lease");
        assert_eq!(dhcp.config.seed, 42, "the seed of the run");
        assert!(
            config.neighbors.is_some(),
            "the router of a lease is resolved"
        );
        // A static plan turns neither on.
        let static_plan = plan();
        let l = layout(&static_plan, Sides::Both).unwrap();
        let pools = Pools {
            client: slice_of(l.client).unwrap(),
            server: slice_of(l.server).unwrap(),
            vlan: None,
        };
        assert!(
            datapath_config(&pools, own_config(&l).unwrap(), 42, &Tuning::default())
                .dhcp
                .is_none()
        );
    }

    #[test]
    fn the_datapath_refuses_the_shapes_it_does_not_serve_and_says_which_package_adds_them() {
        let err = |p: &Plan, sides| check_af_xdp(p, sides).unwrap_err().to_string();

        let mut p = plan();
        p.topology = Topology::ClientSim;
        assert!(err(&p, Sides::Both).contains("TOPOLOGY_APP_SIM"));

        assert!(err(&plan(), Sides::Client).contains("both arms"));

        // A server pool that leases is refused, a client pool that leases is
        // served (AGT-23).
        let mut p = plan();
        p.host_pools[1].dhcp4 = Some(crate::plan::Dhcp4 {});
        p.host_pools[1].ipv4_prefix.clear();
        let text = err(&p, Sides::Both);
        assert!(text.contains("dhcp4") && text.contains("servers"), "{text}");

        let mut p = plan();
        p.host_pools[1].ipv4_prefix.clear();
        let text = err(&p, Sides::Both);
        assert!(
            text.contains("neither an IPv4 nor an IPv6 prefix") && text.contains("servers"),
            "{text}"
        );

        let mut p = plan();
        p.host_pools[1].port = "c".into();
        assert!(err(&p, Sides::Both).contains("same interface"));

        let mut p = plan();
        p.ports[1].interface_name.clear();
        assert!(err(&p, Sides::Both).contains("names no interface"));

        let mut p = plan();
        p.host_pools[0].vlan = 7;
        assert!(err(&p, Sides::Both).contains("VLAN 7 and 0"));

        let mut p = plan();
        p.host_pools
            .push(slice("more", "c", HostRole::Client, "10.3.0.0/24"));
        p.mix.push(MixEntry {
            id: "other".into(),
            client_pool: "more".into(),
            server_pool: "servers".into(),
            ..MixEntry::default()
        });
        assert!(err(&p, Sides::Both).contains("2 Client host pools"));
    }

    /// The plan of [`plan`] with IPv6 pools and no IPv4 prefix (AGT-28).
    fn plan_v6() -> Plan {
        let mut p = plan();
        for (pool, prefix) in p.host_pools.iter_mut().zip(["fd00:1::/64", "fd00:2::/64"]) {
            pool.ipv4_prefix.clear();
            pool.ipv6_prefix = prefix.into();
        }
        p
    }

    #[test]
    fn host_pools_with_an_ipv6_prefix_and_no_ipv4_prefix_pass_the_check() {
        let p = plan_v6();
        check_af_xdp(&p, Sides::Both).unwrap();
        let l = layout(&p, Sides::Both).unwrap();
        assert_eq!(family_of(l.client).unwrap(), Family::V6);
        assert_eq!(family_of(l.server).unwrap(), Family::V6);
        // The pools reach the stack as they are: host `i` of an IPv6 pool has
        // the `i`-th usable address of its prefix, and no IPv4 address.
        let (client, server) = (slice_of(l.client).unwrap(), slice_of(l.server).unwrap());
        assert_eq!(client.ip(0), Some("fd00:1::1".parse().unwrap()));
        assert_eq!(server.ip(1), Some("fd00:2::2".parse().unwrap()));
        assert_eq!(client.address(0), None);
    }

    #[test]
    fn a_pool_with_both_prefixes_is_refused_and_never_runs_over_ipv4_alone() {
        // `assemble` would pick the IPv4 hosts of such a pool and leave its
        // IPv6 hosts unused, so the datapath refuses it (AGT-29).
        for (side, name) in [(0, "clients"), (1, "servers")] {
            let mut p = plan();
            p.host_pools[side].ipv6_prefix = format!("fd00:{}::/64", side + 1);
            let e = check_af_xdp(&p, Sides::Both).unwrap_err();
            assert!(matches!(e, BackendError::Unsupported(_)), "{e:?}");
            let text = e.to_string();
            assert!(
                text.contains(&format!("host pool {name} has an IPv4 and an IPv6 prefix"))
                    && text.contains("IPv4 alone"),
                "{text}"
            );
        }
        // Both pools with both prefixes are refused as well, and so is the
        // start of the backend.
        let mut p = plan();
        for (pool, prefix) in p.host_pools.iter_mut().zip(["fd00:1::/64", "fd00:2::/64"]) {
            pool.ipv6_prefix = prefix.into();
        }
        assert!(check_af_xdp(&p, Sides::Both).is_err());
        assert!(layout(&p, Sides::Both).is_err());
    }

    #[test]
    fn the_two_pools_of_a_lane_have_to_use_the_same_family() {
        let mut p = plan_v6();
        p.host_pools[1].ipv6_prefix.clear();
        p.host_pools[1].ipv4_prefix = "10.2.0.0/24".into();
        let e = check_af_xdp(&p, Sides::Both).unwrap_err();
        assert!(matches!(e, BackendError::Plan(_)), "{e:?}");
        let text = e.to_string();
        assert!(
            text.contains("clients runs over IPv6") && text.contains("servers over IPv4"),
            "{text}"
        );
        // A client pool with both prefixes is refused, whatever the server
        // pool has.
        let mut p = plan_v6();
        p.host_pools[0].ipv4_prefix = "10.1.0.0/24".into();
        assert!(check_af_xdp(&p, Sides::Both).is_err());
    }

    #[test]
    fn a_gateway_of_an_ipv6_pool_turns_the_next_hop_resolution_on() {
        let mut p = plan_v6();
        let off = {
            let l = layout(&p, Sides::Both).unwrap();
            let pools = Pools {
                client: slice_of(l.client).unwrap(),
                server: slice_of(l.server).unwrap(),
                vlan: l.vlan,
            };
            datapath_config(&pools, own_config(&l).unwrap(), 7, &Tuning::default())
        };
        assert!(off.neighbors.is_none() && !off.own.resolve_next_hop);
        p.host_pools[0].gateway = "fd00:1::ffff".into();
        let l = layout(&p, Sides::Both).unwrap();
        let pools = Pools {
            client: slice_of(l.client).unwrap(),
            server: slice_of(l.server).unwrap(),
            vlan: l.vlan,
        };
        assert_eq!(
            pools.client.pool.gateway(),
            Some("fd00:1::ffff".parse().unwrap())
        );
        let on = datapath_config(&pools, own_config(&l).unwrap(), 7, &Tuning::default());
        assert_eq!(on.neighbors, Some(NeighborConfig::default()));
        assert!(on.own.resolve_next_hop);
    }

    #[test]
    fn a_session_between_ipv6_hosts_runs_on_the_datapath_of_a_plan() {
        use fps_backend_afxdp::memory::frame_pair;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let p = plan_v6();
        let l = layout(&p, Sides::Both).unwrap();
        let (cpool, spool) = (slice_of(l.client).unwrap(), slice_of(l.server).unwrap());
        let src = cpool.ip(0).unwrap();
        let dst = SocketAddr::new(spool.ip(0).unwrap(), 8080);
        assert!(src.is_ipv6() && dst.is_ipv6());
        let (c, s) = frame_pair(64, 1600);
        let backend = start_on_queues(&p, Sides::Both, vec![(Box::new(c), Box::new(s))]).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let echoed = {
            let _guard = runtime.enter();
            let mut listener = backend.datapath().listen(8080).unwrap();
            let connector = backend.datapath().connector();
            runtime.block_on(async move {
                let server = tokio::spawn(async move {
                    let (mut session, peer) = listener.accept().await.expect("accept");
                    let mut buf = [0u8; 1000];
                    session.read_exact(&mut buf).await.expect("read");
                    session.write_all(&buf).await.expect("write");
                    let mut rest = Vec::new();
                    let _ = session.read_to_end(&mut rest).await;
                    peer
                });
                let mut session =
                    tokio::time::timeout(Duration::from_secs(5), connector.connect(src, dst))
                        .await
                        .expect("no timeout")
                        .expect("connect");
                let sent = [7u8; 1000];
                session.write_all(&sent).await.expect("write");
                let mut got = [0u8; 1000];
                session.read_exact(&mut got).await.expect("read");
                drop(session);
                let peer = tokio::time::timeout(Duration::from_secs(5), server)
                    .await
                    .expect("the server ends")
                    .expect("the server task");
                (got == sent, peer)
            })
        };
        assert!(echoed.0, "the echo came back wrong");
        assert_eq!(echoed.1.ip(), src, "the server sees the client host");
        let reports = backend.stop();
        assert!(reports.iter().all(|r| !r.panicked), "{reports:?}");
    }

    #[test]
    fn an_ipv6_pool_with_a_gateway_makes_the_datapath_ask_for_its_next_hop() {
        use fps_backend_afxdp::memory::frame_pair;
        let mut p = plan_v6();
        p.host_pools[0].gateway = "fd00:1::ffff".into();
        let l = layout(&p, Sides::Both).unwrap();
        let src = slice_of(l.client).unwrap().ip(0).unwrap();
        // The peer is on no pool prefix: it is behind the gateway.
        let dst = SocketAddr::new("fd00:9::9".parse().unwrap(), 80);
        let (c, s) = frame_pair(64, 1600);
        let backend = start_on_queues(&p, Sides::Both, vec![(Box::new(c), Box::new(s))]).unwrap();
        let connector = backend.datapath().connector();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let first = runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(300), connector.connect(src, dst)).await
        });
        assert!(first.is_err(), "no gateway answered, so no session opens");
        let stats = backend.datapath().stats().remove(0);
        assert!(
            stats.client.neighbor_requests >= 1,
            "the client arm sent no neighbor solicitation: {:?}",
            stats.client
        );
        assert_eq!(stats.client.neighbor_resolved, 0);
        assert_eq!(stats.server.neighbor_requests, 0);
        drop(connector);
        let _ = backend.stop();
    }

    #[test]
    fn each_pool_names_the_os_profile_of_its_side() {
        let mut p = plan();
        let l = layout(&p, Sides::Both).unwrap();
        let none = own_config(&l).unwrap();
        assert!(none.client_os_profile.is_none() && none.server_os_profile.is_none());

        p.host_pools[0].os_profile = "windows11".into();
        p.host_pools[1].os_profile = "macos14".into();
        let l = layout(&p, Sides::Both).unwrap();
        let own = own_config(&l).unwrap();
        assert_eq!(own.client_os_profile.map(|o| o.name), Some("windows11"));
        assert_eq!(own.server_os_profile.map(|o| o.name), Some("macos14"));

        // One side alone leaves the other as it was.
        p.host_pools[0].os_profile.clear();
        let l = layout(&p, Sides::Both).unwrap();
        let own = own_config(&l).unwrap();
        assert!(own.client_os_profile.is_none());
        assert_eq!(own.server_os_profile.map(|o| o.name), Some("macos14"));
    }

    #[test]
    fn an_unknown_os_profile_is_a_plan_error_at_the_check() {
        let mut p = plan();
        p.host_pools[1].os_profile = "beos".into();
        let e = check_af_xdp(&p, Sides::Both).unwrap_err();
        assert!(matches!(e, BackendError::Plan(_)), "{e:?}");
        let text = e.to_string();
        assert!(text.contains("host pool servers"), "{text}");
        assert!(text.contains("os_profile 'beos'"), "{text}");
    }

    #[test]
    fn the_datapath_starts_on_queues_that_the_caller_opened() {
        use fps_backend_afxdp::memory::frame_pair;
        let p = plan();
        let (c, s) = frame_pair(64, 1600);
        let backend = start_on_queues(&p, Sides::Both, vec![(Box::new(c), Box::new(s))]).unwrap();
        assert!(backend.ports().is_empty(), "no socket was bound");
        assert_eq!(backend.datapath().lanes(), 1);
        let reports = backend.stop();
        assert_eq!(reports.len(), 1);
        assert!(!reports[0].panicked);

        let e = start_on_queues(&p, Sides::Both, Vec::new()).err().unwrap();
        assert!(e.to_string().contains("at least one lane"), "{e}");
    }

    /// AGT-31 (bug 746): four lanes on ports with eight receive queues, where
    /// the device picks the receive queue by a hash and not by the lane. The
    /// frames that reach a foreign or a receive only queue go to the owning
    /// lane, so every session completes, and the handoff counters show it.
    #[test]
    fn four_lanes_on_ports_with_more_receive_queues_complete_every_session() {
        use crate::plan::{HostRangePlan, WorkerPlan, WorkerRate};
        use fps_backend_afxdp::memory::{spread_pair, SpreadConfig};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let mut p = plan();
        p.workers = (0..4u32)
            .map(|w| WorkerPlan {
                worker_id: w,
                hosts: vec![
                    HostRangePlan {
                        pool: "clients".into(),
                        offset: 2 * w,
                        count: 2,
                    },
                    HostRangePlan {
                        pool: "servers".into(),
                        offset: 2 * w,
                        count: 2,
                    },
                ],
                rates: vec![WorkerRate::default()],
                ..WorkerPlan::default()
            })
            .collect();
        let l = layout(&p, Sides::Both).unwrap();
        let (cpool, spool) = (slice_of(l.client).unwrap(), slice_of(l.server).unwrap());
        let (mut a, mut b) = spread_pair(SpreadConfig {
            rx_queues: 8,
            tx_queues: 4,
            depth: 4096,
            max_frame_len: 1600,
            seed: 0x746,
        });
        let boxed = |v: Vec<fps_backend_afxdp::memory::SpreadQueue>| -> Vec<Box<dyn FrameIo>> {
            v.into_iter()
                .map(|q| Box::new(q) as Box<dyn FrameIo>)
                .collect()
        };
        let rx_only = RxOnly {
            client: boxed(std::mem::take(&mut a.rx_only)),
            server: boxed(std::mem::take(&mut b.rx_only)),
        };
        let queues = a
            .queues
            .into_iter()
            .zip(b.queues)
            .map(|(c, s)| {
                (
                    Box::new(c) as Box<dyn FrameIo>,
                    Box::new(s) as Box<dyn FrameIo>,
                )
            })
            .collect();
        let backend = start_on_queues_with(&p, Sides::Both, queues, rx_only).unwrap();
        assert_eq!(backend.datapath().lanes(), 4);
        assert_eq!(backend.lane_layout().lanes.len(), 4);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let ok = {
            let _guard = runtime.enter();
            let mut listener = backend.datapath().listen(8080).unwrap();
            let connector = backend.datapath().connector();
            runtime.block_on(async move {
                tokio::spawn(async move {
                    while let Ok((mut session, _)) = listener.accept().await {
                        tokio::spawn(async move {
                            let mut buf = [0u8; 600];
                            if session.read_exact(&mut buf).await.is_ok() {
                                let _ = session.write_all(&buf).await;
                            }
                            let mut rest = Vec::new();
                            let _ = session.read_to_end(&mut rest).await;
                        });
                    }
                });
                let mut ok = 0u32;
                for n in 0..64u32 {
                    // A client host and a server host of its own lane.
                    let (c, s) = (n % 8, 2 * ((n % 8) / 2) + (n / 8) % 2);
                    let src = cpool.ip(c).unwrap();
                    let dst = SocketAddr::new(spool.ip(s).unwrap(), 8080);
                    let Ok(Ok(mut session)) =
                        tokio::time::timeout(Duration::from_secs(5), connector.connect(src, dst))
                            .await
                    else {
                        continue;
                    };
                    let sent = [u8::try_from(n).unwrap(); 600];
                    let mut got = [0u8; 600];
                    if session.write_all(&sent).await.is_ok()
                        && session.read_exact(&mut got).await.is_ok()
                        && got == sent
                    {
                        ok += 1;
                    }
                }
                ok
            })
        };
        let stats = backend.datapath().stats();
        let reports = backend.stop();
        assert!(reports.iter().all(|r| !r.panicked), "{reports:?}");
        assert_eq!(ok, 64, "every session completes: {stats:?}");
        let sum = |f: &dyn Fn(&fps_datapath::LaneStats) -> u64| stats.iter().map(f).sum::<u64>();
        let handed_in = sum(&|s| s.handoff_client.handoff_in + s.handoff_server.handoff_in);
        let rx_only_frames =
            sum(&|s| s.handoff_client.rx_only_frames + s.handoff_server.rx_only_frames);
        let dropped = sum(&|s| s.handoff_client.handoff_dropped + s.handoff_server.handoff_dropped);
        assert!(handed_in > 0, "frames went to the owning lane: {stats:?}");
        assert!(
            rx_only_frames > 0,
            "receive only queues took frames: {stats:?}"
        );
        assert_eq!(dropped, 0, "{stats:?}");
    }

    #[test]
    fn a_gateway_on_a_host_pool_turns_the_next_hop_resolution_on() {
        let cases = [
            ("neither", "", "", false),
            ("the client pool", "10.1.0.1", "", true),
            ("the server pool", "", "10.2.0.1", true),
            ("both pools", "10.1.0.1", "10.2.0.1", true),
        ];
        for (what, client_gw, server_gw, on) in cases {
            let mut p = plan();
            p.host_pools[0].gateway = client_gw.into();
            p.host_pools[1].gateway = server_gw.into();
            let l = layout(&p, Sides::Both).unwrap();
            let pools = Pools {
                client: slice_of(l.client).unwrap(),
                server: slice_of(l.server).unwrap(),
                vlan: l.vlan,
            };
            let config = datapath_config(&pools, own_config(&l).unwrap(), 7, &Tuning::default());
            assert_eq!(config.neighbors.is_some(), on, "{what}");
            assert_eq!(config.own.resolve_next_hop, on, "{what}");
            if on {
                assert_eq!(config.neighbors, Some(NeighborConfig::default()), "{what}");
            }
        }
    }

    #[test]
    fn a_pool_with_a_gateway_makes_the_datapath_ask_for_its_next_hop() {
        use fps_backend_afxdp::memory::frame_pair;
        let mut p = plan();
        p.host_pools[0].gateway = "10.1.0.1".into();
        let l = layout(&p, Sides::Both).unwrap();
        let client_pool = slice_of(l.client).unwrap().pool;
        let src = std::net::IpAddr::V4(client_pool.ipv4_addr(0).unwrap().unwrap());
        // The peer is on no pool address: it is behind the gateway.
        let dst = SocketAddr::new("10.9.9.9".parse().unwrap(), 80);
        let (c, s) = frame_pair(64, 1600);
        let backend = start_on_queues(&p, Sides::Both, vec![(Box::new(c), Box::new(s))]).unwrap();
        let connector = backend.datapath().connector();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        // Nobody answers, so the connect ends in a timeout or an error. The
        // splitter of the client arm asked for the gateway meanwhile and not
        // for the destination, which no pool serves.
        let first = runtime.block_on(async {
            tokio::time::timeout(Duration::from_millis(300), connector.connect(src, dst)).await
        });
        assert!(first.is_err(), "no gateway answered, so no session opens");
        let stats = backend.datapath().stats().remove(0);
        assert!(
            stats.client.neighbor_requests >= 1,
            "the client arm did not ask: {:?}",
            stats.client
        );
        assert_eq!(stats.client.neighbor_resolved, 0);
        assert_eq!(stats.server.neighbor_requests, 0);
        drop(connector);
        let _ = backend.stop();
    }

    #[test]
    fn the_bound_mode_follows_the_attach_mode_and_the_queues() {
        use BoundMode::{Copy, ZeroCopy};
        assert_eq!(mode_of(Attach::Generic, &[ZeroCopy]), XdpMode::Generic);
        assert_eq!(mode_of(Attach::Generic, &[Copy]), XdpMode::Generic);
        assert_eq!(mode_of(Attach::Native, &[Copy]), XdpMode::Native);
        assert_eq!(mode_of(Attach::Native, &[ZeroCopy]), XdpMode::ZeroCopy);
        assert_eq!(
            mode_of(Attach::Native, &[ZeroCopy, Copy]),
            XdpMode::Native,
            "the weakest queue decides"
        );
        assert_eq!(mode_of(Attach::Native, &[]), XdpMode::Native);
    }

    #[test]
    fn the_report_fills_the_ports_that_were_bound_and_no_other() {
        use crate::proto::PortInfo;
        let port = |name: &str| PortInfo {
            name: name.into(),
            xdp_driver_mode: XdpMode::Unspecified,
            ..PortInfo::default()
        };
        let mut caps = Capabilities {
            ports: vec![port("dpa"), port("dpb"), port("eth0")],
            ..Capabilities::default()
        };
        let started = StartedBackend::Kernel;
        started.report(&mut caps);
        assert!(caps
            .ports
            .iter()
            .all(|p| p.xdp_driver_mode == XdpMode::Unspecified));

        // The report of a hand built AF_XDP backend is covered by the root
        // test (tests/afxdp_veth.rs), which owns a real datapath. Here the
        // mapping of one bound port is enough.
        let b = BoundPort {
            name: "c".into(),
            interface: "dpa".into(),
            role: HostRole::Client,
            attach: Attach::Native,
            queues: vec![BoundMode::Copy],
            lane_queues: vec![0],
            rx_only: vec![(1, BoundMode::Copy), (2, BoundMode::ZeroCopy)],
            promiscuous: true,
        };
        assert_eq!(b.xdp_mode(), XdpMode::Native);
        assert_eq!(
            b.to_string(),
            "port c interface dpa attach native queues copy xdp_driver_mode XDP_MODE_NATIVE \
             lane_queues 0 rx_only 1:copy,2:zerocopy promiscuous yes"
        );
    }

    // ---- the fallback of an unforced agent (AGT-29) ----

    /// The plans that the datapath refuses, each with the words of its cause.
    fn refused_shapes() -> Vec<(&'static str, Plan, Sides, &'static str)> {
        let mut shapes = Vec::new();
        let mut p = plan();
        p.topology = Topology::ClientSim;
        shapes.push(("client_sim topology", p, Sides::Both, "TOPOLOGY_APP_SIM"));
        let mut p = plan();
        p.topology = Topology::ServerSim;
        shapes.push(("server_sim topology", p, Sides::Both, "TOPOLOGY_APP_SIM"));
        shapes.push(("the client side only", plan(), Sides::Client, "both arms"));
        shapes.push(("the server side only", plan(), Sides::Server, "both arms"));
        let mut p = plan();
        p.host_pools[1].port = "c".into();
        shapes.push((
            "one interface for both pools",
            p,
            Sides::Both,
            "same interface",
        ));
        let mut p = plan();
        p.ports[1].interface_name.clear();
        shapes.push((
            "a port without an interface",
            p,
            Sides::Both,
            "names no interface",
        ));
        let mut p = plan();
        p.host_pools[1].dhcp4 = Some(crate::plan::Dhcp4 {});
        p.host_pools[1].ipv4_prefix.clear();
        shapes.push(("a DHCP server pool", p, Sides::Both, "dhcp4"));
        let mut p = plan();
        p.host_pools
            .push(slice("more", "c", HostRole::Client, "10.3.0.0/24"));
        p.mix.push(MixEntry {
            id: "other".into(),
            client_pool: "more".into(),
            server_pool: "servers".into(),
            ..MixEntry::default()
        });
        shapes.push(("two client pools", p, Sides::Both, "2 Client host pools"));
        let mut p = plan_v6();
        p.host_pools[1].ipv6_prefix.clear();
        p.host_pools[1].ipv4_prefix = "10.2.0.0/24".into();
        shapes.push(("two families", p, Sides::Both, "a lane carries one family"));
        let mut p = plan();
        p.host_pools[0].ipv6_prefix = "fd00:1::/64".into();
        shapes.push(("a pool with both prefixes", p, Sides::Both, "IPv4 alone"));
        let mut p = plan();
        p.host_pools[0].vlan = 7;
        shapes.push(("two VLANs", p, Sides::Both, "VLAN 7 and 0"));
        let mut p = plan();
        p.host_pools[1].os_profile = "beos".into();
        shapes.push(("an unknown OS profile", p, Sides::Both, "os_profile 'beos'"));
        shapes
    }

    #[test]
    fn an_unforced_agent_runs_every_refused_shape_on_the_kernel_backend_and_says_why() {
        let shapes = refused_shapes();
        assert!(shapes.len() >= 11);
        for (what, p, sides, cause) in shapes {
            let r = resolve_with_fallback(&p, sides, Some(BackendKind::AfXdp), true, &[])
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!(r.kind, BackendKind::Kernel, "{what}");
            let text = r.fallback.unwrap_or_else(|| panic!("{what}: no cause"));
            assert!(text.contains(cause), "{what}: {text}");
            // The cause is the refusal that a forced agent gets.
            let refusal = check_af_xdp(&p, sides).unwrap_err().to_string();
            assert_eq!(text, refusal, "{what}");
        }
    }

    #[test]
    fn a_forced_agent_refuses_every_refused_shape_with_the_cause() {
        for (what, p, sides, cause) in refused_shapes() {
            // A forced agent keeps the AF_XDP backend, and the check of
            // `prepare` refuses the plan.
            let r = resolve_with_fallback(&p, sides, Some(BackendKind::AfXdp), false, &[])
                .unwrap_or_else(|e| panic!("{what}: {e}"));
            assert_eq!((r.kind, r.fallback), (BackendKind::AfXdp, None), "{what}");
            let e = check_af_xdp(&p, sides).expect_err(what);
            assert!(e.to_string().contains(cause), "{what}: {e}");
        }
        // The standalone mode names the backend itself and never falls back,
        // whatever `fall_back` says.
        let mut p = plan();
        p.topology = Topology::ClientSim;
        let r = resolve_with_fallback(&p, Sides::Both, None, true, &[]).unwrap();
        assert_eq!((r.kind, r.fallback), (BackendKind::AfXdp, None));
    }

    #[test]
    fn a_plan_that_the_datapath_serves_does_not_fall_back() {
        for fall_back in [true, false] {
            let r = resolve_with_fallback(
                &plan(),
                Sides::Both,
                Some(BackendKind::AfXdp),
                fall_back,
                &[],
            )
            .unwrap();
            assert_eq!((r.kind, r.fallback), (BackendKind::AfXdp, None));
            let r = resolve_with_fallback(
                &plan_v6(),
                Sides::Both,
                Some(BackendKind::AfXdp),
                fall_back,
                &[],
            )
            .unwrap();
            assert_eq!(r.kind, BackendKind::AfXdp);
        }
        // An agent on the kernel backend has nothing to fall back from, and a
        // plan for another backend than the selected one is refused as before.
        let mut p = plan();
        p.topology = Topology::ClientSim;
        p.backend = Backend::Kernel;
        let r =
            resolve_with_fallback(&p, Sides::Both, Some(BackendKind::Kernel), true, &[]).unwrap();
        assert_eq!((r.kind, r.fallback), (BackendKind::Kernel, None));
        let e = resolve_with_fallback(&plan(), Sides::Both, Some(BackendKind::Kernel), true, &[]);
        assert!(matches!(
            e,
            Err(RunError::Backend(BackendError::Mismatch { .. }))
        ));
    }

    /// The modules of `profiles.yaml` that have an `excluded` mapping.
    fn modules_with_exclusions(yaml: &str) -> usize {
        yaml.lines()
            .filter(|l| l.starts_with("  excluded:"))
            .count()
    }

    #[test]
    fn the_exclusion_list_is_the_file_that_the_realism_run_reads() {
        let list = excluded().expect("the built in list parses");
        let names: Vec<&str> = list.iter().map(|x| x.scenario.as_str()).collect();
        assert_eq!(
            names,
            Vec::<&str>::new(),
            "the TRN-36 list is empty since bug #689; add an entry here with its reason when a scenario cannot run on AF_XDP"
        );
        assert!(list
            .iter()
            .all(|x| x.reason.len() > 40 && !x.reason.contains('\n')));
        // A key that the parser does not read would leave the list empty or
        // short, and the check would pass every scenario.
        let modules: BTreeSet<&str> = list
            .iter()
            .filter_map(|x| x.scenario.split('/').next())
            .collect();
        assert_eq!(modules.len(), modules_with_exclusions(REALISM_PROFILES));
        // The agent reads the file in the repository and not a copy of it.
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../fps-datapath/realism/profiles.yaml");
        let on_disk = std::fs::read_to_string(path).expect("profiles.yaml");
        assert_eq!(parse_excluded(&on_disk).unwrap(), list);
        // Every entry names a scenario that its module has, so a typo cannot
        // leave a scenario unguarded.
        for x in list {
            let (module, scenario) = x.scenario.split_once('/').unwrap();
            let file = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../modules")
                .join(module)
                .join("scenarios")
                .join(format!("{scenario}.yaml"));
            assert!(
                file.exists(),
                "{} has no file {}",
                x.scenario,
                file.display()
            );
        }
    }

    #[test]
    fn the_exclusion_list_reads_folded_text_and_anchors_and_refuses_other_shapes() {
        let list = parse_excluded(
            "# comment\nsmall: &s {sessions: 1}\nbig:\n  sessions: 2\n  excluded:\n    one: >-\n      first line\n      second line\n    two: a reason\nmore: *s\n",
        )
        .unwrap();
        assert_eq!(
            list,
            [
                Excluded {
                    scenario: "big/one".into(),
                    reason: "first line second line".into()
                },
                Excluded {
                    scenario: "big/two".into(),
                    reason: "a reason".into()
                },
            ]
        );
        assert!(parse_excluded("").is_err(), "an empty file is no mapping");
        assert!(parse_excluded("a: [").is_err());
        assert!(parse_excluded("m:\n  excluded: [x]\n").is_err());
        assert!(parse_excluded("m:\n  excluded:\n    x: {a: 1}\n").is_err());
    }

    #[test]
    fn a_mix_entry_of_the_exclusion_list_fails_the_check_with_its_reason() {
        // The list of the file is empty since bug #689, so the check runs
        // against a list that the parser reads from text.
        let list = parse_excluded(
            "strike:\n  excluded:\n    conn_churn: a reason that is long enough, reset before accept\n",
        )
        .unwrap();
        let mut p = plan();
        p.mix[0].id = "churn".into();
        p.mix[0].scenario = "strike/conn_churn".into();
        let e = check_against(&list, &p).unwrap_err();
        assert!(matches!(e, BackendError::Unsupported(_)), "{e:?}");
        let text = e.to_string();
        assert!(
            text.contains("mix entry churn runs scenario strike/conn_churn")
                && text.contains("reset before")
                && text.contains("TRN-36"),
            "{text}"
        );
        let mut other = plan();
        other.mix[0].scenario = "http1/conn_churn".into();
        check_against(&list, &other).unwrap();
        // Nothing is excluded in the built in list: the three scenarios that
        // bugs #688 and #689 took off it pass the check of a forced run.
        for scenario in [
            "strike/conn_churn",
            "http1/conn_churn",
            "strike/slowloris",
            "dns/tcp_fallback",
            "hls/vod_segments",
        ] {
            let mut p = plan();
            p.mix[0].scenario = scenario.into();
            check_af_xdp(&p, Sides::Both).unwrap();
        }
    }

    #[test]
    fn the_run_reports_each_port_of_the_plan_in_plan_order() {
        use fps_backend_afxdp::memory::frame_pair;
        let p = plan();
        // The kernel backend binds nothing, so no port has a mode.
        let kernel = StartedBackend::Kernel.run_ports(&p);
        assert_eq!(
            kernel,
            [
                RunPort {
                    name: "c".into(),
                    interface_name: "dpa".into(),
                    xdp_mode: XdpMode::Unspecified
                },
                RunPort {
                    name: "s".into(),
                    interface_name: "dpb".into(),
                    xdp_mode: XdpMode::Unspecified
                },
            ]
        );
        // The AF_XDP backend reports what each port bound in, by port name,
        // and a port of the plan that no pool uses has no mode.
        let (c, s) = frame_pair(64, 1600);
        let mut backend =
            start_on_queues(&p, Sides::Both, vec![(Box::new(c), Box::new(s))]).unwrap();
        backend.ports = vec![
            BoundPort {
                name: "s".into(),
                interface: "dpb".into(),
                role: HostRole::Server,
                attach: Attach::Native,
                queues: vec![BoundMode::ZeroCopy],
                lane_queues: vec![0],
                rx_only: Vec::new(),
                promiscuous: true,
            },
            BoundPort {
                name: "c".into(),
                interface: "dpa".into(),
                role: HostRole::Client,
                attach: Attach::Generic,
                queues: vec![BoundMode::Copy],
                lane_queues: vec![0],
                rx_only: Vec::new(),
                promiscuous: true,
            },
        ];
        let mut with_spare = plan();
        with_spare.ports.push(PortBinding {
            name: "spare".into(),
            interface_name: "dpc".into(),
            mtu: 0,
        });
        let started = StartedBackend::AfXdp(Box::new(backend));
        let modes: Vec<(String, XdpMode)> = started
            .run_ports(&with_spare)
            .into_iter()
            .map(|r| (r.name, r.xdp_mode))
            .collect();
        assert_eq!(
            modes,
            [
                ("c".to_owned(), XdpMode::Generic),
                ("s".to_owned(), XdpMode::ZeroCopy),
                ("spare".to_owned(), XdpMode::Unspecified),
            ]
        );
        let _ = started.stop();
    }

    // ---- AGT-32: the flags are measurement settings, and no flag is main ----

    /// The datapath settings of main before the flags: the two lines of the
    /// literal that `datapath_config` held.
    fn main_datapath_config(pools: &Pools, own: OwnConfig, seed: u64) -> DatapathConfig {
        let leasing = pools.client.pool.is_dhcp();
        let resolving = leasing
            || pools.client.pool.gateway().is_some()
            || pools.server.pool.gateway().is_some();
        let mut own = own;
        own.resolve_next_hop = resolving;
        DatapathConfig {
            own,
            neighbors: resolving.then(NeighborConfig::default),
            dhcp: leasing.then(|| DhcpSettings {
                config: DhcpConfig {
                    seed,
                    ..DhcpConfig::default()
                },
                ..DhcpSettings::default()
            }),
            ..DatapathConfig::default()
        }
    }

    fn pools_of(p: &Plan) -> (Pools, OwnConfig) {
        let l = layout(p, Sides::Both).unwrap();
        let pools = Pools {
            client: slice_of(l.client).unwrap(),
            server: slice_of(l.server).unwrap(),
            vlan: l.vlan,
        };
        (pools, own_config(&l).unwrap())
    }

    #[test]
    fn without_a_flag_the_settings_equal_those_of_main() {
        let tuning = Tuning::default();
        assert!(tuning.is_default());
        // The values of main, written out.
        assert_eq!(tuning.lane_spin_passes, 64);
        assert_eq!(tuning.lane_idle_sleep_us, 30);
        assert_eq!(tuning.lane_timer_slack_ns, 0);
        assert_eq!(tuning.tcp_backlog, 4096);
        assert_eq!(tuning.tcp_rto_ms, 200);
        assert_eq!(tuning.lanes, 0);

        let mut p = plan();
        p.host_pools[0].os_profile = "windows11".into();
        p.host_pools[1].os_profile = "macos14".into();
        for leasing in [false, true] {
            let mut p = p.clone();
            if leasing {
                p.host_pools[0].dhcp4 = Some(crate::plan::Dhcp4 {});
                p.host_pools[0].ipv4_prefix.clear();
            }
            let (pools, own) = pools_of(&p);
            let main = main_datapath_config(&pools, own.clone(), 7);
            let now = datapath_config(&pools, own, 7, &tuning);
            assert_eq!(now.own, main.own, "the stack settings");
            assert_eq!(
                format!("{now:?}"),
                format!("{main:?}"),
                "the datapath settings"
            );
            assert_eq!(now.own.backlog, 4096);
            assert_eq!(now.own.rto_us, 200_000);
            assert_eq!(now.own.min_rto_us, 200_000);
            assert_eq!(now.spin_passes, 64);
            assert_eq!(now.idle_sleep, Duration::from_micros(30));
            assert_eq!(now.lane_timer_slack_ns, 0);
        }

        // The lanes: no flag leaves the limit of main, and `start_on_queues`
        // is the call without a tuning.
        assert_eq!(AfXdpSettings::default().lanes, 0);
        assert_eq!(tuning.lane_limit(), usize::MAX);
        assert_eq!(AfXdpSettings::default().tuning, tuning);
        let p = plan();
        let queues = || -> Vec<(Box<dyn FrameIo>, Box<dyn FrameIo>)> {
            (0..2)
                .map(|_| {
                    let (c, s) = fps_backend_afxdp::memory::frame_pair(64, 1600);
                    (
                        Box::new(c) as Box<dyn FrameIo>,
                        Box::new(s) as Box<dyn FrameIo>,
                    )
                })
                .collect()
        };
        let a = start_on_queues(&p, Sides::Both, queues()).unwrap();
        let b =
            start_on_queues_tuned(&p, Sides::Both, queues(), RxOnly::default(), &tuning).unwrap();
        assert_eq!(a.lane_layout().lanes.len(), b.lane_layout().lanes.len());
        let _ = (a.stop(), b.stop());
    }

    #[test]
    fn each_flag_changes_its_one_field() {
        let (pools, own) = pools_of(&plan());
        let base = datapath_config(&pools, own.clone(), 7, &Tuning::default());
        let with = |f: &dyn Fn(&mut Tuning)| {
            let mut t = Tuning::default();
            f(&mut t);
            assert!(!t.is_default());
            datapath_config(&pools, own.clone(), 7, &t)
        };

        let c = with(&|t| t.lane_spin_passes = 128);
        assert_eq!(c.spin_passes, 128);
        let mut expect = base.clone();
        expect.spin_passes = 128;
        assert_eq!(format!("{c:?}"), format!("{expect:?}"));
        assert_eq!(c.own, base.own);

        let c = with(&|t| t.lane_idle_sleep_us = 500);
        assert_eq!(c.idle_sleep, Duration::from_micros(500));
        let mut expect = base.clone();
        expect.idle_sleep = Duration::from_micros(500);
        assert_eq!(format!("{c:?}"), format!("{expect:?}"));
        assert_eq!(c.own, base.own);

        let c = with(&|t| t.lane_timer_slack_ns = 1);
        assert_eq!(c.lane_timer_slack_ns, 1);
        let mut expect = base.clone();
        expect.lane_timer_slack_ns = 1;
        assert_eq!(format!("{c:?}"), format!("{expect:?}"));
        assert_eq!(c.own, base.own);

        let c = with(&|t| t.tcp_backlog = 16_384);
        let mut expect = base.own.clone();
        expect.backlog = 16_384;
        assert_eq!(c.own, expect);
        assert_eq!(format!("{c:?}"), format!("{base:?}"));

        let c = with(&|t| t.tcp_rto_ms = 1000);
        let mut expect = base.own.clone();
        expect.rto_us = 1_000_000;
        assert_eq!(c.own, expect, "only the initial timeout, min_rto_us stays");
        assert_eq!(c.own.min_rto_us, 200_000);
        assert_eq!(format!("{c:?}"), format!("{base:?}"));

        // The lanes flag moves the limit and nothing else.
        let t = Tuning {
            lanes: 3,
            ..Tuning::default()
        };
        assert!(!t.is_default());
        assert_eq!(t.lane_limit(), 3);
        assert_eq!(AfXdpSettings::from_tuning(&t).lanes, 3);
        let c = datapath_config(&pools, own, 7, &t);
        assert_eq!(c.own, base.own);
        assert_eq!(format!("{c:?}"), format!("{base:?}"));
    }

    #[test]
    fn the_lanes_flag_limits_the_lanes_of_a_datapath_on_queues() {
        use crate::plan::{HostRangePlan, WorkerPlan, WorkerRate};
        let mut p = plan();
        p.workers = (0..4u32)
            .map(|w| WorkerPlan {
                worker_id: w,
                hosts: vec![
                    HostRangePlan {
                        pool: "clients".into(),
                        offset: 2 * w,
                        count: 2,
                    },
                    HostRangePlan {
                        pool: "servers".into(),
                        offset: 2 * w,
                        count: 2,
                    },
                ],
                rates: vec![WorkerRate::default()],
                ..WorkerPlan::default()
            })
            .collect();
        let queues = || -> Vec<(Box<dyn FrameIo>, Box<dyn FrameIo>)> {
            (0..4)
                .map(|_| {
                    let (c, s) = fps_backend_afxdp::memory::frame_pair(64, 1600);
                    (
                        Box::new(c) as Box<dyn FrameIo>,
                        Box::new(s) as Box<dyn FrameIo>,
                    )
                })
                .collect()
        };
        let lanes_with = |lanes: usize| {
            let t = Tuning {
                lanes,
                ..Tuning::default()
            };
            let b =
                start_on_queues_tuned(&p, Sides::Both, queues(), RxOnly::default(), &t).unwrap();
            let n = b.lane_layout().lanes.len();
            let _ = b.stop();
            n
        };
        assert_eq!(lanes_with(0), 4, "no flag: one lane per worker");
        assert_eq!(lanes_with(2), 2);
        assert_eq!(lanes_with(1), 1);
        assert_eq!(
            lanes_with(9),
            4,
            "more than the queues give changes nothing"
        );
    }

    #[test]
    fn the_start_line_lists_the_values_in_force() {
        assert_eq!(
            Tuning::default().line(),
            "stack settings lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 0"
        );
        let t = Tuning {
            lane_spin_passes: 128,
            lanes: 6,
            ..Tuning::default()
        };
        assert_eq!(
            t.line(),
            "stack settings lane_spin_passes 128 lane_idle_sleep_us 30 lane_timer_slack_ns 0 tcp_backlog 4096 tcp_rto_ms 200 lanes 6 diagnostic 1"
        );
        let t = Tuning {
            lane_timer_slack_ns: 1,
            ..Tuning::default()
        };
        assert_eq!(
            t.line(),
            "stack settings lane_spin_passes 64 lane_idle_sleep_us 30 lane_timer_slack_ns 1 tcp_backlog 4096 tcp_rto_ms 200 lanes 0 diagnostic 1"
        );
    }
}
