// SPDX-License-Identifier: GPL-3.0-only
//! The in memory network of `fps-agent module test`, and the environment in
//! which one scenario instance runs both sides of every flow over it.
//!
//! Every session has its own network. A `connect` reaches the `accept` of the
//! same port and transport protocol, as the listener backlog of a kernel does.
//! The network keeps, for each direction of a connection, the bytes that one
//! side wrote and the other has not read yet. For a TLS flow these are the
//! bytes above TLS, after the handshake.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap, VecDeque};
use std::future::Future;
use std::io;
use std::net::{IpAddr, Ipv4Addr};
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};

use fps_flow::program::{CloseMode, Flow, Op, Program, StopRule, L4};
use fps_flow::{FnCall, FnError, FnErrorKind, Scenario, TemplateFn};
use fps_interp::{
    BoxedIo, DatagramOpener, FlowEnv, OpenKind, OpenRequest, Opener, Side, TlsUpgrader,
    UpgradeFuture, UpgradeRequest,
};
use fps_io::memory::{datagram_pair, duplex, MemoryDatagram, MemoryIo};
use fps_io::{DatagramIo, SessionIo};
use fps_runtime::{ExtensionSet, SessionExtensions, SessionKey, TlsProfiles, Transport};
use rand::RngCore;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::oneshot;

use crate::modules::NativeFunctions;

/// Bytes that one direction of a connection holds in flight. It is larger than
/// the socket buffers of a kernel, so two sides that both send a large message
/// before they read do not block each other here.
const IN_FLIGHT: usize = 4 << 20;

/// Datagrams that one direction of a UDP flow holds.
const DATAGRAMS: usize = 1 << 16;

/// In an exact session, a side reads the last bytes of each message one at a
/// time, so it takes no byte that no `expect` asks for. A reply that is too
/// long by up to this many bytes is then counted exactly.
const EXACT_TAIL: u64 = 1024;

/// An exact session that moved this much reads in large pieces again, so a
/// session with very many messages stays fast.
const EXACT_LIMIT: u64 = 8 << 20;
/// The most bytes of one read.
const READ_ROOM: usize = 256 << 10;

/// The most messages that one session may send before the test gives it up.
const MAX_SENDS: u64 = 200_000;

/// The most bytes that one session may move before the test gives it up.
pub const MAX_SESSION_BYTES: u64 = 256 << 20;

/// What one side wrote on a connection and the other side did not read.
#[derive(Debug, Default)]
pub(super) struct Direction {
    pub(super) unread: VecDeque<u8>,
    /// The lengths of the datagrams that were not received, for a UDP flow.
    pub(super) datagrams: VecDeque<usize>,
    written: u64,
    read: u64,
    /// The stream offsets at which a `send` ended.
    ends: VecDeque<u64>,
    /// The bytes of the running `send`.
    message: Vec<u8>,
    /// Every byte of the direction, when the session is recorded.
    pub(super) transcript: Vec<u8>,
}

impl Direction {
    /// How many bytes the next read of an exact session may take.
    fn limit(&self) -> usize {
        let end = self
            .ends
            .iter()
            .copied()
            .find(|&e| e > self.read)
            .unwrap_or(self.written);
        let left = end.saturating_sub(self.read);
        usize::try_from(left.saturating_sub(EXACT_TAIL))
            .unwrap_or(usize::MAX)
            .max(1)
    }

    fn take(&mut self, n: usize) {
        self.unread.drain(..n.min(self.unread.len()));
        self.read += n as u64;
        while self.ends.front().is_some_and(|&e| e <= self.read) {
            self.ends.pop_front();
        }
    }
}

/// One connection of a session. Index 0 is the client, 1 the server.
#[derive(Debug)]
pub(super) struct Conn {
    pub(super) flow: String,
    pub(super) udp: bool,
    /// What the client wrote, then what the server wrote.
    pub(super) dir: [Direction; 2],
    /// True once the side upgraded to TLS, so its lower layer records nothing.
    tls: [bool; 2],
    /// True when the side reads with `expect min_bytes`, which takes whatever
    /// has arrived.
    pub(super) takes_all: [bool; 2],
}

/// One `send` of a recorded session.
#[derive(Debug)]
pub(super) struct Sent {
    pub(super) conn: usize,
    pub(super) side: usize,
    pub(super) bytes: Vec<u8>,
}

type Waiting = VecDeque<oneshot::Sender<End>>;

/// The network of one session.
#[derive(Debug, Default)]
pub(super) struct Net {
    pub(super) conns: Vec<Conn>,
    pub(super) sends: Vec<Sent>,
    pub(super) connects: BTreeSet<u16>,
    pub(super) accepts: BTreeSet<u16>,
    pub(super) messages: u64,
    total: u64,
    most: u64,
    /// True when the session passed a limit of the test.
    pub(super) over_limit: bool,
    record: bool,
    backlog: HashMap<(u16, bool), VecDeque<End>>,
    waiting: HashMap<(u16, bool), Waiting>,
}

type Shared = Arc<Mutex<Net>>;

fn lock(net: &Shared) -> MutexGuard<'_, Net> {
    net.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Net {
    pub(super) fn shared(record: bool, most: u64) -> Shared {
        Arc::new(Mutex::new(Net {
            record,
            most,
            ..Net::default()
        }))
    }

    fn wrote(&mut self, conn: usize, side: usize, data: &[u8]) -> io::Result<()> {
        self.total += data.len() as u64;
        if self.total > self.most {
            return Err(self.limit());
        }
        if let Some(c) = self.conns.get_mut(conn) {
            let dir = &mut c.dir[side];
            dir.written += data.len() as u64;
            if c.udp {
                dir.datagrams.push_back(data.len());
            }
            dir.unread.extend(data);
            if self.record {
                dir.message.extend_from_slice(data);
                dir.transcript.extend_from_slice(data);
            }
        }
        Ok(())
    }

    fn limit(&mut self) -> io::Error {
        self.over_limit = true;
        io::Error::other("the session passed a limit of fps-agent module test")
    }

    /// Ends the message that the side of `conn` is writing.
    fn ended(&mut self, conn: usize, side: usize) -> io::Result<()> {
        let Some(c) = self.conns.get_mut(conn) else {
            return Ok(());
        };
        let dir = &mut c.dir[side];
        if dir.ends.back() != Some(&dir.written) {
            dir.ends.push_back(dir.written);
        }
        if !dir.message.is_empty() {
            let bytes = std::mem::take(&mut dir.message);
            self.sends.push(Sent { conn, side, bytes });
        }
        self.messages += 1;
        if self.messages > MAX_SENDS {
            return Err(self.limit());
        }
        Ok(())
    }
}

/// How one side of a flow reads.
#[derive(Clone, Copy, Debug, Default)]
struct Reads {
    exact: bool,
    /// What the side reads after its own `close` counts as never read,
    /// because only the drain of `close: fin` reads then.
    drains: bool,
    takes_all: bool,
}

/// The connection and reading of the flow side that the instance is starting.
#[derive(Debug, Default)]
struct Slot {
    conn: Option<usize>,
    reads: Reads,
}

type SharedSlot = Arc<Mutex<Slot>>;

/// A transport layer of one side, which records what it carries.
pub(super) struct Tap<S> {
    inner: S,
    net: Shared,
    conn: usize,
    side: usize,
    reads: Reads,
    /// The layer above TLS.
    upper: bool,
    shut: bool,
}

impl<S> Tap<S> {
    /// The lower layer stops recording once the side runs TLS above it.
    fn records(&self) -> bool {
        self.upper
            || !lock(&self.net)
                .conns
                .get(self.conn)
                .is_some_and(|c| c.tls[self.side])
    }
}

impl<S: SessionIo> AsyncRead for Tap<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if !this.records() {
            return Pin::new(&mut this.inner).poll_read(cx, buf);
        }
        let peer = 1 - this.side;
        let limit = {
            let net = lock(&this.net);
            match net.conns.get(this.conn) {
                Some(c) if this.reads.exact && net.total < EXACT_LIMIT => c.dir[peer].limit(),
                _ => usize::MAX,
            }
        };
        // The reader may offer a buffer of the size of a whole message, and
        // the part that is handed on is zeroed first.
        let room = limit.min(buf.remaining()).min(READ_ROOM);
        if room == 0 {
            return Poll::Ready(Ok(()));
        }
        let mut part = ReadBuf::new(buf.initialize_unfilled_to(room));
        let read = Pin::new(&mut this.inner).poll_read(cx, &mut part);
        let n = part.filled().len();
        if let Poll::Ready(Ok(())) = read {
            buf.advance(n);
            if !(this.shut && this.reads.drains) {
                if let Some(c) = lock(&this.net).conns.get_mut(this.conn) {
                    c.dir[peer].take(n);
                }
            }
        }
        read
    }
}

impl<S: SessionIo> AsyncWrite for Tap<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let records = this.records();
        if records && lock(&this.net).over_limit {
            return Poll::Ready(Err(lock(&this.net).limit()));
        }
        let wrote = Pin::new(&mut this.inner).poll_write(cx, data);
        if let Poll::Ready(Ok(n)) = wrote {
            if records {
                lock(&this.net).wrote(this.conn, this.side, &data[..n])?;
            }
        }
        wrote
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let flushed = Pin::new(&mut this.inner).poll_flush(cx);
        if matches!(flushed, Poll::Ready(Ok(()))) && this.records() {
            lock(&this.net).ended(this.conn, this.side)?;
        }
        flushed
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let done = Pin::new(&mut this.inner).poll_shutdown(cx);
        if matches!(done, Poll::Ready(Ok(()))) {
            this.shut = true;
        }
        done
    }
}

impl<S: SessionIo> SessionIo for Tap<S> {
    fn abort(&mut self) {
        self.inner.abort();
    }
}

/// The datagram socket of one side, which records what it carries.
pub(super) struct DatagramTap {
    inner: MemoryDatagram,
    net: Shared,
    conn: usize,
    side: usize,
}

impl DatagramIo for DatagramTap {
    fn poll_send(&mut self, cx: &mut Context<'_>, datagram: &[u8]) -> Poll<io::Result<()>> {
        if lock(&self.net).over_limit {
            return Poll::Ready(Err(lock(&self.net).limit()));
        }
        let sent = self.inner.poll_send(cx, datagram);
        if matches!(sent, Poll::Ready(Ok(()))) {
            let mut net = lock(&self.net);
            net.wrote(self.conn, self.side, datagram)?;
            net.ended(self.conn, self.side)?;
        }
        sent
    }

    fn poll_recv(&mut self, cx: &mut Context<'_>, buf: &mut [u8]) -> Poll<io::Result<usize>> {
        let got = self.inner.poll_recv(cx, buf);
        if matches!(got, Poll::Ready(Ok(_))) {
            if let Some(c) = lock(&self.net).conns.get_mut(self.conn) {
                let dir = &mut c.dir[1 - self.side];
                if let Some(n) = dir.datagrams.pop_front() {
                    dir.take(n);
                }
            }
        }
        got
    }

    fn close(&mut self) {
        self.inner.close();
    }
}

/// The server end of a connection that waits for its `accept`.
#[derive(Debug)]
enum End {
    Stream(MemoryIo, usize),
    Datagram(MemoryDatagram, usize),
}

/// Opens one side of a flow.
pub(super) struct Open {
    net: Shared,
    slot: SharedSlot,
    flow: String,
}

/// Waits for the connection of `port`, or hands out the one that waits.
async fn accept(net: &Shared, port: u16, udp: bool) -> io::Result<End> {
    let waiting = {
        let mut net = lock(net);
        net.accepts.insert(port);
        let waits = net.backlog.get_mut(&(port, udp));
        match waits.and_then(VecDeque::pop_front) {
            Some(end) => return Ok(end),
            None => {
                let (tx, rx) = oneshot::channel();
                net.waiting.entry((port, udp)).or_default().push_back(tx);
                rx
            }
        }
    };
    waiting
        .await
        .map_err(|_| io::Error::new(io::ErrorKind::NotConnected, "the network is gone"))
}

impl Open {
    /// Adds a connection of `port` and hands its server end to the `accept`.
    fn connect(&self, port: u16, udp: bool, end: impl FnOnce(usize) -> End) -> usize {
        let mut net = lock(&self.net);
        let conn = net.conns.len();
        net.conns.push(Conn {
            flow: self.flow.clone(),
            udp,
            dir: Default::default(),
            tls: [false; 2],
            takes_all: [false; 2],
        });
        net.connects.insert(port);
        let mut end = end(conn);
        while let Some(tx) = net
            .waiting
            .get_mut(&(port, udp))
            .and_then(VecDeque::pop_front)
        {
            match tx.send(end) {
                Ok(()) => return conn,
                Err(back) => end = back,
            }
        }
        net.backlog.entry((port, udp)).or_default().push_back(end);
        conn
    }

    fn joined(&self, conn: usize, side: usize) -> Reads {
        let mut slot = lock_slot(&self.slot);
        slot.conn = Some(conn);
        if let Some(c) = lock(&self.net).conns.get_mut(conn) {
            c.takes_all[side] = slot.reads.takes_all;
        }
        slot.reads
    }

    fn tap(&self, inner: MemoryIo, conn: usize, side: usize) -> Tap<MemoryIo> {
        Tap {
            inner,
            net: Arc::clone(&self.net),
            conn,
            side,
            reads: self.joined(conn, side),
            upper: false,
            shut: false,
        }
    }
}

fn lock_slot(slot: &SharedSlot) -> MutexGuard<'_, Slot> {
    slot.lock().unwrap_or_else(PoisonError::into_inner)
}

fn wrong_end() -> io::Error {
    io::Error::other("the connection of this port has another transport")
}

/// The address that every server of the test has, from the block that RFC
/// 5737 keeps for documentation.
const SERVER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 0, 2, 10));

impl Opener for Open {
    type Io = Tap<MemoryIo>;

    fn server_ip(&self, _request: &OpenRequest<'_>) -> Option<IpAddr> {
        Some(SERVER)
    }

    fn open(&mut self, request: OpenRequest<'_>) -> impl Future<Output = io::Result<Self::Io>> {
        let (kind, port) = (request.kind, request.port);
        async move {
            match kind {
                OpenKind::Connect => {
                    let (client, server) = duplex(IN_FLIGHT);
                    let conn = self.connect(port, false, |c| End::Stream(server, c));
                    Ok(self.tap(client, conn, 0))
                }
                OpenKind::Accept => match accept(&self.net, port, false).await? {
                    End::Stream(io, conn) => Ok(self.tap(io, conn, 1)),
                    End::Datagram(..) => Err(wrong_end()),
                },
            }
        }
    }
}

impl DatagramOpener for Open {
    type Io = DatagramTap;

    fn server_ip(&self, _request: &OpenRequest<'_>) -> Option<IpAddr> {
        Some(SERVER)
    }

    async fn open(&mut self, request: OpenRequest<'_>) -> io::Result<DatagramTap> {
        let (io, conn, side) = match request.kind {
            OpenKind::Connect => {
                let (client, server) = datagram_pair(DATAGRAMS);
                let conn = self.connect(request.port, true, |c| End::Datagram(server, c));
                (client, conn, 0)
            }
            OpenKind::Accept => match accept(&self.net, request.port, true).await? {
                End::Datagram(io, conn) => {
                    // The first datagram of the peer opens the session and
                    // stays queued for the first `expect`.
                    io.readable().await?;
                    (io, conn, 1)
                }
                End::Stream(..) => return Err(wrong_end()),
            },
        };
        self.joined(conn, side);
        Ok(DatagramTap {
            inner: io,
            net: Arc::clone(&self.net),
            conn,
            side,
        })
    }
}

/// Upgrades as a run does, and records the bytes above TLS.
struct Upgrade {
    profiles: Arc<TlsProfiles>,
    net: Shared,
    slot: SharedSlot,
    side: usize,
}

impl TlsUpgrader for Upgrade {
    fn upgrade<'io>(&self, io: BoxedIo<'io>, request: UpgradeRequest<'_>) -> UpgradeFuture<'io> {
        let (conn, reads) = {
            let slot = lock_slot(&self.slot);
            (slot.conn.unwrap_or(usize::MAX), slot.reads)
        };
        if let Some(c) = lock(&self.net).conns.get_mut(conn) {
            c.tls[self.side] = true;
        }
        let (net, side) = (Arc::clone(&self.net), self.side);
        let secured = self.profiles.upgrade(io, request);
        Box::pin(async move {
            let tap = Tap {
                inner: secured.await?,
                net,
                conn,
                side,
                reads,
                upper: true,
                shut: false,
            };
            Ok(Box::new(tap) as BoxedIo<'io>)
        })
    }
}

/// The extension instances of one flow side, shared so the test can end them.
type Extensions = Rc<RefCell<Option<SessionExtensions>>>;

struct SharedFunctions(Extensions);

impl TemplateFn for SharedFunctions {
    fn render(
        &mut self,
        call: &FnCall<'_>,
        rng: &mut dyn RngCore,
        out: &mut Vec<u8>,
    ) -> Result<(), FnError> {
        match self.0.borrow_mut().as_mut() {
            Some(f) => f.render(call, rng, out),
            None => Err(FnError::new(
                FnErrorKind::Internal,
                "the extensions of this flow side already ended",
            )),
        }
    }
}

/// What the sessions of one module share, as the workers of a run do.
pub(super) struct Engine {
    pub(super) functions: NativeFunctions,
    pub(super) extensions: Option<Arc<ExtensionSet>>,
    pub(super) tls: Option<Arc<TlsProfiles>>,
}

/// The [`FlowEnv`] of one session.
pub(super) struct Env<'a> {
    engine: &'a Engine,
    scenario: Arc<Scenario>,
    pub(super) net: Shared,
    seed: u64,
    next_id: u64,
    exact: bool,
    slot: SharedSlot,
    extensions: Vec<Extensions>,
}

impl<'a> Env<'a> {
    pub(super) fn new(
        engine: &'a Engine,
        scenario: Arc<Scenario>,
        net: Shared,
        seed: u64,
        first_id: u64,
        exact: bool,
    ) -> Self {
        Env {
            engine,
            scenario,
            net,
            seed,
            next_id: first_id,
            exact,
            slot: SharedSlot::default(),
            extensions: Vec::new(),
        }
    }

    /// Ends the extension sessions, which runs their `on-close` hook.
    pub(super) fn finish(&mut self) {
        for shared in self.extensions.drain(..) {
            if let Some(functions) = shared.borrow_mut().take() {
                let _ = functions.finish(fps_wasm::CloseReason::Finished);
            }
        }
    }

    fn open(&self, flow: &Flow) -> Open {
        Open {
            net: Arc::clone(&self.net),
            slot: Arc::clone(&self.slot),
            flow: flow.id.clone(),
        }
    }
}

fn reads(program: &Program, exact: bool) -> Reads {
    let takes_all = program.ops.iter().any(|op| {
        matches!(
            op,
            Op::Expect {
                rule: StopRule::MinBytes(_),
                ..
            }
        )
    });
    Reads {
        exact: exact && !takes_all,
        drains: !program
            .ops
            .iter()
            .any(|op| matches!(op, Op::Close(CloseMode::Half))),
        takes_all,
    }
}

impl FlowEnv for Env<'_> {
    type Stream = Open;
    type Datagram = Open;

    fn stream(&mut self, flow: &Flow, _side: Side) -> Open {
        self.open(flow)
    }

    fn datagram(&mut self, flow: &Flow, _side: Side) -> Open {
        self.open(flow)
    }

    // The instance asks for the functions first for every side that it starts,
    // so this call also begins the slot of the side.
    fn functions(&mut self, flow: &Flow, side: Side) -> Box<dyn TemplateFn> {
        let program = match side {
            Side::Client => Some(&flow.client),
            Side::Server => flow.server.as_ref(),
        };
        self.slot = Arc::new(Mutex::new(Slot {
            conn: None,
            reads: program.map_or_else(Reads::default, |p| reads(p, self.exact)),
        }));
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        let native: Box<dyn TemplateFn> = Box::new(self.engine.functions.clone());
        let Some(set) = &self.engine.extensions else {
            return native;
        };
        let index = self.scenario.flows.iter().position(|f| f.id == flow.id);
        let shared = Rc::new(RefCell::new(Some(set.session_functions(
            SessionKey {
                seed: self.seed,
                session_id: id,
                side,
                scenario: Arc::clone(&self.scenario),
                flow: index.unwrap_or(0),
                transport: match flow.l4 {
                    L4::Udp => Transport::Udp,
                    L4::Tcp => Transport::Tcp,
                },
            },
            native,
        ))));
        self.extensions.push(Rc::clone(&shared));
        Box::new(SharedFunctions(shared))
    }

    fn tls_upgrader(&mut self, _flow: &Flow, side: Side) -> Option<Box<dyn TlsUpgrader>> {
        let profiles = self.engine.tls.clone()?;
        Some(Box::new(Upgrade {
            profiles,
            net: Arc::clone(&self.net),
            slot: Arc::clone(&self.slot),
            side: match side {
                Side::Client => 0,
                Side::Server => 1,
            },
        }))
    }
}
