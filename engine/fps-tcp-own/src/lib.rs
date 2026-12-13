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
pub mod wire;

use std::collections::VecDeque;
use std::future::Future;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::ops::{Deref, DerefMut};
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::frame_pair;
use fps_backend_afxdp::FrameIo;
use fps_io::SessionIo;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::sync::Notify;

use crate::clock::{Clock, MonotonicClock};

use host::{Host, HostCounters, NO_DEADLINE};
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
    /// The receive that the lane does outside the lock (TRN-41 round 4,
    /// change 3).
    pub recv: RecvStats,
    /// The passes of the lane that took no lock of the stack: no frame for a
    /// host, no connection that awaited work, and no timer that was due
    /// (TRN-41). The passes that did are the `calls` of `locks` for the
    /// `Pass` caller, and `pump_passes` counts their batches.
    pub pass_free: u64,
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

/// The time of the receive of a pass, which runs with the stack lock released
/// (TRN-41 round 4, change 3): the look at both links, the frames of other
/// lanes handed on, and the hooks of the links. It is the counterpart of
/// [`SendStats`]. Only receives that brought work are counted and timed, so
/// the empty passes read no clock for it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RecvStats {
    /// Receives that brought work: frames off a queue, or what a hook did.
    pub recvs: u64,
    /// The time of those receives, in nanoseconds of the wall clock, from the
    /// start of the look at the links to its end.
    pub ns: u64,
    /// The longest receive since the stack began.
    pub max_ns: u64,
}

/// The receive figures, kept as the send figures are.
#[derive(Default)]
struct RecvFigures {
    recvs: AtomicU64,
    ns: AtomicU64,
    max_ns: AtomicU64,
    /// The longest receive since the last read of the maxima of the second.
    second_max_ns: AtomicU64,
}

impl RecvFigures {
    fn note(&self, ns: u64) {
        self.recvs.fetch_add(1, Ordering::Relaxed);
        self.ns.fetch_add(ns, Ordering::Relaxed);
        self.max_ns.fetch_max(ns, Ordering::Relaxed);
        self.second_max_ns.fetch_max(ns, Ordering::Relaxed);
    }

    fn read(&self) -> RecvStats {
        RecvStats {
            recvs: self.recvs.load(Ordering::Relaxed),
            ns: self.ns.load(Ordering::Relaxed),
            max_ns: self.max_ns.load(Ordering::Relaxed),
        }
    }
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
    /// Processes the frames that the lane took from the link without the
    /// lock, and notes the largest gap between two looks of the lane at the
    /// links since the last batch. Returns the number of frames processed.
    fn ingest(&mut self, rx: &RxBuf, now: i64, gap_us: u64) -> usize {
        let host = &mut self.host;
        host.counters.slow_start.note_gap(gap_us);
        for frame in rx.frames() {
            host.input(frame, now);
        }
        rx.len()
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

/// The frames that the lane took from a link for its own host, one after the
/// other in one buffer, so that taking them allocates nothing once the buffer
/// has grown (TRN-41).
#[derive(Default)]
struct RxBuf {
    data: Vec<u8>,
    /// The end of each frame in `data`.
    ends: Vec<usize>,
}

impl RxBuf {
    fn push(&mut self, frame: &[u8]) {
        self.data.extend_from_slice(frame);
        self.ends.push(self.data.len());
    }

    fn len(&self) -> usize {
        self.ends.len()
    }

    fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    fn clear(&mut self) {
        self.data.clear();
        self.ends.clear();
    }

    fn frames(&self) -> impl Iterator<Item = &[u8]> {
        let mut begin = 0;
        self.ends.iter().map(move |&end| {
            let frame = &self.data[begin..end];
            begin = end;
            frame
        })
    }
}

/// The most batches that one look at a link takes, so that a link that never
/// runs dry does not keep the lane from sending and from giving the hosts
/// their turn.
const RX_BATCHES: usize = 16;

/// Takes the frames that wait at `link` into `rx`. The link hands on the
/// frames of other lanes and runs its hooks inside this call, and the stack
/// lock is not held. Returns what the link counts as work: the frames that
/// came off the queue and what its hooks did.
fn take_frames(link: &mut dyn FrameIo, rx: &mut RxBuf) -> usize {
    let mut total = 0;
    for _ in 0..RX_BATCHES {
        let taken = link
            .recv_batch(BATCH, &mut |frame| rx.push(frame))
            .unwrap_or(0);
        if taken == 0 {
            break;
        }
        total += taken;
    }
    total
}

/// The two links of a stack and the frames that wait for them (TRN-41). This
/// is the second mutex of the stack: only the thread that pumps takes it, so
/// a send or a receive that blocks holds up the next pass and nobody else.
struct LinkLane {
    client: Box<dyn FrameIo>,
    server: Box<dyn FrameIo>,
    /// The frames that the client host built, oldest first.
    client_out: VecDeque<Vec<u8>>,
    /// The frames that the server host built, oldest first.
    server_out: VecDeque<Vec<u8>>,
    /// The frames taken from the client link and not yet given to the host.
    client_rx: RxBuf,
    /// The frames taken from the server link and not yet given to the host.
    server_rx: RxBuf,
    /// When the lane last looked at the links.
    last_look: Option<Instant>,
    /// The largest gap between two looks since the last batch under the lock,
    /// in microseconds. It is for the diagnostic of the slow start, which the
    /// hosts could keep from the clock of every receive when every pass took
    /// the lock, and cannot now ([`host::SlowStartDiag::note_gap`]).
    max_gap_us: u64,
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

    /// Takes the waiting frames of both links, with no lock of the stack.
    /// Returns the work that the links report.
    fn receive(&mut self) -> usize {
        take_frames(&mut *self.client, &mut self.client_rx)
            + take_frames(&mut *self.server, &mut self.server_rx)
    }

    /// Notes a look at the links at `at`.
    fn look(&mut self, at: Instant) {
        if let Some(prev) = self.last_look {
            let gap =
                u64::try_from(at.saturating_duration_since(prev).as_micros()).unwrap_or(u64::MAX);
            self.max_gap_us = self.max_gap_us.max(gap);
        }
        self.last_look = Some(at);
    }

    /// True when a frame came for one of the hosts.
    fn has_rx(&self) -> bool {
        !self.client_rx.is_empty() || !self.server_rx.is_empty()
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
    /// The hosts that this hold of the lock reached through
    /// [`Inner::endpoint`]: bit 0 the client, bit 1 the server. The end of a
    /// call reads the change flags of these hosts only, and none when the
    /// call reached no host (TRN-41 round 4, change 3b).
    touched: u8,
    /// The full recomputations of the cache of [`Wake`] ([`Inner::publish`]),
    /// which only the pass makes. Tests count them.
    #[cfg(test)]
    publish_scans: u64,
}

impl Inner {
    fn endpoint(&mut self, side: Side) -> &mut Host {
        match side {
            Side::Client => {
                self.touched |= TOUCHED_CLIENT;
                &mut self.client.host
            }
            Side::Server => {
                self.touched |= TOUCHED_SERVER;
                &mut self.server.host
            }
        }
    }

    /// One batch of a pass under the lock: gives the hosts the frames that the
    /// lane took from the links, fires timers, builds the frames of dirty
    /// connections, and hands the frames of both hosts to the lane, which
    /// sends them after the lock is released. Returns the amount of work done.
    /// The clock is read again before every step: a call can run for
    /// milliseconds (an unoptimized build takes 65 microseconds per segment)
    /// while frames go out and their acknowledgments come back, and a time
    /// read once at the start would stamp a segment and its acknowledgment
    /// with the same instant. The round trip samples then read 1 microsecond,
    /// which poisons the smallest round trip of HyStart (bug #732), and the
    /// pacing and the timers of RACK run on a time that stands still.
    fn gather(&mut self, links: &mut LinkLane, clock: &dyn Clock) -> usize {
        self.passes += 1;
        let gap = std::mem::take(&mut links.max_gap_us);
        let work = self
            .client
            .ingest(&links.client_rx, clock.now_micros(), gap)
            + self
                .server
                .ingest(&links.server_rx, clock.now_micros(), gap);
        links.client_rx.clear();
        links.server_rx.clear();
        work + self.client.build(clock.now_micros(), &mut links.client_out)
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

    /// True when a pass has something to do for the hosts that no frame and no
    /// timer tells it: connections that await work, and frames that a call
    /// queued at once (the reset of an abort, say) without marking one.
    fn has_work(&self) -> bool {
        self.has_dirty()
            || !self.client.host.out.queue.is_empty()
            || !self.server.host.out.queue.is_empty()
    }

    /// True when this hold of the lock marked a connection dirty or queued a
    /// frame in a host that it reached. It reads two flags of each such host
    /// and scans nothing.
    fn work_changed(&self) -> bool {
        (self.touched & TOUCHED_CLIENT != 0 && self.client.host.work_changed())
            || (self.touched & TOUCHED_SERVER != 0 && self.server.host.work_changed())
    }

    /// The pass writes what it needs to know without the lock into `wake`,
    /// from the hosts, before it releases the lock: whether a host holds work,
    /// and the earliest deadline of the timers. This is the one scan of the
    /// hosts at an unlock, and only the pass makes it (TRN-41 round 4, change
    /// 3b). The cache is that of the last unlock of a pass, plus what the
    /// calls since then published with [`Inner::publish_changes`].
    fn publish(&mut self, wake: &Wake) {
        #[cfg(test)]
        {
            self.publish_scans += 1;
        }
        let work = self.has_work();
        if wake.work.load(Ordering::Relaxed) != work {
            wake.work.store(work, Ordering::Release);
        }
        let deadline = self.next_deadline().unwrap_or(NO_DEADLINE);
        if wake.deadline.load(Ordering::Relaxed) != deadline {
            wake.deadline.store(deadline, Ordering::Release);
        }
        // The flags are spent: what they told is in the cache now.
        let _ = self.client.host.take_changes();
        let _ = self.server.host.take_changes();
        self.touched = 0;
    }

    /// A caller other than the pass writes into `wake` only what its call
    /// changed: `work` when it marked a connection dirty or queued a frame,
    /// and `deadline` when it armed a timer earlier than the cached one. A
    /// call that changed nothing reads no host and writes nothing, and a call
    /// that reached one host reads the flags of that host only, which it has
    /// just used. A call never clears `work` or raises `deadline`: that is the
    /// pass's, at its release (TRN-41 round 4, change 3b).
    fn publish_changes(&mut self, wake: &Wake) {
        let touched = std::mem::take(&mut self.touched);
        if touched == 0 {
            return;
        }
        let mut work = false;
        let mut earliest = NO_DEADLINE;
        if touched & TOUCHED_CLIENT != 0 {
            let c = self.client.host.take_changes();
            work |= c.work;
            earliest = earliest.min(c.earliest);
        }
        if touched & TOUCHED_SERVER != 0 {
            let c = self.server.host.take_changes();
            work |= c.work;
            earliest = earliest.min(c.earliest);
        }
        if work && !wake.work.load(Ordering::Relaxed) {
            wake.work.store(true, Ordering::Release);
        }
        if earliest < wake.deadline.load(Ordering::Relaxed) {
            wake.deadline.store(earliest, Ordering::Release);
        }
    }
}

/// The bits of [`Inner::touched`].
const TOUCHED_CLIENT: u8 = 1;
const TOUCHED_SERVER: u8 = 2;

/// What the pumping thread reads without the stack lock to decide whether a
/// pass needs it (TRN-41). Both fields are written under the lock, by the
/// holder, before it releases it. The pass recomputes both from the hosts
/// ([`Inner::publish`]); every other caller adds only what its call changed:
/// `work` when it marked a connection dirty or queued a frame, and `deadline`
/// when it armed a timer earlier than the cached one
/// ([`Inner::publish_changes`], round 4 change 3b).
struct Wake {
    /// Set when a call left work for the hosts: dirty connections, or frames
    /// in the queue of a host.
    work: AtomicBool,
    /// The earliest deadline of the timers of both hosts, which may be stale,
    /// or [`NO_DEADLINE`].
    deadline: AtomicI64,
}

impl Wake {
    fn new() -> Self {
        Self {
            work: AtomicBool::new(false),
            deadline: AtomicI64::new(NO_DEADLINE),
        }
    }

    /// True when a pass must take the lock for the hosts: a call left work, or
    /// a timer is due at `now`. Reads the clock only when a timer is armed.
    fn needs_pass(&self, clock: &dyn Clock) -> bool {
        if self.work.load(Ordering::Acquire) {
            return true;
        }
        let deadline = self.deadline.load(Ordering::Acquire);
        deadline != NO_DEADLINE && deadline <= clock.now_micros()
    }

    fn next_deadline(&self) -> Option<i64> {
        match self.deadline.load(Ordering::Acquire) {
            NO_DEADLINE => None,
            d => Some(d),
        }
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
    /// What the pumping thread reads without the stack lock (TRN-41).
    wake: Wake,
    /// What the sends of the lane took (TRN-41).
    send: SendFigures,
    /// What the receives of the lane took (TRN-41 round 4, change 3).
    recv: RecvFigures,
    /// The passes that took no lock of the stack. Only the pumping thread
    /// writes it, so it adds with a load and a store and not an atomic add.
    pass_free: AtomicU64,
    work: Notify,
    clock: Arc<dyn Clock>,
    pumped: AtomicU64,
}

/// The lock of a stack, held by one caller. It notes the hold when it is
/// dropped (TRN-41).
struct Held<'a> {
    guard: MutexGuard<'a, Inner>,
    wake: &'a Wake,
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
        // The guard is released after this, so the cache that the pumping
        // thread reads has what the last holder changed. The pass recomputes
        // it from the hosts, and every other caller adds what its call
        // changed (TRN-41 round 4, change 3b).
        if self.caller == LockCaller::Pass {
            self.guard.publish(self.wake);
        } else {
            self.guard.publish_changes(self.wake);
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
    /// caller are counted (TRN-41). A wait is measured from the clock read
    /// that finds the lock taken, and a hold from the one at the acquisition:
    /// no caller passes an earlier instant, the pass of the lane included, as
    /// the pass may spend time at the links before it needs the lock.
    fn lock(&self, caller: LockCaller) -> Held<'_> {
        let (mut guard, acquired, waited) = match self.inner.try_lock() {
            Ok(guard) => (guard, Instant::now(), None),
            Err(std::sync::TryLockError::Poisoned(p)) => (p.into_inner(), Instant::now(), None),
            Err(std::sync::TryLockError::WouldBlock) => {
                let began = Instant::now();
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
            wake: &self.wake,
            caller,
            acquired,
            timed: true,
        }
    }

    fn now(&self) -> i64 {
        self.clock.now_micros()
    }

    /// Wakes the driver when the last operation left work for it. The work is
    /// stored in the cache of the pass first: the lock is released after the
    /// notification, so the cache that the woken driver reads would still be
    /// that of an earlier unlock, and a pass that found it empty would go back
    /// to sleep with the work waiting (drive mode). The call reads the flags
    /// of the hosts that it reached and scans nothing (TRN-41 round 4,
    /// change 3b).
    fn kick(&self, inner: &Inner) {
        if inner.work_changed() {
            self.wake.work.store(true, Ordering::Release);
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
                    touched: 0,
                    #[cfg(test)]
                    publish_scans: 0,
                }),
                links: Mutex::new(LinkLane {
                    client,
                    server,
                    client_out: VecDeque::new(),
                    server_out: VecDeque::new(),
                    client_rx: RxBuf::default(),
                    server_rx: RxBuf::default(),
                    last_look: None,
                    max_gap_us: 0,
                }),
                wake: Wake::new(),
                pass_free: AtomicU64::new(0),
                send: SendFigures::default(),
                recv: RecvFigures::default(),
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
    /// `began` just before the call: `began` is the time of the look at the
    /// links (the diagnostic of the slow start takes the gap between two
    /// looks from it, and the receive figures time from it), and not the start
    /// of a wait for the lock. A batch that moved something is timed as a hold
    /// of the lock (TRN-41).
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
/// frames of the links, hands the frames of other lanes on, and runs the hooks
/// of the links with the stack lock free. It takes the stack lock only for
/// frames of its own hosts, for connections that a call left with work, and
/// for a timer that is due, and then only to run the hosts and to build
/// frames. It sends them, and kicks the link, with the stack lock released,
/// and takes the lock again for the next batch. A pass that has none of the
/// three takes no lock at all, and a receive or a send that blocks holds up
/// this thread and nobody else.
pub struct Pumper<'a> {
    shared: &'a Shared,
    links: MutexGuard<'a, LinkLane>,
}

impl Pumper<'_> {
    /// One pass of the lane, with the meaning of [`OwnStack::pump_timed`].
    /// `began`, which the lane read at the start of the pass, is the time of
    /// the look at the links, from which the diagnostic of the slow start
    /// takes the gap between two looks. It is not the start of a wait for the
    /// lock: the pass may spend time at the links before it needs the lock,
    /// and that time is neither a wait nor a hold.
    pub fn pump_timed(&mut self, began: Instant) -> bool {
        self.run(began, false).moved
    }

    /// Runs batches until nothing moves. `deadline` asks for the next
    /// deadline of the hosts, read from the cache of the last unlock.
    fn run(&mut self, began: Instant, deadline: bool) -> Pumped {
        let shared = self.shared;
        shared.pumped.fetch_add(1, Ordering::Relaxed);
        let mut moved = false;
        let mut locked = false;
        let mut at = began;
        loop {
            self.links.look(at);
            // The links, with no lock: the frames of other lanes go on and the
            // hooks run here.
            let received = self.links.receive();
            if received > 0 {
                // `at` is the instant that the look began: no clock is read
                // for a receive that brought nothing.
                shared.recv.note(ns_since(at));
            }
            let built = if self.links.has_rx() || shared.wake.needs_pass(&*shared.clock) {
                locked = true;
                let mut inner = shared.lock(LockCaller::Pass);
                let built = inner.gather(&mut self.links, &*shared.clock);
                if built == 0 {
                    inner.untimed();
                }
                built
            } else {
                0
            };
            // The stack lock is free from here: the send and its kick run
            // without it.
            let (sent, bad) = if self.links.blocked() {
                let began = Instant::now();
                let out = self.links.send();
                shared.send.note(out.0, ns_since(began));
                out
            } else {
                (0, [0, 0])
            };
            if bad != [0, 0] {
                locked = true;
                let mut inner = shared.lock(LockCaller::Pass);
                inner.client.host.counters.bad_frames += bad[0];
                inner.server.host.counters.bad_frames += bad[1];
                inner.untimed();
            }
            if received + built + sent == 0 {
                if !locked {
                    let free = shared.pass_free.load(Ordering::Relaxed);
                    shared.pass_free.store(free + 1, Ordering::Relaxed);
                }
                return Pumped {
                    moved,
                    blocked: self.links.blocked(),
                    deadline: if deadline {
                        shared.wake.next_deadline()
                    } else {
                        None
                    },
                };
            }
            moved = true;
            at = Instant::now();
        }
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
                    let pumped = stack.pumper().run(Instant::now(), true);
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
            recv: self.shared.recv.read(),
            pass_free: self.shared.pass_free.load(Ordering::Relaxed),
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

    /// The longest receive of the lane since the last call, in nanoseconds,
    /// which starts the next second (TRN-41 round 4). Read it with
    /// [`OwnStack::take_lock_maxima`], once a second, from one reader.
    pub fn take_recv_max_ns(&self) -> u64 {
        self.shared.recv.second_max_ns.swap(0, Ordering::Relaxed)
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

    /// TRN-41, round 4 change 3: a pass that has no frame for a host, no
    /// connection that awaits work, and no timer that is due takes no lock of
    /// the stack. The test holds the lock and pumps from another thread: the
    /// pass returns, and it counts no call of the lock.
    #[test]
    fn a_pass_with_nothing_to_do_returns_while_the_lock_is_held() {
        let stack = OwnStack::default();
        let calls = stack.stats().locks.of(LockCaller::Pass).calls;
        let held = stack.shared.lock(LockCaller::Session);
        let (done, answer) = mpsc::channel();
        let pumped = std::thread::scope(|scope| {
            let lane = stack.clone();
            scope.spawn(move || {
                let _ = done.send(lane.pump());
            });
            let got = answer.recv_timeout(Duration::from_secs(3));
            // Release the lock before the scope joins, so a failure shows as
            // the assertion below and not as a hang.
            drop(held);
            got
        });
        assert!(
            !pumped.expect("the pass returned while the lock was held"),
            "nothing moved"
        );
        assert_eq!(
            stack.stats().locks.of(LockCaller::Pass).calls,
            calls,
            "the pass took no lock"
        );
        assert_eq!(stack.stats().pass_free, 1, "and it is counted as such");
    }

    /// TRN-41, round 4 change 3: what the pass reads without the lock is that
    /// of the last unlock. `drop_app` of a session in FIN_WAIT_2 arms a timer
    /// and marks no connection dirty, an abort queues a reset at once, and the
    /// pass must see both: the first when the timer is due and not before, the
    /// second at the next pass.
    #[tokio::test(flavor = "current_thread")]
    async fn a_timer_armed_by_a_call_without_dirty_work_is_seen_when_due() {
        let clock = Arc::new(crate::clock::ManualClock::new());
        let stack = OwnStack::with_clock(OwnConfig::default(), clock.clone());
        stack.listen(8080).expect("listen");
        let connect = tokio::spawn({
            let stack = stack.clone();
            async move { stack.connect(8080).await }
        });
        let accept = tokio::spawn({
            let stack = stack.clone();
            async move { stack.accept(8080).await }
        });
        for _ in 0..8 {
            tokio::task::yield_now().await;
            stack.pump();
        }
        let mut client = connect.await.expect("task").expect("connect");
        let server = accept.await.expect("task").expect("accept");

        // The client closes its side: the FIN goes out and is acknowledged,
        // so the client is in FIN_WAIT_2 and the server in CLOSE_WAIT.
        std::future::poll_fn(|cx| Pin::new(&mut client).poll_shutdown(cx))
            .await
            .expect("shutdown");
        for _ in 0..4 {
            stack.pump();
        }
        assert_eq!(
            stack.state().client.sizes.live,
            1,
            "the client connection waits for the FIN"
        );

        // The app lets go of the session: the timer of FIN_WAIT_2 is armed and
        // nothing is marked dirty.
        drop(client);
        {
            let inner = stack.shared.lock(LockCaller::Monitor);
            assert!(!inner.has_work(), "the call left no work");
            assert!(inner.next_deadline().is_some(), "the call armed a timer");
        }
        let armed = stack.shared.wake.next_deadline();
        assert!(armed.is_some(), "the cache holds the timer");
        assert!(!stack.shared.wake.work.load(Ordering::Acquire));

        // Not due: the pass moves nothing and takes no lock.
        let calls = stack.stats().locks.of(LockCaller::Pass).calls;
        let free = stack.stats().pass_free;
        assert!(!stack.pump());
        assert_eq!(stack.stats().locks.of(LockCaller::Pass).calls, calls);
        assert_eq!(stack.stats().pass_free, free + 1);

        // Due: the pass takes the lock, fires the timer, and frees the
        // connection.
        clock.advance_micros(OwnConfig::default().fin_wait2_us + 1);
        assert!(stack.pump(), "the pass saw the timer that fell due");
        assert_eq!(
            stack.state().client.sizes.live,
            0,
            "the client connection is gone"
        );
        assert!(stack.stats().locks.of(LockCaller::Pass).calls > calls);
        assert_eq!(
            stack.stats().pass_free,
            free + 1,
            "the pass that took the lock is not a free one"
        );

        // A reset that a call queued without marking anything dirty goes out
        // at the next pass: the server session has unread data when it drops.
        let frames = stack.stats().frames;
        drop(server);
        assert!(
            stack.shared.wake.work.load(Ordering::Acquire)
                || stack.shared.wake.next_deadline().is_some(),
            "the call left something for the pass"
        );
        stack.pump();
        assert!(stack.stats().frames >= frames);
    }

    /// Opens one connection on port 8080 of `stack` and pumps until it is
    /// established on both sides.
    #[allow(clippy::expect_used)]
    async fn open_pair(stack: &OwnStack) -> (OwnSession, OwnSession) {
        let connect = tokio::spawn({
            let stack = stack.clone();
            async move { stack.connect(8080).await }
        });
        let accept = tokio::spawn({
            let stack = stack.clone();
            async move { stack.accept(8080).await }
        });
        for _ in 0..8 {
            tokio::task::yield_now().await;
            stack.pump();
        }
        let client = connect.await.expect("task").expect("connect");
        let server = accept.await.expect("task").expect("accept");
        while stack.pump() {}
        (client, server)
    }

    /// A stack on a manual clock, listening on 8080, with one handshaken
    /// session on each side, pumped until nothing moves.
    #[allow(clippy::expect_used)]
    async fn quiet_pair(
        clock: &Arc<crate::clock::ManualClock>,
    ) -> (OwnStack, OwnSession, OwnSession) {
        let stack = OwnStack::with_clock(OwnConfig::default(), clock.clone());
        stack.listen(8080).expect("listen");
        let (client, server) = open_pair(&stack).await;
        (stack, client, server)
    }

    /// The scans of the hosts that the pass made at its unlocks.
    fn publish_scans(stack: &OwnStack) -> u64 {
        stack.shared.lock(LockCaller::Monitor).publish_scans
    }

    /// What the pass reads without the lock.
    fn cache(stack: &OwnStack) -> (bool, Option<i64>) {
        (
            stack.shared.wake.work.load(Ordering::Acquire),
            stack.shared.wake.next_deadline(),
        )
    }

    /// The hosts' own view of the same.
    fn hosts_say(stack: &OwnStack) -> (bool, Option<i64>) {
        let inner = stack.shared.lock(LockCaller::Monitor);
        (inner.has_work(), inner.next_deadline())
    }

    /// TRN-41, round 4 change 3b: a call that changes nothing does not scan
    /// the hosts and does not write the cache of the pass. The pass does scan:
    /// the counter is the proof that it counts.
    #[tokio::test(flavor = "current_thread")]
    async fn a_session_call_that_changes_nothing_scans_no_host() {
        let clock = Arc::new(crate::clock::ManualClock::new());
        let (stack, mut client, mut server) = quiet_pair(&clock).await;
        let scans = publish_scans(&stack);
        assert!(scans > 0, "the passes that moved the handshake scanned");
        let before = cache(&stack);
        assert_eq!(
            before.0,
            hosts_say(&stack).0,
            "the cache is that of the hosts"
        );

        let mut cx = Context::from_waker(std::task::Waker::noop());
        let mut bytes = [0u8; 64];
        for session in [&mut client, &mut server] {
            let mut buf = ReadBuf::new(&mut bytes);
            assert!(
                Pin::new(&mut *session)
                    .poll_read(&mut cx, &mut buf)
                    .is_pending(),
                "nothing to read"
            );
        }
        let _ = stack.stats();
        let _ = stack.state();
        assert_eq!(publish_scans(&stack), scans, "no call scanned a host");
        assert_eq!(cache(&stack), before, "and none wrote the cache");

        // A pass that takes the lock does scan.
        let calls = stack.stats().locks.of(LockCaller::Pass).calls;
        let mut session = Pin::new(&mut client);
        assert!(session.as_mut().poll_write(&mut cx, b"x").is_ready());
        assert!(stack.pump());
        assert!(stack.stats().locks.of(LockCaller::Pass).calls > calls);
        assert!(publish_scans(&stack) > scans, "the pass scanned");
    }

    /// TRN-41, round 4 change 3b: a call that marks a connection dirty sets
    /// `work`, with no scan of the hosts, and the pass clears it at its
    /// release.
    #[tokio::test(flavor = "current_thread")]
    async fn a_call_that_marks_a_connection_dirty_sets_work_without_a_scan() {
        let clock = Arc::new(crate::clock::ManualClock::new());
        let (stack, client, _server) = quiet_pair(&clock).await;
        assert!(!cache(&stack).0);
        let scans = publish_scans(&stack);
        let cx = Context::from_waker(std::task::Waker::noop());
        // The call goes to the host directly and no `kick` follows it, so the
        // cache is written by the end of the hold and by nothing else.
        let (id, gen) = client.handle.expect("a handle");
        {
            let mut held = stack.shared.lock(LockCaller::Session);
            let wrote = held
                .endpoint(Side::Client)
                .write(id, gen, b"hello", cx.waker());
            assert!(matches!(wrote, Some(Ok(5))), "{wrote:?}");
            assert!(!cache(&stack).0, "not before the hold ends");
        }
        assert!(cache(&stack).0, "the write left work for the pass");
        assert_eq!(publish_scans(&stack), scans, "and scanned no host");
        assert!(hosts_say(&stack).0);
        while stack.pump() {}
        assert!(!cache(&stack).0, "the pass cleared it at its release");
        assert!(publish_scans(&stack) > scans);
        assert_eq!(cache(&stack).0, hosts_say(&stack).0);
    }

    /// TRN-41, round 4 change 3b: a call that arms a timer earlier than the
    /// cached deadline lowers it, a call that arms a later one leaves it, and
    /// neither scans a host. Only `drop_app` of a session in FIN_WAIT_2 arms a
    /// timer in a call (every other timer is armed by the pass), and it arms
    /// 10 s from the time of the call. The test clock is moved back between
    /// the calls, so that a later call arms an earlier timer.
    #[tokio::test(flavor = "current_thread")]
    async fn a_call_that_arms_an_earlier_timer_lowers_the_deadline() {
        let clock = Arc::new(crate::clock::ManualClock::new());
        let (stack, a, a_peer) = quiet_pair(&clock).await;
        let (b, b_peer) = open_pair(&stack).await;
        let (c, c_peer) = open_pair(&stack).await;
        // Each client closes its side and its FIN is acknowledged: the client
        // sessions are in FIN_WAIT_2.
        let mut cx = Context::from_waker(std::task::Waker::noop());
        let (mut a, mut b, mut c) = (a, b, c);
        for session in [&mut a, &mut b, &mut c] {
            assert!(Pin::new(session).poll_shutdown(&mut cx).is_ready());
        }
        for _ in 0..4 {
            stack.pump();
        }
        assert_eq!(stack.state().client.sizes.live, 3);
        // The timers that the handshakes and the FINs armed fire and go.
        clock.advance_micros(1_000_000);
        while stack.pump() {}
        assert_eq!(hosts_say(&stack).1, None, "no timer is armed");
        assert_eq!(cache(&stack), hosts_say(&stack));
        let _peers = (a_peer, b_peer, c_peer);
        let scans = publish_scans(&stack);

        // At 6 s: the deadline falls from none to 16 s.
        clock.advance_micros(5_000_000);
        drop(a);
        assert_eq!(cache(&stack).1, Some(16_000_000));
        // At 2 s: 12 s is earlier than 16 s, and the deadline falls to it.
        clock.advance_micros(-4_000_000);
        drop(b);
        assert_eq!(cache(&stack).1, Some(12_000_000), "an earlier timer");
        // At 10 s: 20 s is later, and the deadline stays.
        clock.advance_micros(8_000_000);
        drop(c);
        assert_eq!(cache(&stack).1, Some(12_000_000), "a later timer");
        assert_eq!(cache(&stack), hosts_say(&stack), "the cache is the hosts'");
        assert_eq!(publish_scans(&stack), scans, "no call scanned a host");
    }

    /// TRN-41, round 4 change 3 (vetting): an abort and an unlisten queue a
    /// reset at once and mark no connection dirty, so what tells the pass that
    /// they left work is the queued frame. `has_work` sees it, and so does the
    /// end of the hold. The calls go to the host directly, so that no `kick`
    /// stands between them and the cache.
    #[tokio::test(flavor = "current_thread")]
    async fn an_abort_and_an_unlisten_leave_a_queued_reset_that_the_pass_is_told_of() {
        let clock = Arc::new(crate::clock::ManualClock::new());
        let (stack, client, mut server) = quiet_pair(&clock).await;
        assert!(!cache(&stack).0);
        let mut cx = Context::from_waker(std::task::Waker::noop());
        let mut bytes = [0u8; 8];

        // An abort of an established connection.
        let (id, gen) = client.handle.expect("a handle");
        {
            let mut held = stack.shared.lock(LockCaller::Session);
            held.endpoint(Side::Client).abort(id, gen);
            assert!(!held.has_dirty(), "the abort marked nothing dirty");
            assert!(held.has_work(), "and has_work sees the queued reset");
            assert!(held.work_changed(), "as the flags of the host do");
        }
        assert!(cache(&stack).0, "the end of the hold told the pass");
        assert!(
            Pin::new(&mut server)
                .poll_read(&mut cx, &mut ReadBuf::new(&mut bytes))
                .is_pending(),
            "the peer is not told yet"
        );
        assert!(stack.pump(), "the pass sent the reset");
        while stack.pump() {}
        let read = Pin::new(&mut server).poll_read(&mut cx, &mut ReadBuf::new(&mut bytes));
        assert!(matches!(read, Poll::Ready(Err(_))), "the peer was reset");
        assert!(!cache(&stack).0, "the pass cleared the work");

        // An unlisten with a connection that waits in the queue.
        stack.listen(8081).expect("listen");
        let mut connecting = Box::pin(stack.connect(8081));
        assert!(connecting.as_mut().poll(&mut cx).is_pending());
        let mut waiting = None;
        for _ in 0..8 {
            stack.pump();
            if waiting.is_none() {
                if let Poll::Ready(session) = connecting.as_mut().poll(&mut cx) {
                    waiting = Some(session.expect("connect"));
                }
            }
        }
        assert!(waiting.is_some(), "the handshake finished");
        assert_eq!(stack.state().server.sizes.accept_queued, 1);
        assert!(!cache(&stack).0);
        {
            let mut held = stack.shared.lock(LockCaller::Accept);
            assert!(held.endpoint(Side::Server).unlisten(8081));
            assert!(!held.has_dirty(), "the unlisten marked nothing dirty");
            assert!(held.has_work(), "and has_work sees the queued reset");
        }
        assert!(cache(&stack).0, "the end of the hold told the pass");
        assert!(stack.pump(), "the pass sent the reset");
        while stack.pump() {}
        assert!(!cache(&stack).0);
        assert_eq!(cache(&stack), hosts_say(&stack));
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
    /// that has nothing to do takes no lock, and the address calls take none.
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
        // An empty pass takes no lock, so it is neither a call nor a hold.
        let (calls, holds) = {
            let b = stack.stats().locks;
            (b.of(LockCaller::Pass).calls, b.of(LockCaller::Pass).holds)
        };
        assert!(!stack.pump(), "nothing is left to move");
        let b = stack.stats().locks;
        assert_eq!(
            b.of(LockCaller::Pass).calls,
            calls,
            "an empty pass takes no lock"
        );
        assert_eq!(b.of(LockCaller::Pass).holds, holds);
        assert!(stack.stats().pass_free >= 1, "it is counted as a free pass");
        let recv = stack.stats().recv;
        assert!(
            recv.recvs > 0 && recv.ns > 0 && recv.max_ns > 0,
            "the receives that brought frames were timed: {recv:?}"
        );
        assert!(recv.max_ns <= recv.ns);
        assert!(
            stack.take_recv_max_ns() > 0 && stack.take_recv_max_ns() == 0,
            "the longest receive of a second is read once"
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
