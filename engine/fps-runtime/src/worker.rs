// SPDX-License-Identifier: GPL-3.0-only
//! One worker thread with its own single threaded Tokio runtime.

use std::cell::{Cell, RefCell};
use std::net::SocketAddr;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::Duration;

use fps_capture::CaptureCell;
use fps_flow::program::Op;
use fps_flow::template::Filler;
use fps_interp::{session_rng, DetailBudget, Session, SessionCtx, Side, TransactionSink};
use fps_sched::{Clock, Objective, RateHandle, Schedule};
use fps_stats::Shard;
use tokio::sync::{watch, Notify};
use tokio::task::LocalSet;
use tokio::time::{interval_at, sleep_until, Instant, MissedTickBehavior};

use crate::clock::TokioClock;
use crate::collector::WorkerSnapshot;
use crate::config::{ClientConfig, FlowRef, Role, ServerConfig, WorkerConfig};
use crate::control::Control;
use crate::data_ports::DataPorts;
use crate::datagram::{DatagramPorts, Listening};
use crate::extension::close_reason;
use crate::instance::{self, Peer};
use crate::metrics::{SessionMetrics, TlsMetrics};
use crate::opener::{global_session_id, Accepted, ClientOpener, Endpoints, TapOpener};
use crate::runtime::WorkerExit;
use crate::tls::{SessionTls, TlsEvent};
use crate::transport::{StreamListener, Transport as NetTransport};
use crate::{FailureLog, RuntimeError, SessionKey, TlsProfiles, Transport};

/// What a worker thread receives from the runtime.
pub(crate) struct WorkerStart {
    pub(crate) config: WorkerConfig,
    pub(crate) seed: u64,
    pub(crate) snapshot_interval: Duration,
    pub(crate) control: watch::Receiver<Control>,
    pub(crate) snapshots: Sender<WorkerSnapshot>,
    pub(crate) ready: Sender<(u32, Result<Ready, RuntimeError>)>,
    pub(crate) capture: CaptureCell,
    pub(crate) tls: Option<Arc<TlsProfiles>>,
}

/// What a worker reports when it is ready.
pub(crate) struct Ready {
    /// The bound listen addresses of a server worker.
    pub(crate) addrs: Vec<SocketAddr>,
    /// The mix entry name and the rate handle of a client worker.
    pub(crate) rate: Option<(String, RateHandle)>,
}

/// The longest time that a client worker sleeps before it reads its rate
/// handle again. A worker with nothing due, because its rate is 0 or its
/// sessions sit at the cap, would otherwise never see a new target, and a
/// worker that waits for a distant start would keep the old spacing.
pub(crate) const RATE_POLL: Duration = Duration::from_millis(100);

/// The most starts of one pass of a closed loop, a concurrency objective
/// (bug #867). A closed loop that is behind its target takes this many, yields
/// until each of them has been polled, and takes the next ones. The missing
/// sessions stay due, so nothing is forgiven. A rate objective has no bound.
pub const CLOSED_LOOP_BATCH: usize = 1024;

/// The most yields after one bounded pass (bug #867). One yield is one turn of
/// the `LocalSet`, which polls at most 61 tasks, at least 59 of them from its
/// local queue while that queue has work. A batch therefore needs 18 turns, and
/// 64 turns also cover some 2,700 polls of tasks that were queued ahead of it.
/// The limit keeps a queue that never drains from stopping the starts. What a
/// pass leaves unpolled, the wait after the next bounded pass includes.
pub const CLOSED_LOOP_YIELDS: u32 = 64;

/// Returns when a client worker wakes next: at the due time of its schedule,
/// but at most [`RATE_POLL`] after `now`.
pub(crate) fn next_wake(due: Option<Instant>, now: Instant) -> Instant {
    let poll = now + RATE_POLL;
    due.map_or(poll, |d| d.min(poll))
}

/// The body of one worker thread.
pub(crate) fn run_thread(start: WorkerStart) -> Result<WorkerExit, RuntimeError> {
    let worker = start.config.id;
    let pinned = start
        .config
        .core
        .map(|core| core_affinity::set_for_current(core_affinity::CoreId { id: core }));
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(source) => {
            let err = RuntimeError::Thread { worker, source };
            let _ = start.ready.send((worker, Err(clone_err(&err))));
            return Err(err);
        }
    };
    let local = LocalSet::new();
    let mut exit = local.block_on(&rt, run_worker(start))?;
    exit.pinned = pinned;
    Ok(exit)
}

/// The shared state of one worker, which only its own thread touches.
pub(crate) struct Worker {
    pub(crate) id: u32,
    pub(crate) seed: u64,
    side: Side,
    pub(crate) flow: FlowRef,
    pub(crate) filler: Filler,
    pub(crate) shard: RefCell<Shard>,
    /// The session series of the worker. They carry the labels of the entry
    /// flow, so a scenario instance counts as one session in them, with the
    /// bytes of every flow of the instance, see [`instance`].
    metrics: SessionMetrics,
    /// True when the scenario has several flows, so a session start runs a
    /// scenario instance.
    instance: bool,
    /// The TCP data ports that the instances of the worker share.
    pub(crate) data_ports: DataPorts,
    /// The UDP ports that the server sides of the instances share.
    pub(crate) datagram_ports: DatagramPorts,
    open: Cell<u32>,
    /// The session starts of the client loop whose task has been polled.
    polled: Cell<u64>,
    closed: Notify,
    sequence: Cell<u64>,
    snapshots: Sender<WorkerSnapshot>,
    abort: watch::Sender<bool>,
    pub(crate) capture: CaptureCell,
    tls: Option<Arc<TlsProfiles>>,
    /// True when a flow of the scenario has a `tls_upgrade` and the run has
    /// profiles, so its sessions get an upgrader that reports to the metrics.
    uses_tls: bool,
    tls_metrics: TlsMetrics,
    /// How many failed sessions the worker still looks at, for
    /// [`FlowRef::failures`].
    pub(crate) details: Arc<DetailBudget>,
}

impl Worker {
    fn new(
        start: &WorkerStart,
        side: Side,
        flow: &FlowRef,
        transport: &Arc<dyn NetTransport>,
    ) -> Result<Self, RuntimeError> {
        let id = start.config.id;
        let f = flow.get()?;
        let mut shard = Shard::new(id);
        let stats = |source| RuntimeError::Stats { worker: id, source };
        let metrics = SessionMetrics::register(&mut shard, &f.module, &flow.scenario.name, side)
            .map_err(stats)?;
        Ok(Self {
            id,
            seed: start.seed,
            side,
            flow: flow.clone(),
            filler: Filler::new(start.seed),
            shard: RefCell::new(shard),
            metrics,
            instance: flow.scenario.flows.len() > 1,
            data_ports: DataPorts::new(Arc::clone(transport)),
            datagram_ports: DatagramPorts::new(Arc::clone(transport)),
            open: Cell::new(0),
            polled: Cell::new(0),
            closed: Notify::new(),
            sequence: Cell::new(0),
            snapshots: start.snapshots.clone(),
            abort: watch::channel(false).0,
            capture: start.capture.clone(),
            tls: start.tls.clone(),
            uses_tls: start.tls.is_some()
                && flow.scenario.flows.iter().any(|f| {
                    [Some(&f.client), f.server.as_ref()]
                        .into_iter()
                        .flatten()
                        .any(|p| p.ops.iter().any(|op| matches!(op, Op::UpgradeTls(_))))
                }),
            tls_metrics: TlsMetrics::new(flow.port.as_deref()),
            details: FailureLog::budget(),
        })
    }

    /// Returns true when the scenario has several flows, so a session start
    /// runs a scenario instance.
    fn is_instance(&self) -> bool {
        self.instance
    }

    /// Returns the upgrader of a session or instance, which collects its
    /// handshakes for [`Worker::record_tls`], or `None` when no flow of the
    /// scenario upgrades or the run has no profiles.
    pub(crate) fn session_tls(&self) -> Option<SessionTls> {
        let profiles = self.tls.as_ref().filter(|_| self.uses_tls)?;
        Some(SessionTls::new(Arc::clone(profiles)))
    }

    /// Records the handshakes of a session as the `tls.*` metrics.
    pub(crate) fn record_tls(&self, events: Vec<TlsEvent>) {
        if !events.is_empty() {
            self.tls_metrics
                .record(&mut self.shard.borrow_mut(), events);
        }
    }

    /// Returns the session series of the worker, which belong to the entry
    /// flow of the scenario.
    pub(crate) fn metrics(&self) -> &SessionMetrics {
        &self.metrics
    }

    /// Sends the cumulative snapshot of the shard to the collector.
    fn send_snapshot(&self, is_final: bool) {
        let seq = self.sequence.get() + 1;
        self.sequence.set(seq);
        let snapshot = self.shard.borrow().snapshot();
        // A dropped collector only means that nobody reads the snapshots.
        let _ = self.snapshots.send(WorkerSnapshot {
            worker: self.id,
            side: self.side,
            sequence: seq,
            is_final,
            snapshot,
        });
    }

    /// Returns a future that completes when the worker aborts its sessions.
    pub(crate) fn aborted(&self) -> impl std::future::Future<Output = ()> + 'static {
        let mut rx = self.abort.subscribe();
        async move {
            // An error means that the worker dropped the sender, which ends
            // the session as well.
            let _ = rx.wait_for(|a| *a).await;
        }
    }

    /// Runs one session side and records it in the shard.
    ///
    /// An open session is one task, and its size decides what a million of them
    /// cost. An `async fn` keeps each argument twice, once as it was passed and
    /// once as the local of its body. An `async` block keeps it once.
    fn session<'a, O: fps_interp::Opener>(
        &'a self,
        local_id: u64,
        program: &'a fps_flow::program::Program,
        opener: O,
    ) -> impl std::future::Future<Output = ()> + use<'a, O>
    where
        O::Io: Endpoints,
    {
        let id = global_session_id(self.id, local_id);
        let mut opener = TapOpener::new(opener, &self.capture, id, self.side);
        async move {
            let started = Instant::now();
            self.metrics.started(&mut self.shard.borrow_mut());
            let stop = self.aborted();
            // Not a `match` around the session: its scrutinee would stay in the
            // task of every session for as long as the session is open.
            let Ok(flow) = self.flow.get() else {
                // The configuration check rules this out before any thread starts.
                return;
            };
            let native = (self.flow.functions)();
            // A flow without extensions takes the native functions as they
            // are. Otherwise the wrapper routes the modules of the set to
            // the instances that this session owns.
            let mut wrapped = None;
            let mut plain = None;
            let functions: &mut dyn fps_flow::TemplateFn = match &self.flow.extensions {
                Some(set) => wrapped.insert(set.session_functions(
                    SessionKey {
                        seed: self.seed,
                        session_id: id,
                        side: self.side,
                        scenario: Arc::clone(&self.flow.scenario),
                        flow: self.flow.flow,
                        // The worker runs stream sessions only.
                        transport: Transport::Tcp,
                    },
                    native,
                )),
                None => plain.insert(native).as_mut(),
            };
            let mut session = Session::new(SessionCtx {
                vars: &self.flow.scenario.vars,
                filler: &self.filler,
                flow: &flow.id,
                side: self.side,
                session_id: id,
                rng: session_rng(self.seed, id, self.side),
                functions,
                limits: self.flow.limits,
            });
            session.set_transaction_sink(self);
            let tls = self.session_tls();
            if let Some(tls) = &tls {
                session.set_tls_upgrader(tls);
            }
            if self.flow.failures.is_some() {
                session.set_detail_budget(&self.details);
            }
            let outcome = session.run_program(&mut opener, program, stop).await;
            let stats = session.stats();
            if let (Some(log), Err(e), Some(detail)) =
                (&self.flow.failures, &outcome, session.take_detail())
            {
                log.add(&detail, e.reason);
            }
            drop(session);
            if let Some(tls) = &tls {
                self.record_tls(tls.take_events());
            }
            if let Some(w) = wrapped {
                // The outcome is recorded below, so a failing on-close
                // hook cannot change it.
                let _ = w.finish(close_reason(&outcome));
            }
            let us = u64::try_from(started.elapsed().as_micros()).unwrap_or(u64::MAX);
            self.metrics
                .ended(&mut self.shard.borrow_mut(), stats, &outcome, us);
            self.open.set(self.open.get().saturating_sub(1));
            self.closed.notify_one();
        }
    }
}

impl TransactionSink for Worker {
    fn transaction(&self, response_us: Option<u64>) {
        self.metrics
            .transaction(&mut self.shard.borrow_mut(), response_us);
    }
}

impl Worker {
    /// Runs the scenario instance of one session start and ends the session
    /// count of the worker, see [`instance`].
    async fn run_instance(self: Rc<Self>, local_id: u64, peer: Peer) {
        instance::run(Rc::clone(&self), local_id, peer).await;
        self.open.set(self.open.get().saturating_sub(1));
        self.closed.notify_one();
    }
}

async fn run_worker(start: WorkerStart) -> Result<WorkerExit, RuntimeError> {
    let id = start.config.id;
    let role = start.config.role.clone();
    let transport = start.config.transport();
    let prepared = match &role {
        Role::Client(c) => Worker::new(&start, Side::Client, &c.flow, &transport).and_then(|w| {
            let sched = Schedule::new(c.schedule.clone())
                .map_err(|source| RuntimeError::Schedule { worker: id, source })?;
            Ok((w, StreamListening::default(), Some(sched)))
        }),
        Role::Server(s) => {
            Worker::new(&start, Side::Server, &s.flow, &transport).and_then(|w| {
                // A UDP entry flow has no TCP listener.
                let udp = w.is_instance() && instance::entry_is_udp(&s.flow.scenario, s.flow.flow);
                let listening = if udp {
                    StreamListening::default()
                } else {
                    bind(id, s, &*transport)?
                };
                Ok((w, listening, None))
            })
        }
    };
    let (
        worker,
        StreamListening {
            listeners,
            addrs: stream_addrs,
        },
        sched,
    ) = match prepared {
        Ok(p) => p,
        Err(e) => {
            let _ = start.ready.send((id, Err(clone_err(&e))));
            return Err(e);
        }
    };
    // A server worker whose entry flow is UDP listens on datagram ports, and
    // the guards keep them bound between two sessions.
    let datagram_entries = match &role {
        Role::Server(s)
            if worker.is_instance() && instance::entry_is_udp(&s.flow.scenario, s.flow.flow) =>
        {
            match bind_datagrams(&worker, id, s).await {
                Ok(entries) => entries,
                Err(e) => {
                    let _ = start.ready.send((id, Err(clone_err(&e))));
                    return Err(e);
                }
            }
        }
        _ => Vec::new(),
    };
    let addrs = stream_addrs
        .into_iter()
        .chain(datagram_entries.iter().map(|(_, a)| *a))
        .collect();
    let rate = match (&role, &sched) {
        (Role::Client(c), Some(sched)) => Some((
            c.flow
                .entry
                .clone()
                .unwrap_or_else(|| c.flow.scenario.name.clone()),
            sched.rate_handle(),
        )),
        _ => None,
    };
    let _ = start.ready.send((id, Ok(Ready { addrs, rate })));
    let worker = Rc::new(worker);
    let mut control = start.control;
    let mut tick = interval_at(
        Instant::now() + start.snapshot_interval,
        start.snapshot_interval,
    );
    tick.set_missed_tick_behavior(MissedTickBehavior::Skip);
    let mut bounded_passes = None;
    let stop = match role {
        Role::Client(c) => match sched {
            Some(sched) => {
                let closed = matches!(c.schedule.objective, Objective::ConcurrentSessions(_));
                let (stop, bounded) =
                    client_loop(&worker, *c, transport, sched, &mut control, &mut tick).await;
                if closed {
                    tracing::info!(
                        worker = id,
                        bounded_passes = bounded,
                        "closed loop passes that hit the bound of {CLOSED_LOOP_BATCH} starts"
                    );
                    bounded_passes = Some(bounded);
                }
                stop
            }
            None => Control::Run,
        },
        Role::Server(_) => {
            server_loop(
                &worker,
                listeners,
                datagram_entries,
                &mut control,
                &mut tick,
            )
            .await
        }
    };
    // Open sessions finish within the ramp down time and are reset after it.
    // An abort, or a lost handle, resets them at once.
    let mut deadline = match stop {
        Control::Run => None,
        Control::Drain(d) => Some(Instant::now() + d),
        Control::Abort => Some(Instant::now()),
    };
    while worker.open.get() > 0 {
        let aborted = *worker.abort.borrow();
        tokio::select! {
            biased;
            () = sleep_until(deadline.unwrap_or_else(Instant::now)), if deadline.is_some() && !aborted => {
                let _ = worker.abort.send_replace(true);
            }
            r = control.changed(), if !aborted => {
                if r.is_err() || *control.borrow_and_update() == Control::Abort {
                    deadline = Some(Instant::now());
                }
            }
            () = worker.closed.notified() => {}
            _ = tick.tick() => worker.send_snapshot(false),
        }
    }
    worker.send_snapshot(true);
    let shard = worker.shard.borrow();
    Ok(WorkerExit {
        worker: id,
        side: worker.side,
        pinned: None,
        sessions: shard.snapshot(),
        bounded_passes,
    })
}

/// Binds the UDP ports of a server worker whose entry flow is UDP.
async fn bind_datagrams(
    w: &Worker,
    worker: u32,
    s: &ServerConfig,
) -> Result<Vec<(Listening, SocketAddr)>, RuntimeError> {
    let mut entries = Vec::with_capacity(s.listen.len());
    for address in &s.listen {
        let entry = w.datagram_ports.listen(*address).await.map_err(|source| {
            RuntimeError::ListenDatagram {
                worker,
                address: *address,
                source,
            }
        })?;
        entries.push(entry);
    }
    Ok(entries)
}

/// The stream listeners of a server worker and their bound addresses in the
/// order of [`ServerConfig::listen`].
#[derive(Default)]
struct StreamListening {
    listeners: Vec<Box<dyn StreamListener>>,
    addrs: Vec<SocketAddr>,
}

/// Starts the stream listeners of a server worker, one call to the transport
/// for each port, so a transport whose stack serves a port for all hosts
/// listens on it once. The addresses of port 0 stay one call each, because
/// each one gets a port of its own.
fn bind(
    worker: u32,
    s: &ServerConfig,
    transport: &dyn NetTransport,
) -> Result<StreamListening, RuntimeError> {
    let mut groups: Vec<(u16, Vec<usize>)> = Vec::new();
    for (i, a) in s.listen.iter().enumerate() {
        match groups
            .iter_mut()
            .find(|(port, _)| *port != 0 && *port == a.port())
        {
            Some((_, members)) => members.push(i),
            None => groups.push((a.port(), vec![i])),
        }
    }
    let mut listening = StreamListening::default();
    let mut bound: Vec<Option<SocketAddr>> = vec![None; s.listen.len()];
    for (_, members) in groups {
        let addresses: Vec<SocketAddr> = members
            .iter()
            .filter_map(|i| s.listen.get(*i).copied())
            .collect();
        let listener = transport
            .listen(&addresses)
            .map_err(|source| RuntimeError::Listen { worker, source })?;
        for (i, a) in members.iter().zip(listener.local_addrs()) {
            if let Some(slot) = bound.get_mut(*i) {
                *slot = Some(a);
            }
        }
        listening.listeners.push(listener);
    }
    listening.addrs = bound.into_iter().flatten().collect();
    Ok(listening)
}

/// Starts sessions on the schedule until it ends or a stop arrives. Returns the
/// stop, or [`Control::Run`] when the schedule ended, and the number of passes
/// that hit [`CLOSED_LOOP_BATCH`] with sessions still due.
async fn client_loop(
    worker: &Rc<Worker>,
    c: ClientConfig,
    transport: Arc<dyn NetTransport>,
    mut sched: Schedule,
    control: &mut watch::Receiver<Control>,
    tick: &mut tokio::time::Interval,
) -> (Control, u64) {
    // A handle keeps the kind of its objective, so the bound holds for the run.
    let batch = match c.schedule.objective {
        Objective::ConcurrentSessions(_) => CLOSED_LOOP_BATCH,
        Objective::SessionsPerSecond(_) => usize::MAX,
    };
    let mut bounded = 0;
    let mut spawned = 0;
    let rate = sched.rate_handle();
    let ctx = Rc::new(ClientCtx {
        transport,
        config: c,
    });
    let clock = TokioClock::start_now();
    loop {
        let state = *control.borrow_and_update();
        if state != Control::Run {
            return (state, bounded);
        }
        let target = rate.get();
        let mut open = worker.open.get();
        let mut taken = 0;
        for start in sched.drain(&clock, open).take(batch) {
            #[cfg(test)]
            tests::note_start();
            taken += 1;
            spawned += 1;
            open += 1;
            worker.open.set(open);
            let (w, ctx) = (Rc::clone(worker), Rc::clone(&ctx));
            tokio::task::spawn_local(async move {
                w.polled.set(w.polled.get() + 1);
                if w.is_instance() {
                    let local = start.session_id;
                    w.run_instance(local, Peer::Client(ctx)).await;
                    return;
                }
                let ctx = &*ctx;
                let opener = ClientOpener::new(
                    &*ctx.transport,
                    &ctx.config.sources,
                    &ctx.config.servers,
                    ctx.config.port,
                    start.session_id,
                );
                let flow = match ctx.config.flow.get() {
                    Ok(f) => f,
                    Err(_) => return,
                };
                w.session(start.session_id, &flow.client, opener).await;
            });
        }
        if sched.is_finished(&clock) && worker.open.get() == 0 {
            return (Control::Run, bounded);
        }
        if taken == batch
            && sched
                .next_due(&clock, worker.open.get())
                .is_some_and(|d| d <= clock.elapsed())
        {
            bounded += 1;
            // The wait below is skipped, so a stop, a new target, and the
            // snapshots are looked at after every yield.
            yield_to_batch(
                || worker.polled.get() >= spawned,
                || control.has_changed().unwrap_or(true) || rate.get() != target,
                tick,
                || worker.send_snapshot(false),
            )
            .await;
            if control.has_changed().is_err() {
                return (Control::Abort, bounded);
            }
            continue;
        }
        let due = sched
            .next_due(&clock, worker.open.get())
            .map(|d| clock.instant_at(d));
        // Wake at least every RATE_POLL to read the rate handle, which also
        // ends the wait of a paused schedule, whose next_due is None.
        let wake = next_wake(due, Instant::now());
        tokio::select! {
            biased;
            r = control.changed() => {
                if r.is_err() {
                    return (Control::Abort, bounded);
                }
            }
            () = sleep_until(wake) => {}
            () = worker.closed.notified() => {}
            _ = tick.tick() => worker.send_snapshot(false),
        }
    }
}

/// Yields until `all_polled`, until `interrupted`, or [`CLOSED_LOOP_YIELDS`]
/// times, and returns the number of yields. A tick that is due after a yield
/// calls `on_tick`. It must run in a `LocalSet`, whose turn one yield is. The
/// UDP client loop of `fps-agent` uses it too (bug #911), so both loops bound a
/// closed loop the same way.
pub async fn yield_to_batch(
    all_polled: impl Fn() -> bool,
    interrupted: impl Fn() -> bool,
    tick: &mut tokio::time::Interval,
    mut on_tick: impl FnMut(),
) -> u32 {
    for yields in 1..=CLOSED_LOOP_YIELDS {
        tokio::task::yield_now().await;
        tokio::select! {
            biased;
            _ = tick.tick() => on_tick(),
            () = std::future::ready(()) => {}
        }
        if all_polled() || interrupted() {
            return yields;
        }
    }
    CLOSED_LOOP_YIELDS
}

pub(crate) struct ClientCtx {
    pub(crate) transport: Arc<dyn NetTransport>,
    pub(crate) config: ClientConfig,
}

/// Accepts sessions until a stop arrives, and returns the stop.
async fn server_loop(
    worker: &Rc<Worker>,
    listeners: Vec<Box<dyn StreamListener>>,
    datagram_entries: Vec<(Listening, SocketAddr)>,
    control: &mut watch::Receiver<Control>,
    tick: &mut tokio::time::Interval,
) -> Control {
    let next_id = Rc::new(Cell::new(0u64));
    let mut accepts = Vec::with_capacity(listeners.len());
    for mut listener in listeners {
        let (w, next_id) = (Rc::clone(worker), Rc::clone(&next_id));
        accepts.push(tokio::task::spawn_local(async move {
            loop {
                let Ok(io) = listener.accept().await else {
                    // One failed accept, such as EMFILE, leaves the listener usable.
                    tokio::task::yield_now().await;
                    continue;
                };
                let local_id = next_id.get();
                next_id.set(local_id + 1);
                w.open.set(w.open.get() + 1);
                let w = Rc::clone(&w);
                tokio::task::spawn_local(async move {
                    if w.is_instance() {
                        w.run_instance(local_id, Peer::Server(io)).await;
                        return;
                    }
                    let flow = match w.flow.get() {
                        Ok(f) => f,
                        Err(_) => return,
                    };
                    let Some(program) = flow.server.as_ref() else {
                        return;
                    };
                    w.session(local_id, program, Accepted::new(io)).await;
                });
            }
        }));
    }
    // A UDP entry flow starts an instance for the first datagram of each peer.
    // The task owns the guard that keeps its port bound.
    for (pin, address) in datagram_entries {
        let (w, next_id) = (Rc::clone(worker), Rc::clone(&next_id));
        accepts.push(tokio::task::spawn_local(async move {
            let _pin = pin;
            loop {
                let Ok(session) = w.datagram_ports.accept(address, None).await else {
                    tokio::task::yield_now().await;
                    continue;
                };
                let local_id = next_id.get();
                next_id.set(local_id + 1);
                w.open.set(w.open.get() + 1);
                let w = Rc::clone(&w);
                tokio::task::spawn_local(async move {
                    w.run_instance(local_id, Peer::ServerDatagram(session))
                        .await;
                });
            }
        }));
    }
    let state = loop {
        let state = *control.borrow_and_update();
        if state != Control::Run {
            break state;
        }
        tokio::select! {
            biased;
            r = control.changed() => {
                if r.is_err() {
                    break Control::Abort;
                }
            }
            _ = tick.tick() => worker.send_snapshot(false),
        }
    };
    // Dropping the accept tasks closes the listeners, so no new session starts.
    for a in accepts {
        a.abort();
    }
    state
}

/// Copies an error for the ready report, which the thread result also holds.
fn clone_err(e: &RuntimeError) -> RuntimeError {
    RuntimeError::Config {
        detail: error_chain(e),
    }
}

fn error_chain(e: &dyn std::error::Error) -> String {
    let mut s = e.to_string();
    let mut cur = e.source();
    while let Some(c) = cur {
        s.push_str(": ");
        s.push_str(&c.to_string());
        cur = c.source();
    }
    s
}

#[cfg(test)]
mod tests {
    use std::io;
    use std::net::IpAddr;
    use std::path::Path;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::Mutex;

    use fps_backend_kernel::ConnectConfig;
    use fps_flow::Scenario;
    use fps_hosts::{HostPool, HostSelector, PoolSpec, Selection};
    use fps_io::memory::{duplex, MemoryIo};
    use fps_sched::{LoadProfile, Phase, ScheduleConfig, Shape};
    use fps_stats::metric;

    use super::*;
    use crate::transport::{BoxFuture, DatagramListener, DatagramSession, StreamSession};
    use crate::SourceHosts;

    thread_local! {
        /// The connects of the sessions of this thread.
        static CONNECTS: Cell<u64> = const { Cell::new(0) };
        /// The value of `CONNECTS` at every start, in start order.
        static AT_START: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
    }

    pub(super) fn note_start() {
        AT_START.with(|a| a.borrow_mut().push(CONNECTS.with(Cell::get)));
    }

    const SEED: u64 = 867;

    /// A network in memory on the thread of the worker, which connects every
    /// session and never replies.
    #[derive(Debug, Default)]
    struct MemoryNet {
        connects: AtomicU64,
        peers: Mutex<Vec<MemoryIo>>,
    }

    impl NetTransport for MemoryNet {
        fn connect(
            &self,
            source: IpAddr,
            destination: SocketAddr,
        ) -> BoxFuture<'_, io::Result<StreamSession>> {
            Box::pin(async move {
                CONNECTS.with(|c| c.set(c.get() + 1));
                self.connects.fetch_add(1, Ordering::SeqCst);
                let (client, server) = duplex(4096);
                self.peers.lock().unwrap().push(server);
                let from = SocketAddr::new(source, 40_000);
                Ok(StreamSession::new(client, Some(from), Some(destination)))
            })
        }

        fn listen(&self, _: &[SocketAddr]) -> io::Result<Box<dyn StreamListener>> {
            Err(io::ErrorKind::Unsupported.into())
        }

        fn connect_datagram(&self, _: IpAddr, _: SocketAddr) -> io::Result<DatagramSession> {
            Err(io::ErrorKind::Unsupported.into())
        }

        fn listen_datagram(&self, _: &[SocketAddr]) -> io::Result<Box<dyn DatagramListener>> {
            Err(io::ErrorKind::Unsupported.into())
        }
    }

    /// Runs one client worker with a concurrency objective on this thread, and
    /// aborts it once it has connected `level` times.
    fn closed_loop(level: u32, phases: Vec<Phase>) -> WorkerExit {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../contracts/examples/modules/http1/scenarios/web_get.yaml");
        let mut scenario = Scenario::load(&path).unwrap();
        scenario.fold_constants().unwrap();
        let flow = FlowRef::new(Arc::new(scenario), 0);
        let net = Arc::new(MemoryNet::default());
        let transport = Some(Arc::clone(&net) as Arc<dyn NetTransport>);
        let server: SocketAddr = "203.0.113.1:8080".parse().unwrap();
        let hosts = HostPool::parse(&PoolSpec {
            name: "clients",
            ipv4: Some("198.51.100.0/24"),
            count: 4,
            ..PoolSpec::default()
        })
        .unwrap();
        let selector =
            HostSelector::new("clients", hosts.range(), Selection::RoundRobin, SEED, 0).unwrap();
        let schedule = ScheduleConfig::new(
            Objective::ConcurrentSessions(level),
            LoadProfile::new(phases).unwrap(),
            SEED,
        );
        let config = WorkerConfig {
            id: 0,
            core: None,
            transport,
            role: Role::Client(Box::new(ClientConfig {
                flow,
                schedule,
                servers: vec![server.ip()],
                port: Some(server.port()),
                sources: SourceHosts {
                    selector,
                    pool: hosts,
                    ipv6: false,
                },
                connect: ConnectConfig::default(),
            })),
        };
        let (control_tx, control) = watch::channel(Control::Run);
        let (snapshots, _snapshots_rx) = std::sync::mpsc::channel();
        let (ready, _ready_rx) = std::sync::mpsc::channel();
        let stopper = {
            let net = Arc::clone(&net);
            std::thread::spawn(move || {
                let limit = std::time::Instant::now() + Duration::from_secs(30);
                while net.connects.load(Ordering::SeqCst) < u64::from(level)
                    && std::time::Instant::now() < limit
                {
                    std::thread::sleep(Duration::from_millis(10));
                }
                control_tx.send_replace(Control::Abort);
                control_tx
            })
        };
        let exit = run_thread(WorkerStart {
            config,
            seed: SEED,
            snapshot_interval: Duration::from_secs(1),
            control,
            snapshots,
            ready,
            capture: CaptureCell::new(),
            tls: None,
        })
        .unwrap();
        let _ = stopper.join();
        exit
    }

    fn attempted(exit: &WorkerExit) -> u64 {
        exit.sessions.counter_total(metric::SESSIONS_ATTEMPTED)
    }

    #[test]
    fn a_step_starts_a_batch_after_the_batch_before_it_was_polled() {
        let step = vec![Phase::new(
            "steady",
            Duration::from_secs(60),
            Shape::Hold,
            1.0,
            1.0,
        )];
        let exit = closed_loop(20_000, step);
        let at_start = AT_START.with(RefCell::take);
        assert_eq!(at_start.len(), 20_000);
        assert_eq!(attempted(&exit), 20_000);
        assert_eq!(exit.bounded_passes, Some(19));
        // Before the first start of a batch, every session of the batches
        // before it had connected.
        for (k, connects) in at_start.iter().step_by(CLOSED_LOOP_BATCH).enumerate() {
            assert_eq!(*connects, (k * CLOSED_LOOP_BATCH) as u64, "batch {k}");
        }
    }

    /// Runs `yield_to_batch` on a runtime with no other task.
    fn yields(all_polled: impl Fn() -> bool, interrupted: impl Fn() -> bool) -> u32 {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            let hour = Duration::from_secs(3600);
            let mut tick = interval_at(Instant::now() + hour, hour);
            yield_to_batch(all_polled, interrupted, &mut tick, || {}).await
        })
    }

    #[test]
    fn the_yields_of_a_bounded_pass_end() {
        assert_eq!(yields(|| false, || false), CLOSED_LOOP_YIELDS);
        assert_eq!(yields(|| true, || false), 1);
        // A stop or a new target does not wait for the batch.
        assert_eq!(yields(|| false, || true), 1);
    }

    #[test]
    fn a_client_that_keeps_up_with_its_ramp_never_hits_the_bound() {
        // 2,000 starts a second, so a pass would need a stall of half a second
        // to find a whole batch due.
        let ramp = vec![
            Phase::new("ramp_up", Duration::from_secs(2), Shape::Linear, 0.0, 1.0),
            Phase::new("steady", Duration::from_secs(60), Shape::Hold, 1.0, 1.0),
        ];
        let exit = closed_loop(4_000, ramp);
        assert_eq!(attempted(&exit), 4_000);
        assert_eq!(exit.bounded_passes, Some(0));
    }

    #[test]
    fn a_wait_never_exceeds_the_poll_interval() {
        let now = Instant::now();
        assert_eq!(next_wake(None, now), now + RATE_POLL);
        let far = now + Duration::from_secs(5);
        assert_eq!(next_wake(Some(far), now), now + RATE_POLL);
        let near = now + Duration::from_millis(7);
        assert_eq!(next_wake(Some(near), now), near);
        // An overdue start wakes at once.
        assert_eq!(next_wake(Some(now), now), now);
    }
}
