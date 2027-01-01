// SPDX-License-Identifier: GPL-3.0-only
//! The standalone run mode, `fps-agent run --plan FILE --modules DIR`.
//!
//! The mode runs a plan without a controller. It reads the plan, loads and
//! checks the modules, starts the server workers and then the client
//! workers, and writes one counter snapshot per snapshot interval to its
//! output as a JSON line. Each line is the proto3 JSON mapping of an
//! aggregate `CounterSnapshot` of every side that the process runs. Every
//! scenario and transport series carries the `side` label (CON-08), so the
//! client and the server series of one session sit side by side and do not
//! add up. The last line carries `isFinal`.
//!
//! The client workers end when their schedules end and their sessions
//! close. A process with server workers only stops them when the load
//! phases end plus the linger time, which also holds for the plan of an agent
//! that only serves a test (CON-41): no stop command reaches this mode, so
//! `--linger` has to cover the slow sessions of the clients. Server workers then drain for
//! [`SERVER_RAMP_DOWN`]. The criteria of the plan decide the [`Outcome`], and
//! they count the client side, or the server side in a process that runs no
//! client workers, see [`crate::criteria`]. A plan with servers only judges no
//! criterion that counts the client side. Every error before or during the
//! run is a [`RunError`].

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use fps_interp::Side;
use fps_runtime::{
    Collector, RunReport, Runtime, RuntimeConfig, RuntimeError, RuntimeHandle, TlsProfiles,
};
use fps_sched::LoadProfile;
use fps_stats::{metric, SeriesValue, Snapshot, SnapshotMeta, StatsError, Timestamp};

use fps_backend_afxdp::BackendKind;

use crate::assemble::{assemble, load_profile, Sides};
use crate::backend::{self, AfXdpSettings, BackendError, StartedBackend, Tuning};
use crate::capabilities::DetectedPort;
use crate::control::{CaptureCell, Rates};
use crate::criteria::{evaluate_for, CriterionResult};
use crate::memory::{guard_workers, Guard, MemoryReport, MemorySetting};
use crate::modules::{self, ModuleError};
use crate::plan::{Plan, PlanError};
use crate::tls::{self, KeyTap};
use crate::trust::ModulePolicy;
use crate::udp::{UdpError, UdpHooks, UdpRuntime};

/// How long server workers let open sessions finish after the stop.
pub const SERVER_RAMP_DOWN: Duration = Duration::from_secs(2);

/// How long after the load phases an agent with servers only waits for the
/// stop command of the controller. The clients of other agents start up to
/// half a start lead later than it, and reset their sessions [`CLIENT_GRACE`]
/// after their own load end, so this covers both. A plan with a
/// `drainTimeout` of its own raises it, see [`servers_wait`].
pub const SERVERS_ONLY_LINGER: Duration = Duration::from_secs(35);

/// How long client sessions may stay open after the load phases end before
/// the agent aborts them, for a plan without a `drainTimeout`.
pub const CLIENT_GRACE: Duration = Duration::from_secs(30);

/// How much longer servers wait than the drain time of a plan, which covers
/// clients elsewhere that start a little later.
const SERVERS_MARGIN: Duration = Duration::from_secs(5);

/// Returns how long the client sessions of a plan with `drain` as its
/// `drainTimeout` may stay open after the load phases.
fn client_grace(drain: Option<Duration>) -> Duration {
    drain.unwrap_or(CLIENT_GRACE)
}

/// Returns how long after the load phases servers wait for the clients of
/// other agents: `set`, and at least [`SERVERS_MARGIN`] past the `drainTimeout`
/// of a plan that names one, so that they do not leave before a long drain
/// ends.
fn servers_wait(set: Duration, drain: Option<Duration>) -> Duration {
    drain.map_or(set, |d| set.max(d.saturating_add(SERVERS_MARGIN)))
}

/// The options of one run.
#[derive(Debug, Clone)]
pub struct RunOptions {
    /// The plan file.
    pub plan: PathBuf,
    /// The directory that holds one directory per module.
    pub modules: PathBuf,
    /// The sides that this process runs.
    pub sides: Sides,
    /// The interval between two snapshot lines.
    pub interval: Duration,
    /// How long a process with server workers only keeps them after the load
    /// phases end.
    pub linger: Duration,
    /// What the agent requires of the module signatures. The default asks for
    /// none.
    pub policy: ModulePolicy,
    /// A file that receives the TLS secrets of the run in the NSS key log
    /// format, so that a capture of the run can be decrypted. The default is
    /// none, and the secrets then stay in memory. The file is created with
    /// mode 0600.
    pub keylog: Option<PathBuf>,
    /// The memory guard, see [`crate::memory`]. The default derives the
    /// budget from the available memory.
    pub memory: MemorySetting,
    /// The lane and stack settings of the AF_XDP backend, which the flags of
    /// `fps-agent run` change for a measurement (AGT-32). The default is the
    /// settings of the agent before the flags existed. A value that is not the
    /// default on a run that does not use the AF_XDP backend is refused.
    pub tuning: Tuning,
}

impl RunOptions {
    /// Returns options with both sides, one second snapshots, and a five
    /// second linger.
    pub fn new(plan: PathBuf, modules: PathBuf) -> Self {
        Self {
            plan,
            modules,
            sides: Sides::Both,
            interval: Duration::from_secs(1),
            linger: Duration::from_secs(5),
            policy: ModulePolicy::default(),
            keylog: None,
            memory: MemorySetting::Auto,
            tuning: Tuning::default(),
        }
    }
}

/// The verdict of a run that completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Every criterion holds.
    Pass,
    /// At least one criterion fails.
    Fail,
}

/// Errors that end a run without a verdict.
#[derive(Debug, thiserror::Error)]
pub enum RunError {
    /// The plan file is unreadable or breaks a rule.
    #[error(transparent)]
    Plan(#[from] PlanError),
    /// A module or scenario failed its checks.
    #[error(transparent)]
    Module(#[from] ModuleError),
    /// The plan needs something that the standalone mode does not run.
    #[error("unimplemented: {0}")]
    Unimplemented(String),
    /// The host lacks an address or a route that the plan needs (AGT-40).
    #[error("{0}")]
    Host(String),
    /// A TCP worker failed.
    #[error("runtime")]
    Runtime(#[from] RuntimeError),
    /// A UDP worker failed.
    #[error("udp runtime")]
    Udp(#[from] UdpError),
    /// The transport backend of the run did not start, or the plan names
    /// another backend than the agent runs (AGT-24).
    #[error(transparent)]
    Backend(#[from] BackendError),
    /// A snapshot could not be merged or serialized.
    #[error("statistics")]
    Stats(#[from] StatsError),
    /// The output could not be written.
    #[error("write output")]
    Output(#[from] std::io::Error),
}

impl RunError {
    /// Returns a plan rule error.
    pub fn rule(message: String) -> Self {
        RunError::Plan(PlanError::Rule(message))
    }
}

/// What a finished run reports.
#[derive(Debug)]
pub struct RunSummary {
    /// The verdict.
    pub outcome: Outcome,
    /// The outcome of each criterion.
    pub criteria: Vec<CriterionResult>,
    /// The final client side totals, when the process ran client workers.
    pub client: Option<Snapshot>,
    /// The final server side totals, when the process ran server workers.
    pub server: Option<Snapshot>,
    /// The number of snapshot lines written, including the final one.
    pub lines: u64,
    /// What each lane of the datapath did, for a run on the AF_XDP backend,
    /// and nothing for the kernel backend.
    pub lanes: Vec<fps_datapath::LaneReport>,
    /// What the memory guard did, or `None` for a run without one.
    pub memory: Option<MemoryReport>,
}

/// The TCP and UDP workers of one side.
struct SideRun {
    tcp: Option<RuntimeHandle>,
    udp: Option<UdpRuntime>,
}

impl SideRun {
    fn start(
        seed: u64,
        interval: Duration,
        tcp: Vec<fps_runtime::WorkerConfig>,
        udp: Vec<fps_runtime::WorkerConfig>,
        hooks: UdpHooks,
        tcp_capture: CaptureCell,
        tls: Option<Arc<TlsProfiles>>,
    ) -> Result<Self, RunError> {
        let tcp = if tcp.is_empty() {
            None
        } else {
            let mut cfg = RuntimeConfig::new(seed, tcp);
            cfg.snapshot_interval = interval;
            cfg.capture = tcp_capture;
            cfg.tls = tls;
            Some(Runtime::start(cfg)?)
        };
        let udp = if udp.is_empty() {
            None
        } else {
            Some(UdpRuntime::start_with(seed, interval, udp, hooks)?)
        };
        Ok(Self { tcp, udp })
    }

    fn is_empty(&self) -> bool {
        self.tcp.is_none() && self.udp.is_none()
    }

    fn is_finished(&self) -> bool {
        self.tcp.as_ref().is_none_or(RuntimeHandle::is_finished)
            && self.udp.as_ref().is_none_or(UdpRuntime::is_finished)
    }

    fn stop(&self, ramp_down: Duration) {
        if let Some(t) = &self.tcp {
            t.stop(ramp_down);
        }
        if let Some(u) = &self.udp {
            u.stop(ramp_down);
        }
    }

    fn total(&mut self, side: Side) -> Result<Snapshot, StatsError> {
        let mut out = Snapshot::aggregate();
        if let Some(t) = &mut self.tcp {
            out.merge(&t.collect().total(side)?)?;
        }
        if let Some(u) = &mut self.udp {
            out.merge(&u.collect().total(side)?)?;
        }
        Ok(out)
    }

    /// Waits for every worker and returns the final totals of `side`, and the
    /// bounded passes of the closed loop workers (bug #867), if any ran.
    fn join(self, side: Side) -> Result<(Snapshot, Option<u64>), RunError> {
        let mut out = Snapshot::aggregate();
        let mut bounded = None;
        if let Some(t) = self.tcp {
            let RunReport { workers, collector } = t.join();
            for (_, r) in workers {
                if let Some(n) = r?.bounded_passes {
                    *bounded.get_or_insert(0) += n;
                }
            }
            out.merge(&collector.total(side)?)?;
        }
        if let Some(u) = self.udp {
            let (collector, workers): (Collector, _) = u.join();
            for (_, r) in workers {
                if let Some(n) = r? {
                    *bounded.get_or_insert(0) += n;
                }
            }
            out.merge(&collector.total(side)?)?;
        }
        Ok((out, bounded))
    }
}

/// Returns the side that the `side` label names for a side of the engine.
fn stats_side(side: Side) -> fps_stats::Side {
    match side {
        Side::Client => fps_stats::Side::Client,
        Side::Server => fps_stats::Side::Server,
    }
}

/// Merges the totals of the two sides into one snapshot. A side that the
/// process does not run has an empty total. The `side` label keeps the series
/// of the sides apart.
fn both_sides(client: &Snapshot, server: &Snapshot) -> Result<Snapshot, StatsError> {
    let mut out = Snapshot::aggregate();
    out.merge(client)?;
    out.merge(server)?;
    Ok(out)
}

/// A plan that passed its checks, with its modules loaded and its workers
/// assembled, which waits for [`Prepared::start`].
pub struct Prepared {
    plan: Plan,
    backend: BackendKind,
    /// Why the run starts the kernel backend and not the AF_XDP backend that
    /// the agent selected, see [`backend::resolve_with_fallback`].
    fallback: Option<String>,
    sides: Sides,
    assembly: crate::assemble::Assembly,
    profile: LoadProfile,
    reports: Side,
    notes: Vec<String>,
    warnings: Vec<String>,
    summary: String,
    tls: Option<Arc<TlsProfiles>>,
    memory: MemorySetting,
    tuning: Tuning,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("plan_id", &self.plan.plan_id)
            .field("summary", &self.summary)
            .finish_non_exhaustive()
    }
}

/// Checks `plan`, loads its modules from `modules_dir` under `policy`, and
/// assembles the workers of `sides`. The TLS profiles of the run send their
/// secrets nowhere, see [`prepare_with`].
pub fn prepare(
    plan: Plan,
    modules_dir: &Path,
    sides: Sides,
    policy: &ModulePolicy,
) -> Result<Prepared, RunError> {
    prepare_with(plan, modules_dir, sides, policy, &KeyTap::new())
}

/// Like [`prepare`], and the TLS profiles of the run send their secrets to
/// `keys`. The plan names the backend (the standalone mode), see
/// [`prepare_on`].
pub fn prepare_with(
    plan: Plan,
    modules_dir: &Path,
    sides: Sides,
    policy: &ModulePolicy,
    keys: &KeyTap,
) -> Result<Prepared, RunError> {
    prepare_on(plan, modules_dir, sides, policy, keys, None)
}

/// Like [`prepare_with`], and `selected` is the backend that the agent
/// selected at boot (AGT-24), or `None` in the standalone mode. The run starts
/// the selected backend and not the one that the plan names, and a plan that
/// names another one is refused, see [`backend::resolve`].
///
/// The TLS profiles that the scenarios name send the secrets of their
/// handshakes to `keys`, which a capture that exports TLS keys reads. A
/// scenario whose `tls_upgrade` names a profile that the agent does not
/// provide refuses the plan here, see [`tls::scan`].
pub fn prepare_on(
    plan: Plan,
    modules_dir: &Path,
    sides: Sides,
    policy: &ModulePolicy,
    keys: &KeyTap,
    selected: Option<BackendKind>,
) -> Result<Prepared, RunError> {
    prepare_selected(plan, modules_dir, sides, policy, keys, selected, false, &[])
}

/// Like [`prepare_on`], and `fall_back` says whether the backend of the agent
/// was selected by the rules and not forced by the operator (AGT-29). Such an
/// agent runs a plan that the AF_XDP datapath refuses on the kernel backend
/// and keeps the cause in [`Prepared::fallback`], where a forced agent, and
/// [`prepare_on`], refuse the plan with the cause. See
/// [`backend::resolve_with_fallback`].
///
/// `ports` are the ports of the host as they are now, which an agent that
/// selected AF_XDP compares with the ports of the plan
/// ([`backend::check_ports`]).
#[allow(clippy::too_many_arguments)]
pub fn prepare_selected(
    plan: Plan,
    modules_dir: &Path,
    sides: Sides,
    policy: &ModulePolicy,
    keys: &KeyTap,
    selected: Option<BackendKind>,
    fall_back: bool,
    ports: &[DetectedPort],
) -> Result<Prepared, RunError> {
    plan.check()?;
    let backend::Resolution {
        kind: backend,
        fallback,
    } = backend::resolve_with_fallback(&plan, sides, selected, fall_back, ports)?;
    if backend == BackendKind::Kernel {
        backend::check_kernel_dhcp(&plan, fallback.as_deref())?;
    }
    // A kernel session holds a descriptor; a limit of the host must be an error
    // with numbers and not a ceiling that fails every further connect (bug 839).
    crate::fdlimit::ensure(&plan, sides, backend)?;
    let loaded = modules::load(&plan, modules_dir, policy)?;
    // With the parameters of each entry, because they can name other sites.
    let mut mix = Vec::with_capacity(plan.mix.len());
    for e in &plan.mix {
        if let Some(s) = loaded.scenarios.get(&e.scenario) {
            let s = modules::with_params(&e.id, s, &e.params)?;
            mix.push((e.scenario.as_str(), s));
        }
    }
    let needs = tls::scan(mix.iter().map(|(name, s)| (*name, s)))?;
    drop(mix);
    let assembly = assemble(&plan, &loaded, sides, backend)?;
    let profile = load_profile(&plan)?;
    // The run seed and not the seed of the agent: the client and the server of
    // a session may run on different agents and must share the authority.
    let tls = tls::build(plan.seed, &needs, keys)?;
    let reports = if assembly.has_clients() {
        Side::Client
    } else {
        Side::Server
    };
    let summary = format!(
        "plan {} with {} tcp and {} udp client workers and {} tcp and {} udp server workers, native functions [{}], load {:?}",
        plan.plan_id,
        assembly.tcp_clients.len(),
        assembly.udp_clients.len(),
        assembly.tcp_servers.len(),
        assembly.udp_servers.len(),
        loaded.functions.modules().join(", "),
        plan.load_duration()
    );
    Ok(Prepared {
        plan,
        backend,
        fallback,
        sides,
        assembly,
        profile,
        reports,
        notes: loaded.notes,
        warnings: loaded.warnings,
        summary,
        tls,
        memory: MemorySetting::default(),
        tuning: Tuning::default(),
    })
}

impl Prepared {
    /// Sets the memory guard of the run, which defaults to the budget that the
    /// available memory gives (bug 754).
    pub fn set_memory(&mut self, memory: MemorySetting) {
        self.memory = memory;
    }

    /// Sets the lane and stack settings of the AF_XDP backend, which default
    /// to the values of the agent before the flags of AGT-32.
    pub fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    /// Returns the lane and stack settings of the run.
    pub fn tuning(&self) -> &Tuning {
        &self.tuning
    }

    /// Returns the plan.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Returns the warnings of module loading: the modules that the agent
    /// accepted without a valid signature, and the missing trust store.
    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    /// Returns the notes of module loading, such as a module that runs
    /// without native functions.
    pub fn notes(&self) -> &[String] {
        &self.notes
    }

    /// Returns one line that describes the workers and the load.
    pub fn summary(&self) -> &str {
        &self.summary
    }

    /// Starts the server workers and then the client workers, which take
    /// cumulative snapshots every `interval`.
    pub fn start(self, interval: Duration) -> Result<Active, RunError> {
        self.start_with(interval, CaptureCell::new())
    }

    /// Like [`Prepared::start`], and the TCP and UDP workers tap the sessions
    /// that begin while `capture` holds a capture.
    pub fn start_with(self, interval: Duration, capture: CaptureCell) -> Result<Active, RunError> {
        let started = self.start_backend()?;
        self.start_on(started, interval, capture)
    }

    /// Returns the backend that the run starts, which is the backend that the
    /// agent selected or the one that the standalone plan named, and the
    /// kernel backend when [`Prepared::fallback`] holds a cause.
    pub fn backend(&self) -> BackendKind {
        self.backend
    }

    /// Returns the failure logs of the mix entries, which the workers fill
    /// while the run lasts and which outlive it.
    pub fn failures(&self) -> &[crate::assemble::EntryFailures] {
        &self.assembly.failures
    }

    /// Returns why the run starts the kernel backend although the agent
    /// selected AF_XDP: the cause that the datapath refused the plan (AGT-29).
    /// It is `None` for every other run.
    pub fn fallback(&self) -> Option<&str> {
        self.fallback.as_deref()
    }

    /// Starts the transport backend of the run (AGT-24). The kernel backend
    /// needs nothing. The AF_XDP backend opens the queues of the plan ports
    /// and starts the datapath on them, and the result holds the mode that
    /// each socket bound in, which [`StartedBackend::report`] writes into the
    /// `xdp_driver_mode` of a [`crate::proto::Capabilities`]. The run logs one
    /// line per bound port.
    ///
    /// # Errors
    ///
    /// Returns [`RunError::Backend`] when a queue does not bind or the
    /// datapath does not start.
    pub fn start_backend(&self) -> Result<StartedBackend, RunError> {
        let started = backend::start(
            self.backend,
            &self.plan,
            self.sides,
            &AfXdpSettings::from_tuning(&self.tuning),
        )?;
        for port in started.ports() {
            tracing::info!(
                plan_id = %self.plan.plan_id,
                backend = started.kind().name(),
                port = %port.name,
                interface = %port.interface,
                xdp_driver_mode = port.xdp_mode().proto_name(),
                "bound the AF_XDP queues of a port"
            );
        }
        for (k, lane) in started.lane_specs().iter().enumerate() {
            tracing::info!(
                plan_id = %self.plan.plan_id,
                lane = k,
                workers = ?lane.workers,
                client_hosts = %format!("{}+{}", lane.client.offset, lane.client.count),
                server_hosts = %format!("{}+{}", lane.server.offset, lane.server.count),
                "started a datapath lane"
            );
        }
        Ok(started)
    }

    /// Like [`Prepared::start_with`], on a backend that [`Prepared::start_backend`]
    /// started.
    ///
    /// On the kernel backend the workers open kernel sockets. On the AF_XDP
    /// backend every worker, TCP and UDP, gets the datapath as its
    /// [`fps_runtime::transport::Transport`] (AGT-25), so the sessions of the
    /// run go through the queues of the plan ports. The returned [`Active`]
    /// owns the backend and stops it in [`Active::finish`], after the workers
    /// ended. When the workers do not start, the backend stops before the
    /// error returns, and the queues are released.
    ///
    /// # Errors
    ///
    /// Returns the [`RunError`] of the worker that did not start.
    pub fn start_on(
        self,
        started: StartedBackend,
        interval: Duration,
        capture: CaptureCell,
    ) -> Result<Active, RunError> {
        let Prepared {
            plan,
            mut assembly,
            profile,
            reports,
            tls,
            backend: backend_kind,
            sides,
            memory,
            ..
        } = self;
        if let StartedBackend::AfXdp(af_xdp) = &started {
            let hub = af_xdp.transport();
            if let Err(e) = hub.prelisten_tcp(&assembly.spawned_tcp_ports) {
                let _ = started.stop();
                return Err(RunError::rule(format!(
                    "the datapath cannot listen on the ports of the spawned flows: {e}"
                )));
            }
            let transport: Arc<dyn fps_runtime::transport::Transport> = Arc::new(hub);
            for worker in assembly
                .tcp_servers
                .iter_mut()
                .chain(&mut assembly.udp_servers)
                .chain(&mut assembly.tcp_clients)
                .chain(&mut assembly.udp_clients)
            {
                worker.transport = Some(Arc::clone(&transport));
            }
        }
        let guard = memory.build(backend_kind, sides);
        if let Some(g) = &guard {
            guard_workers(
                assembly
                    .tcp_servers
                    .iter_mut()
                    .chain(&mut assembly.tcp_clients)
                    .collect(),
                g,
                sides,
            );
        }
        // A client session holds both directions of its conversation, so a
        // process that runs clients taps those and not its server sessions.
        let tap_servers = !assembly.has_clients();
        // A process with clients and servers would record each connection
        // twice, so its server runtime gets a cell that stays empty.
        let server_cell = if tap_servers {
            capture.clone()
        } else {
            CaptureCell::new()
        };
        let client_cell = capture.clone();
        let hooks = UdpHooks {
            capture,
            tap_servers,
        };
        let servers = SideRun::start(
            plan.agent_seed(),
            interval,
            assembly.tcp_servers,
            assembly.udp_servers,
            hooks.clone(),
            server_cell,
            tls.clone(),
        );
        let servers = match servers {
            Ok(s) => s,
            Err(e) => {
                let _ = started.stop();
                return Err(e);
            }
        };
        let clients = match SideRun::start(
            plan.agent_seed(),
            interval,
            assembly.tcp_clients,
            assembly.udp_clients,
            hooks,
            client_cell,
            tls,
        ) {
            Ok(c) => c,
            Err(e) => {
                servers.stop(Duration::ZERO);
                let _ = servers.join(Side::Server);
                let _ = started.stop();
                return Err(e);
            }
        };
        Ok(Active {
            plan,
            profile,
            reports,
            backend: Some(started),
            servers,
            clients,
            start: Instant::now(),
            interval,
            remote: RemoteClients::new(Instant::now()),
            baseline: None,
            reset: false,
            guard,
        })
    }
}

/// How often an agent of both directions reads the sessions of its servers.
const REMOTE_CHECK: Duration = Duration::from_millis(200);

/// What an agent knows about the clients of other agents on its servers, when
/// it also runs clients of its own ([`Plan::serves_remote`]).
struct RemoteClients {
    /// The longest wait after the load phases.
    bound: Duration,
    /// The server sessions that had arrived at the last read.
    arrived: u64,
    /// The last read that found an open or a new server session.
    busy: Instant,
    /// The last read.
    read: Option<Instant>,
}

impl RemoteClients {
    fn new(start: Instant) -> Self {
        Self {
            bound: SERVERS_ONLY_LINGER,
            arrived: 0,
            busy: start,
            read: None,
        }
    }

    /// Records one read of the server sessions.
    fn record(&mut self, now: Instant, open: f64, arrived: u64) {
        if open > 0.0 || arrived != self.arrived {
            self.busy = now;
        }
        self.arrived = arrived;
        self.read = Some(now);
    }
}

/// A started plan.
///
/// The caller samples it with [`Active::sample`], asks [`Active::is_done`]
/// whether the load ended, and calls [`Active::finish`] once to collect the
/// final totals. [`Active::stop`] ends the run early.
pub struct Active {
    plan: Plan,
    profile: LoadProfile,
    reports: Side,
    /// The backend of the run, which [`Active::finish`] stops after the
    /// workers ended.
    backend: Option<StartedBackend>,
    servers: SideRun,
    clients: SideRun,
    start: Instant,
    interval: Duration,
    remote: RemoteClients,
    baseline: Option<Snapshot>,
    reset: bool,
    guard: Option<Arc<Guard>>,
}

impl Active {
    /// A handle on the counters of the datapath, when the run uses the
    /// AF_XDP backend (TRN-41).
    #[must_use]
    pub fn monitor(&self) -> Option<fps_datapath::Monitor> {
        match self.backend.as_ref()? {
            StartedBackend::AfXdp(b) => Some(b.datapath().monitor()),
            StartedBackend::Kernel => None,
        }
    }

    /// The transport of the hub, when the run uses the AF_XDP backend, for the
    /// hub figures of the `stack second` line (AGT-32).
    #[must_use]
    pub fn hub(&self) -> Option<crate::transport::DatapathTransport> {
        match self.backend.as_ref()? {
            StartedBackend::AfXdp(b) => Some(b.transport()),
            StartedBackend::Kernel => None,
        }
    }
}

impl std::fmt::Debug for Active {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Active")
            .field("plan_id", &self.plan.plan_id)
            .field("elapsed", &self.start.elapsed())
            .finish_non_exhaustive()
    }
}

/// The totals of a finished run.
#[derive(Debug)]
pub struct Finished {
    /// The final totals of every side that the process ran, in one snapshot
    /// whose series carry the `side` label.
    pub shown: Snapshot,
    /// The side that the criteria count by default, which is the client side
    /// unless the process ran no client workers.
    pub criteria_side: fps_stats::Side,
    /// The final client side totals, when the process ran client workers.
    pub client: Option<Snapshot>,
    /// The final server side totals, when the process ran server workers.
    pub server: Option<Snapshot>,
    /// The totals of every side at the end of the warmup.
    pub baseline: Option<Snapshot>,
    /// The time from the start to the end of the run.
    pub elapsed: Duration,
    /// What each lane of the datapath did, for a run on the AF_XDP backend,
    /// and nothing for the kernel backend.
    pub lanes: Vec<fps_datapath::LaneReport>,
    /// What the memory guard did, or `None` for a run without one.
    pub memory: Option<MemoryReport>,
    /// The passes of the closed loop workers that hit the bound of the starts
    /// of one pass (bugs #867 and #911), or `None` when no client worker ran a
    /// closed loop.
    pub bounded_passes: Option<u64>,
}

impl Active {
    /// Returns the plan.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// Returns what the memory guard did so far, or `None` for a run without
    /// one.
    pub fn memory(&self) -> Option<MemoryReport> {
        self.guard.as_ref().map(|g| g.report())
    }

    /// Returns the rate registries of the client workers, which
    /// `UpdateRates` drives. A mix entry that no client worker of this process
    /// serves is not in them.
    pub fn rates(&self) -> Rates {
        Rates::new(
            self.clients.tcp.as_ref().map(RuntimeHandle::rate_control),
            self.clients.udp.as_ref().map(UdpRuntime::rate_control),
            self.plan.mix.iter().map(|e| e.id.clone()).collect(),
        )
    }

    /// Returns the time since the start.
    pub fn elapsed(&self) -> Duration {
        self.start.elapsed()
    }

    /// Returns the name of the load phase at `elapsed`, or an empty string
    /// after the last phase.
    pub fn phase_at(&self, elapsed: Duration) -> String {
        self.profile
            .phase_at(elapsed.as_secs_f64())
            .map(|p| p.name.clone())
            .unwrap_or_default()
    }

    /// Returns true when the run ended on its own. Client workers end when
    /// their schedules end and their sessions close. A process with server
    /// workers only ends `linger` after the load phases.
    ///
    /// A plan of both directions ([`Plan::serves_remote`]) also serves clients
    /// that may still hold sessions when its own have ended. It ends when its
    /// clients ended, the load phases ended, and its servers have had no open
    /// session for `linger`, and at the latest [`SERVERS_ONLY_LINGER`] after
    /// the load phases, see [`Active::set_remote_bound`].
    pub fn is_done(&mut self, linger: Duration) -> bool {
        let drain = self.plan.drain_timeout;
        if self.clients.is_empty() {
            return self.start.elapsed() >= self.plan.load_duration() + servers_wait(linger, drain);
        }
        if !self.plan.serves_remote() {
            return self.clients.is_finished();
        }
        // Read while the own clients run too, so that the quiet time is known
        // when they end.
        self.read_servers();
        let elapsed = self.start.elapsed();
        let load = self.plan.load_duration();
        if !self.clients.is_finished() || elapsed < load {
            return false;
        }
        // The workers publish their counters once an interval, so a shorter
        // quiet time says nothing.
        let quiet = linger.max(self.interval.saturating_mul(2));
        elapsed >= load + servers_wait(self.remote.bound, drain)
            || self.remote.busy.elapsed() >= quiet
    }

    /// Sets the longest wait after the load phases of a plan of both
    /// directions, [`SERVERS_ONLY_LINGER`] by default.
    pub fn set_remote_bound(&mut self, bound: Duration) {
        self.remote.bound = bound;
    }

    /// Reads the open and the arrived sessions of the servers.
    fn read_servers(&mut self) {
        let now = Instant::now();
        if self
            .remote
            .read
            .is_some_and(|t| now.duration_since(t) < REMOTE_CHECK)
        {
            return;
        }
        // A read that fails counts as busy, and the bound still ends the run.
        let (open, arrived) = match self.servers.total(Side::Server) {
            Ok(s) => (
                s.iter()
                    .filter(|(k, _)| k.metric() == metric::SESSIONS_CONCURRENT)
                    .map(|(_, v)| match v {
                        SeriesValue::Gauge(g) => *g,
                        _ => 0.0,
                    })
                    .sum(),
                s.counter_total(metric::SESSIONS_ATTEMPTED),
            ),
            Err(_) => (1.0, self.remote.arrived),
        };
        self.remote.record(now, open, arrived);
    }

    /// Returns true when every client worker ended, which is at once for a
    /// process without client workers.
    pub fn clients_finished(&self) -> bool {
        self.clients.is_finished()
    }

    /// Resets client sessions that stay open for the `drainTimeout` of the
    /// plan, or [`CLIENT_GRACE`], after the load phases, and returns a message
    /// the first time it does.
    pub fn enforce_grace(&mut self) -> Option<String> {
        let grace = client_grace(self.plan.drain_timeout);
        if self.clients.is_empty()
            || self.reset
            || self.start.elapsed() < self.plan.load_duration() + grace
        {
            return None;
        }
        self.clients.stop(Duration::ZERO);
        self.reset = true;
        Some(format!(
            "client sessions still open {grace:?} after the load phases, resetting them"
        ))
    }

    /// Returns the cumulative totals of every side that the process runs, in
    /// one snapshot, and records the warmup baseline once the warmup has
    /// passed.
    pub fn sample(&mut self) -> Result<Snapshot, RunError> {
        let elapsed = self.start.elapsed();
        let c = self.clients.total(Side::Client)?;
        let s = self.servers.total(Side::Server)?;
        let mut both = both_sides(&c, &s)?;
        both.merge(&Guard::counters(self.guard.as_deref())?)?;
        if self.baseline.is_none() && !self.plan.warmup.is_zero() && elapsed >= self.plan.warmup {
            self.baseline = Some(both.clone());
        }
        Ok(both)
    }

    /// Returns the side that the criteria count by default.
    pub fn criteria_side(&self) -> fps_stats::Side {
        stats_side(self.reports)
    }

    /// Stops new client sessions and lets open sessions finish within
    /// `ramp_down`. [`Active::finish`] then stops the servers.
    pub fn stop(&self, ramp_down: Duration) {
        self.clients.stop(ramp_down);
        if ramp_down.is_zero() {
            self.servers.stop(Duration::ZERO);
        }
    }

    /// Waits for the client workers, stops the server workers with
    /// `server_ramp_down`, waits for them, and returns the final totals.
    pub fn finish(self, server_ramp_down: Duration) -> Result<Finished, RunError> {
        let Active {
            reports,
            backend,
            servers,
            clients,
            start,
            baseline,
            guard,
            ..
        } = self;
        let has_clients = !clients.is_empty();
        let has_servers = !servers.is_empty();
        let client_total = clients.join(Side::Client);
        servers.stop(server_ramp_down);
        let server_total = servers.join(Side::Server).map(|(total, _)| total);
        // The workers ended, so no session is left on the datapath.
        let lanes = backend.map(StartedBackend::stop).unwrap_or_default();
        for (n, lane) in lanes.iter().enumerate() {
            if lane.panicked {
                tracing::error!(lane = n, "a lane of the datapath panicked during the run");
            }
        }
        let ((client_total, bounded_passes), server_total) = (client_total?, server_total?);
        let mut shown = both_sides(&client_total, &server_total)?;
        shown.merge(&Guard::counters(guard.as_deref())?)?;
        Ok(Finished {
            shown,
            criteria_side: stats_side(reports),
            client: has_clients.then_some(client_total),
            server: has_servers.then_some(server_total),
            baseline,
            elapsed: start.elapsed(),
            lanes,
            memory: guard.map(|g| g.report()),
            bounded_passes,
        })
    }

    /// Resets every session at once and waits for every worker, for an
    /// error path that discards the totals.
    pub fn abort(self) {
        self.stop(Duration::ZERO);
        let _ = self.finish(Duration::ZERO);
    }
}

/// Writes snapshot lines with increasing sequence numbers.
struct Printer<'a> {
    out: &'a mut dyn Write,
    plan_id: String,
    sequence: u64,
}

impl Printer<'_> {
    fn line(&mut self, snap: &Snapshot, phase: String, is_final: bool) -> Result<(), RunError> {
        self.sequence += 1;
        let meta = SnapshotMeta {
            plan_id: self.plan_id.clone(),
            sequence: self.sequence,
            time: Timestamp::from_system_time(SystemTime::now()),
            phase,
            is_final,
        };
        let text = snap.to_proto_json_string(&meta)?;
        writeln!(self.out, "{text}")?;
        self.out.flush()?;
        Ok(())
    }
}

/// Runs the plan of `opts`, writes snapshot lines to `out` and operator
/// messages to `log`, and returns the summary.
pub fn run(
    opts: &RunOptions,
    out: &mut dyn Write,
    log: &mut dyn Write,
) -> Result<RunSummary, RunError> {
    run_with_backend(opts, out, log, Prepared::start_backend)
}

/// As [`run`], and `start` starts the backend of the prepared run. A test
/// passes the datapath on in memory ports here
/// ([`crate::backend::start_on_queues_tuned`]), which makes the whole loop of
/// the command, with its `stack second` lines, run without root.
pub fn run_with_backend(
    opts: &RunOptions,
    out: &mut dyn Write,
    log: &mut dyn Write,
    start: impl FnOnce(&Prepared) -> Result<StartedBackend, RunError>,
) -> Result<RunSummary, RunError> {
    let plan = Plan::load(&opts.plan)?;
    // The file exists before the run starts, so that a path that cannot be
    // written ends the command before any load.
    let mut keylog = match &opts.keylog {
        Some(path) => Some((create_private(path)?, path)),
        None => None,
    };
    let keys = KeyTap::new();
    if keylog.is_some() {
        keys.begin();
    }
    let mut prepared = prepare_with(plan, &opts.modules, opts.sides, &opts.policy, &keys)?;
    prepared.set_memory(opts.memory);
    if !opts.tuning.is_default() && prepared.backend() != BackendKind::AfXdp {
        return Err(RunError::rule(
            "the lane and stack flags (--lane-spin-passes, --lane-idle-sleep-us, --tcp-backlog, \
             --tcp-rto-ms, --lanes) apply to the AF_XDP backend, and this run uses the kernel backend"
                .to_owned(),
        ));
    }
    // After the flags: a wrong command line is refused before the host is
    // looked at.
    if prepared.backend() == BackendKind::Kernel {
        crate::hostcheck::check(prepared.plan(), opts.sides)?;
    }
    prepared.set_tuning(opts.tuning.clone());
    for warning in prepared.warnings() {
        writeln!(log, "fps-agent: warning: {warning}")?;
    }
    for note in prepared.notes() {
        writeln!(log, "fps-agent: {note}")?;
    }
    writeln!(log, "fps-agent: {}", prepared.summary())?;
    // An agent with servers only has no number of the client side, so it
    // judges no criterion that counts that side (AGT-39). The agent of the
    // clients does.
    let mut criteria_plan = prepared.plan().criteria.clone();
    let mut skipped = Vec::new();
    if prepared.plan().serves_only() {
        let (other, own) = criteria_plan
            .into_iter()
            .partition(crate::criteria::counts_client);
        (skipped, criteria_plan) = (other, own);
    }
    if prepared.backend() == BackendKind::AfXdp {
        // The values in force, as `k v` pairs.
        writeln!(log, "fps-agent: {}", prepared.tuning().line())?;
    }
    let failures = prepared.failures().to_vec();
    let started = start(&prepared)?;
    for port in started.ports() {
        writeln!(log, "fps-agent: backend af_xdp bound {port}")?;
    }
    let mut active = prepared.start_on(started, opts.interval, CaptureCell::new())?;
    if let Some(m) = active.memory() {
        writeln!(log, "fps-agent: {}", m.start_line())?;
        if let Some(w) = m.unstarted_line() {
            writeln!(log, "fps-agent: warning: {w}")?;
        }
    }
    let mut printer = Printer {
        out,
        plan_id: active.plan().plan_id.clone(),
        sequence: 0,
    };
    let mut next = Instant::now() + opts.interval;
    // TRN-41: one `stack second` line a second on the AF_XDP backend.
    let monitor = active.monitor();
    let hub = active.hub();
    let mut next_stack = Instant::now();
    let result = (|| -> Result<(), RunError> {
        loop {
            if active.is_done(opts.linger) {
                return Ok(());
            }
            if let Some(message) = active.enforce_grace() {
                writeln!(log, "fps-agent: {message}")?;
            }
            let now = Instant::now();
            // AGT-32: a line for every second, whatever the snapshot interval.
            if let (Some(m), Some(h)) = (&monitor, &hub) {
                if now >= next_stack {
                    next_stack = next_stack_after(next_stack, now);
                    writeln!(log, "{}", stack_second(active.elapsed(), m, h))?;
                }
            }
            if now < next {
                std::thread::sleep((next - now).min(Duration::from_millis(50)));
                continue;
            }
            next += opts.interval;
            let elapsed = active.elapsed();
            let shown = active.sample()?;
            printer.line(&shown, active.phase_at(elapsed), false)?;
        }
    })();
    if let Err(e) = result {
        active.abort();
        return Err(e);
    }
    let phase_end = active.phase_at(active.elapsed());
    let finished = active.finish(SERVER_RAMP_DOWN)?;
    if let Some((file, path)) = keylog.as_mut() {
        let lines = keys.end();
        file.write_all(lines.text.as_bytes())?;
        file.flush()?;
        writeln!(
            log,
            "fps-agent: wrote {} bytes of TLS secrets to {}{}",
            lines.text.len(),
            path.display(),
            if lines.truncated { " (truncated)" } else { "" }
        )?;
    }
    printer.line(&finished.shown, phase_end, true)?;
    let lines = printer.sequence;

    let criteria = evaluate_for(
        &criteria_plan,
        &finished.shown,
        finished.baseline.as_ref(),
        finished.criteria_side,
    )?;
    for side in [("client", &finished.client), ("server", &finished.server)] {
        if let (name, Some(total)) = side {
            writeln!(
                log,
                "fps-agent: {} sessions attempted {} succeeded {} failed {}",
                name,
                total.counter_total(metric::SESSIONS_ATTEMPTED),
                total.counter_total(metric::SESSIONS_SUCCEEDED),
                total.counter_total(metric::SESSIONS_FAILED)
            )?;
        }
    }
    for s in crate::assemble::failure_samples(&failures) {
        writeln!(
            log,
            "fps-agent: {} of the first failures of {}: flow {} {} {}: {}: {}",
            s.sample.count,
            s.scenario,
            s.sample.flow,
            s.sample.side.as_str(),
            s.sample.action,
            s.sample.reason.as_str(),
            s.sample.detail
        )?;
    }
    for c in &skipped {
        writeln!(
            log,
            "fps-agent: criterion {} {} {} not evaluated: it counts the client side, and this \
             agent runs servers only",
            c.metric,
            c.op.symbol(),
            c.value
        )?;
    }
    for c in &criteria {
        writeln!(
            log,
            "fps-agent: criterion {} {} {} measured {} {}",
            c.metric,
            c.op.symbol(),
            c.threshold,
            c.value,
            if c.holds { "holds" } else { "fails" }
        )?;
    }
    for (n, lane) in finished.lanes.iter().enumerate() {
        let s = &lane.stats;
        writeln!(
            log,
            "fps-agent: datapath lane {n} tcp frames {} udp datagrams sent {} delivered {} accepted {} \
             handoff_out {} handoff_in {} handoff_dropped {} unowned {} rx_only_frames {} \
             ring_high_water {} dropped_owner_idle {} drop_owner_age_max_us {} \
             kernel_rx_dropped {} kernel_rx_ring_full {} kernel_rx_fill_empty {}{}",
            s.client.tcp + s.server.tcp,
            s.udp_client.tx_datagrams + s.udp_server.tx_datagrams,
            s.udp_client.rx_delivered + s.udp_server.rx_delivered,
            s.udp_client.rx_accepted + s.udp_server.rx_accepted,
            s.handoff_client.handoff_out + s.handoff_server.handoff_out,
            s.handoff_client.handoff_in + s.handoff_server.handoff_in,
            s.handoff_client.handoff_dropped + s.handoff_server.handoff_dropped,
            s.handoff_client.unowned + s.handoff_server.unowned,
            s.handoff_client.rx_only_frames + s.handoff_server.rx_only_frames,
            [&s.handoff_client, &s.handoff_server]
                .iter()
                .flat_map(|h| h.ring_high_water.iter().map(|(_, n)| *n))
                .max()
                .unwrap_or(0),
            s.handoff_client.dropped_owner_idle + s.handoff_server.dropped_owner_idle,
            s.handoff_client
                .drop_owner_age_max_us
                .max(s.handoff_server.drop_owner_age_max_us),
            kernel_sum(s, |k| k.rx_dropped),
            kernel_sum(s, |k| k.rx_ring_full),
            kernel_sum(s, |k| k.rx_fill_ring_empty_descs),
            if lane.panicked { " panicked" } else { "" }
        )?;
        // TRN-41: what the lane thread and the two hosts of its stack did.
        let (l, c, v) = (&s.lane_loop, &s.client_host, &s.server_host);
        writeln!(
            log,
            "fps-agent: stack lane {n} busy_passes {} sleeps {} sleep_ns {} timer_slack_ns {} \
             pass_max_us {} slow_passes {} thread_cpu_ns {} thread_runq_wait_ns {} syn_retransmits {} synack_retransmits {} \
             syn_dropped_backlog {} resets_sent {} aborted {} retransmits {} port_wraps {} \
             port_conflicts {} port_exhausted {} time_wait_reused {} timers_stale {} holds_expired {} \
             client_timer_heap {} client_table {} server_timer_heap {} server_table {} \
             lock_contended {} lock_wait_ns {} lock_wait_max_ns {}",
            l.busy_passes,
            l.sleeps,
            l.sleep_ns,
            l.timer_slack_ns,
            l.pass_max_us,
            l.slow_passes,
            l.thread.cpu_ns,
            l.thread.runq_wait_ns,
            c.syn_retransmits,
            v.synack_retransmits,
            v.syn_dropped_backlog,
            c.resets_sent + v.resets_sent,
            c.aborted + v.aborted,
            c.retransmits + v.retransmits,
            c.port_wraps,
            c.port_conflicts,
            c.port_exhausted,
            v.time_wait_reused,
            c.timers_stale + v.timers_stale,
            c.holds_expired + v.holds_expired,
            s.stack.client_sizes.timer_heap,
            s.stack.client_sizes.table,
            s.stack.server_sizes.timer_heap,
            s.stack.server_sizes.table,
            s.stack.lock_contended,
            s.stack.lock_wait_ns,
            s.stack.lock_wait_max_ns,
        )?;
    }
    if let Some(n) = finished.bounded_passes {
        writeln!(log, "fps-agent: closed loop bounded passes {n}")?;
    }
    // A session that the guard refused is a failed session whatever the
    // criteria say, because the server side does not count it.
    let refused = finished.memory.as_ref().map_or(0, MemoryReport::refused);
    if let Some(m) = &finished.memory {
        writeln!(log, "fps-agent: {}", m.line())?;
        if let Some(cause) = m.cause_line() {
            writeln!(log, "fps-agent: {cause}")?;
        }
    }
    let outcome = if refused == 0 && criteria.iter().all(|c| c.holds) {
        Outcome::Pass
    } else {
        Outcome::Fail
    };
    writeln!(
        log,
        "fps-agent: verdict {}",
        match outcome {
            Outcome::Pass => "pass",
            Outcome::Fail => "fail",
        }
    )?;
    Ok(RunSummary {
        outcome,
        criteria,
        client: finished.client,
        server: finished.server,
        lines,
        lanes: finished.lanes,
        memory: finished.memory,
    })
}

/// Creates or truncates the key log file with mode 0600, because it holds the
/// secrets of every session of the run. A file that exists keeps its owner, and
/// its mode is set to 0600 too.
fn create_private(path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
    Ok(file)
}

/// The sum of one kernel socket counter over every queue of both arms of a
/// lane (TRN-39).
/// One line of what the stacks of every lane hold now and what they did so
/// far (TRN-41), summed over the lanes. Counters are totals since the start,
/// sizes are the values now. It reads every connection slot once, so the
/// caller writes it once a second.
fn stack_second(
    elapsed: Duration,
    m: &fps_datapath::Monitor,
    hub: &crate::transport::DatapathTransport,
) -> String {
    use std::fmt::Write as _;
    let stats = m.stats();
    let states = m.states();
    let sum = |f: &dyn Fn(&fps_datapath::LaneStats) -> u64| stats.iter().map(f).sum::<u64>();
    let mut line = format!("fps-agent: stack second {:.3}", elapsed.as_secs_f64());
    let mut put = |k: &str, v: u64| {
        let _ = write!(line, " {k} {v}");
    };
    put("lanes", stats.len() as u64);
    put("passes", sum(&|s| s.lane_loop.passes));
    put("busy_passes", sum(&|s| s.lane_loop.busy_passes));
    put("sleeps", sum(&|s| s.lane_loop.sleeps));
    // TRN-41 round 4, step 4: the measured time of those sleeps (the clock
    // read around each sleep), so `sleep_ns / sleeps` is the length of one.
    put("sleep_ns", sum(&|s| s.lane_loop.sleep_ns));
    put(
        "pass_max_us",
        stats
            .iter()
            .map(|s| s.lane_loop.pass_max_us)
            .max()
            .unwrap_or(0),
    );
    put("slow_passes", sum(&|s| s.lane_loop.slow_passes));
    put("lane_cpu_ns", sum(&|s| s.lane_loop.thread.cpu_ns));
    put(
        "lane_runq_wait_ns",
        sum(&|s| s.lane_loop.thread.runq_wait_ns),
    );
    // The threads that the lanes do not report, and the hub (AGT-32). The
    // times are totals since each thread started, read from /proc/self/task
    // by thread name, and the hub figures are totals except the two maxima of
    // the second.
    let threads = crate::threads::read_self();
    for (prefix, g) in [
        ("hub", threads.hub),
        ("sworker", threads.server_workers),
        ("cworker", threads.client_workers),
    ] {
        put(&format!("{prefix}_threads"), g.threads);
        put(&format!("{prefix}_cpu_ns"), g.cpu_ns);
        put(&format!("{prefix}_runq_wait_ns"), g.runq_wait_ns);
        put(&format!("{prefix}_slices"), g.slices);
    }
    let h = hub.take_hub_figures();
    put("hub_routed", h.routed);
    put("hub_reset_queue_full", h.reset_queue_full);
    put("hub_reset_no_call", h.reset_no_call);
    put("hub_queue_depth_max", h.queue_depth_max);
    put("hub_lag_max_us", h.lag_max_us);
    put("hub_busy_ns", h.busy_ns);
    // TRN-41 round 4: the time of the first timer delay above 10 ms in this
    // second, in microseconds of CLOCK_MONOTONIC (0: none in the second), as
    // the lanes' first event times on the `stack lock lane` lines.
    put("hub_first_lag_us", h.first_lag_us);
    put("syn_retransmits", sum(&|s| s.client_host.syn_retransmits));
    put(
        "synack_retransmits",
        sum(&|s| s.server_host.synack_retransmits),
    );
    put(
        "syn_dropped_backlog",
        sum(&|s| s.server_host.syn_dropped_backlog),
    );
    put(
        "resets_sent",
        sum(&|s| s.client_host.resets_sent + s.server_host.resets_sent),
    );
    put(
        "aborted",
        sum(&|s| s.client_host.aborted + s.server_host.aborted),
    );
    put(
        "retransmits",
        sum(&|s| s.client_host.retransmits + s.server_host.retransmits),
    );
    put("port_conflicts", sum(&|s| s.client_host.port_conflicts));
    put("time_wait_reused", sum(&|s| s.server_host.time_wait_reused));
    put(
        "timers_stale",
        sum(&|s| s.client_host.timers_stale + s.server_host.timers_stale),
    );
    put("lock_contended", sum(&|s| s.stack.lock_contended));
    put("lock_wait_ns", sum(&|s| s.stack.lock_wait_ns));
    put(
        "lock_wait_max_ns",
        stats
            .iter()
            .map(|s| s.stack.lock_wait_max_ns)
            .max()
            .unwrap_or(0),
    );
    // TRN-41: the lock of each stack by caller. The counts, waits, and holds
    // are totals since the start over all lanes; the two maxima of each caller
    // and the longest pass are those of the second (`Monitor::lock_maxima`
    // resets them, so this is its only caller).
    let second = m.lock_maxima();
    put(
        "pass_max_second_us",
        second.iter().map(|l| l.pass_max_us).max().unwrap_or(0),
    );
    put("lane_busy_ns", sum(&|s| s.lane_loop.busy_ns));
    // TRN-41 round 4: the send outside the lock, next to the hold.
    put("send_calls", sum(&|s| s.stack.send.sends));
    put("send_frames", sum(&|s| s.stack.send.frames));
    put("send_ns", sum(&|s| s.stack.send.ns));
    put(
        "send_max_ns",
        second.iter().map(|l| l.send_max_ns).max().unwrap_or(0),
    );
    for c in fps_datapath::LOCK_CALLER_ALL {
        let n = c.name();
        let by = |f: &dyn Fn(&fps_datapath::LockStats) -> u64| {
            stats.iter().map(|s| f(s.stack.locks.of(c))).sum::<u64>()
        };
        put(&format!("lk_{n}_calls"), by(&|k| k.calls));
        put(&format!("lk_{n}_contended"), by(&|k| k.contended));
        put(&format!("lk_{n}_wait_ns"), by(&|k| k.wait_ns));
        put(&format!("lk_{n}_holds"), by(&|k| k.holds));
        put(&format!("lk_{n}_hold_ns"), by(&|k| k.hold_ns));
        put(
            &format!("lk_{n}_wait_max_ns"),
            second
                .iter()
                .map(|l| l.locks[c as usize].wait_ns)
                .max()
                .unwrap_or(0),
        );
        put(
            &format!("lk_{n}_hold_max_ns"),
            second
                .iter()
                .map(|l| l.locks[c as usize].hold_ns)
                .max()
                .unwrap_or(0),
        );
    }
    for b in 0..fps_datapath::HOLD_BUCKETS {
        put(
            &format!("lk_pass_hold_b{b}"),
            sum(&|s| s.stack.locks.of(fps_datapath::LockCaller::Pass).hold_hist[b]),
        );
    }
    put(
        "handoff_dropped",
        sum(&|s| s.handoff_client.handoff_dropped + s.handoff_server.handoff_dropped),
    );
    put(
        "kernel_rx_dropped",
        sum(&|s| kernel_sum(s, |k| k.rx_dropped)),
    );
    put(
        "kernel_rx_ring_full",
        sum(&|s| kernel_sum(s, |k| k.rx_ring_full)),
    );
    for (side, pick) in [
        (
            "client",
            (|o: &fps_tcp_own::OwnState| o.client)
                as fn(&fps_tcp_own::OwnState) -> fps_tcp_own::HostState,
        ),
        ("server", |o: &fps_tcp_own::OwnState| o.server),
    ] {
        let hs: Vec<_> = states.iter().map(pick).collect();
        let z = |f: &dyn Fn(&fps_tcp_own::HostState) -> u64| hs.iter().map(f).sum::<u64>();
        put(&format!("{side}_live"), z(&|h| h.sizes.live));
        put(&format!("{side}_table"), z(&|h| h.sizes.table));
        put(&format!("{side}_slots"), z(&|h| h.sizes.slots));
        put(&format!("{side}_timer_heap"), z(&|h| h.sizes.timer_heap));
        put(
            &format!("{side}_backlog_pending"),
            z(&|h| h.sizes.backlog_pending),
        );
        put(
            &format!("{side}_accept_queued"),
            z(&|h| h.sizes.accept_queued),
        );
        put(
            &format!("{side}_accept_waiters"),
            z(&|h| h.sizes.accept_waiters),
        );
        for (i, st) in fps_tcp_own::host::State::ALL.iter().enumerate() {
            put(&format!("{side}_{}", st.name()), z(&|h| h.by_state[i]));
        }
    }
    put("rss_kib", rss_kib().unwrap_or(0));
    // TRN-46: the sessions that the lanes handed to the queues of the calls,
    // and the sessions that found the queue of their call full and waited in
    // the accept queue of their lane (each counted once), as totals.
    put("accept_handed", sum(&|s| s.server_host.accept_handed));
    put("accept_full", sum(&|s| s.server_host.accept_full));
    // TRN-41: one `stack lock` line a lane, so that the wait of the hub at
    // each lane and the hold of each lane's pass are figures. The fields are
    // the same as above, for one lane. The line is joined to the `stack
    // second` line with a newline, and the parsers of `stack second` skip it.
    for (i, (s, l)) in stats.iter().zip(&second).enumerate() {
        let _ = write!(
            line,
            "\nfps-agent: stack lock lane {i} second {:.3} pass_max_second_us {} lane_busy_ns {} \
             send_calls {} send_frames {} send_ns {} send_max_ns {}",
            elapsed.as_secs_f64(),
            l.pass_max_us,
            s.lane_loop.busy_ns,
            s.stack.send.sends,
            s.stack.send.frames,
            s.stack.send.ns,
            l.send_max_ns
        );
        // TRN-41 round 4: the first event times of this stack in this second,
        // in microseconds of CLOCK_MONOTONIC (0: none in the second; they are
        // taken with the maxima, as the lk_*_max figures are), and the CPU
        // time, run queue wait, and time slices of its lane thread.
        let _ = write!(
            line,
            " first_pass_us {} first_pass_hold_us {}",
            l.first_pass_us,
            l.locks[fps_datapath::LockCaller::Pass as usize].first_hold_us
        );
        for c in fps_datapath::LOCK_CALLER_ALL {
            let _ = write!(
                line,
                " first_wait_{}_us {}",
                c.name(),
                l.locks[c as usize].first_wait_us
            );
        }
        let t = &s.lane_loop.thread;
        let _ = write!(
            line,
            " first_accept_queue_us {} lane_cpu_ns {} lane_runq_wait_ns {} lane_slices {}",
            l.first_accept_queue_us, t.cpu_ns, t.runq_wait_ns, t.slices
        );
        // TRN-41 round 4, step 4: the sleeps of this lane, their measured time
        // (totals since the start), and the timer slack its thread read back.
        let _ = write!(
            line,
            " lane_sleeps {} lane_sleep_ns {} lane_timer_slack_ns {}",
            s.lane_loop.sleeps, s.lane_loop.sleep_ns, s.lane_loop.timer_slack_ns
        );
        for c in fps_datapath::LOCK_CALLER_ALL {
            let (n, k, mx) = (c.name(), s.stack.locks.of(c), &l.locks[c as usize]);
            let _ = write!(
                line,
                " lk_{n}_calls {} lk_{n}_contended {} lk_{n}_wait_ns {} lk_{n}_holds {} \
                 lk_{n}_hold_ns {} lk_{n}_wait_max_ns {} lk_{n}_hold_max_ns {}",
                k.calls, k.contended, k.wait_ns, k.holds, k.hold_ns, mx.wait_ns, mx.hold_ns
            );
        }
        for (b, v) in s
            .stack
            .locks
            .of(fps_datapath::LockCaller::Pass)
            .hold_hist
            .iter()
            .enumerate()
        {
            let _ = write!(line, " lk_pass_hold_b{b} {v}");
        }
        // TRN-46: what this lane handed to the calls, and the sessions that
        // waited in its accept queue for a call with room (totals).
        let _ = write!(
            line,
            " accept_handed {} accept_full {}",
            s.server_host.accept_handed, s.server_host.accept_full
        );
    }
    line
}

/// When the next `stack second` line is due, after the one due at `due` was
/// written at `now`. The schedule advances by one second from its own value,
/// so a tick that comes a few milliseconds early or late neither skips a line
/// nor moves the later ones. A schedule that fell more than a second behind
/// (the thread stood still) starts again from `now`, so it does not write a
/// burst of lines to catch up.
fn next_stack_after(due: Instant, now: Instant) -> Instant {
    let next = due + Duration::from_secs(1);
    if next < now {
        now + Duration::from_secs(1)
    } else {
        next
    }
}

/// The resident size of this process in KiB, from `/proc/self/status`.
fn rss_kib() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    text.lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
}

fn kernel_sum(
    s: &fps_datapath::LaneStats,
    field: impl Fn(&fps_backend_afxdp::KernelCounters) -> u64,
) -> u64 {
    [&s.handoff_client, &s.handoff_server]
        .iter()
        .flat_map(|h| h.kernel.iter())
        .map(|(_, k)| field(k))
        .sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// AGT-32: the stack second schedule advances by one second from its own
    /// value. A tick that comes a few milliseconds early skipped a line when
    /// the next due time was `now + 1 s` (65% of the lines were written).
    #[test]
    fn the_stack_second_schedule_advances_by_one_second_from_its_own_value() {
        let t0 = Instant::now();
        let ms = Duration::from_millis;
        // A tick that comes a little late does not move the later lines.
        let due1 = next_stack_after(t0, t0 + ms(40));
        assert_eq!(due1, t0 + ms(1000));
        // The tick of the next line comes 3 ms before the loop would have
        // written it at `now + 1 s`, and still lands on its own second.
        let due2 = next_stack_after(due1, due1 + ms(2));
        assert_eq!(due2, t0 + ms(2000));
        // One hundred ticks, each up to 49 ms late, never skip a second.
        let mut due = t0;
        for n in 1..=100u32 {
            let now = due + ms(u64::from(n * 7 % 50));
            due = next_stack_after(due, now);
            assert_eq!(due, t0 + Duration::from_secs(u64::from(n)));
        }
        // A thread that stood still for 5 s starts again from `now`.
        let now = t0 + Duration::from_secs(6);
        assert_eq!(next_stack_after(t0, now), now + Duration::from_secs(1));
        // Exactly one second behind is not behind.
        assert_eq!(
            next_stack_after(t0, t0 + Duration::from_secs(1)),
            t0 + Duration::from_secs(1)
        );
    }

    /// BUG-1007: without a `drainTimeout` the agent does what it always did. A
    /// session that needs 40 s after the load is reset without the field and
    /// not with 60 s, and servers stay 5 s longer than the field.
    #[test]
    fn the_drain_timeout_moves_the_reset_of_the_clients_and_the_wait_of_the_servers() {
        let s = Duration::from_secs;
        assert_eq!(client_grace(None), s(30));
        assert!(client_grace(None) < s(40));
        assert!(client_grace(Some(s(60))) > s(40));
        assert_eq!(client_grace(Some(Duration::ZERO)), Duration::ZERO);
        assert_eq!(servers_wait(s(35), None), s(35));
        assert_eq!(servers_wait(s(5), None), s(5));
        assert_eq!(servers_wait(s(35), Some(s(90))), s(95));
        assert_eq!(servers_wait(s(5), Some(s(90))), s(95));
        assert_eq!(servers_wait(s(35), Some(Duration::ZERO)), s(35));
    }
}
