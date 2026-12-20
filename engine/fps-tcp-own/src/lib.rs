// SPDX-License-Identifier: GPL-3.0-only
//! The own TCP stack of the engine, the second measured candidate of TRN-10.
//!
//! The stack is two [`host::Host`]s, a client side and a server side, each
//! serving a pool of hosts ([`Pools`]; by default one host at `10.0.0.1` and
//! one at `10.0.1.1`), that exchange Ethernet frames (IPv4 or IPv6, optionally with an
//! 802.1Q tag, see [`net`]) over a pair of
//! [`fps_backend_afxdp::FrameIo`] queues. The default link is the in memory
//! pair of the AF_XDP crate, so the stack needs no root, and the same code
//! runs over an AF_XDP queue in TRN-12. Sessions leave the stack as
//! [`SessionIo`].
//!
//! # What the stack does
//!
//! * Connection setup with SYN, SYN-ACK, and ACK, an MSS option, and an
//!   initial sequence number of the kind RFC 6528 describes: a counter that
//!   ticks every 4 microseconds plus a hash of the tuple and a secret.
//! * Data transfer with sequence and acknowledgment numbers, a receive window
//!   that follows the free space of the receive buffer, and window updates
//!   when the application reads.
//! * Teardown with FIN in both directions, the states FIN-WAIT-1, FIN-WAIT-2,
//!   CLOSE-WAIT, CLOSING, LAST-ACK, and TIME-WAIT, and RST for aborts, for
//!   segments to unknown connections, and for refused connections.
//! * IPv4 and IPv6 (TRN-30): the headers without options or extension headers,
//!   the IPv4 header checksum, and the TCP checksum of both families, computed
//!   and verified on every frame. The family of a connection is the family of
//!   its addresses, and a pool may have prefixes of both.
//!
//! # Loss recovery (TRN-23)
//!
//! The pure mechanisms are in [`recovery`], the state machine that uses them in
//! [`host`].
//!
//! * A round trip estimator with the retransmission timeout of RFC 6298
//!   (`SRTT`, `RTTVAR`, a timeout of `SRTT + max(G, 4 RTTVAR)` between a
//!   minimum of 200 ms and a maximum of 2 s), Karn's rule (one segment is
//!   timed at a time, and none that was sent again), and a timeout that doubles
//!   on every expiry and keeps its backoff until a valid sample arrives.
//! * Fast retransmit on the third duplicate acknowledgment (RFC 5681), with
//!   Limited Transmit (RFC 3042) on the first two.
//! * An out of order queue: segments inside the receive window that arrive
//!   behind a hole are held, the receiver repeats its ACK at once for every
//!   one of them (so the sender counts duplicates), and a FIN behind a hole is
//!   remembered until the hole fills.
//! * NewReno: slow start and congestion avoidance (RFC 5681), fast recovery
//!   with partial acknowledgments (RFC 6582), a window of 10 segments to start
//!   with (RFC 6928, [`OwnConfig::initial_cwnd_segments`]), and a window of one
//!   segment after a timeout.
//!
//! The state of these mechanisms lives in a box that a connection holds only
//! while data is in flight or queued to send, or while data waits behind a
//! hole. An idle connection holds a `None` of 8 bytes, so the per socket cost
//! stays flat; the price is that an idle connection restarts slow start from
//! the initial window and forgets `SRTT` and the slow start threshold (its
//! retransmission timeout stays).
//!
//! # What the stack leaves out, on purpose
//!
//! These are the limits that decision record 0014 has to weigh, because every
//! one of them is work that a production stack would still have to do.
//!
//! * No selective acknowledgment (TRN-24), so a window with several losses
//!   recovers one hole per round trip, and no persist timer beyond the
//!   retransmission probe. A connection is reset after 8 timeouts without any
//!   segment from the peer.
//! * No window scaling, so a window is at most 65,535 bytes, which caps the
//!   goodput at 13 Mbit/s on a round trip of 40 ms. No timestamps, no delayed
//!   acknowledgments, no Nagle (the stack sends what it has). The receiver
//!   sends a window update when a read opened the window by a segment or half
//!   the buffer since the last one it sent.
//! * No simultaneous open, no urgent data, no IP fragmentation or options, no
//!   keepalive, and no IPv6 extension headers, path MTU discovery, or ICMP.
//! * No ARP requests of its own: the neighbors are read from the tables of
//!   `fps-hosts` (HST-03), and the stack answers ARP for its own hosts. The
//!   connection table is keyed by both addresses and both ports (TRN-32).
//!   With [`OwnConfig::resolve_next_hop`] (TRN-35) the stack leaves the MAC
//!   address of every peer to the layer below it, which resolves the next hop
//!   of a peer behind a router (`fps-datapath`).
//!
//! The timers sit in a heap with at most one entry per connection, so a poll
//! with idle sockets costs the same for ten sockets and for a million, which
//! is the reason `idle_poll_us` of this stack is flat where a stack that walks
//! its socket set grows with the socket count.

#![forbid(unsafe_code)]
#![warn(missing_docs, clippy::unwrap_used, clippy::expect_used, clippy::panic)]

pub mod clock;
pub mod cubic;
pub mod host;
pub mod leases;
pub mod lockstat;
pub mod net;
pub mod pools;
pub mod profile;
pub mod rack;
pub mod recovery;
pub mod sack;
pub mod sink;
pub mod wire;

use std::collections::VecDeque;
use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::ops::{Deref, DerefMut};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::frame_pair;
use fps_backend_afxdp::FrameIo;
use fps_io::SessionIo;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::Notify;

use crate::clock::{Clock, MonotonicClock};

use host::{Host, HostCounters};
pub use host::{HostSizes, HostState};
pub use leases::{BoardError, Follower, LeaseBoard, Leases, Snapshot};
pub use lockstat::{
    monotonic_us, LockBook, LockCaller, LockMax, LockStats, FIRST_ACCEPT_QUEUE, FIRST_PASS_HOLD_US,
    FIRST_WAIT_US, HOLD_BUCKETS, LOCK_CALLERS, LOCK_CALLER_ALL,
};
use lockstat::{ns_since, LockLedger};
use net::{ETH_LEN, VLAN_TAG_LEN};
pub use pools::{Blocks, HostSlice, PoolError, Pools, Tables};
pub use profile::{OsProfile, ProfileError};
pub use recovery::CongestionControl;
pub use sink::{AcceptPermit, AcceptSink, Reserve};

/// The frames that one call of the link moves at most.
const BATCH: usize = 64;

/// Settings of an [`OwnStack`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OwnConfig {
    /// The largest IP packet, which sets the MSS to this minus 40 bytes. The
    /// link carries this plus the Ethernet header (14 bytes, 18 with a VLAN
    /// tag). A link with a smaller frame limit lowers it.
    pub mtu: usize,
    /// The receive buffer of a connection in bytes, which is also the
    /// advertised window. Above 65,535 the window needs the scale option
    /// (`window_scale`) and the peer's agreement.
    pub rcv_buffer: usize,
    /// The send buffer of a connection in bytes.
    pub snd_buffer: usize,
    /// The retransmission timeout before the first round trip sample, in
    /// microseconds.
    pub rto_us: i64,
    /// The smallest retransmission timeout, in microseconds. RFC 6298 asks
    /// for one second, which the kernel lowers to 200 ms, and so does this
    /// stack.
    pub min_rto_us: i64,
    /// The largest retransmission timeout, in microseconds.
    pub max_rto_us: i64,
    /// The initial congestion window in segments (RFC 6928 allows ten).
    pub initial_cwnd_segments: u32,
    /// The congestion control: CUBIC (RFC 9438, the default of the Linux
    /// kernel) or NewReno (RFC 5681, RFC 6582). Both run on the same loss
    /// recovery; only the window rules differ.
    pub congestion_control: CongestionControl,
    /// The timeouts in a row after which a connection is reset.
    pub max_retries: u8,
    /// How long a closed tuple is held, in microseconds. RFC 9293 says twice
    /// the maximum segment lifetime, which is minutes, and the default of the
    /// stack is one second, so a rate run does not run out of ports.
    pub time_wait_us: i64,
    /// How long an orphaned connection waits for the FIN of its peer, in
    /// microseconds.
    pub fin_wait2_us: i64,
    /// The connections of a port that handshake or wait for an accept.
    pub backlog: usize,
    /// The secret of the initial sequence number.
    pub isn_secret: u64,
    /// The frames that the in memory link holds per direction.
    pub link_depth: usize,
    /// Offer the window scale option (RFC 7323) in the handshake. It is used
    /// when the peer offers it too.
    pub window_scale: bool,
    /// Offer the timestamp option (RFC 7323), which gives a round trip sample
    /// per acknowledgment and protects against old duplicate segments (PAWS).
    pub timestamps: bool,
    /// Offer selective acknowledgment (RFC 2018) and recover with the
    /// scoreboard of RFC 6675 when the peer offers it too.
    pub sack: bool,
    /// Delay the acknowledgment of in order data until a second full segment
    /// arrives or `delayed_ack_us` has passed (RFC 1122 section 4.2.3.2,
    /// RFC 5681 section 4.2).
    pub delayed_ack: bool,
    /// The longest an acknowledgment waits, in microseconds. RFC 1122 allows
    /// 500 ms, the kernel waits 40 ms at the shortest.
    pub delayed_ack_us: i64,
    /// The operating system profile of the client side (TRN-28), or `None`
    /// for TTL 64 and the option order of the Linux kernel. A profile sets
    /// the TTL, MSS, window, window scale, and option order of the SYN, and
    /// decides which of window scaling, timestamps, and SACK the side offers,
    /// in place of `window_scale`, `timestamps`, and `sack`. See [`profile`].
    pub client_os_profile: Option<OsProfile>,
    /// The operating system profile of the server side, as above.
    pub server_os_profile: Option<OsProfile>,
    /// Leave the MAC address of every peer to the layer below the stack
    /// (TRN-35): frames to a peer carry [`net::NEXT_HOP_MAC`], and a peer
    /// need not be in the neighbor table, so a host behind a router can be
    /// reached. The datapath sets it with its neighbor resolution. With
    /// `false` the stack reads the peers from the pools, as before.
    pub resolve_next_hop: bool,
    /// Pace the sender (TRN-34): the segments of a window leave spread over a
    /// round trip, at twice the rate of the window in slow start and 1.25
    /// times in congestion avoidance, and not in one burst, which a short
    /// queue overflows. Needs a round trip sample, so the first flight goes
    /// out unpaced.
    pub pacing: bool,
    /// HyStart for CUBIC (TRN-34, as in the Linux kernel): slow start ends
    /// when the acknowledgments of a round arrive in a train that fills the
    /// pipe, or when the round trip of a round rises by a few milliseconds,
    /// before the window overflows the queue. No effect with NewReno.
    pub hystart: bool,
    /// Time based loss detection (RACK, RFC 8985, TRN-34): a segment is lost
    /// when one that was sent later has been delivered and a round trip plus
    /// a reordering window have passed. Needs SACK on the connection.
    pub rack: bool,
    /// Tail loss probes (RFC 8985 section 7, TRN-34): after two round trips
    /// without an acknowledgment the sender sends one probe segment, so that a
    /// lost tail is found by the answer to the probe and not by the
    /// retransmission timeout.
    pub tlp: bool,
}

impl OwnConfig {
    /// The switches of TRN-34 as the recovery state takes them.
    pub fn features(&self) -> rack::Features {
        rack::Features {
            pacing: self.pacing,
            hystart: self.hystart,
            rack: self.rack,
            tlp: self.tlp,
        }
    }
}

impl Default for OwnConfig {
    fn default() -> Self {
        Self {
            mtu: 1500,
            rcv_buffer: 1024 * 1024,
            snd_buffer: 1024 * 1024,
            rto_us: 200_000,
            min_rto_us: 200_000,
            max_rto_us: 2_000_000,
            initial_cwnd_segments: 10,
            congestion_control: CongestionControl::Cubic,
            max_retries: 8,
            time_wait_us: 1_000_000,
            fin_wait2_us: 10_000_000,
            backlog: 4096,
            isn_secret: 0x005E_ED0F_F1C5_0001,
            link_depth: 8192,
            window_scale: true,
            timestamps: true,
            sack: true,
            delayed_ack: true,
            delayed_ack_us: 40_000,
            client_os_profile: None,
            server_os_profile: None,
            resolve_next_hop: false,
            // TRN-34. RACK and tail loss probes are on: they remove the
            // stalls of a tail loss. HyStart is on, as with CUBIC in Linux:
            // on the hosted runner it brings a short queue to the kernel's
            // retransmissions (10.25 against 10) at no cost on the fat row,
            // and the fairness of four flows stays at the bar on the mean
            // (0.908 against 0.9). Pacing is experimental and off.
            pacing: false,
            hystart: true,
            rack: true,
            tlp: true,
        }
    }
}

/// The counters of both hosts, for tests and reports.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnCounters {
    /// The client host.
    pub client: HostCounters,
    /// The server host.
    pub server: HostCounters,
}

/// The totals of an [`OwnStack`], for the reports of the bench harness.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnStats {
    /// Sockets that the pair holds now, counted on both hosts.
    pub sockets_open: u64,
    /// The hosts that serve the client side, which is the size of its pool.
    pub client_hosts: u64,
    /// The hosts that serve the server side.
    pub server_hosts: u64,
    /// Passes of the driver that moved at least one frame or socket event.
    pub pump_passes: u64,
    /// Frames that both hosts transmitted since the pair was created.
    pub frames: u64,
    /// What the client host holds, apart from the count by state (TRN-41):
    /// the sizes of its table, timer heap, and slots. The reads are cheap.
    pub client_sizes: HostSizes,
    /// What the server host holds, as above.
    pub server_sizes: HostSizes,
    /// Locks of the stack that found it taken (TRN-41), all callers.
    pub lock_contended: u64,
    /// The time that those calls waited, in nanoseconds.
    pub lock_wait_ns: u64,
    /// The longest wait of one call since the stack began, in nanoseconds.
    /// The longest wait of a second is in [`OwnStack::take_lock_maxima`].
    pub lock_wait_max_ns: u64,
    /// The calls, waits, holds, and the histogram of the hold by kind of
    /// caller (TRN-41).
    pub locks: LockBook,
    /// The send that the lane does outside the lock (TRN-41).
    pub send: SendStats,
}

/// The time of the send of a pass, which runs with the stack lock released
/// (TRN-41): the frames of a pass go to the link in batches and the link is
/// kicked. Next to the hold of the lock it says how much of a pass left the
/// lock. Only phases that had frames to send are counted and timed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SendStats {
    /// Sends that had at least one frame to hand to the link.
    pub sends: u64,
    /// The frames that the link took.
    pub frames: u64,
    /// The time of those sends, in nanoseconds of the wall clock.
    pub ns: u64,
    /// The longest send since the stack began.
    pub max_ns: u64,
}

/// The send figures, kept in atomics because the lane thread writes them
/// while it holds no lock of the stack, and the monitor reads them without
/// taking the lock of the links.
#[derive(Default)]
struct SendFigures {
    sends: AtomicU64,
    frames: AtomicU64,
    ns: AtomicU64,
    max_ns: AtomicU64,
    /// The longest send since the last read of the maxima of the second.
    second_max_ns: AtomicU64,
}

impl SendFigures {
    fn note(&self, frames: usize, ns: u64) {
        self.sends.fetch_add(1, Ordering::Relaxed);
        self.frames.fetch_add(frames as u64, Ordering::Relaxed);
        self.ns.fetch_add(ns, Ordering::Relaxed);
        self.max_ns.fetch_max(ns, Ordering::Relaxed);
        self.second_max_ns.fetch_max(ns, Ordering::Relaxed);
    }

    fn read(&self) -> SendStats {
        SendStats {
            sends: self.sends.load(Ordering::Relaxed),
            frames: self.frames.load(Ordering::Relaxed),
            ns: self.ns.load(Ordering::Relaxed),
            max_ns: self.max_ns.load(Ordering::Relaxed),
        }
    }
}

/// The two states of the hosts of an [`OwnStack`], by connection state
/// (TRN-41). Counting them takes one pass over the connection slots.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OwnState {
    /// The client host.
    pub client: HostState,
    /// The server host.
    pub server: HostState,
}

/// A host of the stack. Its link is not here: the links live in the second
/// mutex of the stack, which only the pumping thread takes (TRN-41).
struct Endpoint {
    host: Host,
}

impl Endpoint {
    /// Takes every waiting frame from `link` and processes it.
    fn receive(&mut self, link: &mut dyn FrameIo, now: i64) -> usize {
        let host = &mut self.host;
        host.counters.slow_start.note_receive(now);
        let mut total = 0;
        loop {
            let taken = link
                .recv_batch(BATCH, &mut |frame| host.input(frame, now))
                .unwrap_or(0);
            if taken == 0 {
                return total;
            }
            total += taken;
        }
    }

    /// Fires timers and builds the frames of dirty connections, then hands the
    /// frames that the host holds to `out`, behind those that are still there.
    /// The send itself happens in [`LinkLane::send`], with the stack lock
    /// released. Returns the amount of work done.
    fn build(&mut self, now: i64, out: &mut VecDeque<Vec<u8>>) -> usize {
        let host = &mut self.host;
        let work = host.expire(now) + host.flush_dirty(now);
        if out.is_empty() {
            std::mem::swap(out, &mut host.out.queue);
        } else {
            out.append(&mut host.out.queue);
        }
        work
    }
}

/// The two links of a stack and the frames that wait for them (TRN-41). This
/// is the second mutex of the stack: only the thread that pumps takes it, so
/// a send that blocks holds up the next pass and nobody else.
struct LinkLane {
    client: Box<dyn FrameIo>,
    server: Box<dyn FrameIo>,
    /// The frames that the client host built, oldest first.
    client_out: VecDeque<Vec<u8>>,
    /// The frames that the server host built, oldest first.
    server_out: VecDeque<Vec<u8>>,
}

/// Sends the frames of `out` to `link` in batches and kicks the link when any
/// went. Returns the frames sent and the frames that the link refused (a
/// frame that the link refuses can never be sent, so it is dropped).
fn send_out(link: &mut dyn FrameIo, out: &mut VecDeque<Vec<u8>>) -> (usize, u64) {
    let mut sent = 0;
    let mut bad = 0;
    while !out.is_empty() {
        let queued = {
            let frames: Vec<&[u8]> = out.iter().take(BATCH).map(Vec::as_slice).collect();
            link.send_batch(&frames)
        };
        match queued {
            Ok(0) => break,
            Ok(count) => {
                out.drain(..count);
                sent += count;
            }
            Err(_) => {
                out.pop_front();
                bad += 1;
            }
        }
    }
    if sent > 0 {
        let _ = link.flush();
    }
    (sent, bad)
}

impl LinkLane {
    /// Sends what both hosts handed over. Returns the frames sent and the
    /// refused frames of each side.
    fn send(&mut self) -> (usize, [u64; 2]) {
        let (c, bad_c) = send_out(&mut *self.client, &mut self.client_out);
        let (s, bad_s) = send_out(&mut *self.server, &mut self.server_out);
        (c + s, [bad_c, bad_s])
    }

    fn blocked(&self) -> bool {
        !self.client_out.is_empty() || !self.server_out.is_empty()
    }
}

struct Inner {
    client: Endpoint,
    server: Endpoint,
    client_hosts: HostSlice,
    server_hosts: HostSlice,
    /// The lease boards of the sides whose pool leases (TRN-37).
    leases: Leases,
    /// The number of connects so far, which picks the next pair of hosts.
    connects: u64,
    passes: u64,
    /// Who waited for this lock and who held it (TRN-41). It lives inside the
    /// lock, so the holder updates it with plain integers.
    locks: LockLedger,
}

impl Inner {
    fn endpoint(&mut self, side: Side) -> &mut Host {
        match side {
            Side::Client => &mut self.client.host,
            Side::Server => &mut self.server.host,
        }
    }

    /// One batch of a pass under the lock: takes the frames that wait at the
    /// two links, fires timers, builds the frames of dirty connections, and
    /// hands the frames of both hosts to the lane, which sends them after the
    /// lock is released. Returns the amount of work done. The clock is read
    /// again before every step: a call can run for milliseconds (an
    /// unoptimized build takes 65 microseconds per segment) while frames go
    /// out and their acknowledgments come back, and a time read once at the
    /// start would stamp a segment and its acknowledgment with the same
    /// instant. The round trip samples then read 1 microsecond, which poisons
    /// the smallest round trip of HyStart (bug #732), and the pacing and the
    /// timers of RACK run on a time that stands still.
    fn gather(&mut self, links: &mut LinkLane, clock: &dyn Clock) -> usize {
        self.passes += 1;
        self.client.receive(&mut *links.client, clock.now_micros())
            + self.server.receive(&mut *links.server, clock.now_micros())
            + self.client.build(clock.now_micros(), &mut links.client_out)
            + self.server.build(clock.now_micros(), &mut links.server_out)
    }

    /// The pair of addresses of the next connect: the client hosts take
    /// turns, and the server host changes after each full round of them.
    fn next_pair(&mut self) -> Option<(IpAddr, IpAddr)> {
        let (n, m) = (
            u64::from(self.client_hosts.hosts()),
            u64::from(self.server_hosts.hosts()),
        );
        if n == 0 || m == 0 {
            return None;
        }
        // A host that holds no lease has no address, so the turn passes it.
        for _ in 0..n.saturating_mul(m) {
            let c = self.connects;
            self.connects = self.connects.wrapping_add(1);
            let local = self.host_ip(Side::Client, (c % n) as u32);
            let remote = self.host_ip(Side::Server, ((c / n) % m) as u32);
            if let Some(pair) = local.zip(remote) {
                return Some(pair);
            }
        }
        None
    }

    /// The address of host `i` of a side: by arithmetic for a static pool, and
    /// from the lease board for a pool that leases.
    fn host_ip(&self, side: Side, i: u32) -> Option<IpAddr> {
        let (slice, board) = match side {
            Side::Client => (&self.client_hosts, &self.leases.client),
            Side::Server => (&self.server_hosts, &self.leases.server),
        };
        match board {
            Some(b) => {
                if i >= slice.range.count {
                    return None;
                }
                b.addr_of(slice.range.offset + i).map(IpAddr::V4)
            }
            None => slice.ip(i),
        }
    }

    fn next_deadline(&self) -> Option<i64> {
        match (
            self.client.host.next_deadline(),
            self.server.host.next_deadline(),
        ) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    fn has_dirty(&self) -> bool {
        self.client.host.has_dirty() || self.server.host.has_dirty()
    }

    /// Offers the accepted connections of the listeners that have a sink to
    /// their sinks (TRN-46). Returns what left the accept queues.
    fn offer(&mut self, out: &mut Vec<host::Offered>) -> usize {
        self.server.host.take_offers(out)
    }

    /// True when a pass has something to do for the hosts that no frame and no
    /// timer tells it: connections that await work, and frames that a call
    /// queued at once without marking one (the reset of an abort, of an
    /// unlisten with connections in the accept queue, or of the drop of a
    /// session with unread data; bug #806).
    fn has_work(&self) -> bool {
        self.has_dirty()
            || !self.client.host.out.queue.is_empty()
            || !self.server.host.out.queue.is_empty()
    }
}

/// Which hosts a connect uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Target {
    /// The next pair in turn.
    Next,
    /// A client host and a server host by index.
    Hosts(usize, usize),
    /// A client host and a server host by address.
    Addrs(IpAddr, IpAddr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Client,
    Server,
}

struct Shared {
    inner: Mutex<Inner>,
    /// The links, and the frames that wait for them. Only the pumping thread
    /// takes it (TRN-41).
    links: Mutex<LinkLane>,
    /// What the sends of the lane took (TRN-41).
    send: SendFigures,
    work: Notify,
    clock: Arc<dyn Clock>,
    pumped: AtomicU64,
}

/// The lock of a stack, held by one caller. It notes the hold when it is
/// dropped (TRN-41).
struct Held<'a> {
    guard: MutexGuard<'a, Inner>,
    caller: LockCaller,
    acquired: Instant,
    timed: bool,
}

impl Deref for Held<'_> {
    type Target = Inner;
    fn deref(&self) -> &Inner {
        &self.guard
    }
}

impl DerefMut for Held<'_> {
    fn deref_mut(&mut self) -> &mut Inner {
        &mut self.guard
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        if self.timed {
            let hold = ns_since(self.acquired);
            self.guard.locks.held(self.caller, hold);
        }
    }
}

impl Held<'_> {
    /// Leaves this hold out of the figures. The lane does so for a pass that
    /// moved nothing, which holds the lock for well under a microsecond and
    /// happens millions of times a second.
    fn untimed(&mut self) {
        self.timed = false;
    }
}

impl Shared {
    /// Takes the lock for `caller`. The lane thread, the session tasks of the
    /// workers, and the accept tasks of the hub all take this one lock, and a
    /// `std` mutex is not fair, so the wait and the hold of each kind of
    /// caller are counted (TRN-41).
    fn lock(&self, caller: LockCaller) -> Held<'_> {
        self.lock_from(caller, None)
    }

    /// `began`, for a pass of the lane thread, is the instant that the lane read
    /// already. A lock that is free is taken at once, so `began` stands for the
    /// moment of the acquisition and the call reads no clock of its own.
    fn lock_from(&self, caller: LockCaller, began: Option<Instant>) -> Held<'_> {
        let (mut guard, acquired, waited) = match self.inner.try_lock() {
            Ok(guard) => (guard, began.unwrap_or_else(Instant::now), None),
            Err(std::sync::TryLockError::Poisoned(p)) => {
                (p.into_inner(), began.unwrap_or_else(Instant::now), None)
            }
            Err(std::sync::TryLockError::WouldBlock) => {
                let began = began.unwrap_or_else(Instant::now);
                let guard = self.inner.lock().unwrap_or_else(PoisonError::into_inner);
                let acquired = Instant::now();
                let waited = u64::try_from(acquired.saturating_duration_since(began).as_nanos())
                    .unwrap_or(u64::MAX);
                (guard, acquired, Some(waited))
            }
        };
        guard
            .locks
            .acquired(caller, waited.is_some(), waited.unwrap_or(0));
        Held {
            guard,
            caller,
            acquired,
            timed: true,
        }
    }

    fn now(&self) -> i64 {
        self.clock.now_micros()
    }

    /// Wakes the driver when the last operation left work for it: dirty
    /// connections, or frames queued at once, such as a reset (bug #806).
    fn kick(&self, inner: &Inner) {
        if inner.has_work() {
            self.work.notify_one();
        }
    }
}

/// The own stack: a client host and a server host joined by a frame link.
///
/// The stack is cheap to clone, and all clones share the two hosts. It makes
/// progress while a task polls [`OwnStack::drive`], or when a test calls
/// [`OwnStack::pump`].
#[derive(Clone)]
pub struct OwnStack {
    shared: Arc<Shared>,
}

impl OwnStack {
    /// Creates a stack over an in memory link, with the wall clock.
    pub fn new(config: OwnConfig) -> Self {
        Self::with_clock(config, Arc::new(MonotonicClock::new()))
    }

    /// Creates a stack over an in memory link that reads `clock`, with one
    /// client host and one server host.
    #[allow(clippy::expect_used)]
    pub fn with_clock(config: OwnConfig, clock: Arc<dyn Clock>) -> Self {
        Self::with_pools(config, Pools::pair(), clock).expect("the constant pair of pools is valid")
    }

    /// Creates a stack whose sides serve the host pools `pools`, joined by
    /// the in memory link.
    pub fn with_pools(
        config: OwnConfig,
        pools: Pools,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, PoolError> {
        let frame = config.mtu + ETH_LEN + VLAN_TAG_LEN;
        let (client, server) = frame_pair(config.link_depth.max(1), frame);
        Self::with_links_and_pools(Box::new(client), Box::new(server), config, pools, clock)
    }

    /// Creates a stack over two ends of a link, which tests use to lose or
    /// delay frames and TRN-12 uses for AF_XDP queues, with one client host
    /// and one server host.
    #[allow(clippy::expect_used)]
    pub fn with_links(
        client: Box<dyn FrameIo>,
        server: Box<dyn FrameIo>,
        config: OwnConfig,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self::with_links_and_pools(client, server, config, Pools::pair(), clock)
            .expect("the constant pair of pools is valid")
    }

    /// Creates a stack over the given links whose sides serve `pools`.
    pub fn with_links_and_pools(
        client: Box<dyn FrameIo>,
        server: Box<dyn FrameIo>,
        config: OwnConfig,
        pools: Pools,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, PoolError> {
        Self::with_links_pools_and_leases(client, server, config, pools, Leases::default(), clock)
    }

    /// Like [`OwnStack::with_links_and_pools`], for pools of which a side may
    /// lease its addresses (TRN-37). `leases` holds the board of each such
    /// side (see [`Pools::leases`]). The stations and the choice of hosts
    /// read the boards, so a host starts to work when its lease is bound and
    /// stops when it is lost.
    pub fn with_links_pools_and_leases(
        client: Box<dyn FrameIo>,
        server: Box<dyn FrameIo>,
        config: OwnConfig,
        pools: Pools,
        leases: Leases,
        clock: Arc<dyn Clock>,
    ) -> Result<Self, PoolError> {
        let mut built = pools.stations_with(&leases)?;
        if config.resolve_next_hop {
            built.client = built.client.defer_peers();
            built.server = built.server.defer_peers();
        }
        let (client_profile, server_profile) = (config.client_os_profile, config.server_os_profile);
        let overhead = ETH_LEN
            + if pools.vlan.is_some() {
                VLAN_TAG_LEN
            } else {
                0
            };
        let mtu = config
            .mtu
            .min(client.max_frame_len().saturating_sub(overhead))
            .min(server.max_frame_len().saturating_sub(overhead));
        Ok(Self {
            shared: Arc::new(Shared {
                inner: Mutex::new(Inner {
                    client: Endpoint {
                        host: Host::new(built.client, config.clone(), mtu)
                            .with_profile(client_profile),
                    },
                    server: Endpoint {
                        host: Host::new(built.server, config, mtu).with_profile(server_profile),
                    },
                    client_hosts: pools.client,
                    server_hosts: pools.server,
                    leases,
                    connects: 0,
                    passes: 0,
                    locks: LockLedger::default(),
                }),
                links: Mutex::new(LinkLane {
                    client,
                    server,
                    client_out: VecDeque::new(),
                    server_out: VecDeque::new(),
                }),
                send: SendFigures::default(),
                work: Notify::new(),
                clock,
                pumped: AtomicU64::new(0),
            }),
        })
    }

    /// Runs the hosts until nothing moves and returns whether anything did.
    /// This is one poll of the poll mode driver.
    pub fn pump(&self) -> bool {
        self.pump_timed(Instant::now())
    }

    /// Like [`OwnStack::pump`], for a lane thread that read the clock at
    /// `began` just before the call: the wait for the lock is measured from
    /// `began`, and a free lock costs no clock read. A pass that moved
    /// something is timed as a hold of the lock (TRN-41).
    pub fn pump_timed(&self, began: Instant) -> bool {
        self.pumper().pump_timed(began)
    }

    /// The handle of the thread that pumps the stack, which holds the second
    /// mutex of the stack (the links) for as long as it lives. A lane thread
    /// takes it once and passes with it, so a pass takes no second lock. Any
    /// other call of [`OwnStack::pump`] waits while it lives, so only one
    /// thread pumps a stack at a time (TRN-41).
    pub fn pumper(&self) -> Pumper<'_> {
        Pumper {
            shared: &self.shared,
            offers: Vec::new(),
            links: self
                .shared
                .links
                .lock()
                .unwrap_or_else(PoisonError::into_inner),
        }
    }

    /// The counters of both hosts.
    pub fn counters(&self) -> OwnCounters {
        let inner = self.shared.lock(LockCaller::Monitor);
        OwnCounters {
            client: inner.client.host.counters,
            server: inner.server.host.counters,
        }
    }

    fn session(
        &self,
        side: Side,
        handle: (u32, u32),
        addrs: (SocketAddr, SocketAddr),
    ) -> OwnSession {
        OwnSession {
            shared: Arc::clone(&self.shared),
            side,
            handle: Some(handle),
            addrs,
        }
    }
}

/// What a pass left behind: whether it moved anything, whether the link
/// refused frames that are still waiting, and the next deadline of the hosts.
struct Pumped {
    moved: bool,
    blocked: bool,
    deadline: Option<i64>,
}

/// The pumping thread of a stack, holding its links (TRN-41). A pass takes the
/// stack lock to receive, to fire timers, and to build frames, and hands the
/// frames of the pass to the links. It sends them, and kicks the link, with
/// the stack lock released, and takes the lock again for the next batch, so a
/// slow send holds up this thread and nobody else.
pub struct Pumper<'a> {
    shared: &'a Arc<Shared>,
    /// The connections that sinks kept room for in the batch that ran, which
    /// the pass delivers outside the lock (TRN-46).
    offers: Vec<host::Offered>,
    links: MutexGuard<'a, LinkLane>,
}

impl Pumper<'_> {
    /// One pass of the lane, with the meaning of [`OwnStack::pump_timed`].
    pub fn pump_timed(&mut self, began: Instant) -> bool {
        self.run(Some(began), false).moved
    }

    /// Runs batches until nothing moves. `deadline` asks for the next
    /// deadline of the hosts, read under the lock of the last batch.
    fn run(&mut self, mut began: Option<Instant>, deadline: bool) -> Pumped {
        let shared = self.shared;
        shared.pumped.fetch_add(1, Ordering::Relaxed);
        let mut moved = false;
        loop {
            let (built, left, next) = {
                let mut inner = shared.lock_from(LockCaller::Pass, began.take());
                let built = inner.gather(&mut self.links, &*shared.clock);
                // The connections that a sink has room for leave the accept
                // queues here, in the hold that received them. A pass that
                // finds only connections that no sink has room for moves
                // nothing, so the lane stays idle (TRN-46).
                let left = inner.offer(&mut self.offers);
                if built == 0 && left == 0 {
                    inner.untimed();
                }
                (
                    built,
                    left,
                    if deadline {
                        inner.next_deadline()
                    } else {
                        None
                    },
                )
            };
            // The stack lock is free from here: the send, its kick, and the
            // delivery run without it. The frames go first, so the link has
            // them before the session reaches its call (TRN-46).
            let (sent, bad) = if self.links.blocked() {
                let began = Instant::now();
                let out = self.links.send();
                shared.send.note(out.0, ns_since(began));
                out
            } else {
                (0, [0, 0])
            };
            for offered in self.offers.drain(..) {
                let (permit, handle, addrs) = offered.parts();
                let peer = addrs.1;
                permit.send(session_of(shared, handle, addrs), peer);
            }
            if bad != [0, 0] {
                let mut inner = shared.lock_from(LockCaller::Pass, None);
                inner.client.host.counters.bad_frames += bad[0];
                inner.server.host.counters.bad_frames += bad[1];
                inner.untimed();
            }
            if built + sent + left == 0 {
                return Pumped {
                    moved,
                    blocked: self.links.blocked(),
                    deadline: next,
                };
            }
            moved = true;
        }
    }
}

/// The session of a server side connection that a pass hands over.
fn session_of(
    shared: &Arc<Shared>,
    handle: (u32, u32),
    addrs: (SocketAddr, SocketAddr),
) -> OwnSession {
    OwnSession {
        shared: Arc::clone(shared),
        side: Side::Server,
        handle: Some(handle),
        addrs,
    }
}

impl Default for OwnStack {
    fn default() -> Self {
        Self::new(OwnConfig::default())
    }
}

/// Cancels the registration of an accept that is dropped.
struct AcceptGuard {
    shared: Arc<Shared>,
    port: u16,
    ticket: Option<u64>,
}

impl Drop for AcceptGuard {
    fn drop(&mut self) {
        if let Some(ticket) = self.ticket.take() {
            self.shared
                .lock(LockCaller::Accept)
                .endpoint(Side::Server)
                .cancel_accept(self.port, ticket);
        }
    }
}

impl OwnStack {
    /// Starts listening on `port` at the server host.
    ///
    /// A port may be listened on once at a time: listening again fails with
    /// `AddrInUse` until [`OwnStack::unlisten`] stopped the first listener.
    pub fn listen(&self, port: u16) -> io::Result<()> {
        self.shared
            .lock(LockCaller::Accept)
            .endpoint(Side::Server)
            .listen(port)
    }

    /// Starts listening on `port` at the server host with a sink (TRN-46).
    ///
    /// There is no accept task: the thread that pumps the stack offers each
    /// connection that finished its handshake to `sink` in its pass (see the
    /// [`sink`] module), so [`OwnStack::accept`] has nothing to take on this
    /// port. Fails with `AddrInUse` as [`OwnStack::listen`] does, and
    /// [`OwnStack::unlisten`] stops it and resets the connections that the sink
    /// did not take.
    pub fn listen_sink(&self, port: u16, sink: Arc<dyn AcceptSink>) -> io::Result<()> {
        self.shared
            .lock(LockCaller::Accept)
            .endpoint(Side::Server)
            .listen_sink(port, sink)
    }

    /// Stops listening on `port` at the server host and frees the port, as
    /// closing a listening socket does (TRN-33).
    ///
    /// Connections that arrived and were not accepted yet are reset, a task
    /// that waits in [`OwnStack::accept`] for the port fails with
    /// `InvalidInput`, and the port can be listened on again. Sessions that
    /// were accepted keep running. Returns `false` when the port was not
    /// listened on.
    pub fn unlisten(&self, port: u16) -> bool {
        let mut inner = self.shared.lock(LockCaller::Accept);
        let was = inner.endpoint(Side::Server).unlisten(port);
        self.shared.kick(&inner);
        was
    }

    /// Opens a session from the client host to `port` at the server host and
    /// completes when the handshake finished.
    pub fn connect(&self, port: u16) -> impl Future<Output = io::Result<OwnSession>> + Send {
        self.connect_with(Target::Next, port)
    }

    /// Opens a connection from client host `client_host` to server host
    /// `server_host` (indexes into the two slices) on `port`, over IPv4 when
    /// the pools have IPv4 prefixes and over IPv6 when they have only IPv6
    /// ones. [`OwnStack::connect_addrs`] picks the family.
    pub fn connect_hosts(
        &self,
        client_host: usize,
        server_host: usize,
        port: u16,
    ) -> impl Future<Output = io::Result<OwnSession>> + Send {
        self.connect_with(Target::Hosts(client_host, server_host), port)
    }

    /// Opens a connection from the client host that owns `local` to the server
    /// host that owns `remote` on `port`. The two addresses are of one family,
    /// which is the family of the connection (TRN-30).
    pub fn connect_addrs(
        &self,
        local: IpAddr,
        remote: IpAddr,
        port: u16,
    ) -> impl Future<Output = io::Result<OwnSession>> + Send {
        self.connect_with(Target::Addrs(local, remote), port)
    }

    fn connect_with(
        &self,
        target: Target,
        port: u16,
    ) -> impl Future<Output = io::Result<OwnSession>> + Send {
        let stack = self.clone();
        async move {
            let now = stack.shared.now();
            let handle = {
                let mut inner = stack.shared.lock(LockCaller::Connect);
                let pair = match target {
                    Target::Next => inner.next_pair(),
                    Target::Addrs(local, remote) => Some((local, remote)),
                    Target::Hosts(c, s) => u32::try_from(c)
                        .ok()
                        .zip(u32::try_from(s).ok())
                        .and_then(|(c, s)| {
                            inner
                                .host_ip(Side::Client, c)
                                .zip(inner.host_ip(Side::Server, s))
                        }),
                };
                let Some((local, remote)) = pair else {
                    return Err(io::Error::new(
                        io::ErrorKind::AddrNotAvailable,
                        "no such client or server host",
                    ));
                };
                let handle = inner
                    .endpoint(Side::Client)
                    .open(local, remote, port, now)?;
                // The connection exists now, so its two addresses are read
                // under this lock and the session keeps them (TRN-41).
                let addrs = inner
                    .endpoint(Side::Client)
                    .addrs(handle.0, handle.1)
                    .ok_or_else(not_connected)?;
                stack.shared.kick(&inner);
                (handle, addrs)
            };
            let (handle, addrs) = handle;
            let session = stack.session(Side::Client, handle, addrs);
            std::future::poll_fn(|cx| {
                let mut inner = stack.shared.lock(LockCaller::Connect);
                match inner
                    .endpoint(Side::Client)
                    .connected(handle.0, handle.1, cx.waker())
                {
                    Some(result) => Poll::Ready(result),
                    None => Poll::Pending,
                }
            })
            .await?;
            Ok(session)
        }
    }

    /// Completes with the next session that arrived at `port` on the server
    /// host.
    pub fn accept(&self, port: u16) -> impl Future<Output = io::Result<OwnSession>> + Send {
        let stack = self.clone();
        async move {
            let mut guard = AcceptGuard {
                shared: Arc::clone(&stack.shared),
                port,
                ticket: None,
            };
            let (handle, addrs) = std::future::poll_fn(|cx| {
                let mut inner = stack.shared.lock(LockCaller::Accept);
                loop {
                    let mut ticket = guard.ticket;
                    let result = inner
                        .endpoint(Side::Server)
                        .accept(port, &mut ticket, cx.waker());
                    guard.ticket = ticket;
                    match result {
                        // The addresses are read in the lock that took the
                        // session off the queue, so the hub takes the lock of
                        // the stack once for an accepted session (TRN-41). A
                        // handle whose addresses are gone is a connection
                        // that was freed already: it is skipped and the next
                        // one is taken, because an error here would end the
                        // accept task of the lane in `Datapath::listen`.
                        Ok(Some(handle)) => {
                            if let Some(addrs) =
                                inner.endpoint(Side::Server).addrs(handle.0, handle.1)
                            {
                                return Poll::Ready(Ok((handle, addrs)));
                            }
                        }
                        Ok(None) => return Poll::Pending,
                        Err(error) => return Poll::Ready(Err(error)),
                    }
                }
            })
            .await?;
            Ok(stack.session(Side::Server, handle, addrs))
        }
    }

    /// Moves frames and timers for both hosts until the future is dropped.
    /// The stack makes progress only while a task polls this future.
    pub fn drive(&self) -> impl Future<Output = ()> + Send {
        let stack = self.clone();
        async move {
            loop {
                let (moved, blocked, wait) = {
                    let pumped = stack.pumper().run(Some(Instant::now()), true);
                    let now = stack.shared.now();
                    let wait = pumped
                        .deadline
                        .map_or(1_000_000, |d| (d - now).clamp(0, 1_000_000));
                    (pumped.moved, pumped.blocked, wait)
                };
                if moved {
                    // Let the tasks that were woken run before the next pass.
                    tokio::task::yield_now().await;
                    continue;
                }
                let sleep = if blocked {
                    Duration::from_micros(50)
                } else {
                    Duration::from_micros(u64::try_from(wait).unwrap_or(0))
                };
                let _ = tokio::time::timeout(sleep, stack.shared.work.notified()).await;
            }
        }
    }

    /// The counters of the pair.
    pub fn stats(&self) -> OwnStats {
        let inner = self.shared.lock(LockCaller::Monitor);
        let locks = inner.locks.book();
        OwnStats {
            sockets_open: inner.client.host.sockets() + inner.server.host.sockets(),
            client_hosts: u64::from(inner.client_hosts.hosts()),
            server_hosts: u64::from(inner.server_hosts.hosts()),
            pump_passes: inner.passes,
            frames: inner.client.host.counters.frames_out + inner.server.host.counters.frames_out,
            client_sizes: inner.client.host.sizes(),
            server_sizes: inner.server.host.sizes(),
            lock_contended: locks.contended(),
            lock_wait_ns: locks.wait_ns(),
            lock_wait_max_ns: locks.wait_max_ns(),
            locks,
            send: self.shared.send.read(),
        }
    }

    /// The longest wait and the longest hold of each kind of caller since
    /// the last call, indexed as [`LOCK_CALLER_ALL`], and starts the next
    /// second (TRN-41). One reader calls it once a second, so that the
    /// maxima are those of the second of a line and not of the whole run.
    /// A second reader would take the maxima of the first.
    pub fn take_lock_maxima(&self) -> [LockMax; LOCK_CALLERS] {
        self.shared.lock(LockCaller::Monitor).locks.take_second()
    }

    /// The time, in microseconds of `CLOCK_MONOTONIC`, at which the accept
    /// queue of a listener of the server host first held more than
    /// [`FIRST_ACCEPT_QUEUE`] connections since the last call (0: none), which
    /// starts the next second. Read it with [`OwnStack::take_lock_maxima`],
    /// once a second, from one reader.
    pub fn take_first_accept_queue_us(&self) -> u64 {
        self.shared
            .lock(LockCaller::Monitor)
            .server
            .host
            .take_first_accept_queue_us()
    }

    /// The longest send of the lane since the last call, in nanoseconds, which
    /// starts the next second (TRN-41). Read it with
    /// [`OwnStack::take_lock_maxima`], once a second, from one reader.
    pub fn take_send_max_ns(&self) -> u64 {
        self.shared.send.second_max_ns.swap(0, Ordering::Relaxed)
    }

    /// What both hosts hold now, with the connections counted by state. This
    /// takes the lock of the stack for one pass over the connection slots, so
    /// read it once a second at most.
    pub fn state(&self) -> OwnState {
        let inner = self.shared.lock(LockCaller::Monitor);
        OwnState {
            client: inner.client.host.state(),
            server: inner.server.host.state(),
        }
    }
}

/// One session of the own stack, on the client or the server host, which
/// implements [`SessionIo`].
///
/// Closing the write side with `poll_shutdown` queues a FIN behind the data.
/// Dropping the session closes it the way a kernel close does, with a FIN, or
/// with a reset when unread data is left, and [`SessionIo::abort`] resets it.
pub struct OwnSession {
    shared: Arc<Shared>,
    side: Side,
    handle: Option<(u32, u32)>,
    /// The local and the peer address, read once when the session was
    /// accepted or connected, so that asking for them takes no lock of the
    /// stack (TRN-41). A connection never changes them.
    addrs: (SocketAddr, SocketAddr),
}

impl std::fmt::Debug for OwnSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OwnSession")
            .field("side", &self.side)
            .field("handle", &self.handle)
            .finish()
    }
}

fn not_connected() -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, "the session was aborted")
}

impl OwnSession {
    /// The address of the host of this side and the port of the session:
    /// the client host and its ephemeral port on the client side, the server
    /// host that the peer reached and the listening port on the server side.
    ///
    /// # Errors
    ///
    /// `NotConnected` after [`SessionIo::abort`].
    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.addrs().map(|(local, _)| local)
    }

    /// The address and port of the other end, which is what
    /// `KernelListener::accept` returns next to a session.
    ///
    /// # Errors
    ///
    /// `NotConnected` after [`SessionIo::abort`].
    pub fn peer_addr(&self) -> io::Result<SocketAddr> {
        self.addrs().map(|(_, peer)| peer)
    }

    fn addrs(&self) -> io::Result<(SocketAddr, SocketAddr)> {
        self.handle.ok_or_else(not_connected)?;
        Ok(self.addrs)
    }
}

impl AsyncRead for OwnSession {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let Some((id, gen)) = this.handle else {
            return Poll::Ready(Err(not_connected()));
        };
        let mut inner = this.shared.lock(LockCaller::Session);
        let slot = buf.initialize_unfilled();
        match inner.endpoint(this.side).read(id, gen, slot, cx.waker()) {
            Some(Ok(count)) => {
                buf.advance(count);
                this.shared.kick(&inner);
                Poll::Ready(Ok(()))
            }
            Some(Err(error)) => Poll::Ready(Err(error)),
            None => Poll::Pending,
        }
    }
}

impl AsyncWrite for OwnSession {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        data: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        let Some((id, gen)) = this.handle else {
            return Poll::Ready(Err(not_connected()));
        };
        let mut inner = this.shared.lock(LockCaller::Session);
        match inner.endpoint(this.side).write(id, gen, data, cx.waker()) {
            Some(result) => {
                this.shared.kick(&inner);
                Poll::Ready(result)
            }
            None => Poll::Pending,
        }
    }

    fn poll_flush(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn poll_shutdown(self: Pin<&mut Self>, _cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        let Some((id, gen)) = this.handle else {
            return Poll::Ready(Err(not_connected()));
        };
        let mut inner = this.shared.lock(LockCaller::Session);
        let result = inner.endpoint(this.side).shutdown(id, gen);
        this.shared.kick(&inner);
        Poll::Ready(result)
    }
}

impl SessionIo for OwnSession {
    fn abort(&mut self) {
        if let Some((id, gen)) = self.handle.take() {
            let mut inner = self.shared.lock(LockCaller::Session);
            inner.endpoint(self.side).abort(id, gen);
            self.shared.kick(&inner);
        }
    }
}

impl Drop for OwnSession {
    fn drop(&mut self) {
        if let Some((id, gen)) = self.handle.take() {
            let now = self.shared.now();
            let mut inner = self.shared.lock(LockCaller::Session);
            inner.endpoint(self.side).drop_app(id, gen, now);
            self.shared.kick(&inner);
        }
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    /// A sink for the tests of `listen_sink`: room for `room` sessions.
    struct Counting {
        room: std::sync::atomic::AtomicUsize,
        got: Mutex<Vec<OwnSession>>,
        asked: AtomicU64,
    }

    struct Permit(Arc<Counting>);

    impl AcceptPermit for Permit {
        fn send(self: Box<Self>, session: OwnSession, _peer: SocketAddr) {
            self.0.got.lock().expect("the lock").push(session);
        }
    }

    struct Sink(Arc<Counting>);

    impl AcceptSink for Sink {
        fn reserve(&self, _local: SocketAddr, _peer: SocketAddr) -> Reserve {
            self.0.asked.fetch_add(1, Ordering::Relaxed);
            let room = &self.0.room;
            let mut now = room.load(Ordering::Acquire);
            while now > 0 {
                match room.compare_exchange(now, now - 1, Ordering::AcqRel, Ordering::Acquire) {
                    Ok(_) => return Reserve::Room(Box::new(Permit(Arc::clone(&self.0)))),
                    Err(seen) => now = seen,
                }
            }
            Reserve::Full
        }
    }

    /// TRN-46: a pass hands a connection to the sink of its listener, keeps the
    /// ones that the sink has no room for in the accept queue and the backlog,
    /// asks once for each host that has none, and hands them over in order when
    /// room appears; an unlisten resets what it holds.
    #[test]
    fn a_pass_offers_accepted_connections_to_the_sink_and_keeps_the_rest() {
        let stack = OwnStack::default();
        let sink = Arc::new(Counting {
            room: std::sync::atomic::AtomicUsize::new(1),
            got: Mutex::new(Vec::new()),
            asked: AtomicU64::new(0),
        });
        stack
            .listen_sink(8080, Arc::new(Sink(Arc::clone(&sink))))
            .expect("listen");
        assert!(stack
            .listen_sink(8080, Arc::new(Sink(Arc::clone(&sink))))
            .is_err());
        let mut clients = Vec::new();
        let mut pumper = stack.pumper();
        for _ in 0..3 {
            let connecting = stack.connect(8080);
            let mut connecting = Box::pin(connecting);
            let waker = std::task::Waker::noop();
            let mut cx = Context::from_waker(waker);
            let session = loop {
                if let Poll::Ready(done) = connecting.as_mut().poll(&mut cx) {
                    break done.expect("connect");
                }
                pumper.pump_timed(Instant::now());
            };
            clients.push(session);
        }
        // One connection was handed over, two are held, and they count.
        for _ in 0..4 {
            pumper.pump_timed(Instant::now());
        }
        assert_eq!(sink.got.lock().expect("the lock").len(), 1);
        let sizes = stack.state().server.sizes;
        assert_eq!((sizes.accept_queued, sizes.backlog_pending), (2, 2));
        let counters = stack.counters().server;
        assert_eq!((counters.accept_handed, counters.accept_full), (1, 2));
        // A pass that finds no room moves nothing, and asks once for the host.
        let asked = sink.asked.load(Ordering::Relaxed);
        assert!(!pumper.pump_timed(Instant::now()));
        assert_eq!(sink.asked.load(Ordering::Relaxed), asked + 1);
        // Room for one: the oldest held connection is next.
        sink.room.store(1, Ordering::Release);
        assert!(pumper.pump_timed(Instant::now()));
        let got = sink.got.lock().expect("the lock");
        assert_eq!(got.len(), 2);
        assert_eq!(
            got[1].peer_addr().expect("a peer").port(),
            clients[1].local_addr().expect("a local").port()
        );
        drop(got);
        // The unlisten resets the connection that is still held.
        drop(pumper);
        assert!(stack.unlisten(8080));
        assert_eq!(stack.state().server.sizes.accept_queued, 0);
    }

    /// TRN-46 (revision of 2026-12-20): in a pass that has frames to send and
    /// a session to deliver, the frames reach the link before the sink sees the
    /// session.
    #[test]
    fn a_pass_sends_its_frames_before_it_delivers_its_sessions() {
        struct Watch {
            shared: Arc<Shared>,
            room: std::sync::atomic::AtomicUsize,
            /// The frames that the link had taken when the session arrived.
            frames_at_send: Mutex<Vec<u64>>,
            got: Mutex<Vec<OwnSession>>,
        }
        struct WatchPermit(Arc<Watch>);
        impl AcceptPermit for WatchPermit {
            fn send(self: Box<Self>, session: OwnSession, _peer: SocketAddr) {
                let frames = self.0.shared.send.frames.load(Ordering::Relaxed);
                self.0.frames_at_send.lock().expect("the lock").push(frames);
                self.0.got.lock().expect("the lock").push(session);
            }
        }
        struct WatchSink(Arc<Watch>);
        impl AcceptSink for WatchSink {
            fn reserve(&self, _local: SocketAddr, _peer: SocketAddr) -> Reserve {
                if self.0.room.swap(0, Ordering::AcqRel) > 0 {
                    Reserve::Room(Box::new(WatchPermit(Arc::clone(&self.0))))
                } else {
                    Reserve::Full
                }
            }
        }

        let stack = OwnStack::default();
        let watch = Arc::new(Watch {
            shared: Arc::clone(&stack.shared),
            room: std::sync::atomic::AtomicUsize::new(0),
            frames_at_send: Mutex::new(Vec::new()),
            got: Mutex::new(Vec::new()),
        });
        stack
            .listen_sink(8080, Arc::new(WatchSink(Arc::clone(&watch))))
            .expect("listen");
        let mut pumper = stack.pumper();
        let mut connecting = Box::pin(stack.connect(8080));
        let mut cx = Context::from_waker(std::task::Waker::noop());
        let mut client = loop {
            if let Poll::Ready(done) = connecting.as_mut().poll(&mut cx) {
                break done.expect("connect");
            }
            pumper.pump_timed(Instant::now());
        };
        // The connection waits in the accept queue: the sink has no room.
        for _ in 0..4 {
            pumper.pump_timed(Instant::now());
        }
        assert!(watch.got.lock().expect("the lock").is_empty());
        assert_eq!(stack.state().server.sizes.accept_queued, 1);

        // Room appears in the pass that also has a frame to send: the client
        // wrote.
        watch.room.store(1, Ordering::Release);
        let frames_before = stack.stats().send.frames;
        let written = Pin::new(&mut client).poll_write(&mut cx, b"hello");
        assert!(matches!(written, Poll::Ready(Ok(5))));
        assert!(pumper.pump_timed(Instant::now()));
        let seen = watch.frames_at_send.lock().expect("the lock").clone();
        assert_eq!(seen.len(), 1, "the session was delivered in the pass");
        assert!(
            seen[0] > frames_before,
            "the frames of the pass reached the link first: {} frames before, {} when \
             the sink saw the session",
            frames_before,
            seen[0]
        );
    }

    /// TRN-41: the hub asked a session for its addresses under the lock of
    /// the stack, which a busy lane holds. The addresses are known at accept
    /// and connect, so asking takes no lock.
    #[tokio::test(flavor = "current_thread")]
    async fn the_addresses_of_a_session_need_no_lock_of_the_stack() {
        let stack = OwnStack::default();
        stack.listen(8080).expect("listen");
        let driver = stack.clone();
        let task = tokio::spawn(async move { driver.drive().await });
        let (client, server) = tokio::time::timeout(Duration::from_secs(30), async {
            tokio::join!(stack.connect(8080), stack.accept(8080))
        })
        .await
        .expect("the handshake finishes");
        let (client, server) = (client.expect("connect"), server.expect("accept"));
        task.abort();

        let held = stack.shared.inner.lock().expect("the lock");
        let (done, answer) = mpsc::channel();
        let asked = std::thread::scope(|scope| {
            scope.spawn(|| {
                let all = (
                    client.local_addr(),
                    client.peer_addr(),
                    server.local_addr(),
                    server.peer_addr(),
                );
                let _ = done.send(all);
            });
            let got = answer.recv_timeout(Duration::from_secs(2));
            // Release the lock before the scope joins, so a failure shows as
            // the assertion below and not as a hang.
            drop(held);
            got
        });
        let (cl, cp, sl, sp) = asked.expect("the addresses were returned while the lock was held");
        let (cl, cp, sl, sp) = (
            cl.expect("client local"),
            cp.expect("client peer"),
            sl.expect("server local"),
            sp.expect("server peer"),
        );
        assert_eq!((cl, cp), (sp, sl));
        assert_eq!(cp.port(), 8080);
        assert!(cl.port() >= 10_000, "an ephemeral port, got {cl}");

        // The addresses survive the freeing of the connection: reset the
        // server side under the lock, so that its slot is freed, and the
        // session still answers with the addresses it read at accept.
        let (id, gen) = server.handle.expect("the server session has a handle");
        {
            let mut inner = stack.shared.lock(LockCaller::Session);
            inner.endpoint(Side::Server).abort(id, gen);
            assert!(
                inner.endpoint(Side::Server).addrs(id, gen).is_none(),
                "the connection is freed, so its handle is stale"
            );
        }
        assert_eq!(server.local_addr().expect("server local after free"), sl);
        assert_eq!(server.peer_addr().expect("server peer after free"), sp);
    }

    /// TRN-41: a wait is charged to the caller that waited and a hold to the
    /// caller that held, and the maxima of a second start again when read.
    #[test]
    fn a_wait_and_a_hold_are_charged_to_their_callers() {
        let stack = OwnStack::default();
        let before = stack.stats().locks;
        let began = Instant::now();
        let held = stack.shared.lock(LockCaller::Session);
        let reader = stack.clone();
        let wait = std::thread::spawn(move || reader.stats().locks);
        // 300 ms and not 30: the asserts want 20 ms, and a loaded machine can
        // delay the second thread by much more than 10 ms.
        std::thread::sleep(Duration::from_millis(300));
        drop(held);
        let seen = wait.join().expect("the reader finished");
        assert!(began.elapsed() >= Duration::from_millis(300));
        let _ = seen;

        let after = stack.stats().locks;
        let monitor = after.of(LockCaller::Monitor);
        assert_eq!(
            monitor.contended - before.of(LockCaller::Monitor).contended,
            1
        );
        assert!(
            monitor.wait_max_ns >= 20_000_000,
            "the monitor waited about 300 ms, got {} ns",
            monitor.wait_max_ns
        );
        let session = after.of(LockCaller::Session);
        assert_eq!(session.holds, 1);
        assert!(session.hold_max_ns >= 20_000_000);
        assert_eq!(
            session.hold_hist[HOLD_BUCKETS - 1],
            1,
            "300 ms is the last bucket"
        );
        assert_eq!(session.contended, 0, "the holder did not wait");

        let second = stack.take_lock_maxima();
        assert!(second[LockCaller::Monitor as usize].wait_ns >= 20_000_000);
        assert!(second[LockCaller::Session as usize].hold_ns >= 20_000_000);
        let again = stack.take_lock_maxima();
        assert_eq!(again[LockCaller::Monitor as usize].wait_ns, 0);
        assert_eq!(again[LockCaller::Session as usize].hold_ns, 0);
        // The totals of the stack keep the longest ones.
        assert!(stack.stats().lock_wait_max_ns >= 20_000_000);
    }

    /// TRN-41: the kinds of caller are told apart on a real handshake, a pass
    /// that moved nothing is not timed, and the address calls take no lock.
    #[tokio::test(flavor = "current_thread")]
    async fn the_callers_of_a_handshake_are_counted_apart() {
        let stack = OwnStack::default();
        stack.listen(8080).expect("listen");
        let driver = stack.clone();
        let task = tokio::spawn(async move { driver.drive().await });
        let (client, server) = tokio::time::timeout(Duration::from_secs(30), async {
            tokio::join!(stack.connect(8080), stack.accept(8080))
        })
        .await
        .expect("the handshake finishes");
        let (client, server) = (client.expect("connect"), server.expect("accept"));
        task.abort();
        let _ = task.await;
        // An empty pass is counted as a call and not timed.
        let (calls, holds) = {
            let b = stack.stats().locks;
            (b.of(LockCaller::Pass).calls, b.of(LockCaller::Pass).holds)
        };
        assert!(!stack.pump(), "nothing is left to move");
        let b = stack.stats().locks;
        assert_eq!(b.of(LockCaller::Pass).calls, calls + 1);
        assert_eq!(
            b.of(LockCaller::Pass).holds,
            holds,
            "an empty pass is not timed"
        );
        assert!(holds > 0, "the passes that moved the handshake were timed");
        assert!(b.of(LockCaller::Accept).calls >= 2, "listen and accept");
        assert!(
            b.of(LockCaller::Connect).calls >= 2,
            "open and the poll of the handshake"
        );
        // The address calls add no call of any kind.
        let total = |b: &LockBook| b.by_caller.iter().map(|s| s.calls).sum::<u64>();
        let (before, monitor_before) = (total(&b), b.of(LockCaller::Monitor).calls);
        let _ = (client.local_addr(), client.peer_addr());
        let _ = (server.local_addr(), server.peer_addr());
        let after = stack.stats().locks;
        assert_eq!(
            total(&after) - after.of(LockCaller::Monitor).calls,
            before - monitor_before,
            "no lock for the addresses"
        );
    }

    /// TRN-41 round 4: a pass that holds the lock for more than 4 ms sets the
    /// time of the first long hold of its second, and the read of the second
    /// takes it. Only positive facts are asserted against the real lock: a
    /// sleep lasts at least its time, and a test that asserted "no event" after
    /// a short sleep would depend on the scheduler (the thresholds themselves
    /// are tested on the ledger with given nanoseconds, in `lockstat`).
    #[test]
    fn the_first_long_pass_hold_is_noted_and_taken_each_second() {
        let stack = OwnStack::default();
        let pass = LockCaller::Pass as usize;
        let before = monotonic_us();
        {
            // Another caller's long hold is not a pass.
            let _held = stack.shared.lock(LockCaller::Session);
            std::thread::sleep(Duration::from_millis(6));
        }
        assert_eq!(
            stack.take_lock_maxima()[pass].first_hold_us,
            0,
            "not a pass"
        );
        {
            let _long = stack.shared.lock(LockCaller::Pass);
            std::thread::sleep(Duration::from_millis(6));
        }
        let first = stack.take_lock_maxima()[pass].first_hold_us;
        assert!(first >= before, "{first} is on the clock of monotonic_us");
        // The time was taken with the second: nothing is left for the next.
        assert_eq!(stack.take_lock_maxima()[pass].first_hold_us, 0);
        {
            let _later = stack.shared.lock(LockCaller::Pass);
            std::thread::sleep(Duration::from_millis(6));
        }
        assert!(stack.take_lock_maxima()[pass].first_hold_us >= first);
    }

    /// TRN-41 round 4: a wait above 2 ms is noted for its kind of caller, in
    /// the second of the wait.
    #[test]
    fn the_first_long_wait_is_noted_for_its_caller() {
        let stack = OwnStack::default();
        let held = stack.shared.lock(LockCaller::Session);
        let reader = stack.clone();
        let wait = std::thread::spawn(move || {
            let _ = reader.stats();
        });
        std::thread::sleep(Duration::from_millis(300));
        drop(held);
        wait.join().expect("the reader finished");
        let m = stack.take_lock_maxima();
        assert!(m[LockCaller::Monitor as usize].first_wait_us > 0);
        assert_eq!(m[LockCaller::Pass as usize].first_wait_us, 0);
        assert_eq!(m[LockCaller::Pass as usize].first_hold_us, 0);
        let next = stack.take_lock_maxima();
        assert_eq!(next[LockCaller::Monitor as usize].first_wait_us, 0, "taken");
    }

    /// TRN-41 round 4: an accept queue of one listener above 256 sets its time
    /// at the server host, a queue of 256 does not, and the sum over listeners
    /// does not count. The time resets when it is taken.
    #[tokio::test(flavor = "current_thread")]
    async fn an_accept_queue_above_256_notes_its_time() {
        let stack = OwnStack::default();
        stack.listen(9090).expect("listen");
        stack.listen(9091).expect("listen");
        let driver = stack.clone();
        let task = tokio::spawn(async move { driver.drive().await });
        let connect_n = |port: u16, n: usize| {
            let stack = stack.clone();
            async move {
                let all = (0..n).map(|_| stack.connect(port));
                let done = tokio::time::timeout(
                    Duration::from_secs(60),
                    futures_lite_join(all.collect::<Vec<_>>()),
                )
                .await
                .expect("the handshakes finish");
                done.into_iter()
                    .map(|r| r.expect("connect"))
                    .collect::<Vec<_>>()
            }
        };
        assert_eq!(FIRST_ACCEPT_QUEUE, 256);
        // 400 queued connections in all, 200 of each listener: no event.
        let mut held = connect_n(9090, 200).await;
        held.extend(connect_n(9091, 200).await);
        assert_eq!(stack.take_first_accept_queue_us(), 0, "per listener");
        // 256 of one listener: no event; the 257th: the event.
        held.extend(connect_n(9090, 56).await);
        assert_eq!(stack.take_first_accept_queue_us(), 0, "256");
        let before = monotonic_us();
        held.extend(connect_n(9090, 1).await);
        let first = stack.take_first_accept_queue_us();
        assert!(first >= before, "257 queued connections");
        // Taken: the second is over. A queue that stays above 256 is an event
        // of the next second at its next push.
        assert_eq!(stack.take_first_accept_queue_us(), 0);
        held.extend(connect_n(9090, 1).await);
        assert!(stack.take_first_accept_queue_us() >= first);
        task.abort();
        let _ = task.await;
    }

    /// True when the driver of `stack` would wake at once: `kick` stored a
    /// permit in `work`. Polling the wait takes the permit.
    fn driver_woken(stack: &OwnStack) -> bool {
        let mut cx = Context::from_waker(std::task::Waker::noop());
        let notified = stack.shared.work.notified();
        let mut notified = std::pin::pin!(notified);
        notified.as_mut().poll(&mut cx).is_ready()
    }

    /// Pumps `stack` until the handshake of `connecting` finished.
    fn handshake(
        stack: &OwnStack,
        connecting: &mut Pin<Box<impl Future<Output = io::Result<OwnSession>>>>,
    ) -> OwnSession {
        let mut cx = Context::from_waker(std::task::Waker::noop());
        for _ in 0..16 {
            stack.pump();
            if let Poll::Ready(session) = connecting.as_mut().poll(&mut cx) {
                while stack.pump() {}
                return session.expect("connect");
            }
        }
        panic!("the handshake did not finish");
    }

    /// Bug #806: an abort, an unlisten with a connection in the accept queue,
    /// and the drop of a session with unread data queue a reset at once and
    /// mark no connection dirty. `kick` wakes the driver for them, so the
    /// reset leaves now and not at the next timer of the driver (up to 1 s).
    /// The clock is manual, so no timer fires in the test.
    #[tokio::test(flavor = "current_thread")]
    async fn kick_wakes_the_driver_for_a_reset_that_marks_nothing_dirty() {
        let clock = Arc::new(crate::clock::ManualClock::new());
        let stack = OwnStack::with_clock(OwnConfig::default(), clock);
        let mut cx = Context::from_waker(std::task::Waker::noop());
        let mut bytes = [0u8; 8];

        // An abort of an established connection.
        stack.listen(8080).expect("listen");
        let mut connecting = Box::pin(stack.connect(8080));
        let mut client = handshake(&stack, &mut connecting);
        let mut server = match Box::pin(stack.accept(8080)).as_mut().poll(&mut cx) {
            Poll::Ready(s) => s.expect("accept"),
            Poll::Pending => panic!("the connection waits in the queue"),
        };
        let _ = driver_woken(&stack);
        SessionIo::abort(&mut client);
        {
            let held = stack.shared.lock(LockCaller::Monitor);
            assert!(!held.has_dirty(), "the abort marked nothing dirty");
            assert!(held.has_work(), "it queued a reset");
        }
        assert!(driver_woken(&stack), "kick woke the driver for the abort");
        while stack.pump() {}
        let read = Pin::new(&mut server).poll_read(&mut cx, &mut ReadBuf::new(&mut bytes));
        assert!(matches!(read, Poll::Ready(Err(_))), "the peer was reset");

        // An unlisten with a connection that waits in the accept queue.
        stack.listen(8081).expect("listen");
        let mut connecting = Box::pin(stack.connect(8081));
        let _waiting = handshake(&stack, &mut connecting);
        assert_eq!(stack.state().server.sizes.accept_queued, 1);
        let _ = driver_woken(&stack);
        assert!(stack.unlisten(8081));
        {
            let held = stack.shared.lock(LockCaller::Monitor);
            assert!(!held.has_dirty(), "the unlisten marked nothing dirty");
            assert!(held.has_work(), "it queued a reset");
        }
        assert!(
            driver_woken(&stack),
            "kick woke the driver for the unlisten"
        );
        while stack.pump() {}

        // The drop of a session with unread data.
        stack.listen(8082).expect("listen");
        let mut connecting = Box::pin(stack.connect(8082));
        let mut client = handshake(&stack, &mut connecting);
        let server = match Box::pin(stack.accept(8082)).as_mut().poll(&mut cx) {
            Poll::Ready(s) => s.expect("accept"),
            Poll::Pending => panic!("the connection waits in the queue"),
        };
        let wrote = Pin::new(&mut client).poll_write(&mut cx, b"unread");
        assert!(matches!(wrote, Poll::Ready(Ok(6))));
        while stack.pump() {}
        let _ = driver_woken(&stack);
        drop(server);
        {
            let held = stack.shared.lock(LockCaller::Monitor);
            assert!(!held.has_dirty(), "the drop marked nothing dirty");
            assert!(held.has_work(), "it queued a reset");
        }
        assert!(driver_woken(&stack), "kick woke the driver for the drop");
        while stack.pump() {}
        let read = Pin::new(&mut client).poll_read(&mut cx, &mut ReadBuf::new(&mut bytes));
        assert!(matches!(read, Poll::Ready(Err(_))), "the peer was reset");
    }

    /// Polls the futures together on the current task.
    async fn futures_lite_join<F: Future>(fs: Vec<F>) -> Vec<F::Output> {
        let mut out = Vec::new();
        let mut pinned: Vec<_> = fs.into_iter().map(Box::pin).collect();
        let mut done: Vec<Option<F::Output>> = (0..pinned.len()).map(|_| None).collect();
        std::future::poll_fn(|cx| {
            let mut left = false;
            for (f, d) in pinned.iter_mut().zip(done.iter_mut()) {
                if d.is_none() {
                    match f.as_mut().poll(cx) {
                        std::task::Poll::Ready(v) => *d = Some(v),
                        std::task::Poll::Pending => left = true,
                    }
                }
            }
            if left {
                std::task::Poll::Pending
            } else {
                std::task::Poll::Ready(())
            }
        })
        .await;
        out.extend(done.into_iter().flatten());
        out
    }
}
