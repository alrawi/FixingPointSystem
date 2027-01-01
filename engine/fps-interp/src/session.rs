// SPDX-License-Identifier: GPL-3.0-only
//! The interpreter of one session side.
//!
//! A TCP side runs over a [`SessionIo`] byte stream and a UDP side over a
//! [`DatagramIo`] socket. Both run the same loop over the compiled ops and
//! differ only in `send`, `expect`, and `close`.

use std::future::Future;
use std::io::{self, IoSlice};
use std::net::IpAddr;
use std::pin::Pin;
use std::task::{Context, Poll};
use std::time::Duration;

use bytes::{Buf, BytesMut};
use fps_flow::program::{CloseMode, Comparison, Op, Program, StopRule, TlsRole, TlsUpgrade};
use fps_flow::template::{Filler, Part, RenderCtx, SERVER_IP};
use fps_flow::{Clock, Step, SystemClock, Template, TemplateFn, Value, Vars};
use fps_io::{DatagramIo, DatagramIoExt, SessionIo, MAX_DATAGRAM};
use rand::Rng;
use rand_pcg::Pcg64Mcg;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::time::error::Elapsed;
use tokio::time::{timeout_at, Instant};

use crate::delay;
use crate::detail::{self, Cause, DetailBudget, FailureDetail, Waited, HEAD_BYTES};
use crate::failure::{Failure, FailureKind};
use crate::instance::{SpawnQueue, SpawnRequest};
use crate::open::{DatagramOpener, OpenKind, OpenRequest, Opener};
use crate::rng::Side;
use crate::upgrade::{Borrowed, Swappable, TlsUpgrader, UpgradeError, UpgradeRequest};

/// Growth step of the read buffer. Spike S1 measured that 16 KiB reads keep
/// small request and response exchanges cheap without per read reallocation.
pub const READ_CHUNK: usize = 16 * 1024;

/// Size of the scratch buffer through which `expect bytes` discards payload.
/// Spike S1 measured that 64 KiB reads keep bulk bodies near line rate, and
/// the payload never grows the read buffer. A side reaches this size only
/// when a read fills a smaller scratch buffer (see [`SMALL_SCRATCH`]).
pub const DISCARD_CHUNK: usize = 64 * 1024;

/// Size of the scratch buffer with which `expect bytes` and the drain of
/// `close: fin` start. A side that waits for a few bytes holds only this
/// much, so that a held session costs a few KiB instead of
/// [`DISCARD_CHUNK`] (bug 759). A read that fills the buffer widens it to
/// [`DISCARD_CHUNK`], so a bulk body is read in 64 KiB pieces after its
/// first 4 KiB.
pub const SMALL_SCRATCH: usize = 4 * 1024;

/// Smallest `fill()` body that `send` writes straight from the shared
/// filler. Shorter bodies are copied into the write buffer, which costs
/// less than an extra I/O slice. Spike S1 measured that copying 1 MiB
/// bodies cost about a quarter of the bulk session rate.
pub const VECTORED_FILL_MIN: usize = 16 * 1024;

/// Largest number of I/O slices that one vectored write passes, well below
/// the `IOV_MAX` of every supported kernel.
const MAX_SLICES: usize = 16;

/// Limits and timeouts of a session that the flow program does not set.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Limits {
    /// Bound on `connect` and `accept`.
    pub open_timeout: Duration,
    /// Bound on the drain of `close: fin`, which waits for the peer to close.
    pub drain_timeout: Duration,
    /// Largest number of unmatched bytes that `expect pattern` buffers before
    /// it fails with reason `pattern_mismatch`.
    pub max_pattern_buffer: usize,
    /// Largest `last` that the session keeps for templates that refer to it.
    pub max_last: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            open_timeout: Duration::from_secs(5),
            drain_timeout: Duration::from_secs(10),
            max_pattern_buffer: 16 << 20,
            max_last: 16 << 20,
        }
    }
}

/// Everything one session side needs besides its program and transport.
pub struct SessionCtx<'a> {
    /// Scenario variables after overrides.
    pub vars: &'a Vars,
    /// The shared filler of the run.
    pub filler: &'a Filler,
    /// Flow id.
    pub flow: &'a str,
    /// The side that this session runs.
    pub side: Side,
    /// Session id that `{{ session.id }}` renders.
    pub session_id: u64,
    /// The session generator, normally from [`crate::session_rng`].
    pub rng: Pcg64Mcg,
    /// Module functions of the session.
    pub functions: &'a mut dyn TemplateFn,
    /// Limits and timeouts.
    pub limits: Limits,
}

/// Where a client side reports its transactions, see
/// [`Session::set_transaction_sink`].
pub trait TransactionSink {
    /// One transaction ended. `response_us` is the time from its first `send`
    /// to the end of its last `expect`, or `None` when it failed.
    fn transaction(&self, response_us: Option<u64>);
}

/// The running transaction of a side.
#[derive(Clone, Copy)]
struct Transaction {
    /// The stamp of the first `send`.
    start: Instant,
    /// The stamp of the last successful `expect`, or `None` while no answer
    /// arrived.
    answered: Option<Instant>,
}

/// Byte counters of one session side, counting application payload only.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SideStats {
    /// Bytes written.
    pub bytes_tx: u64,
    /// Bytes read, including bytes that `close: fin` drained.
    pub bytes_rx: u64,
    /// True once `connect` or `accept` completed.
    pub established: bool,
}

/// One side of one session.
///
/// A session owns its read, write, and scratch buffers and reuses them for
/// every action, so actions do not allocate except where a template or a
/// `set` needs it.
pub struct Session<'a> {
    vars: &'a Vars,
    filler: &'a Filler,
    flow: &'a str,
    side: Side,
    session_id: u64,
    rng: Pcg64Mcg,
    functions: &'a mut dyn TemplateFn,
    limits: Limits,
    overlay: Vars,
    last: Vec<u8>,
    keep_last: bool,
    rbuf: BytesMut,
    wbuf: Vec<u8>,
    parts: Vec<Part>,
    scratch: Vec<u8>,
    counters: Vec<i64>,
    pc: usize,
    stats: SideStats,
    max_datagram: u32,
    spawns: Option<SpawnQueue>,
    upgrader: Option<&'a dyn TlsUpgrader>,
    clock: &'a dyn Clock,
    budget: Option<&'a DetailBudget>,
    /// True when the budget allowed a detail as the run began. Only then does
    /// an `expect` note what it saw.
    capture: bool,
    /// The first bytes of the running `expect bytes`, which reads them into a
    /// scratch buffer that the next read overwrites.
    head: Vec<u8>,
    /// What a failing `expect` waited for and saw.
    seen: Option<Box<Cause>>,
    detail: Option<Box<FailureDetail>>,
    /// Where a client side reports its transactions. A side without one keeps
    /// none and reads no clock for them.
    sink: Option<&'a dyn TransactionSink>,
    transaction: Option<Transaction>,
}

impl<'a> Session<'a> {
    /// Makes `now()` read `clock` instead of the wall clock of the host. A
    /// test, a golden, or a replay pins the clock to get equal bytes.
    pub fn set_clock(&mut self, clock: &'a dyn Clock) {
        self.clock = clock;
    }

    /// Creates a session side.
    pub fn new(ctx: SessionCtx<'a>) -> Self {
        Session {
            vars: ctx.vars,
            filler: ctx.filler,
            flow: ctx.flow,
            side: ctx.side,
            session_id: ctx.session_id,
            rng: ctx.rng,
            functions: ctx.functions,
            limits: ctx.limits,
            overlay: Vars::new(),
            last: Vec::new(),
            keep_last: false,
            rbuf: BytesMut::with_capacity(READ_CHUNK),
            wbuf: Vec::with_capacity(READ_CHUNK),
            parts: Vec::new(),
            scratch: Vec::new(),
            counters: Vec::new(),
            pc: 0,
            stats: SideStats::default(),
            max_datagram: MAX_DATAGRAM as u32,
            spawns: None,
            upgrader: None,
            clock: &SystemClock,
            budget: None,
            capture: false,
            head: Vec::new(),
            seen: None,
            detail: None,
            sink: None,
            transaction: None,
        }
    }

    /// Reports the transactions of this side to `sink`.
    ///
    /// A transaction starts at the first `send` while none is open, and its
    /// response time ends at the last successful `expect`. A `send` after an
    /// `expect`, a `delay` above 0, a `tls_upgrade`, `close: fin` or `rst`,
    /// and the end of the program only decide when it is reported. Without an
    /// `expect` it is dropped there. A failed `send` or `expect` reports a
    /// failure, and a side that the engine stopped reports nothing. A server
    /// side reports nothing, so this call does nothing on one.
    pub fn set_transaction_sink(&mut self, sink: &'a dyn TransactionSink) {
        if self.side == Side::Client {
            self.sink = Some(sink);
        }
    }

    /// Starts a transaction at a `send`, after reporting the answered one.
    fn transaction_send(&mut self) {
        if self.sink.is_none() {
            return;
        }
        if self.transaction.is_some_and(|t| t.answered.is_some()) {
            self.transaction_end();
        }
        if self.transaction.is_none() {
            self.transaction = Some(Transaction {
                start: Instant::now(),
                answered: None,
            });
        }
    }

    /// Stamps the running transaction after a successful `expect`.
    fn transaction_answered(&mut self) {
        if let Some(t) = &mut self.transaction {
            t.answered = Some(Instant::now());
        }
    }

    /// Ends the running transaction at a boundary: reports it when it has an
    /// answer, and drops it otherwise.
    fn transaction_end(&mut self) {
        let Some(t) = self.transaction.take() else {
            return;
        };
        if let (Some(sink), Some(answered)) = (self.sink, t.answered) {
            let us = answered.saturating_duration_since(t.start).as_micros();
            sink.transaction(Some(u64::try_from(us).unwrap_or(u64::MAX)));
        }
    }

    /// Reports the running transaction as failed.
    fn transaction_failed(&mut self) {
        if self.transaction.take().is_some() {
            if let Some(sink) = self.sink {
                sink.transaction(None);
            }
        }
    }

    /// Lets a failure of this side make a [`FailureDetail`] while `budget` has
    /// one left. A side without a budget, the default, makes none.
    pub fn set_detail_budget(&mut self, budget: &'a DetailBudget) {
        self.budget = Some(budget);
    }

    /// Returns the detail of the failure of the last run, once. It is `None`
    /// when the side did not fail, had no budget left, or was stopped with
    /// reason `aborted`.
    pub fn take_detail(&mut self) -> Option<Box<FailureDetail>> {
        self.detail.take()
    }

    /// Hands `spawn` actions of this side to `queue`.
    ///
    /// A [`crate::ScenarioInstance`] sets the queue and starts the requested
    /// flows. A side without a queue fails at its first `spawn` with reason
    /// `invalid`, because only a scenario instance runs spawned flows.
    pub fn set_spawn_queue(&mut self, queue: SpawnQueue) {
        self.spawns = Some(queue);
    }

    /// Hands the `tls_upgrade` actions of this side to `upgrader`.
    ///
    /// A side without an upgrader fails at its first `tls_upgrade` with
    /// reason `internal`, because the interpreter itself has no TLS code.
    pub fn set_tls_upgrader(&mut self, upgrader: &'a dyn TlsUpgrader) {
        self.upgrader = Some(upgrader);
    }

    /// Sets the largest datagram that an `expect` of a UDP side accepts.
    ///
    /// The value is clamped to the range from 1 to
    /// [`fps_io::MAX_DATAGRAM`], which is also the default. A longer
    /// datagram fails the session with reason `pattern_mismatch`, and the
    /// interpreter never truncates it silently.
    pub fn set_max_datagram(&mut self, limit: usize) {
        self.max_datagram = limit.clamp(1, MAX_DATAGRAM) as u32;
    }

    /// Returns the datagram limit of `expect` on a UDP side.
    pub fn max_datagram(&self) -> usize {
        self.max_datagram as usize
    }

    /// Returns the byte counters.
    pub fn stats(&self) -> SideStats {
        self.stats
    }

    /// Returns the variables that `set` actions bound.
    pub fn overlay(&self) -> &Vars {
        &self.overlay
    }

    /// Opens the session with `opener` and runs the body of `program`.
    ///
    /// When `stop` completes first, the session aborts its transport and
    /// fails with reason `aborted`. The transport is dropped at the end, so
    /// a program without `close` ends like a close by the process.
    pub async fn run_program<O: Opener, F: Future<Output = ()>>(
        &mut self,
        opener: &mut O,
        program: &Program,
        stop: F,
    ) -> Result<(), Failure> {
        tokio::pin!(stop);
        let mut io = self.open_pinned(opener, program, stop.as_mut()).await?;
        self.run_stream(&mut io, &program.ops, stop).await
    }

    /// Opens a UDP session with `opener` and runs the body of `program`
    /// under the datagram rules.
    ///
    /// When `stop` completes first, the session closes its socket and fails
    /// with reason `aborted`. The socket is dropped at the end, so a program
    /// without `close` releases it too.
    pub async fn run_datagram_program<O: DatagramOpener, F: Future<Output = ()>>(
        &mut self,
        opener: &mut O,
        program: &Program,
        stop: F,
    ) -> Result<(), Failure> {
        tokio::pin!(stop);
        let mut io = self
            .open_datagram_pinned(opener, program, stop.as_mut())
            .await?;
        self.run_pinned(Wire::<NoStream, _>::Datagram(&mut io), &program.ops, stop)
            .await
    }

    /// Renders the opening action of a UDP `program` and opens the socket.
    pub async fn open_datagram<O: DatagramOpener, F: Future<Output = ()>>(
        &mut self,
        opener: &mut O,
        program: &Program,
        stop: F,
    ) -> Result<O::Io, Failure> {
        tokio::pin!(stop);
        self.open_datagram_pinned(opener, program, stop).await
    }

    /// Runs `ops` over an open UDP socket under the datagram rules.
    ///
    /// When `stop` completes first, the session closes `io` and fails with
    /// reason `aborted`.
    pub async fn run_datagram<D: DatagramIo, F: Future<Output = ()>>(
        &mut self,
        io: &mut D,
        ops: &[Op],
        stop: F,
    ) -> Result<(), Failure> {
        tokio::pin!(stop);
        self.run_pinned(Wire::<NoStream, _>::Datagram(io), ops, stop)
            .await
    }

    /// Renders the opening action of `program` and opens the transport.
    pub async fn open<O: Opener, F: Future<Output = ()>>(
        &mut self,
        opener: &mut O,
        program: &Program,
        stop: F,
    ) -> Result<O::Io, Failure> {
        tokio::pin!(stop);
        self.open_pinned(opener, program, stop).await
    }

    /// Runs `ops` over an open transport.
    ///
    /// When `stop` completes first, the session aborts `io` and fails with
    /// reason `aborted`.
    pub async fn run<S: SessionIo, F: Future<Output = ()>>(
        &mut self,
        io: &mut S,
        ops: &[Op],
        stop: F,
    ) -> Result<(), Failure> {
        tokio::pin!(stop);
        self.run_stream(io, ops, stop).await
    }

    /// Runs `ops` over a stream. A program with a `tls_upgrade` runs over a
    /// swappable transport, and every other program runs over the stream
    /// itself, so it pays nothing for the upgrade.
    async fn run_stream<S: SessionIo, F: Future<Output = ()>>(
        &mut self,
        io: &mut S,
        ops: &[Op],
        stop: Pin<&mut F>,
    ) -> Result<(), Failure> {
        if ops.iter().any(|op| matches!(op, Op::UpgradeTls(_))) {
            let mut slot = Swappable::new(Box::new(Borrowed(io)));
            self.run_pinned(Wire::<NoStream, NoDatagram>::Swap(&mut slot), ops, stop)
                .await
        } else {
            self.run_pinned(Wire::<_, NoDatagram>::Stream(io), ops, stop)
                .await
        }
    }

    async fn open_pinned<O: Opener, F: Future<Output = ()>>(
        &mut self,
        opener: &mut O,
        program: &Program,
        stop: Pin<&mut F>,
    ) -> Result<O::Io, Failure> {
        self.begin();
        let (kind, port, host) = self.render_open(program)?;
        let request = OpenRequest {
            kind,
            host: program.host.as_ref().map(|_| host.as_slice()),
            port,
        };
        let server = program.server_ip.then(|| opener.server_ip(&request));
        self.keep_server_ip(server.flatten());
        let opened = race(stop, self.limits.open_timeout, opener.open(request)).await;
        self.wbuf = host;
        self.finish_open(opened, port, program.host.is_some())
    }

    async fn open_datagram_pinned<O: DatagramOpener, F: Future<Output = ()>>(
        &mut self,
        opener: &mut O,
        program: &Program,
        stop: Pin<&mut F>,
    ) -> Result<O::Io, Failure> {
        self.begin();
        let (kind, port, host) = self.render_open(program)?;
        let request = OpenRequest {
            kind,
            host: program.host.as_ref().map(|_| host.as_slice()),
            port,
        };
        let server = program.server_ip.then(|| opener.server_ip(&request));
        self.keep_server_ip(server.flatten());
        let opened = race(stop, self.limits.open_timeout, opener.open(request)).await;
        self.wbuf = host;
        self.finish_open(opened, port, program.host.is_some())
    }

    /// Keeps the address that `session.server_ip` renders in the overlay,
    /// which costs memory only in a session that reads it. The listener on
    /// every address of a host names none of them.
    fn keep_server_ip(&mut self, server: Option<IpAddr>) {
        let server = server.map(|ip| ip.to_canonical());
        if let Some(ip) = server.filter(|ip| !ip.is_unspecified()) {
            let ip = Value::Str(ip.to_string());
            self.overlay.insert(SERVER_IP.into(), ip);
        }
    }

    /// Forgets the detail of an earlier run.
    fn begin(&mut self) {
        self.capture = self.budget.is_some_and(|b| b.remaining() > 0);
        self.seen = None;
        self.detail = None;
    }

    /// Renders the port and host of the opening action. The host lands in
    /// the returned buffer, which the caller hands back as the write buffer.
    fn render_open(&mut self, program: &Program) -> Result<(OpenKind, u16, Vec<u8>), Failure> {
        let port = match self.render_int(&program.port) {
            Ok(port) => port,
            Err(kind) => return Err(self.open_failure(kind, None)),
        };
        let port = u16::try_from(port).map_err(|_| {
            let kind = FailureKind::Invalid(format!("port {port} is out of range"));
            self.open_failure(kind, None)
        })?;
        let mut host = std::mem::take(&mut self.wbuf);
        host.clear();
        if let Some(t) = &program.host {
            let (mut ctx, _) = self.split();
            if let Err(source) = t.render_into(&mut ctx, &mut host) {
                self.wbuf = host;
                return Err(self.open_failure(FailureKind::Render { source }, None));
            }
        }
        let kind = match self.side {
            Side::Client => OpenKind::Connect,
            Side::Server => OpenKind::Accept,
        };
        Ok((kind, port, host))
    }

    /// Maps the outcome of an open race to the transport or a failure.
    fn finish_open<T>(
        &mut self,
        opened: Option<Result<io::Result<T>, Elapsed>>,
        port: u16,
        has_host: bool,
    ) -> Result<T, Failure> {
        let timeout_ms = millis(self.limits.open_timeout);
        let kind = match opened {
            None => FailureKind::Aborted,
            Some(Err(_)) => FailureKind::OpenTimeout { timeout_ms },
            Some(Ok(Err(e))) => FailureKind::from_open_io(e, timeout_ms),
            Some(Ok(Ok(io))) => {
                self.stats.established = true;
                return Ok(io);
            }
        };
        Err(self.open_failure(kind, Some((port, has_host))))
    }

    async fn run_pinned<S: SessionIo, D: DatagramIo, F: Future<Output = ()>>(
        &mut self,
        mut wire: Wire<'_, '_, S, D>,
        ops: &[Op],
        stop: Pin<&mut F>,
    ) -> Result<(), Failure> {
        self.keep_last = ops.iter().any(op_uses_last);
        self.pc = 0;
        self.counters.clear();
        self.begin();
        // A run that was dropped leaves its transaction, which counts nowhere.
        self.transaction = None;
        let outcome = {
            let body = self.run_ops(&mut wire, ops);
            tokio::pin!(body);
            tokio::select! {
                biased;
                () = stop => None,
                r = &mut body => Some(r),
            }
        };
        match outcome {
            Some(Ok(())) => {
                self.transaction_end();
                Ok(())
            }
            Some(Err(kind)) => {
                // A failed `send` or `expect` reported itself already.
                self.transaction_end();
                Err(self.failure(ops, kind))
            }
            None => {
                self.transaction = None;
                match wire {
                    Wire::Stream(io) => io.abort(),
                    Wire::Swap(io) => io.abort(),
                    Wire::Datagram(io) => io.close(),
                }
                Err(self.failure(ops, FailureKind::Aborted))
            }
        }
    }

    async fn run_ops<S: SessionIo, D: DatagramIo>(
        &mut self,
        wire: &mut Wire<'_, '_, S, D>,
        ops: &[Op],
    ) -> Result<(), FailureKind> {
        while let Some(op) = ops.get(self.pc) {
            match op {
                Op::Send(t) => match wire {
                    Wire::Stream(io) => self.send(*io, t).await?,
                    Wire::Swap(io) => self.send(*io, t).await?,
                    Wire::Datagram(io) => self.send_datagram(*io, t).await?,
                },
                Op::Expect { rule, timeout } => {
                    let read = match wire {
                        Wire::Stream(io) => self.expect(*io, rule, *timeout).await,
                        Wire::Swap(io) => self.expect(*io, rule, *timeout).await,
                        Wire::Datagram(io) => self.expect_datagram(*io, rule, *timeout).await,
                    };
                    match read {
                        Ok(()) => self.transaction_answered(),
                        Err(kind) => {
                            self.transaction_failed();
                            return Err(kind);
                        }
                    }
                }
                Op::Delay(d) => {
                    let fixed_ms = match d {
                        fps_flow::program::Delay::Fixed(t) => self.render_int(t)?,
                        _ => 0,
                    };
                    let dur =
                        delay::sample(d, fixed_ms, &mut self.rng).map_err(FailureKind::Invalid)?;
                    if !dur.is_zero() {
                        self.transaction_end();
                        tokio::time::sleep(dur).await;
                    }
                }
                Op::Set(binds) => {
                    for (name, t) in binds {
                        self.wbuf.clear();
                        let (mut ctx, out) = self.split();
                        t.render_into(&mut ctx, out)
                            .map_err(|source| FailureKind::Render { source })?;
                        let value = Value::from_rendered(&self.wbuf);
                        self.overlay.insert(name.clone(), value);
                    }
                }
                Op::Assert {
                    value,
                    comparison,
                    other,
                } => self.assert(value, *comparison, other)?,
                Op::LoopStart { count, end } => {
                    let n = self.render_int(count)?;
                    if n < 0 {
                        return Err(FailureKind::Invalid(format!(
                            "loop count is negative, got {n}"
                        )));
                    }
                    if n == 0 {
                        self.pc = end + 1;
                        continue;
                    }
                    self.counters.push(n);
                }
                Op::LoopEnd { start } => {
                    let Some(top) = self.counters.last_mut() else {
                        return Err(FailureKind::Invalid(
                            "invariant: loop end without a running loop".into(),
                        ));
                    };
                    *top -= 1;
                    if *top > 0 {
                        self.pc = start + 1;
                        continue;
                    }
                    self.counters.pop();
                }
                Op::Branch { arms } => {
                    let x: f64 = self.rng.gen();
                    self.pc = arms
                        .iter()
                        .find(|(c, _)| x < *c)
                        .or(arms.last())
                        .map_or(self.pc + 1, |a| a.1);
                    continue;
                }
                Op::Jump(to) => {
                    self.pc = *to;
                    continue;
                }
                Op::Close(mode) => {
                    if *mode != CloseMode::Half {
                        self.transaction_end();
                    }
                    match wire {
                        Wire::Stream(io) => self.close(*io, *mode).await?,
                        Wire::Swap(io) => self.close(*io, *mode).await?,
                        // UDP has no close handshake, so every mode releases the socket.
                        Wire::Datagram(io) => io.close(),
                    }
                }
                Op::Spawn(flow) => self.spawn(flow)?,
                Op::UpgradeTls(upgrade) => match wire {
                    Wire::Swap(io) => {
                        self.transaction_end();
                        self.upgrade_tls(io, upgrade).await?;
                    }
                    Wire::Datagram(_) => {
                        return Err(FailureKind::Invalid(
                            "tls_upgrade does not apply to UDP flows".into(),
                        ))
                    }
                    Wire::Stream(_) => {
                        return Err(FailureKind::Invalid(
                            "invariant: tls_upgrade runs over a swappable transport".into(),
                        ))
                    }
                },
            }
            self.pc += 1;
        }
        Ok(())
    }

    /// Wraps the transport in TLS through the upgrader of the session.
    ///
    /// The handshake runs under the open timeout. It fails with reason
    /// `tls_failure` when the handshake fails or times out, and with reason
    /// `internal` when the session has no upgrader or the upgrader does not
    /// know the profile. Bytes that the peer sent before the handshake and
    /// that an earlier `expect` left in the read buffer fail the upgrade too,
    /// because they would be plaintext that precedes the handshake.
    async fn upgrade_tls(
        &mut self,
        io: &mut Swappable<'_>,
        upgrade: &TlsUpgrade,
    ) -> Result<(), FailureKind> {
        let Some(upgrader) = self.upgrader else {
            return Err(FailureKind::Invalid(
                "tls_upgrade needs a TLS upgrader, which this runner does not provide".into(),
            ));
        };
        if !self.rbuf.is_empty() {
            return Err(FailureKind::Invalid(format!(
                "{} bytes are buffered before tls_upgrade, so the peer sent data before the handshake",
                self.rbuf.len()
            )));
        }
        let role = upgrade.role.unwrap_or(match self.side {
            Side::Client => TlsRole::Client,
            Side::Server => TlsRole::Server,
        });
        let server_name = match &upgrade.server_name {
            Some(t) if role == TlsRole::Client => Some(self.render_name(t)?),
            _ => None,
        };
        let request = UpgradeRequest {
            role,
            profile: &upgrade.profile,
            server_name: server_name.as_deref(),
        };
        let Some(inner) = io.take() else {
            return Err(FailureKind::from_io(io::Error::new(
                io::ErrorKind::NotConnected,
                "transport lost in an earlier upgrade",
            )));
        };
        let limit = self.limits.open_timeout;
        match tokio::time::timeout(limit, upgrader.upgrade(inner, request)).await {
            Err(_) => Err(FailureKind::Tls {
                source: io::Error::new(
                    io::ErrorKind::TimedOut,
                    format!("tls handshake timed out after {} ms", millis(limit)),
                ),
            }),
            Ok(Ok(secured)) => {
                io.put(secured);
                Ok(())
            }
            Ok(Err(UpgradeError::Unavailable(detail))) => Err(FailureKind::Invalid(detail)),
            Ok(Err(UpgradeError::Handshake(source))) => Err(FailureKind::Tls { source }),
        }
    }

    /// Fails the session unless `value` compares with `other`. Both render
    /// into the write buffer, one after the other.
    fn assert(
        &mut self,
        value: &Template,
        comparison: Comparison,
        other: &Template,
    ) -> Result<(), FailureKind> {
        self.wbuf.clear();
        let (mut ctx, out) = self.split();
        let rendered = value
            .render_into(&mut ctx, out)
            .map(|_| out.len())
            .and_then(|at| other.render_into(&mut ctx, out).map(|_| at));
        let at = rendered.map_err(|source| FailureKind::Render { source })?;
        let (value, other) = self.wbuf.split_at(at);
        if comparison.holds(value, other) {
            return Ok(());
        }
        let shown = |bytes: &[u8]| {
            let more = if bytes.len() > HEAD_BYTES { "..." } else { "" };
            format!("\"{}{more}\"", detail::head(bytes).escape_ascii())
        };
        let rule = match comparison {
            Comparison::Equals => "must equal",
            Comparison::NotEquals => "must not equal",
            Comparison::Contains => "must contain",
        };
        let text = format!("the value is {} and {rule} {}", shown(value), shown(other));
        // An answer arrived, but not the one that the scenario asks for.
        self.transaction_failed();
        Err(FailureKind::Assertion(text))
    }

    /// Renders the server name of a `tls_upgrade`. The TLS layer judges the
    /// name itself, and a name that is not text cannot reach it.
    fn render_name(&mut self, t: &Template) -> Result<String, FailureKind> {
        let (mut ctx, _) = self.split();
        let name = t
            .render_to_vec(&mut ctx)
            .map_err(|source| FailureKind::Render { source })?;
        String::from_utf8(name)
            .map_err(|_| FailureKind::Invalid("the server name of tls_upgrade is not text".into()))
    }

    /// Queues the start of the same side of `flow` with the variables that
    /// this side sees now, so the spawned flow reads every `set` so far.
    fn spawn(&mut self, flow: &str) -> Result<(), FailureKind> {
        let Some(queue) = &self.spawns else {
            return Err(FailureKind::Invalid(format!(
                "spawn of flow '{flow}' runs only in a scenario instance"
            )));
        };
        let mut vars = self.vars.clone();
        vars.extend(self.overlay.iter().map(|(k, v)| (k.clone(), v.clone())));
        queue.push(SpawnRequest {
            parent: self.flow.to_string(),
            side: self.side,
            flow: flow.to_string(),
            vars,
        });
        Ok(())
    }

    /// Renders a template and writes it. Large `fill()` bodies go out as
    /// slices of the shared filler in one vectored write, so the session
    /// copies only the bytes around them.
    async fn send<S: SessionIo>(&mut self, io: &mut S, t: &Template) -> Result<(), FailureKind> {
        self.wbuf.clear();
        self.parts.clear();
        let mut parts = std::mem::take(&mut self.parts);
        let rendered = {
            let (mut ctx, out) = self.split();
            t.render_parts(&mut ctx, out, &mut parts, VECTORED_FILL_MIN)
        };
        self.parts = parts;
        rendered.map_err(|source| FailureKind::Render { source })?;
        self.transaction_send();
        let sent = if self.parts.iter().any(|p| matches!(p, Part::Filler { .. })) {
            write_parts(io, &self.wbuf, self.filler.as_bytes(), &self.parts).await
        } else {
            io.write_all(&self.wbuf).await.map(|()| self.wbuf.len())
        };
        // A TLS layer buffers records, so the bytes leave only on flush.
        let sent = match sent {
            Ok(n) => io.flush().await.map(|()| n),
            Err(e) => Err(e),
        };
        let sent = sent.map_err(|e| {
            self.transaction_failed();
            FailureKind::from_io(e)
        })?;
        self.stats.bytes_tx += sent as u64;
        Ok(())
    }

    async fn expect<S: SessionIo>(
        &mut self,
        io: &mut S,
        rule: &StopRule,
        timeout: Duration,
    ) -> Result<(), FailureKind> {
        let deadline = Instant::now() + timeout;
        let timeout_ms = millis(timeout);
        match rule {
            StopRule::Pattern(p) => {
                let finder = memchr::memmem::Finder::new(p);
                let mut from = 0;
                loop {
                    if let Some(i) = self.rbuf.get(from..).and_then(|b| finder.find(b)) {
                        let end = from + i + p.len();
                        self.consume_into_last(end)?;
                        return Ok(());
                    }
                    // A match may start in the last pattern length minus one bytes.
                    from = self.rbuf.len().saturating_sub(p.len().saturating_sub(1));
                    if self.rbuf.len() > self.limits.max_pattern_buffer {
                        let kind = FailureKind::PatternOverflow {
                            buffered: self.rbuf.len(),
                            limit: self.limits.max_pattern_buffer,
                        };
                        return Err(self.unmet(kind, || Waited::Pattern(p.clone())));
                    }
                    if let Err(kind) = self.fill(io, deadline, timeout_ms).await {
                        return Err(self.unmet(kind, || Waited::Pattern(p.clone())));
                    }
                }
            }
            StopRule::MinBytes(t) => {
                let want = self.render_count(t, "expect min_bytes")?;
                while self.rbuf.len() < want {
                    if let Err(kind) = self.fill(io, deadline, timeout_ms).await {
                        return Err(self.unmet(kind, || Waited::MinBytes(want)));
                    }
                }
                self.consume_into_last(self.rbuf.len())
            }
            StopRule::Bytes(t) => {
                let want = self.render_count(t, "expect bytes")?;
                if self.keep_last && want > self.limits.max_last {
                    return Err(FailureKind::Invalid(format!(
                        "expect bytes {want} exceeds the last limit of {} bytes",
                        self.limits.max_last
                    )));
                }
                let buffered = want.min(self.rbuf.len());
                if self.capture {
                    self.head.clear();
                    self.head
                        .extend_from_slice(&self.rbuf[..buffered.min(HEAD_BYTES)]);
                }
                self.consume_into_last(buffered)?;
                let mut remaining = want - buffered;
                if remaining > 0 {
                    self.ensure_scratch(SMALL_SCRATCH);
                }
                while remaining > 0 {
                    let read = match timeout_at(deadline, io.read(&mut self.scratch)).await {
                        Err(_) => Err(FailureKind::ExpectTimeout {
                            timeout_ms,
                            received: want - remaining,
                        }),
                        Ok(Err(e)) => Err(FailureKind::from_io(e)),
                        Ok(Ok(0)) => Err(FailureKind::PeerClosed {
                            received: want - remaining,
                        }),
                        Ok(Ok(n)) => Ok(n),
                    };
                    let n = match read {
                        Ok(n) => n,
                        Err(kind) => return Err(self.unmet_bytes(kind, want, want - remaining)),
                    };
                    self.stats.bytes_rx += n as u64;
                    let used = n.min(remaining);
                    if self.keep_last {
                        self.last.extend_from_slice(&self.scratch[..used]);
                    }
                    if self.capture && self.head.len() < HEAD_BYTES {
                        let more = used.min(HEAD_BYTES - self.head.len());
                        self.head.extend_from_slice(&self.scratch[..more]);
                    }
                    if n > used {
                        // Bytes past the count stay for the next expect.
                        self.rbuf.extend_from_slice(&self.scratch[used..n]);
                    }
                    remaining -= used;
                    self.widen_scratch(n);
                }
                Ok(())
            }
        }
    }

    /// Notes what a failing `expect pattern` or `expect min_bytes` waited for
    /// and what its read buffer holds, and hands `kind` back.
    fn unmet(&mut self, kind: FailureKind, waited: impl FnOnce() -> Waited) -> FailureKind {
        if self.capture {
            self.seen = Some(Box::new(Cause::Expect {
                waited: waited(),
                received: self.rbuf.len(),
                head: detail::head(&self.rbuf),
            }));
        }
        kind
    }

    /// Like [`Session::unmet`] for `expect bytes`.
    fn unmet_bytes(&mut self, kind: FailureKind, want: usize, received: usize) -> FailureKind {
        if self.capture {
            self.seen = Some(Box::new(Cause::Expect {
                waited: Waited::Bytes(want),
                received,
                head: std::mem::take(&mut self.head),
            }));
        }
        kind
    }

    /// Notes what a failing `expect` of a UDP side waited for and the
    /// rejected datagram of `size` bytes, of which the scratch buffer holds
    /// the first ones.
    fn unmet_datagram(
        &mut self,
        kind: FailureKind,
        rule: &StopRule,
        want: usize,
        size: usize,
    ) -> FailureKind {
        if self.capture {
            let held = size.min(self.max_datagram());
            self.seen = Some(Box::new(Cause::Expect {
                waited: match rule {
                    StopRule::Pattern(p) => Waited::Pattern(p.clone()),
                    StopRule::Bytes(_) => Waited::Bytes(want),
                    StopRule::MinBytes(_) => Waited::MinBytes(want),
                },
                received: size,
                head: detail::head(self.scratch.get(..held).unwrap_or_default()),
            }));
        }
        kind
    }

    /// Makes the scratch buffer at least `len` bytes long.
    fn ensure_scratch(&mut self, len: usize) {
        if self.scratch.len() < len {
            self.scratch.resize(len, 0);
        }
    }

    /// Widens the scratch buffer to [`DISCARD_CHUNK`] after a read of `n`
    /// bytes that filled it: more payload is waiting, so larger reads pay.
    fn widen_scratch(&mut self, n: usize) {
        if n == self.scratch.len() && n < DISCARD_CHUNK {
            self.scratch.resize(DISCARD_CHUNK, 0);
        }
    }

    /// Renders a template and sends it as one datagram.
    async fn send_datagram<D: DatagramIo>(
        &mut self,
        io: &mut D,
        t: &Template,
    ) -> Result<(), FailureKind> {
        self.wbuf.clear();
        let (mut ctx, out) = self.split();
        t.render_into(&mut ctx, out)
            .map_err(|source| FailureKind::Render { source })?;
        if self.wbuf.len() > MAX_DATAGRAM {
            return Err(FailureKind::Invalid(format!(
                "send rendered {} bytes, above the datagram limit of {MAX_DATAGRAM} bytes",
                self.wbuf.len()
            )));
        }
        self.transaction_send();
        if let Err(e) = io.send_datagram(&self.wbuf).await {
            self.transaction_failed();
            return Err(FailureKind::from_datagram_io(e));
        }
        self.stats.bytes_tx += self.wbuf.len() as u64;
        Ok(())
    }

    /// Reads exactly one datagram, checks it against the stop rule, and
    /// consumes all of it.
    async fn expect_datagram<D: DatagramIo>(
        &mut self,
        io: &mut D,
        rule: &StopRule,
        timeout: Duration,
    ) -> Result<(), FailureKind> {
        let deadline = Instant::now() + timeout;
        // Render the size before the read, so a render error does not eat a datagram.
        let want = match rule {
            StopRule::Pattern(_) => 0,
            StopRule::Bytes(t) => self.render_count(t, "expect bytes")?,
            StopRule::MinBytes(t) => self.render_count(t, "expect min_bytes")?,
        };
        let limit = self.max_datagram();
        if self.scratch.len() < limit {
            self.scratch.resize(limit.max(DISCARD_CHUNK), 0);
        }
        let Some(buf) = self.scratch.get_mut(..limit) else {
            return Err(FailureKind::Invalid(
                "invariant: the scratch buffer holds the datagram limit".into(),
            ));
        };
        let read = match timeout_at(deadline, io.recv_datagram(buf)).await {
            Err(_) => Err(FailureKind::ExpectTimeout {
                timeout_ms: millis(timeout),
                received: 0,
            }),
            Ok(read) => read.map_err(FailureKind::from_datagram_io),
        };
        let size = match read {
            Ok(size) => size,
            Err(kind) => return Err(self.unmet_datagram(kind, rule, want, 0)),
        };
        self.stats.bytes_rx += size as u64;
        if size > limit {
            let kind = FailureKind::DatagramTooLarge { size, limit };
            return Err(self.unmet_datagram(kind, rule, want, size));
        }
        let datagram = self.scratch.get(..size).unwrap_or_default();
        let matched = match rule {
            StopRule::Pattern(p) => memchr::memmem::find(datagram, p).is_some(),
            StopRule::Bytes(_) => size == want,
            StopRule::MinBytes(_) => size >= want,
        };
        if !matched {
            let text = match rule {
                StopRule::Pattern(p) => format!("pattern {:?}", String::from_utf8_lossy(p)),
                StopRule::Bytes(_) => format!("bytes {want}"),
                StopRule::MinBytes(_) => format!("min_bytes {want}"),
            };
            let kind = FailureKind::DatagramMismatch { size, rule: text };
            return Err(self.unmet_datagram(kind, rule, want, size));
        }
        if self.keep_last {
            if size > self.limits.max_last {
                return Err(FailureKind::Invalid(format!(
                    "expect consumed {size} bytes, above the last limit of {} bytes",
                    self.limits.max_last
                )));
            }
            self.last.clear();
            self.last.extend_from_slice(datagram);
        }
        Ok(())
    }

    /// Consumes `n` buffered bytes, which become `last` when a template of
    /// the program refers to it.
    fn consume_into_last(&mut self, n: usize) -> Result<(), FailureKind> {
        if self.keep_last {
            if n > self.limits.max_last {
                return Err(FailureKind::Invalid(format!(
                    "expect consumed {n} bytes, above the last limit of {} bytes",
                    self.limits.max_last
                )));
            }
            self.last.clear();
            self.last.extend_from_slice(&self.rbuf[..n]);
        }
        self.rbuf.advance(n);
        Ok(())
    }

    /// Reads once into the read buffer before `deadline`.
    async fn fill<S: SessionIo>(
        &mut self,
        io: &mut S,
        deadline: Instant,
        timeout_ms: u64,
    ) -> Result<(), FailureKind> {
        if self.rbuf.capacity() - self.rbuf.len() < READ_CHUNK / 4 {
            self.rbuf.reserve(READ_CHUNK);
        }
        let received = self.rbuf.len();
        match timeout_at(deadline, io.read_buf(&mut self.rbuf)).await {
            Err(_) => Err(FailureKind::ExpectTimeout {
                timeout_ms,
                received,
            }),
            Ok(Err(e)) => Err(FailureKind::from_io(e)),
            Ok(Ok(0)) => Err(FailureKind::PeerClosed { received }),
            Ok(Ok(n)) => {
                self.stats.bytes_rx += n as u64;
                Ok(())
            }
        }
    }

    async fn close<S: SessionIo>(
        &mut self,
        io: &mut S,
        mode: CloseMode,
    ) -> Result<(), FailureKind> {
        match mode {
            CloseMode::Rst => {
                io.abort();
                Ok(())
            }
            CloseMode::Half => io.shutdown().await.map_err(FailureKind::from_io),
            CloseMode::Fin => {
                io.shutdown().await.map_err(FailureKind::from_io)?;
                // Drain until the peer closes, so neither side leaves data unread.
                self.rbuf.clear();
                self.ensure_scratch(SMALL_SCRATCH);
                let deadline = Instant::now() + self.limits.drain_timeout;
                loop {
                    match timeout_at(deadline, io.read(&mut self.scratch)).await {
                        Err(_) => {
                            return Err(FailureKind::DrainTimeout {
                                timeout_ms: millis(self.limits.drain_timeout),
                            })
                        }
                        Ok(Ok(0)) => return Ok(()),
                        Ok(Ok(n)) => {
                            self.stats.bytes_rx += n as u64;
                            self.widen_scratch(n);
                        }
                        Ok(Err(e)) => match FailureKind::from_io(e) {
                            // A reset after our FIN still ends the session cleanly.
                            FailureKind::Reset { .. } => return Ok(()),
                            other => return Err(other),
                        },
                    }
                }
            }
        }
    }

    /// Splits the session into a render context and the write buffer.
    fn split(&mut self) -> (RenderCtx<'_, Pcg64Mcg>, &mut Vec<u8>) {
        let Session {
            vars,
            filler,
            flow,
            session_id,
            rng,
            functions,
            overlay,
            last,
            wbuf,
            clock,
            ..
        } = self;
        (
            RenderCtx {
                vars,
                overlay,
                session_id: *session_id,
                flow,
                last,
                rng,
                filler,
                functions: &mut **functions,
                clock: *clock,
            },
            wbuf,
        )
    }

    fn render_int(&mut self, t: &Template) -> Result<i64, FailureKind> {
        let (mut ctx, _) = self.split();
        t.render_int(&mut ctx)
            .map_err(|source| FailureKind::Render { source })
    }

    fn render_count(&mut self, t: &Template, what: &str) -> Result<usize, FailureKind> {
        let n = self.render_int(t)?;
        usize::try_from(n).map_err(|_| FailureKind::Invalid(format!("{what} is negative, got {n}")))
    }

    fn open_failure(&mut self, kind: FailureKind, opened: Option<(u16, bool)>) -> Failure {
        if self.allows_detail(&kind) {
            let cause = match opened {
                Some((port, has_host)) => Cause::Open {
                    host: has_host
                        .then(|| self.wbuf[..self.wbuf.len().min(detail::TEXT_BYTES)].to_vec()),
                    port,
                },
                None => Cause::of(&kind),
            };
            self.note(detail::opener_path(self.side), self.side.opener(), cause);
        }
        Failure {
            flow: self.flow.to_string(),
            side: self.side,
            action_index: 0,
            action_type: self.side.opener(),
            reason: kind.reason(),
            kind: Box::new(kind),
        }
    }

    fn failure(&mut self, ops: &[Op], kind: FailureKind) -> Failure {
        let (action_index, action_type) = locate(ops, self.pc);
        if self.allows_detail(&kind) {
            let cause = match self.seen.take() {
                Some(seen) => *seen,
                None => Cause::of(&kind),
            };
            self.note(detail::path(ops, self.pc), action_type, cause);
        }
        Failure {
            flow: self.flow.to_string(),
            side: self.side,
            action_index,
            action_type,
            reason: kind.reason(),
            kind: Box::new(kind),
        }
    }

    /// Takes one detail from the budget for the failure `kind`. A side that
    /// the engine stopped did not fail on its own, so it takes none.
    fn allows_detail(&self, kind: &FailureKind) -> bool {
        !matches!(kind, FailureKind::Aborted) && self.budget.is_some_and(DetailBudget::take)
    }

    fn note(&mut self, path: Vec<Step>, action_type: &'static str, cause: Cause) {
        self.detail = Some(Box::new(FailureDetail {
            flow: self.flow.to_string(),
            side: self.side,
            path,
            action_type,
            cause,
        }));
    }
}

/// The transport of a running side, a byte stream or a datagram socket.
enum Wire<'w, 's, S, D> {
    Stream(&'w mut S),
    /// A byte stream that a `tls_upgrade` may replace.
    Swap(&'w mut Swappable<'s>),
    Datagram(&'w mut D),
}

/// The stream type of a UDP side, which has no stream.
enum NoStream {}

impl AsyncRead for NoStream {
    fn poll_read(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        _buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match *self.get_mut() {}
    }
}

impl AsyncWrite for NoStream {
    fn poll_write(
        self: Pin<&mut Self>,
        _cx: &mut Context<'_>,
        _data: &[u8],
    ) -> Poll<io::Result<usize>> {
        match *self.get_mut() {}
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match *self.get_mut() {}
    }

    fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match *self.get_mut() {}
    }
}

impl SessionIo for NoStream {
    fn abort(&mut self) {
        match *self {}
    }
}

/// The datagram type of a TCP side, which has no datagram socket.
enum NoDatagram {}

impl DatagramIo for NoDatagram {
    fn poll_send(&mut self, _cx: &mut Context<'_>, _datagram: &[u8]) -> Poll<io::Result<()>> {
        match *self {}
    }

    fn poll_recv(&mut self, _cx: &mut Context<'_>, _buf: &mut [u8]) -> Poll<io::Result<usize>> {
        match *self {}
    }

    fn close(&mut self) {
        match *self {}
    }
}

/// Returns the bytes of `part`, which index `out` or the filler `filler`.
fn part_bytes<'b>(part: &Part, out: &'b [u8], filler: &'b [u8]) -> io::Result<&'b [u8]> {
    let (buf, start, end) = match *part {
        Part::Out { start, end } => (out, start, end),
        Part::Filler { start, end } => (filler, start, end),
    };
    buf.get(start..end).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invariant: render part {start}..{end} lies outside its buffer"),
        )
    })
}

/// Writes every part in order and returns the number of bytes written.
///
/// A transport with vectored writes receives up to [`MAX_SLICES`] parts per
/// call, and other transports receive one part per call, so neither path
/// copies the filler slices.
async fn write_parts<W: AsyncWrite + Unpin>(
    io: &mut W,
    out: &[u8],
    filler: &[u8],
    parts: &[Part],
) -> io::Result<usize> {
    let mut total = 0;
    if !io.is_write_vectored() {
        for part in parts {
            let bytes = part_bytes(part, out, filler)?;
            io.write_all(bytes).await?;
            total += bytes.len();
        }
        return Ok(total);
    }
    // The next part to write and the bytes of it already written.
    let (mut next, mut skip) = (0, 0);
    while next < parts.len() {
        let mut slices = [IoSlice::new(&[]); MAX_SLICES];
        let mut count = 0;
        for (i, part) in parts.iter().enumerate().skip(next).take(MAX_SLICES) {
            let bytes = part_bytes(part, out, filler)?;
            let bytes = if i == next {
                bytes.get(skip..).unwrap_or_default()
            } else {
                bytes
            };
            slices[count] = IoSlice::new(bytes);
            count += 1;
        }
        let mut n = io.write_vectored(&slices[..count]).await?;
        if n == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        total += n;
        // Advance past the parts that the write finished.
        while n > 0 && next < parts.len() {
            let left = part_bytes(&parts[next], out, filler)?.len() - skip;
            if n < left {
                skip += n;
                n = 0;
            } else {
                n -= left;
                next += 1;
                skip = 0;
            }
        }
    }
    Ok(total)
}

/// Runs `open` under `timeout` and returns `None` when `stop` completes first.
async fn race<T, F: Future<Output = ()>>(
    stop: Pin<&mut F>,
    timeout: Duration,
    open: impl Future<Output = io::Result<T>>,
) -> Option<Result<io::Result<T>, Elapsed>> {
    let open = tokio::time::timeout(timeout, open);
    tokio::pin!(open);
    tokio::select! {
        biased;
        () = stop => None,
        r = &mut open => Some(r),
    }
}

/// Maps an op index to the catalog action index and action type.
///
/// The compiled program omits the opening action and adds `LoopEnd` and
/// `Jump` ops, which are not actions. The action index therefore counts the
/// ops before `pc` that are actions and adds one for the opening action.
fn locate(ops: &[Op], pc: usize) -> (usize, &'static str) {
    let pc = match ops.get(pc) {
        Some(Op::LoopEnd { start }) => *start,
        _ => pc,
    };
    // The upgrade of `transport` is no action of the author and counts as the
    // opening action.
    let index = usize::from(pc >= detail::implicit_ops(ops))
        + ops
            .iter()
            .take(pc)
            .skip(detail::implicit_ops(ops))
            .filter(|op| !matches!(op, Op::LoopEnd { .. } | Op::Jump(_)))
            .count();
    // A failure after the last op, such as an abort at the end, counts as
    // `close`.
    let kind = ops.get(pc).map_or("close", detail::name);
    (index, kind)
}

fn op_uses_last(op: &Op) -> bool {
    let mut found = false;
    op.templates(&mut |t| found |= t.uses_last());
    found
}

fn millis(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use fps_flow::Scenario;

    use super::*;

    #[test]
    fn locate_counts_actions_in_document_order() {
        let s = Scenario::parse(
            r#"
scenario: t
flows:
  - id: a
    module: m
    client:
      - connect: { port: 1 }
      - loop:
          count: 2
          do:
            - send: "x"
            - branch:
                - { p: 0.5, do: [ { delay: { ms: 1 } } ] }
                - { p: 0.5, do: [ { send: "y" } ] }
      - close: fin
"#,
        )
        .unwrap();
        let ops = &s.flows[0].client.ops;
        // connect 0, loop 1, send 2, branch 3, delay 4, send 5, close 6
        assert_eq!(locate(ops, 0), (1, "loop"));
        assert_eq!(locate(ops, 1), (2, "send"));
        assert_eq!(locate(ops, 2), (3, "branch"));
        assert_eq!(locate(ops, 3), (4, "delay"));
        assert_eq!(locate(ops, 5), (5, "send"));
        assert_eq!(locate(ops, 7), (1, "loop"));
        assert_eq!(locate(ops, 8), (6, "close"));
    }
}
