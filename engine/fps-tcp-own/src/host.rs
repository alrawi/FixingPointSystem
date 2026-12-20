// SPDX-License-Identifier: GPL-3.0-only
//! One host of the own stack: the connection table, the TCP state machine,
//! the timers, and the frames that wait for the link.
//!
//! A host does no I/O. [`Host::input`] consumes a frame, [`Host::expire`]
//! fires the timers that are due, [`Host::flush_dirty`] turns the pending work
//! of connections into frames, and the owner moves the frames of
//! [`Host::out`] to the link. The clock is an argument everywhere, so tests
//! fix the time.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap, HashMap, VecDeque};
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::sync::Arc;
use std::task::Waker;

use super::cubic::AckContext;
use super::net::{
    NetError, Received, Station, ETH_LEN, MAX_REPLY_LEN, MIN_FRAME_LEN, VLAN_TAG_LEN,
};
use super::profile::OsProfile;
use super::rack;
use super::recovery::{self, AckView, Action, NewReno, Recovery, SlowStartEnd, TimerKind};
use super::sink::{AcceptPermit, AcceptSink, Reserve};
use super::wire::{self, flags, Header, Options, Style};
use super::OwnConfig;

/// The MSS that a peer is assumed to have when its SYN carries no option.
const DEFAULT_PEER_MSS: u16 = 536;
/// The MSS that a peer is assumed to have over IPv6 when its SYN carries no
/// option (RFC 6691: the minimum MTU of 1280 less 60 bytes of headers).
const DEFAULT_PEER_MSS_V6: u16 = 1220;
/// The first port of the ephemeral range of an active open.
const EPHEMERAL_FIRST: u16 = 10_000;
/// The bytes that the timestamp option takes in every segment, which the
/// payload of a segment gives up (RFC 7323 section 2.2).
const TS_OVERHEAD: u16 = wire::TIMESTAMP_OPTION_LEN as u16;

// The option bits of a connection, packed into `Conn::opts` with the two
// window scale shifts (4 bits each) and two flags of the delayed ACK.
/// Window scaling is in use (or offered, before the handshake ends).
const O_WS: u16 = 1;
/// Timestamps are in use.
const O_TS: u16 = 1 << 1;
/// Selective acknowledgment is in use.
const O_SACK: u16 = 1 << 2;
/// The connection timer runs for a delayed ACK and not for a timeout.
const O_DELACK: u16 = 1 << 3;
/// One in order segment was received and its ACK is held back.
const O_UNACKED: u16 = 1 << 4;
/// An entry of the timer heap that was pushed for a delayed ACK may be in the
/// heap, which keeps a second delayed ACK from pushing another. The entry of
/// a timeout cannot serve: it lies at least 200 ms ahead.
const O_DQ: u16 = 1 << 13;
/// The connection counts in the backlog of its listener.
const O_BACKLOG: u16 = 1 << 14;
/// An entry for the connection is in the pacing heap: the sender waits for
/// the time at which its next segment may leave.
const O_PACE: u16 = 1 << 15;
const RCV_SHIFT_AT: u16 = 5;
const SND_SHIFT_AT: u16 = 9;
const SHIFT_MASK: u16 = 0xF;

/// The shift that lets a buffer of `buffer` bytes fit the 16 bit window.
fn shift_for(buffer: usize) -> u8 {
    let mut shift = 0u8;
    while shift < wire::MAX_WSCALE && (buffer >> shift) > 65_535 {
        shift += 1;
    }
    shift
}

/// The MSS that a host with the IP MTU `mtu` offers to a peer at `ip`.
fn mss_for(mtu: usize, ip: IpAddr) -> u16 {
    u16::try_from(mtu.saturating_sub(wire::ip_header_len(ip) + wire::TCP_LEN))
        .unwrap_or(u16::MAX)
        .max(64)
}

/// The MSS that a peer at `ip` is assumed to have without an MSS option.
fn default_peer_mss(ip: IpAddr) -> u16 {
    if ip.is_ipv4() {
        DEFAULT_PEER_MSS
    } else {
        DEFAULT_PEER_MSS_V6
    }
}

/// An address folded into 64 bits for the initial sequence number.
fn ip_fold(ip: IpAddr) -> u64 {
    match ip {
        IpAddr::V4(a) => u64::from(u32::from(a)),
        IpAddr::V6(a) => {
            let n = u128::from(a);
            (n as u64) ^ ((n >> 64) as u64)
        }
    }
}

fn hash_ip<H: Hasher>(ip: IpAddr, state: &mut H) {
    match ip {
        IpAddr::V4(a) => state.write_u32(u32::from(a)),
        IpAddr::V6(a) => {
            let n = u128::from(a);
            state.write_u64(n as u64);
            state.write_u64((n >> 64) as u64);
        }
    }
}

/// The timestamp clock: milliseconds of `now` plus a per host offset.
fn ts_clock(base: u32, now: i64) -> u32 {
    ((now.max(0) / 1000) as u32).wrapping_add(base)
}

/// The state of a connection, as RFC 9293 names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    /// The SYN is out and the SYN-ACK is awaited.
    SynSent,
    /// The SYN-ACK is out and the final ACK is awaited.
    SynReceived,
    /// Data flows both ways.
    Established,
    /// The own FIN is out and unacknowledged.
    FinWait1,
    /// The own FIN is acknowledged and the FIN of the peer is awaited.
    FinWait2,
    /// The peer closed and the application has not.
    CloseWait,
    /// Both FINs crossed and the own one is unacknowledged.
    Closing,
    /// The application closed after the peer and the FIN is unacknowledged.
    LastAck,
    /// Both sides closed and the tuple is held back for a while.
    TimeWait,
    /// The connection is over.
    Closed,
}

impl State {
    /// Every state, in the order of the counts of [`HostState::by_state`].
    pub const ALL: [State; 10] = [
        State::SynSent,
        State::SynReceived,
        State::Established,
        State::FinWait1,
        State::FinWait2,
        State::CloseWait,
        State::Closing,
        State::LastAck,
        State::TimeWait,
        State::Closed,
    ];

    /// The name of the state as RFC 9293 writes it.
    pub const fn name(self) -> &'static str {
        match self {
            State::SynSent => "syn_sent",
            State::SynReceived => "syn_received",
            State::Established => "established",
            State::FinWait1 => "fin_wait_1",
            State::FinWait2 => "fin_wait_2",
            State::CloseWait => "close_wait",
            State::Closing => "closing",
            State::LastAck => "last_ack",
            State::TimeWait => "time_wait",
            State::Closed => "closed",
        }
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// A hasher for keys that are small integers, which the table of a host uses
/// in place of SipHash, because the keys are not chosen by an attacker.
#[derive(Default)]
pub struct IntHasher(u64);

impl Hasher for IntHasher {
    fn finish(&self) -> u64 {
        // Fold the high half into the low half, because the table takes its
        // bucket from the low bits and the multiplication fills the high ones.
        self.0 ^ (self.0 >> 32)
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517C_C1B7_2722_0A95);
        }
    }
    fn write_u32(&mut self, value: u32) {
        self.0 = (self.0.rotate_left(23) ^ u64::from(value)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn write_u16(&mut self, value: u16) {
        self.0 = (self.0.rotate_left(23) ^ u64::from(value)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn write_u64(&mut self, value: u64) {
        self.0 = (self.0.rotate_left(23) ^ value).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
}

type IntMap<K, V> = HashMap<K, V, BuildHasherDefault<IntHasher>>;

pub(crate) fn seq_lt(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) < 0
}

pub(crate) fn seq_le(a: u32, b: u32) -> bool {
    (a.wrapping_sub(b) as i32) <= 0
}

/// The key of the connection table: the four values that name a connection
/// from this host. An `IpAddr` is 17 bytes with the alignment of a byte, so
/// the key is 38 bytes and an entry of the table with its `u32` handle takes
/// 44 (it was 16 before IPv6, TRN-30).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tuple {
    /// The local address.
    pub local_ip: IpAddr,
    /// The remote address.
    pub remote_ip: IpAddr,
    /// The local port.
    pub local_port: u16,
    /// The remote port.
    pub remote_port: u16,
}

impl Hash for Tuple {
    /// Hashes the four fields with the integer writes that [`IntHasher`]
    /// folds quickly, in place of the byte by byte path of a derived hash.
    fn hash<H: Hasher>(&self, state: &mut H) {
        hash_ip(self.local_ip, state);
        hash_ip(self.remote_ip, state);
        state.write_u16(self.local_port);
        state.write_u16(self.remote_port);
    }
}

/// One connection.
struct Conn {
    state: State,
    local_ip: IpAddr,
    remote_ip: IpAddr,
    local_port: u16,
    remote_port: u16,
    iss: u32,
    snd_una: u32,
    snd_nxt: u32,
    snd_wnd: u32,
    mss: u16,
    rcv_nxt: u32,
    sndbuf: VecDeque<u8>,
    rcvbuf: VecDeque<u8>,
    fin_wanted: bool,
    sent_fin: bool,
    fin_rcvd: bool,
    app_alive: bool,
    /// An active open got its SYN-ACK. `connected` then succeeds even when a
    /// reset arrived before the task looked, as `connect` of a kernel does; the
    /// error is reported by the first read or write.
    handshook: bool,
    dirty: bool,
    ack_pending: bool,
    syn_pending: bool,
    probe: bool,
    armed: bool,
    in_heap: bool,
    retries: u8,
    /// The retransmission timeout in microseconds, 4 bytes (it never
    /// exceeds the maximum of the configuration, seconds at most).
    rto: u32,
    deadline: i64,
    /// The listener whose accept queue the connection belongs to, or 0.
    listener: u16,
    error: Option<io::ErrorKind>,
    read_waker: Option<Waker>,
    write_waker: Option<Waker>,
    /// The loss recovery state, which exists only while data is in flight,
    /// waits to be sent, or waits behind a hole (see [`recovery`]).
    rec: Option<Box<Recovery>>,
    /// The window that the last segment sent advertised, which decides when
    /// a read of the application is worth a window update.
    adv_wnd: u16,
    /// The negotiated options and the window scale shifts (see the `O_`
    /// bits), 2 bytes for the whole set.
    opts: u16,
    /// The timestamp of the peer that is echoed (RFC 7323 `TS.Recent`).
    ts_recent: u32,
}

impl Conn {
    fn new(state: State, tuple: Tuple, iss: u32, rto_us: i64) -> Self {
        let rto = u32::try_from(rto_us.max(0)).unwrap_or(u32::MAX);
        Self {
            state,
            local_ip: tuple.local_ip,
            remote_ip: tuple.remote_ip,
            local_port: tuple.local_port,
            remote_port: tuple.remote_port,
            iss,
            snd_una: iss,
            snd_nxt: iss.wrapping_add(1),
            snd_wnd: 0,
            mss: 0,
            rcv_nxt: 0,
            sndbuf: VecDeque::new(),
            rcvbuf: VecDeque::new(),
            fin_wanted: false,
            sent_fin: false,
            fin_rcvd: false,
            app_alive: true,
            handshook: false,
            dirty: false,
            ack_pending: false,
            syn_pending: true,
            probe: false,
            armed: false,
            in_heap: false,
            retries: 0,
            rto,
            deadline: 0,
            listener: 0,
            error: None,
            read_waker: None,
            write_waker: None,
            rec: None,
            adv_wnd: u16::MAX,
            opts: 0,
            ts_recent: 0,
        }
    }

    /// The retransmission timeout in microseconds.
    fn rto_us(&self) -> i64 {
        i64::from(self.rto)
    }

    fn set_rto(&mut self, us: i64) {
        self.rto = u32::try_from(us.max(0)).unwrap_or(u32::MAX);
    }

    fn has(&self, bit: u16) -> bool {
        self.opts & bit != 0
    }

    fn set(&mut self, bit: u16, on: bool) {
        if on {
            self.opts |= bit;
        } else {
            self.opts &= !bit;
        }
    }

    /// The shift that the receive window of this side is advertised with.
    fn rcv_shift(&self) -> u8 {
        ((self.opts >> RCV_SHIFT_AT) & SHIFT_MASK) as u8
    }

    /// The shift of the window that the peer advertises.
    fn snd_shift(&self) -> u8 {
        ((self.opts >> SND_SHIFT_AT) & SHIFT_MASK) as u8
    }

    fn set_shifts(&mut self, rcv: u8, snd: u8) {
        self.opts &= !((SHIFT_MASK << RCV_SHIFT_AT) | (SHIFT_MASK << SND_SHIFT_AT));
        self.opts |= (u16::from(rcv) << RCV_SHIFT_AT) | (u16::from(snd) << SND_SHIFT_AT);
    }

    /// The window field for `space` free bytes of the receive buffer.
    fn window_field(&self, space: usize) -> u16 {
        u16::try_from((space >> self.rcv_shift()).min(65_535)).unwrap_or(65_535)
    }

    /// An acknowledgment went out (or goes out with a segment): nothing is
    /// owed any more, and a timer that ran for the delayed ACK stops.
    fn acked(&mut self) {
        self.ack_pending = false;
        self.opts &= !O_UNACKED;
        if self.has(O_DELACK) {
            self.opts &= !O_DELACK;
            self.armed = false;
        }
    }

    /// The options of a segment after the handshake: the timestamp, and SACK
    /// blocks while data waits behind a hole.
    fn tx_opts(&self, ts_now: u32) -> Options {
        let mut opts = Options::default();
        if self.has(O_TS) {
            opts.timestamp = Some((ts_now, self.ts_recent));
        }
        if self.has(O_SACK) {
            if let Some(rec) = &self.rec {
                if !rec.ooo.is_empty() {
                    rec.ooo.sack_blocks(self.rcv_nxt, &mut opts);
                }
            }
        }
        opts
    }

    /// The options of a SYN or SYN-ACK: what is offered, or what was agreed.
    fn syn_opts(&self, ts_now: u32) -> Options {
        Options {
            wscale: self.has(O_WS).then(|| self.rcv_shift()),
            sack_permitted: self.has(O_SACK),
            timestamp: self.has(O_TS).then(|| {
                let echo = if self.state == State::SynReceived {
                    self.ts_recent
                } else {
                    0
                };
                (ts_now, echo)
            }),
            ..Options::default()
        }
    }

    /// The highest sequence number sent: `snd_nxt`, or more after a timeout
    /// went back.
    fn snd_max(&self) -> u32 {
        self.rec.as_ref().map_or(self.snd_nxt, |r| {
            if seq_lt(self.snd_nxt, r.snd_max) {
                r.snd_max
            } else {
                self.snd_nxt
            }
        })
    }

    /// Whether the recovery state has nothing left to do, so that the box
    /// can go: no data in flight or waiting, no segment held out of order.
    fn recovery_idle(&self) -> bool {
        self.rec.as_ref().is_some_and(|r| {
            !r.rtx
                && r.ooo.is_empty()
                && r.sb.is_empty()
                && self.sndbuf.is_empty()
                && self.snd_max() == self.snd_una
        })
    }

    /// The recovery state, made on first use.
    fn rec_mut(&mut self, cfg: &OwnConfig) -> &mut Recovery {
        let (mss, snd_nxt) = (self.mss, self.snd_nxt);
        self.rec.get_or_insert_with(|| {
            Box::new(
                Recovery::new(
                    cfg.congestion_control,
                    mss,
                    cfg.initial_cwnd_segments,
                    snd_nxt,
                )
                .with_features(cfg.features()),
            )
        })
    }

    /// The sequence space that was sent and is not acknowledged.
    fn in_flight(&self) -> u32 {
        self.snd_nxt.wrapping_sub(self.snd_una)
    }

    /// The data bytes that were sent and are not acknowledged.
    fn unacked_data(&self) -> usize {
        (self.in_flight() - u32::from(self.sent_fin)) as usize
    }

    fn outstanding(&self) -> bool {
        self.in_flight() > 0
    }

    /// Whether the persist timer applies: the peer closed its window, nothing
    /// is in flight to be acknowledged (a lost window update would never
    /// come again), and data waits to be sent.
    fn persist_wanted(&self) -> bool {
        matches!(self.state, State::Established | State::CloseWait)
            && self.snd_wnd == 0
            && !self.outstanding()
            && self.sndbuf.len() > self.unacked_data()
    }
}

/// The timer that a connection with data in flight needs, as a deadline
/// and what it is for. With the switches of TRN-34 off it is the
/// retransmission timeout, `now` plus `rto`. With RACK it is the reordering
/// timer while a segment waits for its window, and with tail loss probes it
/// is the probe timeout while the connection is not in a recovery and no
/// probe is out.
fn plan_timer(conn: &Conn, now: i64) -> (i64, TimerKind) {
    let rto = now + conn.rto_us();
    let Some(rec) = conn.rec.as_deref() else {
        return (rto, TimerKind::Rto);
    };
    if rec.feat.rack {
        if let Some(at) = rec.reo_at {
            return (at.min(rto), TimerKind::Reo);
        }
    }
    if rec.feat.tlp
        && !rec.probe_out
        && !rec.cc.in_recovery()
        && conn.snd_nxt == conn.snd_max()
        && conn.state == State::Established
    {
        if let Some(srtt) = rec.rtt.srtt_us() {
            let segments = conn.in_flight().div_ceil(u32::from(conn.mss).max(1));
            let pto = rack::pto_us(srtt, segments, conn.rto_us());
            return (now + pto, TimerKind::Pto);
        }
    }
    (rto, TimerKind::Rto)
}

/// Arms the timer of a connection for `deadline`. An entry goes into the heap
/// when there is none, or when the deadline moved ahead of the old one, which
/// a probe or reordering timer does against a timeout that was armed first.
fn arm_conn(
    conn: &mut Conn,
    timers: &mut BinaryHeap<Reverse<(i64, u32, u32)>>,
    id: u32,
    gen: u32,
    deadline: i64,
    kind: TimerKind,
) {
    let earlier = conn.armed && deadline < conn.deadline;
    conn.deadline = deadline;
    conn.armed = true;
    conn.opts &= !O_DELACK;
    if let Some(rec) = conn.rec.as_deref_mut() {
        rec.timer = kind;
    }
    if !conn.in_heap || earlier {
        conn.in_heap = true;
        timers.push(Reverse((deadline, id, gen)));
    }
}

/// Starts a SACK recovery on the evidence of the scoreboard, as the third
/// duplicate acknowledgment does (RFC 6675 section 5), or `lost` says the
/// first hole is lost already. Returns whether one started.
fn enter_sack_recovery(conn: &mut Conn, counters: &mut HostCounters, ack: u32, lost: bool) -> bool {
    let snd_una = conn.snd_una;
    let snd_max = conn.snd_max();
    let Some(rec) = conn.rec.as_deref_mut() else {
        return false;
    };
    let flight = snd_max.wrapping_sub(snd_una);
    let action = rec.cc.on_dupack_sack(ack, flight, snd_max, lost);
    note_slow_start(counters, &rec.cc);
    if action != Action::Retransmit {
        return false;
    }
    // The scoreboard picks the segments. Without SACK information the first
    // segment goes out at once (RFC 6675 section 5, step 4.1).
    rec.sb.clear_rexmit();
    rec.rtx = !lost;
    rec.retransmitted();
    counters.sack_recoveries += 1;
    if lost && rec.sb.rack_lost().is_some() {
        counters.rack_recoveries += 1;
    }
    true
}

/// A listening port.
#[derive(Default)]
struct Listener {
    queue: VecDeque<(u32, u32)>,
    waiters: BTreeMap<u64, Waker>,
    /// The connections that are not accepted yet, handshaking or queued.
    pending: usize,
    next_waiter: u64,
    /// The consumer that the thread of the lane offers the queue to, for a
    /// listener that has no accept task (TRN-46).
    sink: Option<Arc<dyn AcceptSink>>,
    /// The connections that a sink had no room for, by local host, in arrival
    /// order. They are part of the accept queue and of the backlog.
    held: HashMap<IpAddr, VecDeque<(u32, u32)>>,
    /// The connections in `held`.
    held_len: usize,
}

impl Listener {
    /// The connections that wait for an accept, handshake done.
    fn waiting(&self) -> usize {
        self.queue.len() + self.held_len
    }
}

/// A connection that a sink kept room for, which the pass delivers when it
/// has let go of the lock of the stack (TRN-46).
pub struct Offered {
    permit: Box<dyn AcceptPermit>,
    handle: (u32, u32),
    addrs: (SocketAddr, SocketAddr),
}

impl Offered {
    /// The handle of the connection and its two addresses (local, peer).
    pub fn parts(self) -> (Box<dyn AcceptPermit>, (u32, u32), (SocketAddr, SocketAddr)) {
        (self.permit, self.handle, self.addrs)
    }
}

/// What one offer to a sink came to.
enum Offer {
    /// The sink kept room: the connection left the queue.
    Taken,
    /// The sink has no room for the host.
    Full,
    /// The connection is gone, or the sink refused it and it was reset.
    Gone,
}

/// The counters of one host.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostCounters {
    /// Frames that the host queued for the link.
    pub frames_out: u64,
    /// Frames that the host took from the link.
    pub frames_in: u64,
    /// Frames that failed a length or checksum test.
    pub bad_frames: u64,
    /// Segments sent again after a timeout or a fast retransmit.
    pub retransmits: u64,
    /// Retransmission timeouts that fired with data in flight.
    pub timeouts: u64,
    /// Fast retransmits: the oldest segment sent again on the third duplicate
    /// acknowledgment or on a partial acknowledgment in fast recovery.
    pub fast_retransmits: u64,
    /// Segments that were held out of order and joined the stream later.
    pub ooo_segments: u64,
    /// Resets that the host sent.
    pub resets_sent: u64,
    /// Connections that a timeout or a reset ended abnormally.
    pub aborted: u64,
    /// Frames that the host did not send, because the local or the remote
    /// address has no MAC address in its neighbor tables.
    pub unresolved: u64,
    /// Frames that the host dropped for their Ethernet header: another VLAN,
    /// a tag where the port has none, or a tag type that the stack does not
    /// take.
    pub link_dropped: u64,
    /// ARP replies that the host built for hosts it serves.
    pub arp_replies: u64,
    /// Acknowledgments that the delayed ACK timer sent.
    pub delayed_acks: u64,
    /// Segments dropped by the PAWS test of RFC 7323 (an old timestamp, or no
    /// timestamp on a connection that agreed on them).
    pub paws_drops: u64,
    /// Recoveries that the SACK scoreboard drove (RFC 6675).
    pub sack_recoveries: u64,
    /// Segments that the scoreboard picked to send again, which are also in
    /// `retransmits`.
    pub sack_retransmits: u64,
    /// Retransmissions that the scoreboard found lost, because data sent
    /// after them was selectively acknowledged. The range is sent again.
    pub sack_lost_rexmits: u64,
    /// Tail loss probes that were sent (RFC 8985 section 7); a probe that
    /// repeats a segment is also in `retransmits`.
    pub tlp_probes: u64,
    /// Zero window probes that the persist timer sent (RFC 9293 section
    /// 3.8.6.1): an ACK with the sequence number below `snd_una`, which is
    /// no loss and not in `retransmits`.
    pub zero_window_probes: u64,
    /// Recoveries that RACK started, where the count of duplicate
    /// acknowledgments would not have.
    pub rack_recoveries: u64,
    /// Times that the reordering timer of RACK fired.
    pub reorder_timeouts: u64,
    /// Times that HyStart ended a slow start.
    pub hystart_exits: u64,
    /// Times that pacing held a segment back until its time.
    pub paced_waits: u64,
    /// What the first slow start of this host looked like (bug #732).
    pub slow_start: SlowStartDiag,
    /// SYNs sent again after a retransmission timeout, also in
    /// `retransmits` (TRN-41).
    pub syn_retransmits: u64,
    /// SYN-ACKs sent again after a retransmission timeout, also in
    /// `retransmits` (TRN-41).
    pub synack_retransmits: u64,
    /// SYNs that a full backlog dropped without an answer (TRN-41). The
    /// client sends the SYN again after its timeout, which adds load.
    pub syn_dropped_backlog: u64,
    /// Times that the counter of ephemeral ports of an active open wrapped
    /// from the top of the range to its first port (TRN-41).
    pub port_wraps: u64,
    /// Ports of the counter that an active open skipped because the tuple
    /// was in use, which is the length of the scans of `open` (TRN-41).
    pub port_conflicts: u64,
    /// Active opens that failed because no port was free (TRN-41).
    pub port_exhausted: u64,
    /// SYNs that replaced a connection in TIME-WAIT (RFC 9293) (TRN-41).
    pub time_wait_reused: u64,
    /// Connections that a pass of the lane handed to the sink of their
    /// listener (TRN-46), a total.
    pub accept_handed: u64,
    /// Connections that found the sink of their listener without room for
    /// their host, or waited behind one that did, and stayed in the accept
    /// queue (TRN-46). Each connection counts once, however many passes
    /// offer it again.
    pub accept_full: u64,
    /// Entries that the timer heaps popped without a timer to fire: the
    /// connection was gone, its generation had changed, or its timer was
    /// off or later (TRN-41).
    pub timers_stale: u64,
    /// Timers that fired for TIME-WAIT or an orphan in FIN-WAIT-2, which
    /// closed the connection (TRN-41).
    pub holds_expired: u64,
}

/// A diagnostic of the first slow start of a host, for the TRN-34 row of
/// `interop_kernel` (bug #732). Nothing in the stack reads it: it is written
/// where the events happen and read by the harness. A host that runs many
/// connections keeps the first one whose slow start ends.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SlowStartDiag {
    /// A connection has taken an acknowledgment in slow start and the slow
    /// start has not ended yet.
    pub active: bool,
    /// The window in segments at the end of the slow start and what ended it.
    pub ended: Option<(u32, SlowStartEnd)>,
    /// The smallest round trip of HyStart when the slow start ended, in
    /// microseconds (0: none).
    pub delay_min_us: u32,
    /// The rounds whose ACK train a gap over 2 ms broke, up to the end.
    pub broken_rounds: u32,
    /// The largest gap between two clock readings of `receive` while the
    /// slow start ran, in microseconds.
    pub max_receive_gap_us: u64,
    last_receive_us: Option<i64>,
}

impl SlowStartDiag {
    /// Notes a clock reading of a `receive` call.
    pub fn note_receive(&mut self, now: i64) {
        if let Some(prev) = self.last_receive_us {
            if self.active && self.ended.is_none() {
                let gap = u64::try_from(now.saturating_sub(prev)).unwrap_or(0);
                self.max_receive_gap_us = self.max_receive_gap_us.max(gap);
            }
        }
        self.last_receive_us = Some(now);
    }
}

/// What a host holds now, apart from the count by state (TRN-41). Every
/// field is a size that the host keeps, so a read costs a few loads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostSizes {
    /// Connections that the host holds (the slots in use).
    pub live: u64,
    /// The entries of the connection table, which maps a tuple to a slot.
    pub table: u64,
    /// The slots that the connection store has grown to, used or free.
    pub slots: u64,
    /// The free slots among them.
    pub free: u64,
    /// The entries of the timer heap, stale ones included.
    pub timer_heap: u64,
    /// The entries of the pacing heap.
    pub pace_heap: u64,
    /// The connections of listeners that handshake or wait for an accept.
    pub backlog_pending: u64,
    /// The connections that wait in the accept queues, handshake done.
    pub accept_queued: u64,
    /// The tasks that wait in an accept.
    pub accept_waiters: u64,
    /// The connections that await work for `flush_dirty`.
    pub dirty: u64,
    /// The frames that wait for the link.
    pub out_queue: u64,
    /// The next port of an active open.
    pub next_port: u16,
}

/// What a host holds now, with the connections counted by state (TRN-41).
/// [`Host::state`] takes one pass over the slots, so a caller reads it once
/// a second and not per frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HostState {
    /// Connections by state, in the order of [`State::ALL`].
    pub by_state: [u64; State::ALL.len()],
    /// The sizes.
    pub sizes: HostSizes,
}

/// Copies what the window rules of a connection know of its slow start into
/// the diagnostic, until the slow start has ended.
fn note_slow_start(counters: &mut HostCounters, cc: &NewReno) {
    let d = &mut counters.slow_start;
    if d.ended.is_some() {
        return;
    }
    d.active = true;
    if let Some(h) = cc.hystart() {
        d.delay_min_us = h.delay_min_us().unwrap_or(0);
        d.broken_rounds = h.broken_rounds();
    }
    d.ended = cc.slow_start_end();
}

/// The frames that wait for the link.
pub struct Out {
    /// The built frames, oldest first.
    pub queue: VecDeque<Vec<u8>>,
    station: Station,
    /// The TTL and the SYN option order of the host (TRN-28).
    style: Style,
}

impl Out {
    #[allow(clippy::too_many_arguments)]
    fn send(
        &mut self,
        counters: &mut HostCounters,
        ips: (IpAddr, IpAddr),
        local_port: u16,
        remote_port: u16,
        seq: u32,
        ack: u32,
        flag_bits: u8,
        window: u16,
        mss: Option<u16>,
        opts: Options,
        payload: (&[u8], &[u8]),
    ) {
        let header = Header {
            src_ip: ips.0,
            dst_ip: ips.1,
            src_port: local_port,
            dst_port: remote_port,
            seq,
            ack,
            flags: flag_bits,
            window,
            mss,
            opts,
        };
        let body = wire::ip_header_len(ips.0)
            + wire::TCP_LEN
            + wire::options_len_styled(&header, &self.style)
            + payload.0.len()
            + payload.1.len();
        // One allocation for the whole frame, with room for a VLAN tag and
        // for the padding of a short frame.
        let mut frame = Vec::with_capacity((ETH_LEN + VLAN_TAG_LEN + body).max(MIN_FRAME_LEN));
        if !self.station.head(&mut frame, ips.0, ips.1) {
            counters.unresolved += 1;
            return;
        }
        wire::encode_styled(&mut frame, &header, payload, &self.style);
        if frame.len() < MIN_FRAME_LEN {
            frame.resize(MIN_FRAME_LEN, 0);
        }
        self.queue.push_back(frame);
        counters.frames_out += 1;
    }
}

/// One host: its address, connections, listeners, timers, and output queue.
pub struct Host {
    cfg: OwnConfig,
    /// The IP MTU, which gives the MSS that the host offers for each family.
    mtu: usize,
    /// The operating system profile of the host, if it has one (TRN-28).
    profile: Option<OsProfile>,
    conns: Vec<Option<Conn>>,
    gens: Vec<u32>,
    free: Vec<u32>,
    live: u64,
    table: IntMap<Tuple, u32>,
    listeners: IntMap<u16, Listener>,
    dirty: Vec<u32>,
    timers: BinaryHeap<Reverse<(i64, u32, u32)>>,
    /// The times at which paced connections may send again.
    pace_timers: BinaryHeap<Reverse<(i64, u32, u32)>>,
    next_port: u16,
    /// The offset of the timestamp clock of this host.
    ts_base: u32,
    /// The frames that wait for the link.
    pub out: Out,
    /// The counters of the host.
    pub counters: HostCounters,
    /// The time, in microseconds of `CLOCK_MONOTONIC`, at which the accept
    /// queue of a listener of this host first held more than
    /// `FIRST_ACCEPT_QUEUE` (256) connections after a push, in the second
    /// that the reader has not taken yet; 0 means none in it (TRN-41 round 4).
    /// It is not a counter: [`Host::take_first_accept_queue_us`] reads it and
    /// resets it, once a second.
    first_accept_queue_us: u64,
    /// The ports of the listeners that have a sink, so a pass without one
    /// costs a test (TRN-46).
    sink_ports: Vec<u16>,
}

/// The mixing function of the initial sequence number, splitmix64.
fn mix(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

impl Host {
    /// Creates the hosts of `station`, which share one connection table,
    /// with an IP MTU of `mtu` bytes.
    pub fn new(station: Station, cfg: OwnConfig, mtu: usize) -> Self {
        let cfg_secret = cfg.isn_secret;
        Self {
            mtu,
            cfg,
            profile: None,
            conns: Vec::new(),
            gens: Vec::new(),
            free: Vec::new(),
            live: 0,
            table: IntMap::default(),
            listeners: IntMap::default(),
            dirty: Vec::new(),
            timers: BinaryHeap::new(),
            pace_timers: BinaryHeap::new(),
            next_port: EPHEMERAL_FIRST,
            ts_base: mix(cfg_secret) as u32,
            out: Out {
                queue: VecDeque::new(),
                station,
                style: Style::DEFAULT,
            },
            counters: HostCounters::default(),
            first_accept_queue_us: 0,
            sink_ports: Vec::new(),
        }
    }

    /// The time of the first accept queue above `FIRST_ACCEPT_QUEUE` of one
    /// listener since the last call (0: none), which starts the next second.
    pub fn take_first_accept_queue_us(&mut self) -> u64 {
        std::mem::take(&mut self.first_accept_queue_us)
    }

    /// Gives the host the operating system profile `profile` (TRN-28), which
    /// sets the TTL, MSS, SYN window, window scale, offered options, and
    /// option order of its SYN and SYN-ACK. `None` keeps the host as it is.
    /// Call it before the host opens or accepts a connection.
    #[must_use]
    pub fn with_profile(mut self, profile: Option<OsProfile>) -> Self {
        if let Some(p) = profile {
            self.out.style = p.style();
        }
        self.profile = profile.or(self.profile);
        self
    }

    /// The MSS that the host offers to a peer at `ip`: the one of its MTU for
    /// the family, and at most the MSS of its profile.
    fn own_mss(&self, ip: IpAddr) -> u16 {
        mss_for(self.mtu, ip).min(self.profile.map_or(u16::MAX, |p| p.mss))
    }

    /// Whether the host offers window scaling.
    fn want_window_scale(&self) -> bool {
        self.profile
            .map_or(self.cfg.window_scale, |p| p.window_scaling)
    }

    /// Whether the host offers timestamps.
    fn want_timestamps(&self) -> bool {
        self.profile.map_or(self.cfg.timestamps, |p| p.timestamps)
    }

    /// Whether the host offers SACK.
    fn want_sack(&self) -> bool {
        self.profile.map_or(self.cfg.sack, |p| p.sack)
    }

    /// The shift of the window scale option that the host offers.
    fn own_shift(&self) -> u8 {
        self.profile
            .map_or_else(|| shift_for(self.cfg.rcv_buffer), |p| p.window_scale)
    }

    /// The window field of a SYN or SYN-ACK, which is never scaled (RFC 7323
    /// section 2.2) and never more than the receive buffer.
    fn syn_window(&self) -> u16 {
        let wanted = self.profile.map_or(65_535, |p| p.syn_window);
        wanted.min(u16::try_from(self.cfg.rcv_buffer).unwrap_or(u16::MAX))
    }

    /// The sockets of the host, connections plus listeners.
    pub fn sockets(&self) -> u64 {
        self.live + self.listeners.len() as u64
    }

    /// The sizes of what the host holds (TRN-41), which cost a few loads. The
    /// listeners are few, so summing their queues is cheap too.
    pub fn sizes(&self) -> HostSizes {
        HostSizes {
            live: self.live,
            table: self.table.len() as u64,
            slots: self.conns.len() as u64,
            free: self.free.len() as u64,
            timer_heap: self.timers.len() as u64,
            pace_heap: self.pace_timers.len() as u64,
            backlog_pending: self.listeners.values().map(|l| l.pending as u64).sum(),
            accept_queued: self.listeners.values().map(|l| l.waiting() as u64).sum(),
            accept_waiters: self
                .listeners
                .values()
                .map(|l| l.waiters.len() as u64)
                .sum(),
            dirty: self.dirty.len() as u64,
            out_queue: self.out.queue.len() as u64,
            next_port: self.next_port,
        }
    }

    /// What the host holds now, with the connections counted by state
    /// (TRN-41). One pass over the connection slots.
    pub fn state(&self) -> HostState {
        let mut by_state = [0u64; State::ALL.len()];
        for conn in self.conns.iter().flatten() {
            by_state[conn.state.index()] += 1;
        }
        HostState {
            by_state,
            sizes: self.sizes(),
        }
    }

    /// The deadline of the earliest timer, which may be stale.
    pub fn next_deadline(&self) -> Option<i64> {
        let timer = self
            .timers
            .peek()
            .map(|Reverse((deadline, _, _))| *deadline);
        let pace = self
            .pace_timers
            .peek()
            .map(|Reverse((deadline, _, _))| *deadline);
        match (timer, pace) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }

    /// True when connections have work that [`Host::flush_dirty`] would do.
    pub fn has_dirty(&self) -> bool {
        !self.dirty.is_empty()
    }

    /// The initial sequence number of a connection, after RFC 6528: a
    /// counter that ticks every 4 microseconds plus a hash of the tuple and a
    /// secret. The hash is a mixing function and not a keyed cryptographic one.
    fn isn(&self, t: Tuple, now: i64) -> u32 {
        let tuple = (ip_fold(t.local_ip) << 32)
            ^ (u64::from(t.local_port) << 16)
            ^ u64::from(t.remote_port);
        let hash = mix(self.cfg.isn_secret ^ mix(tuple ^ (ip_fold(t.remote_ip) << 17)));
        ((now / 4) as u32).wrapping_add(hash as u32)
    }

    fn conn(&mut self, id: u32) -> Option<&mut Conn> {
        self.conns.get_mut(id as usize).and_then(Option::as_mut)
    }

    fn alloc(&mut self, conn: Conn) -> (u32, u32) {
        self.live += 1;
        if let Some(id) = self.free.pop() {
            self.conns[id as usize] = Some(conn);
            return (id, self.gens[id as usize]);
        }
        self.conns.push(Some(conn));
        self.gens.push(0);
        ((self.conns.len() - 1) as u32, 0)
    }

    fn release(&mut self, id: u32) {
        if let Some(slot) = self.conns.get_mut(id as usize) {
            if slot.take().is_some() {
                self.gens[id as usize] = self.gens[id as usize].wrapping_add(1);
                self.free.push(id);
                self.live -= 1;
            }
        }
    }

    /// Checks that `(id, gen)` still names a connection.
    pub fn valid(&self, id: u32, gen: u32) -> bool {
        self.gens.get(id as usize) == Some(&gen)
            && self.conns.get(id as usize).is_some_and(Option::is_some)
    }

    fn mark_dirty(&mut self, id: u32) {
        if let Some(conn) = self.conn(id) {
            if !conn.dirty {
                conn.dirty = true;
                self.dirty.push(id);
            }
        }
    }

    fn arm(&mut self, id: u32, gen: u32, deadline: i64) {
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };
        conn.deadline = deadline;
        conn.armed = true;
        conn.opts &= !O_DELACK;
        if let Some(rec) = conn.rec.as_deref_mut() {
            rec.timer = TimerKind::Rto;
        }
        if !conn.in_heap {
            conn.in_heap = true;
            self.timers.push(Reverse((deadline, id, gen)));
        }
    }

    fn reply_reset(&mut self, h: &Header, seg_len: u32) {
        if h.flags & flags::RST != 0 {
            return;
        }
        self.counters.resets_sent += 1;
        let (seq, ack, bits) = if h.flags & flags::ACK != 0 {
            (h.ack, 0, flags::RST)
        } else {
            (0, h.seq.wrapping_add(seg_len), flags::RST | flags::ACK)
        };
        self.out.send(
            &mut self.counters,
            (h.dst_ip, h.src_ip),
            h.dst_port,
            h.src_port,
            seq,
            ack,
            bits,
            0,
            None,
            Options::default(),
            (&[], &[]),
        );
    }

    // ----------------------------------------------------------------------
    // The application side.

    /// Starts listening on `port`.
    pub fn listen(&mut self, port: u16) -> io::Result<()> {
        if self.listeners.contains_key(&port) {
            return Err(io::Error::new(
                io::ErrorKind::AddrInUse,
                format!("port {port} is already listened on"),
            ));
        }
        self.listeners.insert(port, Listener::default());
        Ok(())
    }

    /// Starts listening on `port` with a sink: the pump offers every
    /// connection that finished its handshake to `sink` (TRN-46), and there is
    /// no accept task.
    pub fn listen_sink(&mut self, port: u16, sink: Arc<dyn AcceptSink>) -> io::Result<()> {
        self.listen(port)?;
        if let Some(l) = self.listeners.get_mut(&port) {
            l.sink = Some(sink);
        }
        self.sink_ports.push(port);
        Ok(())
    }

    /// Stops listening on `port`, as closing a listening socket does: the
    /// connections that wait in the backlog, handshaking or established and
    /// not accepted yet, are reset, the tasks that wait in an accept are
    /// woken (their accept fails with `InvalidInput`), and the port can be
    /// listened on again. Connections that were accepted are not touched.
    ///
    /// Returns `false` when the port was not listened on.
    pub fn unlisten(&mut self, port: u16) -> bool {
        let Some(listener) = self.listeners.remove(&port) else {
            return false;
        };
        self.sink_ports.retain(|p| *p != port);
        for waker in listener.waiters.into_values() {
            waker.wake();
        }
        let waiting: Vec<(u32, u32)> = self
            .conns
            .iter()
            .enumerate()
            .filter_map(|(id, slot)| {
                let conn = slot.as_ref()?;
                (conn.listener == port && conn.has(O_BACKLOG)).then(|| (id as u32, self.gens[id]))
            })
            .collect();
        for (id, gen) in waiting {
            self.abort(id, gen);
        }
        true
    }

    /// The local and the remote address of connection `id`, or `None` when
    /// the handle is stale.
    pub fn addrs(&self, id: u32, gen: u32) -> Option<(SocketAddr, SocketAddr)> {
        if !self.valid(id, gen) {
            return None;
        }
        let conn = self.conns.get(id as usize)?.as_ref()?;
        Some((
            SocketAddr::new(conn.local_ip, conn.local_port),
            SocketAddr::new(conn.remote_ip, conn.remote_port),
        ))
    }

    /// Starts an active open from the local host `local_ip` to `remote_port`
    /// of the neighbor `remote_ip` and returns the connection handle.
    ///
    /// The local port is the next free one of the ephemeral range for this
    /// tuple, so two local hosts, or two neighbors, can use the same port.
    pub fn open(
        &mut self,
        local_ip: IpAddr,
        remote_ip: IpAddr,
        remote_port: u16,
        now: i64,
    ) -> io::Result<(u32, u32)> {
        if local_ip.is_ipv4() != remote_ip.is_ipv4() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "the local and the remote address are of different families",
            ));
        }
        if !self.out.station.owns(local_ip) {
            return Err(io::Error::new(
                io::ErrorKind::AddrNotAvailable,
                "the local address is not a host of this stack",
            ));
        }
        if self.out.station.resolve(remote_ip).is_none() {
            return Err(io::Error::new(
                io::ErrorKind::HostUnreachable,
                "the remote address has no neighbor entry",
            ));
        }
        let range = u32::from(u16::MAX - EPHEMERAL_FIRST) + 1;
        let mut local_port = None;
        for _ in 0..range {
            let candidate = self.next_port;
            self.next_port = if candidate == u16::MAX {
                self.counters.port_wraps += 1;
                EPHEMERAL_FIRST
            } else {
                candidate + 1
            };
            let tuple = Tuple {
                local_ip,
                remote_ip,
                local_port: candidate,
                remote_port,
            };
            if !self.table.contains_key(&tuple) {
                local_port = Some(candidate);
                break;
            }
            self.counters.port_conflicts += 1;
        }
        let Some(local_port) = local_port else {
            self.counters.port_exhausted += 1;
            return Err(io::Error::new(
                io::ErrorKind::AddrNotAvailable,
                "every local port is in use for this destination",
            ));
        };
        let tuple = Tuple {
            local_ip,
            remote_ip,
            local_port,
            remote_port,
        };
        let iss = self.isn(tuple, now);
        let mut conn = Conn::new(State::SynSent, tuple, iss, self.cfg.rto_us);
        conn.mss = self.own_mss(local_ip);
        conn.set(O_WS, self.want_window_scale());
        conn.set(O_TS, self.want_timestamps());
        conn.set(O_SACK, self.want_sack());
        conn.set_shifts(self.own_shift(), 0);
        let (id, gen) = self.alloc(conn);
        self.table.insert(tuple, id);
        self.mark_dirty(id);
        Ok((id, gen))
    }

    /// Takes the next accepted connection of `port`, or registers `waker`
    /// under the ticket `ticket` and returns `None`.
    pub fn accept(
        &mut self,
        port: u16,
        ticket: &mut Option<u64>,
        waker: &Waker,
    ) -> io::Result<Option<(u32, u32)>> {
        let Some(listener) = self.listeners.get_mut(&port) else {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("port {port} is not listened on"),
            ));
        };
        if let Some(handle) = listener.queue.pop_front() {
            if let Some(t) = ticket.take() {
                listener.waiters.remove(&t);
            }
            listener.pending = listener.pending.saturating_sub(1);
            if let Some(conn) = self.conn(handle.0) {
                conn.set(O_BACKLOG, false);
            }
            return Ok(Some(handle));
        }
        let t = *ticket.get_or_insert_with(|| {
            listener.next_waiter += 1;
            listener.next_waiter
        });
        listener.waiters.insert(t, waker.clone());
        Ok(None)
    }

    /// Removes the waiter of an accept that was dropped.
    pub fn cancel_accept(&mut self, port: u16, ticket: u64) {
        if let Some(listener) = self.listeners.get_mut(&port) {
            listener.waiters.remove(&ticket);
        }
    }

    /// Offers the connections that wait in the accept queues of the listeners
    /// that have a sink to their sinks, and moves the ones that a sink kept
    /// room for into `out` (TRN-46). The pass of the lane thread calls it with
    /// the lock of the stack held, and delivers `out` after it let go.
    ///
    /// The connections that a sink had no room for are kept per local host in
    /// arrival order. Each call asks once for each such host, with its oldest
    /// connection, and scans no further, and then offers what arrived since.
    /// A connection of a host that holds some goes to the back of them, so a
    /// host's sessions stay in order. Returns the number of connections that
    /// left the queue (handed over or reset), which is what the pass moved.
    pub fn take_offers(&mut self, out: &mut Vec<Offered>) -> usize {
        let mut moved = 0;
        for n in 0..self.sink_ports.len() {
            let Some(&port) = self.sink_ports.get(n) else {
                break;
            };
            // A listener that nothing waits at stays in its map.
            if !self
                .listeners
                .get(&port)
                .is_some_and(|l| l.sink.is_some() && l.waiting() > 0)
            {
                continue;
            }
            let Some(mut l) = self.listeners.remove(&port) else {
                continue;
            };
            if let Some(sink) = l.sink.take() {
                if l.waiting() > 0 {
                    moved += self.offer_listener(&mut l, &*sink, out);
                }
                l.sink = Some(sink);
            }
            self.listeners.insert(port, l);
        }
        moved
    }

    fn offer_listener(
        &mut self,
        l: &mut Listener,
        sink: &dyn AcceptSink,
        out: &mut Vec<Offered>,
    ) -> usize {
        let mut left = 0;
        // The connections that waited longest: ask once for each host.
        if l.held_len > 0 {
            let mut gone = 0;
            l.held.retain(|_, q| {
                while let Some(&handle) = q.front() {
                    let offer = match self.addrs(handle.0, handle.1) {
                        Some((local, peer)) => self.offer(sink, handle, local, peer, out),
                        None => Offer::Gone,
                    };
                    if matches!(offer, Offer::Full) {
                        break;
                    }
                    q.pop_front();
                    gone += 1;
                }
                !q.is_empty()
            });
            l.held_len -= gone;
            l.pending = l.pending.saturating_sub(gone);
            left += gone;
        }
        // What arrived since.
        while let Some(handle) = l.queue.pop_front() {
            let Some((local, peer)) = self.addrs(handle.0, handle.1) else {
                // Freed already, as `accept` skips it.
                l.pending = l.pending.saturating_sub(1);
                left += 1;
                continue;
            };
            if let Some(q) = l.held.get_mut(&local.ip()) {
                // Behind the ones of its host that wait.
                q.push_back(handle);
                l.held_len += 1;
                self.counters.accept_full += 1;
                continue;
            }
            match self.offer(sink, handle, local, peer, out) {
                Offer::Taken | Offer::Gone => {
                    l.pending = l.pending.saturating_sub(1);
                    left += 1;
                }
                Offer::Full => {
                    l.held.entry(local.ip()).or_default().push_back(handle);
                    l.held_len += 1;
                    self.counters.accept_full += 1;
                }
            }
        }
        left
    }

    fn offer(
        &mut self,
        sink: &dyn AcceptSink,
        handle: (u32, u32),
        local: SocketAddr,
        peer: SocketAddr,
        out: &mut Vec<Offered>,
    ) -> Offer {
        match sink.reserve(local, peer) {
            Reserve::Room(permit) => {
                if let Some(conn) = self.conn(handle.0) {
                    conn.set(O_BACKLOG, false);
                }
                self.counters.accept_handed += 1;
                out.push(Offered {
                    permit,
                    handle,
                    addrs: (local, peer),
                });
                Offer::Taken
            }
            Reserve::Full => Offer::Full,
            Reserve::Refuse => {
                self.abort(handle.0, handle.1);
                Offer::Gone
            }
        }
    }

    /// What a read of a connection finds.
    pub fn read(
        &mut self,
        id: u32,
        gen: u32,
        buf: &mut [u8],
        waker: &Waker,
    ) -> Option<io::Result<usize>> {
        if !self.valid(id, gen) {
            return Some(Err(not_connected()));
        }
        let rcv_cap = self.cfg.rcv_buffer;
        let conn = self.conn(id)?;
        if let Some(kind) = conn.error {
            return Some(Err(io::Error::new(kind, "the connection failed")));
        }
        if !conn.rcvbuf.is_empty() {
            let take = buf.len().min(conn.rcvbuf.len());
            let (a, b) = conn.rcvbuf.as_slices();
            let first = a.len().min(take);
            buf[..first].copy_from_slice(&a[..first]);
            if take > first {
                buf[first..take].copy_from_slice(&b[..take - first]);
            }
            conn.rcvbuf.drain(..take);
            if conn.rcvbuf.is_empty() {
                conn.rcvbuf = VecDeque::new();
            }
            // Tell the peer when the window opened by a worthwhile amount
            // since the last one it was told: a segment of data or half the
            // buffer, as RFC 1122 section 4.2.3.3 asks. Without this a sender
            // that a congestion window keeps below the receive window would
            // see the window shrink by what is unread at every ACK.
            let space = rcv_cap.saturating_sub(conn.rcvbuf.len());
            let step = usize::from(conn.mss).min(rcv_cap / 2).max(1);
            let shift = conn.rcv_shift();
            let open_now = usize::from(conn.window_field(space)) << shift;
            if open_now.saturating_sub(usize::from(conn.adv_wnd) << shift) >= step
                && !matches!(conn.state, State::Closed | State::TimeWait)
            {
                conn.ack_pending = true;
                self.mark_dirty(id);
            }
            return Some(Ok(take));
        }
        if conn.fin_rcvd || conn.state == State::Closed {
            return Some(Ok(0));
        }
        conn.read_waker = Some(waker.clone());
        None
    }

    /// What a write of a connection does.
    pub fn write(
        &mut self,
        id: u32,
        gen: u32,
        data: &[u8],
        waker: &Waker,
    ) -> Option<io::Result<usize>> {
        if !self.valid(id, gen) {
            return Some(Err(not_connected()));
        }
        let cap = self.cfg.snd_buffer;
        let conn = self.conn(id)?;
        if let Some(kind) = conn.error {
            return Some(Err(io::Error::new(kind, "the connection failed")));
        }
        if conn.fin_wanted || !matches!(conn.state, State::Established | State::CloseWait) {
            return Some(Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "the write side is closed",
            )));
        }
        let space = cap.saturating_sub(conn.sndbuf.len());
        if space == 0 {
            conn.write_waker = Some(waker.clone());
            return None;
        }
        let take = space.min(data.len());
        conn.sndbuf.extend(&data[..take]);
        self.mark_dirty(id);
        Some(Ok(take))
    }

    /// Closes the write side, which sends a FIN after the queued data.
    pub fn shutdown(&mut self, id: u32, gen: u32) -> io::Result<()> {
        if !self.valid(id, gen) {
            return Err(not_connected());
        }
        let Some(conn) = self.conn(id) else {
            return Ok(());
        };
        if let Some(kind) = conn.error {
            return Err(io::Error::new(kind, "the connection failed"));
        }
        if matches!(conn.state, State::Established | State::CloseWait) {
            conn.fin_wanted = true;
            self.mark_dirty(id);
        }
        Ok(())
    }

    /// Whether the connection has left the handshake, and how it ended when it
    /// failed there.
    pub fn connected(&mut self, id: u32, gen: u32, waker: &Waker) -> Option<io::Result<()>> {
        if !self.valid(id, gen) {
            return Some(Err(not_connected()));
        }
        let conn = self.conn(id)?;
        if let Some(kind) = conn.error {
            if !conn.handshook {
                return Some(Err(io::Error::new(kind, "the connection failed")));
            }
            // The handshake finished and the peer reset right after it: the
            // connect succeeded, and the first read or write fails.
            return Some(Ok(()));
        }
        if conn.state == State::SynSent {
            conn.write_waker = Some(waker.clone());
            return None;
        }
        Some(Ok(()))
    }

    /// Ends the connection with a reset and discards its data.
    pub fn abort(&mut self, id: u32, gen: u32) {
        if !self.valid(id, gen) {
            return;
        }
        let Some(conn) = self.conn(id) else { return };
        conn.app_alive = false;
        let state = conn.state;
        if matches!(state, State::Closed | State::TimeWait | State::SynSent) {
            if state == State::SynSent {
                self.close_conn(id, None);
            }
            self.free_if_orphan(id);
            return;
        }
        self.send_reset_for(id);
        self.close_conn(id, None);
    }

    /// The application dropped its session: close it as a kernel close does.
    pub fn drop_app(&mut self, id: u32, gen: u32, now: i64) {
        if !self.valid(id, gen) {
            return;
        }
        let Some(conn) = self.conn(id) else { return };
        conn.app_alive = false;
        conn.read_waker = None;
        conn.write_waker = None;
        let unread = !conn.rcvbuf.is_empty();
        let state = conn.state;
        if state != State::SynReceived && state != State::Established && state != State::CloseWait {
            conn.rcvbuf = VecDeque::new();
        }
        match state {
            State::SynSent => self.close_conn(id, None),
            State::SynReceived | State::Established | State::CloseWait => {
                if unread {
                    self.send_reset_for(id);
                    self.close_conn(id, None);
                } else {
                    if let Some(conn) = self.conn(id) {
                        conn.fin_wanted = true;
                        conn.rcvbuf = VecDeque::new();
                    }
                    self.mark_dirty(id);
                }
            }
            State::FinWait2 => {
                let gen = self.gens[id as usize];
                let deadline = now + self.cfg.fin_wait2_us;
                self.arm(id, gen, deadline);
            }
            State::FinWait1 | State::Closing | State::LastAck | State::TimeWait | State::Closed => {
            }
        }
        self.free_if_orphan(id);
    }

    fn send_reset_for(&mut self, id: u32) {
        let Some(conn) = self.conns.get(id as usize).and_then(Option::as_ref) else {
            return;
        };
        let (ips, lp, rp, seq, ack) = (
            (conn.local_ip, conn.remote_ip),
            conn.local_port,
            conn.remote_port,
            conn.snd_nxt,
            conn.rcv_nxt,
        );
        self.counters.resets_sent += 1;
        self.out.send(
            &mut self.counters,
            ips,
            lp,
            rp,
            seq,
            ack,
            flags::RST | flags::ACK,
            0,
            None,
            Options::default(),
            (&[], &[]),
        );
    }

    /// Frees a connection that nobody holds and that cannot do anything.
    fn free_if_orphan(&mut self, id: u32) {
        let Some(conn) = self.conns.get(id as usize).and_then(Option::as_ref) else {
            return;
        };
        if !conn.app_alive && conn.state == State::Closed {
            self.release(id);
        }
    }

    /// Ends a connection: removes it from the table and wakes its tasks.
    fn close_conn(&mut self, id: u32, error: Option<io::ErrorKind>) {
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };
        let previous = conn.state;
        conn.state = State::Closed;
        conn.armed = false;
        conn.syn_pending = false;
        if error.is_some() {
            conn.error = error;
            conn.rcvbuf = VecDeque::new();
            self.counters.aborted += 1;
        }
        conn.sndbuf = VecDeque::new();
        conn.rec = None;
        let key = Tuple {
            local_ip: conn.local_ip,
            remote_ip: conn.remote_ip,
            local_port: conn.local_port,
            remote_port: conn.remote_port,
        };
        let listener = conn.listener;
        let was_pending = previous == State::SynReceived && conn.has(O_BACKLOG);
        if was_pending {
            conn.set(O_BACKLOG, false);
        }
        for waker in [conn.read_waker.take(), conn.write_waker.take()]
            .into_iter()
            .flatten()
        {
            waker.wake();
        }
        if self.table.get(&key) == Some(&id) {
            self.table.remove(&key);
        }
        if was_pending {
            if let Some(l) = self.listeners.get_mut(&listener) {
                l.pending = l.pending.saturating_sub(1);
            }
        }
        self.free_if_orphan(id);
    }

    // ----------------------------------------------------------------------
    // The network side.

    /// Processes one frame from the link.
    pub fn input(&mut self, frame: &[u8], now: i64) {
        self.counters.frames_in += 1;
        let mut reply = [0u8; MAX_REPLY_LEN];
        let packet = match self.out.station.receive(frame, &mut reply) {
            Ok(Received::Ip(packet)) => packet,
            Ok(Received::Reply(len)) => {
                self.counters.arp_replies += 1;
                self.counters.frames_out += 1;
                self.out.queue.push_back(reply[..len].to_vec());
                return;
            }
            Ok(Received::Ignored) => return,
            Err(NetError::Short) => {
                self.counters.bad_frames += 1;
                return;
            }
            Err(_) => {
                self.counters.link_dropped += 1;
                return;
            }
        };
        let parsed = match wire::parse(packet) {
            Ok(parsed) => parsed,
            Err(_) => {
                self.counters.bad_frames += 1;
                return;
            }
        };
        let h = parsed.header;
        if !self.out.station.owns(h.dst_ip) {
            return;
        }
        let payload = parsed.payload;
        let seg_len = payload.len() as u32
            + u32::from(h.flags & flags::SYN != 0)
            + u32::from(h.flags & flags::FIN != 0);
        let key = Tuple {
            local_ip: h.dst_ip,
            remote_ip: h.src_ip,
            local_port: h.dst_port,
            remote_port: h.src_port,
        };
        if let Some(&id) = self.table.get(&key) {
            let syn_only = h.flags & (flags::SYN | flags::ACK | flags::RST) == flags::SYN;
            let reusable = self
                .conns
                .get(id as usize)
                .and_then(Option::as_ref)
                .is_some_and(|c| {
                    c.state == State::TimeWait
                        && syn_only
                        && seq_lt(c.rcv_nxt.wrapping_sub(1), h.seq)
                })
                && self.listeners.contains_key(&h.dst_port);
            if reusable {
                // RFC 9293 allows a new SYN to replace a TIME-WAIT connection
                // when its sequence number is above the old one.
                self.counters.time_wait_reused += 1;
                self.table.remove(&key);
                if let Some(conn) = self.conn(id) {
                    conn.app_alive = false;
                    conn.state = State::Closed;
                    conn.armed = false;
                }
                self.free_if_orphan(id);
                self.passive_open(&h, now);
                return;
            }
            self.on_segment(id, &h, payload, now);
            return;
        }
        if h.flags & flags::RST != 0 {
            return;
        }
        if h.flags & (flags::SYN | flags::ACK) == flags::SYN {
            self.passive_open(&h, now);
        } else {
            self.reply_reset(&h, seg_len);
        }
    }

    fn passive_open(&mut self, h: &Header, now: i64) {
        let backlog = self.cfg.backlog;
        if self.out.station.resolve(h.src_ip).is_none() {
            // No SYN-ACK could reach a host that has no neighbor entry.
            self.counters.unresolved += 1;
            return;
        }
        match self.listeners.get(&h.dst_port) {
            None => {
                self.reply_reset(h, 1);
                return;
            }
            Some(listener) if listener.pending >= backlog => {
                self.counters.syn_dropped_backlog += 1;
                return;
            }
            Some(_) => {}
        }
        let tuple = Tuple {
            local_ip: h.dst_ip,
            remote_ip: h.src_ip,
            local_port: h.dst_port,
            remote_port: h.src_port,
        };
        let iss = self.isn(tuple, now);
        let mut conn = Conn::new(State::SynReceived, tuple, iss, self.cfg.rto_us);
        conn.rcv_nxt = h.seq.wrapping_add(1);
        // The options: each one is used when the SYN carries it and this host
        // wants it, and the SYN-ACK answers only those.
        let ws = if self.want_window_scale() {
            h.opts.wscale
        } else {
            None
        };
        conn.set(O_WS, ws.is_some());
        let rcv_shift = if ws.is_some() { self.own_shift() } else { 0 };
        conn.set_shifts(rcv_shift, ws.unwrap_or(0));
        conn.adv_wnd = self.syn_window() >> rcv_shift;
        let ts = if self.want_timestamps() {
            h.opts.timestamp
        } else {
            None
        };
        conn.set(O_TS, ts.is_some());
        if let Some((value, _)) = ts {
            conn.ts_recent = value;
        }
        conn.set(O_SACK, self.want_sack() && h.opts.sack_permitted);
        conn.snd_wnd = u32::from(h.window);
        conn.mss = self
            .own_mss(h.dst_ip)
            .min(h.mss.unwrap_or(default_peer_mss(h.src_ip)));
        if ts.is_some() {
            conn.mss = conn.mss.saturating_sub(TS_OVERHEAD).max(1);
        }
        conn.listener = h.dst_port;
        conn.set(O_BACKLOG, true);
        let (id, _gen) = self.alloc(conn);
        self.table.insert(tuple, id);
        if let Some(listener) = self.listeners.get_mut(&h.dst_port) {
            listener.pending += 1;
        }
        self.mark_dirty(id);
    }

    #[allow(clippy::too_many_lines)]
    fn on_segment(&mut self, id: u32, h: &Header, payload: &[u8], now: i64) {
        let ts_now = ts_clock(self.ts_base, now);
        let syn_window = self.syn_window();
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };
        let gen = self.gens[id as usize];
        let syn = h.flags & flags::SYN != 0;
        let fin = h.flags & flags::FIN != 0;
        let rst = h.flags & flags::RST != 0;
        let has_ack = h.flags & flags::ACK != 0;

        if conn.state == State::SynSent {
            if has_ack && h.ack != conn.snd_nxt {
                if !rst {
                    let seg = payload.len() as u32 + u32::from(syn) + u32::from(fin);
                    self.reply_reset(h, seg);
                }
                return;
            }
            if rst {
                if has_ack {
                    self.close_conn(id, Some(io::ErrorKind::ConnectionRefused));
                }
                return;
            }
            if syn && has_ack {
                conn.rcv_nxt = h.seq.wrapping_add(1);
                conn.snd_una = h.ack;
                // The SYN-ACK answers the offer: an option that it lacks is
                // off, and its window is never scaled.
                conn.snd_wnd = u32::from(h.window);
                match h.opts.wscale {
                    Some(shift) if conn.has(O_WS) => conn.set_shifts(conn.rcv_shift(), shift),
                    _ => {
                        conn.set(O_WS, false);
                        conn.set_shifts(0, 0);
                    }
                }
                match h.opts.timestamp {
                    Some((value, _)) if conn.has(O_TS) => conn.ts_recent = value,
                    _ => conn.set(O_TS, false),
                }
                if !h.opts.sack_permitted {
                    conn.set(O_SACK, false);
                }
                conn.adv_wnd = syn_window >> conn.rcv_shift();
                conn.mss = conn
                    .mss
                    .min(h.mss.unwrap_or(default_peer_mss(conn.remote_ip)));
                if conn.has(O_TS) {
                    conn.mss = conn.mss.saturating_sub(TS_OVERHEAD).max(1);
                }
                conn.state = State::Established;
                conn.handshook = true;
                conn.armed = false;
                conn.retries = 0;
                conn.set_rto(self.cfg.rto_us);
                conn.ack_pending = true;
                if let Some(waker) = conn.write_waker.take() {
                    waker.wake();
                }
                self.mark_dirty(id);
            }
            // A SYN without ACK would be a simultaneous open, which the stack
            // does not do, and the segment is dropped.
            return;
        }

        // Closed connections only wait for their session to go away.
        if conn.state == State::Closed {
            return;
        }

        if conn.has(O_TS) && !rst && !syn {
            // PAWS (RFC 7323 section 5): an old timestamp marks a segment of
            // an earlier incarnation or a wrapped sequence number, and a
            // segment without the option breaks the agreement (section 3.2).
            // Either is dropped, and a drop is answered with an ACK.
            match h.opts.timestamp {
                Some((value, _)) if (value.wrapping_sub(conn.ts_recent) as i32) >= 0 => {
                    // TS.Recent follows the segments that start at or before
                    // the next byte expected, and with a delayed ACK pending
                    // it keeps the older one, which the ACK will echo.
                    if seq_le(h.seq, conn.rcv_nxt) && !conn.has(O_UNACKED) {
                        conn.ts_recent = value;
                    }
                }
                _ => {
                    self.counters.paws_drops += 1;
                    conn.ack_pending = true;
                    self.mark_dirty(id);
                    return;
                }
            }
        }
        let wnd_now = self.cfg.rcv_buffer.saturating_sub(conn.rcvbuf.len()) as u32;
        let mut seq = h.seq;
        let mut data = payload;
        let mut fin = fin;
        if syn {
            // A repeated SYN of the handshake gets the SYN-ACK again.
            if conn.state == State::SynReceived && h.seq.wrapping_add(1) == conn.rcv_nxt {
                conn.syn_pending = true;
                self.mark_dirty(id);
            } else {
                conn.ack_pending = true;
                self.mark_dirty(id);
            }
            return;
        }
        // Sequence check and trimming of what was received already.
        let seg_len = data.len() as u32 + u32::from(fin);
        if rst {
            let offset = h.seq.wrapping_sub(conn.rcv_nxt);
            if offset >= wnd_now.max(1) && h.seq != conn.rcv_nxt {
                return;
            }
            let error = if conn.state == State::TimeWait {
                None
            } else {
                Some(io::ErrorKind::ConnectionReset)
            };
            if conn.state == State::SynReceived && has_ack && h.ack == conn.snd_nxt {
                // A reset that carries the ACK of our SYN-ACK completes the
                // handshake before it ends the connection: the peer reset
                // before its plain ACK went out. A kernel keeps such a
                // connection in the accept queue, `accept` returns it, and
                // its first read reports the reset (bug #689).
                conn.snd_una = h.ack;
                conn.state = State::Established;
                conn.armed = false;
                let listener = conn.listener;
                if let Some(l) = self.listeners.get_mut(&listener) {
                    l.queue.push_back((id, gen));
                    if l.waiting() > super::lockstat::FIRST_ACCEPT_QUEUE {
                        super::lockstat::note_first(&mut self.first_accept_queue_us);
                    }
                    if let Some((_, waker)) = l.waiters.pop_first() {
                        waker.wake();
                    }
                }
            }
            self.close_conn(id, error);
            return;
        }
        if seq != conn.rcv_nxt {
            if seq_lt(seq, conn.rcv_nxt) {
                let skip = conn.rcv_nxt.wrapping_sub(seq);
                if skip >= seg_len {
                    // A segment that the peer sent again: acknowledge it, and
                    // let the ACK field below still count.
                    if seg_len == 0
                        && skip == 1
                        && has_ack
                        && matches!(
                            conn.state,
                            State::Established
                                | State::FinWait1
                                | State::FinWait2
                                | State::CloseWait
                                | State::Closing
                                | State::LastAck
                        )
                    {
                        // A zero window probe or a keepalive (`snd_una - 1`,
                        // no data): an unacceptable segment is answered with
                        // an ACK that carries the window (RFC 9293 section
                        // 3.10.7.4).
                        conn.ack_pending = true;
                        self.mark_dirty(id);
                    } else if seg_len > 0 {
                        conn.ack_pending = true;
                        let in_time_wait = conn.state == State::TimeWait;
                        self.mark_dirty(id);
                        if in_time_wait {
                            let deadline = now + self.cfg.time_wait_us;
                            self.arm(id, gen, deadline);
                        }
                    }
                    let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut)
                    else {
                        return;
                    };
                    data = &[];
                    fin = false;
                    seq = conn.rcv_nxt;
                } else {
                    data = &data[(skip as usize).min(data.len())..];
                    seq = conn.rcv_nxt;
                }
            } else {
                // A gap: hold the data (and a FIN) in the out of order queue
                // if it lies inside the window, repeat the ACK at once, so
                // that the sender counts one duplicate for every segment, and
                // go on with the ACK field of the segment.
                if seg_len > 0 {
                    let queue = matches!(
                        conn.state,
                        State::Established | State::FinWait1 | State::FinWait2
                    ) && (conn.app_alive || conn.state == State::Established);
                    if queue {
                        let rcv_nxt = conn.rcv_nxt;
                        let offset = u64::from(seq.wrapping_sub(rcv_nxt));
                        let rec = conn.rec_mut(&self.cfg);
                        if rec.ooo.insert(rcv_nxt, seq, data, wnd_now) > 0 {
                            self.counters.ooo_segments += 1;
                        }
                        if fin && offset + data.len() as u64 <= u64::from(wnd_now) {
                            rec.ooo.set_fin(seq.wrapping_add(data.len() as u32));
                        }
                    }
                    let window = conn.window_field(wnd_now as usize);
                    let opts = conn.tx_opts(ts_now);
                    self.out.send(
                        &mut self.counters,
                        (conn.local_ip, conn.remote_ip),
                        conn.local_port,
                        conn.remote_port,
                        conn.snd_nxt,
                        conn.rcv_nxt,
                        flags::ACK,
                        window,
                        None,
                        opts,
                        (&[], &[]),
                    );
                    conn.acked();
                    conn.adv_wnd = window;
                }
                data = &[];
                fin = false;
                seq = conn.rcv_nxt;
            }
        }
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };
        let _ = seq;
        if !has_ack {
            return;
        }
        conn.retries = 0;

        // Acknowledgment processing.
        if conn.state == State::SynReceived {
            if h.ack == conn.snd_nxt {
                conn.snd_una = h.ack;
                conn.state = State::Established;
                conn.armed = false;
                conn.set_rto(self.cfg.rto_us);
                conn.snd_wnd = u32::from(h.window) << conn.snd_shift();
                let listener = conn.listener;
                let handle = (id, gen);
                if let Some(l) = self.listeners.get_mut(&listener) {
                    l.queue.push_back(handle);
                    if l.waiting() > super::lockstat::FIRST_ACCEPT_QUEUE {
                        super::lockstat::note_first(&mut self.first_accept_queue_us);
                    }
                    if let Some((_, waker)) = l.waiters.pop_first() {
                        waker.wake();
                    }
                }
            } else {
                let seg = payload.len() as u32;
                self.reply_reset(h, seg);
                return;
            }
        }
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };
        let mut state_changed = false;
        let snd_max = conn.snd_max();
        let peer_wnd = u32::from(h.window) << conn.snd_shift();
        let control = h.flags & (flags::SYN | flags::FIN | flags::RST) != 0;
        // The SACK blocks come first: they refine what the acknowledgment
        // number says (RFC 6675 section 5).
        let sack_ok = conn.has(O_SACK);
        let una_now = conn.snd_una;
        let sack_new = sack_ok
            && !h.opts.blocks().is_empty()
            && conn
                .rec
                .as_deref_mut()
                .is_some_and(|r| r.sb.update(una_now, snd_max, h.opts.blocks()));
        if sack_new {
            let mss = u32::from(conn.mss);
            if let Some(rec) = conn.rec.as_deref_mut() {
                if rec.cc.sack_recovery() {
                    self.counters.sack_lost_rexmits +=
                        u64::from(rec.sb.detect_lost_rexmit(mss, snd_max));
                }
                // RACK: the highest byte reported is delivered, and what
                // was sent long enough before it is lost.
                rec.rack_on_sack(now);
                rec.rack_detect(now, una_now);
            }
        }
        let dup = recovery::is_dupack(&AckView {
            ack: h.ack,
            snd_una: conn.snd_una,
            snd_max,
            payload_len: payload.len(),
            control,
            window: peer_wnd,
            last_window: conn.snd_wnd,
        }) || (sack_new
            && h.ack == conn.snd_una
            && conn.snd_una != snd_max
            && payload.is_empty()
            && !control);
        if seq_lt(conn.snd_una, h.ack) && seq_le(h.ack, snd_max) {
            let advanced = h.ack.wrapping_sub(conn.snd_una);
            let fin_in_flight = conn.sent_fin || conn.rec.as_ref().is_some_and(|r| r.fin_sent);
            let fin_acked = fin_in_flight && h.ack == snd_max;
            let data_acked = (advanced - u32::from(fin_acked)) as usize;
            let drop_bytes = data_acked.min(conn.sndbuf.len());
            conn.sndbuf.drain(..drop_bytes);
            if conn.sndbuf.is_empty() {
                conn.sndbuf = VecDeque::new();
            }
            conn.snd_una = h.ack;
            if seq_lt(conn.snd_nxt, h.ack) {
                // The peer holds data that a timeout sent again: skip it.
                conn.snd_nxt = h.ack;
            }
            if fin_acked {
                conn.sent_fin = true;
            }
            // A timestamp echo gives a sample for any acknowledgment that moves
            // `snd_una`, a segment sent again included (RFC 7323 section 4.3),
            // with the resolution of the millisecond clock.
            let ts_sample = match h.opts.timestamp {
                Some((_, echo)) if conn.has(O_TS) && echo != 0 => {
                    let age = ts_now.wrapping_sub(echo) as i32;
                    (age >= 0).then(|| i64::from(age.max(1)) * 1000)
                }
                _ => None,
            };
            let flight_after = conn.snd_max().wrapping_sub(h.ack);
            let snd_nxt_now = conn.snd_nxt;
            if let Some(rec) = conn.rec.as_deref_mut() {
                // The send time of the newest segment that this acknowledgment
                // covers gives a round trip per acknowledgment, which HyStart
                // uses, and is a delivery for RACK.
                let ack_rtt = rec.delivered_cum(h.ack, now);
                // Karn's rule: only a segment that was never sent again gives
                // a sample, and the timeout keeps its backoff until one does.
                // The timed segment has the finer clock, so it wins.
                if let Some(sample) = rec.take_sample(h.ack, now).or(ts_sample) {
                    rec.rtt.sample(sample);
                    if let Some(rto) = rec.rtt.rto_us(self.cfg.min_rto_us, self.cfg.max_rto_us) {
                        conn.rto = u32::try_from(rto.max(0)).unwrap_or(u32::MAX);
                    }
                }
                let ctx = AckContext {
                    now_us: now,
                    srtt_us: rec.rtt.srtt_us(),
                    flight: flight_after,
                    rtt_us: ack_rtt,
                    snd_una: h.ack,
                    snd_nxt: snd_nxt_now,
                };
                let hystart_before = rec.cc.hystart().is_some_and(|h| h.found());
                if rec.cc.on_new_ack_at(h.ack, advanced, &ctx) == Action::Retransmit {
                    rec.rtx = true;
                    rec.retransmitted();
                }
                note_slow_start(&mut self.counters, &rec.cc);
                if !hystart_before && rec.cc.hystart().is_some_and(|h| h.found()) {
                    self.counters.hystart_exits += 1;
                }
                rec.sb.advance(h.ack);
                if !rec.cc.in_recovery() {
                    rec.sb.clear_rexmit();
                }
                // Something was acknowledged: a probe may follow again, and
                // RACK looks at what the new `snd_una` leaves behind.
                rec.log.advance(h.ack);
                rec.probe_out = false;
                rec.rack_detect(now, h.ack);
            }
            if conn.outstanding() {
                if conn.armed {
                    let (deadline, kind) = plan_timer(conn, now);
                    arm_conn(conn, &mut self.timers, id, gen, deadline, kind);
                } else {
                    conn.deadline = now + conn.rto_us();
                }
            } else {
                conn.armed = false;
            }
            if fin_acked {
                match conn.state {
                    State::FinWait1 => {
                        conn.state = State::FinWait2;
                        state_changed = true;
                    }
                    State::Closing => {
                        conn.state = State::TimeWait;
                        state_changed = true;
                    }
                    State::LastAck => {
                        self.close_conn(id, None);
                        return;
                    }
                    _ => {}
                }
            }
            if let Some(waker) = conn.write_waker.take() {
                waker.wake();
            }
        } else if seq_lt(snd_max, h.ack) {
            // An acknowledgment for data that was never sent.
            conn.ack_pending = true;
            self.mark_dirty(id);
            return;
        } else if dup {
            let flight = snd_max.wrapping_sub(conn.snd_una);
            if sack_ok {
                let (una, mss) = (conn.snd_una, u32::from(conn.mss));
                if let Some(lost) = conn.rec.as_deref().map(|r| r.sb.lost_at_una(una, mss)) {
                    enter_sack_recovery(conn, &mut self.counters, h.ack, lost);
                }
            } else if let Some(rec) = conn.rec.as_deref_mut() {
                if rec.cc.on_dupack(h.ack, flight, snd_max) == Action::Retransmit {
                    rec.rtx = true;
                    rec.retransmitted();
                }
                note_slow_start(&mut self.counters, &rec.cc);
            }
        }
        // The timer follows what the scoreboard says now: the reordering
        // timer of RACK while a segment waits for its window, and no probe
        // timeout once a recovery runs.
        if conn.armed && conn.outstanding() {
            let replan = conn.rec.as_deref().is_some_and(|r| {
                (r.feat.rack
                    && r.reo_at
                        .is_some_and(|at| r.timer != TimerKind::Reo || at != conn.deadline))
                    || (r.timer == TimerKind::Reo && r.reo_at.is_none())
                    || (r.timer == TimerKind::Pto && r.cc.in_recovery())
            });
            if replan {
                let (deadline, kind) = plan_timer(conn, now);
                arm_conn(conn, &mut self.timers, id, gen, deadline, kind);
            }
        }
        if !seq_lt(h.ack, conn.snd_una) {
            let wnd = peer_wnd;
            if wnd > conn.snd_wnd {
                if let Some(waker) = conn.write_waker.take() {
                    waker.wake();
                }
            }
            if wnd != conn.snd_wnd {
                conn.snd_wnd = wnd;
            }
            if wnd > 0 {
                if let Some(rec) = conn.rec.as_deref_mut() {
                    rec.persist_backoff = 0;
                }
            }
            self.mark_dirty(id);
        }
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };

        // Data.
        let can_receive = matches!(
            conn.state,
            State::Established | State::FinWait1 | State::FinWait2
        );
        let mut all_taken = true;
        let mut held_fin = false;
        if !data.is_empty() {
            if !can_receive {
                conn.ack_pending = true;
            } else if !conn.app_alive && conn.state != State::Established {
                // An orphan that receives data after its close gets a reset,
                // as the kernel does.
                self.send_reset_for(id);
                self.close_conn(id, Some(io::ErrorKind::ConnectionReset));
                return;
            } else {
                let space = self.cfg.rcv_buffer.saturating_sub(conn.rcvbuf.len());
                let take = space.min(data.len());
                all_taken = take == data.len();
                let behind_hole = conn.rec.as_ref().is_some_and(|r| !r.ooo.is_empty());
                // An acknowledgment is owed already, so this segment is the
                // second one that it would cover.
                let owed = conn.has(O_UNACKED) || conn.ack_pending;
                if take > 0 {
                    conn.rcvbuf.extend(&data[..take]);
                    conn.rcv_nxt = conn.rcv_nxt.wrapping_add(take as u32);
                    if let Some(rec) = conn.rec.as_deref_mut() {
                        if !rec.ooo.is_empty() {
                            // The data may have filled a hole: what was held
                            // behind it joins the stream.
                            let room = self.cfg.rcv_buffer.saturating_sub(conn.rcvbuf.len());
                            rec.ooo
                                .drain_into(&mut conn.rcv_nxt, &mut conn.rcvbuf, room);
                            if rec.ooo.fin_at(conn.rcv_nxt) {
                                rec.ooo.clear_fin();
                                held_fin = true;
                            }
                        }
                    }
                    if let Some(waker) = conn.read_waker.take() {
                        waker.wake();
                    }
                }
                // A delayed ACK (RFC 1122 section 4.2.3.2, RFC 5681 section
                // 4.2): the first in order segment waits for a second one or
                // for the timer. Everything else is answered at once: data
                // that fills or follows a hole, data that did not fit, a
                // FIN, and any segment while a timeout is armed, which the
                // single timer of the connection could not serve together
                // with the delay.
                if self.cfg.delayed_ack
                    && all_taken
                    && !fin
                    && !behind_hole
                    && !conn.has(O_UNACKED)
                    && !conn.armed
                {
                    let due = now + self.cfg.delayed_ack_us;
                    conn.opts |= O_UNACKED | O_DELACK;
                    conn.deadline = due;
                    conn.armed = true;
                    if !conn.has(O_DQ) {
                        conn.opts |= O_DQ;
                        self.timers.push(Reverse((due, id, gen)));
                    }
                } else if owed && take > 0 && all_taken && !fin && !behind_hole {
                    // At least every second full sized segment is
                    // acknowledged when it arrives (RFC 5681 section 4.2),
                    // not once for the batch of frames that the link handed
                    // over together: a stretch of segments behind one ACK
                    // lets the sender send a burst that a short queue drops,
                    // which a sender without SACK recovers from one hole
                    // per round trip or per timeout (bug #699).
                    let window =
                        conn.window_field(self.cfg.rcv_buffer.saturating_sub(conn.rcvbuf.len()));
                    let opts = conn.tx_opts(ts_now);
                    self.out.send(
                        &mut self.counters,
                        (conn.local_ip, conn.remote_ip),
                        conn.local_port,
                        conn.remote_port,
                        conn.snd_nxt,
                        conn.rcv_nxt,
                        flags::ACK,
                        window,
                        None,
                        opts,
                        (&[], &[]),
                    );
                    conn.acked();
                    conn.adv_wnd = window;
                } else {
                    conn.ack_pending = true;
                }
            }
        }

        // FIN.
        let fin = fin || held_fin;
        if fin && all_taken && can_receive && !conn.fin_rcvd {
            conn.rcv_nxt = conn.rcv_nxt.wrapping_add(1);
            conn.fin_rcvd = true;
            conn.ack_pending = true;
            conn.state = match conn.state {
                State::Established => State::CloseWait,
                State::FinWait1 => State::Closing,
                State::FinWait2 => State::TimeWait,
                other => other,
            };
            state_changed = true;
            if let Some(waker) = conn.read_waker.take() {
                waker.wake();
            }
        }
        if state_changed {
            self.after_state_change(id, now);
        }
        if let Some(conn) = self.conn(id) {
            if conn.recovery_idle() {
                conn.rec = None;
            }
            if conn.ack_pending {
                self.mark_dirty(id);
            }
        }
    }

    /// Arms the timers that a state needs and frees what it no longer holds.
    fn after_state_change(&mut self, id: u32, now: i64) {
        let gen = self.gens[id as usize];
        let Some(conn) = self.conn(id) else { return };
        match conn.state {
            State::TimeWait => {
                // Unread data stays readable until the session reads or
                // drops it.
                conn.sndbuf = VecDeque::new();
                conn.rec = None;
                if !conn.app_alive {
                    conn.rcvbuf = VecDeque::new();
                }
                let deadline = now + self.cfg.time_wait_us;
                self.arm(id, gen, deadline);
            }
            State::FinWait2 if !conn.app_alive => {
                let deadline = now + self.cfg.fin_wait2_us;
                self.arm(id, gen, deadline);
            }
            _ => {}
        }
    }

    // ----------------------------------------------------------------------
    // Output and timers.

    /// Fires the timers that are due at `now` and returns how many fired.
    pub fn expire(&mut self, now: i64) -> usize {
        let mut fired = 0;
        while let Some(&Reverse((deadline, id, gen))) = self.pace_timers.peek() {
            if deadline > now {
                break;
            }
            self.pace_timers.pop();
            if self.gens.get(id as usize) != Some(&gen) {
                self.counters.timers_stale += 1;
                continue;
            }
            if let Some(conn) = self.conn(id) {
                conn.opts &= !O_PACE;
                self.mark_dirty(id);
            }
        }
        while let Some(&Reverse((deadline, id, gen))) = self.timers.peek() {
            if deadline > now {
                break;
            }
            self.timers.pop();
            if self.gens.get(id as usize) != Some(&gen) {
                self.counters.timers_stale += 1;
                continue;
            }
            let Some(conn) = self.conn(id) else {
                self.counters.timers_stale += 1;
                continue;
            };
            conn.in_heap = false;
            conn.opts &= !O_DQ;
            if !conn.armed {
                self.counters.timers_stale += 1;
                continue;
            }
            if conn.deadline > now {
                let later = conn.deadline;
                conn.in_heap = true;
                self.counters.timers_stale += 1;
                self.timers.push(Reverse((later, id, gen)));
                continue;
            }
            conn.armed = false;
            fired += 1;
            self.on_timer(id, gen, now);
        }
        fired
    }

    fn on_timer(&mut self, id: u32, gen: u32, now: i64) {
        let max_rto = self.cfg.max_rto_us;
        let max_retries = self.cfg.max_retries;
        let Some(conn) = self.conn(id) else { return };
        if conn.has(O_DELACK) {
            // The timer ran for a delayed ACK: send it.
            conn.set(O_DELACK, false);
            conn.ack_pending = true;
            self.counters.delayed_acks += 1;
            self.mark_dirty(id);
            return;
        }
        match conn.state {
            State::TimeWait | State::FinWait2 => {
                // The hold of TIME-WAIT is over, or an orphan waited long
                // enough for the FIN of its peer.
                if conn.state == State::FinWait2 && conn.app_alive {
                    return;
                }
                self.counters.holds_expired += 1;
                self.close_conn(id, None);
                if let Some(conn) = self.conn(id) {
                    conn.app_alive = false;
                }
                self.free_if_orphan(id);
            }
            State::Closed => {}
            _ => {
                if !conn.outstanding() {
                    // The persist timer: the window is still closed and data
                    // waits, so a probe asks for it. Any ACK of the peer
                    // (also the answer to a probe that says zero again)
                    // resets `retries`, so only a silent peer ends the
                    // connection, after `max_retries` probes.
                    if conn.persist_wanted() {
                        conn.retries += 1;
                        if conn.retries > max_retries {
                            self.send_reset_for(id);
                            self.close_conn(id, Some(io::ErrorKind::TimedOut));
                            return;
                        }
                        if let Some(rec) = conn.rec.as_deref_mut() {
                            rec.zwp_due = true;
                        }
                        self.mark_dirty(id);
                    }
                    return;
                }
                let kind = conn.rec.as_deref().map_or(TimerKind::Rto, |r| r.timer);
                // A persist timer that is still armed when data went out is
                // a retransmission timeout from here on.
                let kind = if kind == TimerKind::Persist {
                    TimerKind::Rto
                } else {
                    kind
                };
                if kind != TimerKind::Rto
                    && matches!(
                        conn.state,
                        State::Established
                            | State::CloseWait
                            | State::FinWait1
                            | State::Closing
                            | State::LastAck
                    )
                {
                    self.on_probe_timer(id, gen, now, kind);
                    return;
                }
                conn.retries += 1;
                if conn.retries > max_retries {
                    self.send_reset_for(id);
                    self.close_conn(id, Some(io::ErrorKind::TimedOut));
                    return;
                }
                conn.set_rto(recovery::backoff_us(conn.rto_us(), max_rto));
                let snd_max = conn.snd_max();
                let mut cc_after: Option<NewReno> = None;
                if let Some(rec) = conn.rec.as_deref_mut() {
                    // The window falls to one segment and slow start sends
                    // the flight again (RFC 5681 section 3.1, RFC 6298 rule
                    // 5.4); a segment that is sent again gives no sample.
                    rec.cc
                        .on_timeout(snd_max.wrapping_sub(conn.snd_una), snd_max);
                    cc_after = Some(rec.cc);
                    rec.snd_max = snd_max;
                    rec.rtx = false;
                    // The receiver may have dropped what it reported
                    // (RFC 2018 section 8), and go back N sends it all again.
                    rec.sb.clear();
                    rec.retransmitted();
                    // The flight is sent again, so its send times say
                    // nothing, no probe is scheduled before something is
                    // acknowledged, and pacing starts over.
                    rec.log.clear();
                    rec.note_rtx_all(snd_max);
                    rec.probe_out = true;
                    rec.probe_due = false;
                    rec.reo_at = None;
                    rec.pace_next = 0;
                }
                // Go back N: everything after the first unacknowledged byte
                // is sent again, within the window, and a zero window gets a
                // one segment probe.
                conn.snd_nxt = conn.snd_una;
                conn.sent_fin = false;
                conn.probe = true;
                if matches!(conn.state, State::SynSent | State::SynReceived) {
                    conn.syn_pending = true;
                    conn.snd_nxt = conn.snd_una;
                    if conn.state == State::SynSent {
                        self.counters.syn_retransmits += 1;
                    } else {
                        self.counters.synack_retransmits += 1;
                    }
                }
                self.counters.retransmits += 1;
                self.counters.timeouts += 1;
                if let Some(cc) = &cc_after {
                    note_slow_start(&mut self.counters, cc);
                }
                let deadline = now + self.conn(id).map_or(0, |c| c.rto_us());
                self.arm(id, gen, deadline);
                self.mark_dirty(id);
            }
        }
    }

    /// The probe timeout or the reordering timer of a connection fired.
    fn on_probe_timer(&mut self, id: u32, gen: u32, now: i64, kind: TimerKind) {
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };
        match kind {
            TimerKind::Pto => {
                if let Some(rec) = conn.rec.as_deref_mut() {
                    if !rec.cc.in_recovery() {
                        rec.probe_due = true;
                    }
                }
                // The retransmission timeout runs from here on.
                let deadline = now + conn.rto_us();
                arm_conn(conn, &mut self.timers, id, gen, deadline, TimerKind::Rto);
            }
            TimerKind::Reo => {
                self.counters.reorder_timeouts += 1;
                let (una, mss) = (conn.snd_una, u32::from(conn.mss));
                let mut lost = false;
                if let Some(rec) = conn.rec.as_deref_mut() {
                    rec.rack_detect(now, una);
                    lost = !rec.cc.in_recovery() && rec.sb.lost_at_una(una, mss);
                }
                if lost {
                    enter_sack_recovery(conn, &mut self.counters, una, true);
                }
                let (mut deadline, kind) = plan_timer(conn, now);
                // `expire` runs every timer that is due at one reading of the
                // clock, so a timer that sets itself for `now` again would
                // keep the host in that loop with the lock of the stack held
                // for good (bug 687). The next pass runs it a microsecond
                // later.
                if kind == TimerKind::Reo {
                    deadline = deadline.max(now + 1);
                }
                arm_conn(conn, &mut self.timers, id, gen, deadline, kind);
            }
            TimerKind::Rto | TimerKind::Persist => {}
        }
        self.mark_dirty(id);
    }

    /// Turns the pending work of every dirty connection into frames.
    pub fn flush_dirty(&mut self, now: i64) -> usize {
        let ids = std::mem::take(&mut self.dirty);
        let count = ids.len();
        for id in ids {
            self.output(id, now);
        }
        count
    }

    #[allow(clippy::too_many_lines)]
    fn output(&mut self, id: u32, now: i64) {
        let gen = self.gens.get(id as usize).copied().unwrap_or(0);
        let window_size = self.cfg.rcv_buffer;
        let mtu = self.mtu;
        let profile_mss = self.profile.map_or(u16::MAX, |p| p.mss);
        let ts_now = ts_clock(self.ts_base, now);
        let syn_window = self.syn_window();
        let (min_rto, max_rto) = (self.cfg.min_rto_us, self.cfg.max_rto_us);
        let Some(conn) = self.conns.get_mut(id as usize).and_then(Option::as_mut) else {
            return;
        };
        conn.dirty = false;
        let space = window_size.saturating_sub(conn.rcvbuf.len());
        let rcv_wnd = conn.window_field(space);
        let ips = (conn.local_ip, conn.remote_ip);
        let (lp, rp) = (conn.local_port, conn.remote_port);
        let mut sent_anything = false;
        // The oldest segment went out again: the timeout starts over, as the
        // kernel does, so a recovery that lasts a round trip does not run
        // into a timer that the last advancing ACK set (RFC 6298 section 5.4
        // for the segment, RFC 6675 section 5.1 for the recovery).
        let mut restart_rto = false;
        let frames_before = self.counters.frames_out;
        // The time at which pacing lets the connection send again, when it
        // held a segment back.
        let mut pace_wait: Option<i64> = None;
        let blocked = |conn: &Conn| {
            conn.rec
                .as_deref()
                .filter(|r| r.feat.pacing && r.pace_next > now + rack::PACING_QUANTUM_US)
                .map(|r| r.pace_next - rack::PACING_QUANTUM_US)
        };

        if conn.syn_pending && matches!(conn.state, State::SynSent | State::SynReceived) {
            conn.syn_pending = false;
            let bits = if conn.state == State::SynSent {
                flags::SYN
            } else {
                flags::SYN | flags::ACK
            };
            let ack = if conn.state == State::SynSent {
                0
            } else {
                conn.rcv_nxt
            };
            // The window of a SYN is never scaled (RFC 7323 section 2.2).
            let opts = conn.syn_opts(ts_now);
            self.out.send(
                &mut self.counters,
                ips,
                lp,
                rp,
                conn.iss,
                ack,
                bits,
                syn_window,
                Some(mss_for(mtu, ips.0).min(profile_mss)),
                opts,
                (&[], &[]),
            );
            conn.snd_nxt = conn.iss.wrapping_add(1);
            conn.acked();
            if !conn.armed {
                let deadline = now + conn.rto_us();
                conn.deadline = deadline;
                conn.armed = true;
                if !conn.in_heap {
                    conn.in_heap = true;
                    self.timers.push(Reverse((deadline, id, gen)));
                }
            }
            return;
        }
        if matches!(
            conn.state,
            State::SynSent | State::SynReceived | State::Closed
        ) {
            return;
        }

        let sendable = matches!(
            conn.state,
            State::Established
                | State::CloseWait
                | State::FinWait1
                | State::Closing
                | State::LastAck
        );
        if sendable {
            if conn
                .rec
                .as_deref()
                .is_some_and(|r| r.probe_due && r.cc.in_recovery())
            {
                // A recovery is running: it finds the losses by itself.
                if let Some(rec) = conn.rec.as_deref_mut() {
                    rec.probe_due = false;
                }
            }
            let rtx_due = conn.rec.as_ref().is_some_and(|r| r.rtx);
            let rtx_wait = if rtx_due { blocked(conn) } else { None };
            if rtx_wait.is_some() {
                pace_wait = rtx_wait;
            }
            if rtx_due && rtx_wait.is_none() {
                // Fast retransmit or a partial acknowledgment: the oldest
                // unacknowledged segment goes out again, and `snd_nxt` stays.
                let fin_out = conn.sent_fin || conn.rec.as_ref().is_some_and(|r| r.fin_sent);
                let outstanding = conn.snd_max().wrapping_sub(conn.snd_una) as usize;
                let data_out = outstanding - usize::from(fin_out).min(outstanding);
                let n = data_out.min(conn.sndbuf.len()).min(usize::from(conn.mss));
                let opts = conn.tx_opts(ts_now);
                if n > 0 {
                    let (a, b) = conn.sndbuf.as_slices();
                    let payload = slices_range(a, b, 0, n);
                    self.out.send(
                        &mut self.counters,
                        ips,
                        lp,
                        rp,
                        conn.snd_una,
                        conn.rcv_nxt,
                        flags::ACK,
                        rcv_wnd,
                        None,
                        opts,
                        payload,
                    );
                } else if fin_out && outstanding > 0 {
                    self.out.send(
                        &mut self.counters,
                        ips,
                        lp,
                        rp,
                        conn.snd_una,
                        conn.rcv_nxt,
                        flags::FIN | flags::ACK,
                        rcv_wnd,
                        None,
                        opts,
                        (&[], &[]),
                    );
                }
                self.counters.retransmits += 1;
                self.counters.fast_retransmits += 1;
                conn.acked();
                sent_anything = true;
                restart_rto = true;
                let una = conn.snd_una;
                let high_sent = conn.snd_max();
                if let Some(rec) = conn.rec.as_deref_mut() {
                    rec.rtx = false;
                    rec.retransmitted();
                    rec.note_rtx(una, una.wrapping_add(n as u32), now);
                    rec.pace_after(now, n as u32);
                    if rec.cc.sack_recovery() {
                        rec.sb.mark_rexmit_at(una, una, n as u32, high_sent);
                    }
                }
            }
            if conn.rec.as_ref().is_some_and(|r| r.cc.sack_recovery()) {
                // RFC 6675 section 5: while the window leaves room beyond the
                // pipe, send the lowest lost range that was not sent again.
                let mss = u32::from(conn.mss);
                loop {
                    let una = conn.snd_una;
                    let high = conn.snd_max();
                    let Some(rec) = conn.rec.as_deref() else {
                        break;
                    };
                    let pipe = rec.sb.pipe(una, high, mss, true);
                    if rec.cc.cwnd().saturating_sub(pipe) < mss {
                        break;
                    }
                    if let Some(at) = blocked(conn) {
                        pace_wait = Some(at);
                        break;
                    }
                    let Some((start, len)) = rec.sb.next_hole(una, mss, true) else {
                        break;
                    };
                    let off = start.wrapping_sub(una) as usize;
                    let n = (len as usize).min(conn.sndbuf.len().saturating_sub(off));
                    if n == 0 {
                        break;
                    }
                    let opts = conn.tx_opts(ts_now);
                    let (a, b) = conn.sndbuf.as_slices();
                    let payload = slices_range(a, b, off, n);
                    self.out.send(
                        &mut self.counters,
                        ips,
                        lp,
                        rp,
                        start,
                        conn.rcv_nxt,
                        flags::ACK,
                        rcv_wnd,
                        None,
                        opts,
                        payload,
                    );
                    conn.acked();
                    self.counters.retransmits += 1;
                    self.counters.sack_retransmits += 1;
                    sent_anything = true;
                    restart_rto |= start == una;
                    if let Some(rec) = conn.rec.as_deref_mut() {
                        rec.sb.mark_rexmit_at(una, start, n as u32, high);
                        rec.retransmitted();
                        rec.note_rtx(start, start.wrapping_add(n as u32), now);
                        rec.pace_after(now, n as u32);
                    }
                }
            }
            // A tail loss probe sends one new segment beyond the window when
            // there is one (RFC 8985 section 7.3).
            let mut probe_credit = conn
                .rec
                .as_deref()
                .is_some_and(|r| r.probe_due && !r.cc.in_recovery())
                && conn.snd_nxt == conn.snd_max();
            loop {
                let unacked = conn.unacked_data();
                let avail = conn.sndbuf.len().saturating_sub(unacked);
                if avail == 0 {
                    break;
                }
                if conn.rec.is_none() {
                    conn.rec_mut(&self.cfg);
                }
                let mut wnd = conn.snd_wnd;
                if conn.probe {
                    wnd = wnd.max(1);
                }
                let room = wnd.saturating_sub(conn.in_flight()) as usize;
                let n = avail.min(room).min(usize::from(conn.mss));
                if n == 0 {
                    break;
                }
                // The congestion window never cuts a segment short: with less
                // room than the segment, the sender waits for an ACK. It
                // cannot stall, because the window is at least one segment.
                // In a recovery on the scoreboard the pipe is what counts
                // against the window, not the distance to `snd_nxt`.
                let cwnd_room = conn.rec.as_ref().map_or(usize::MAX, |r| {
                    let flight = if r.cc.sack_recovery() {
                        r.sb.pipe(conn.snd_una, conn.snd_max(), u32::from(conn.mss), true)
                    } else {
                        conn.in_flight()
                    };
                    r.cc.send_window().saturating_sub(flight) as usize
                });
                if !probe_credit {
                    if cwnd_room < n {
                        break;
                    }
                    if let Some(at) = blocked(conn) {
                        pace_wait = Some(at);
                        break;
                    }
                }
                let opts = conn.tx_opts(ts_now);
                let (a, b) = conn.sndbuf.as_slices();
                let payload = slices_range(a, b, unacked, n);
                let bits = flags::ACK | if n == avail { flags::PSH } else { 0 };
                self.out.send(
                    &mut self.counters,
                    ips,
                    lp,
                    rp,
                    conn.snd_nxt,
                    conn.rcv_nxt,
                    bits,
                    rcv_wnd,
                    None,
                    opts,
                    payload,
                );
                let is_new = conn.snd_max() == conn.snd_nxt;
                let first_seq = conn.snd_nxt;
                conn.snd_nxt = conn.snd_nxt.wrapping_add(n as u32);
                conn.acked();
                conn.probe = false;
                sent_anything = true;
                let snd_nxt = conn.snd_nxt;
                if let Some(rec) = conn.rec.as_deref_mut() {
                    if is_new {
                        rec.time_segment(snd_nxt, now);
                        if rec.feat.needs_log() {
                            rec.log.push(first_seq, snd_nxt, now);
                        }
                    } else {
                        rec.retransmitted();
                    }
                    if seq_lt(rec.snd_max, snd_nxt) {
                        rec.snd_max = snd_nxt;
                    }
                    rec.pace_after(now, n as u32);
                    if probe_credit {
                        rec.probe_due = false;
                        rec.probe_out = true;
                        restart_rto = true;
                        self.counters.tlp_probes += 1;
                    }
                }
                probe_credit = false;
            }
            // No new segment to probe with: the last segment goes out again
            // (RFC 8985 section 7.3).
            if conn.rec.as_deref().is_some_and(|r| r.probe_due) {
                let fin_out = conn.sent_fin || conn.rec.as_ref().is_some_and(|r| r.fin_sent);
                let end = conn.snd_max();
                let data_end = end.wrapping_sub(u32::from(fin_out));
                let outstanding = data_end.wrapping_sub(conn.snd_una) as usize;
                let n = outstanding
                    .min(usize::from(conn.mss))
                    .min(conn.sndbuf.len());
                if let Some(rec) = conn.rec.as_deref_mut() {
                    rec.probe_due = false;
                }
                if n > 0 && conn.snd_nxt == end && outstanding < (1 << 30) {
                    let start = data_end.wrapping_sub(n as u32);
                    let off = start.wrapping_sub(conn.snd_una) as usize;
                    let opts = conn.tx_opts(ts_now);
                    let (a, b) = conn.sndbuf.as_slices();
                    let payload = slices_range(a, b, off, n);
                    self.out.send(
                        &mut self.counters,
                        ips,
                        lp,
                        rp,
                        start,
                        conn.rcv_nxt,
                        flags::ACK,
                        rcv_wnd,
                        None,
                        opts,
                        payload,
                    );
                    conn.acked();
                    self.counters.retransmits += 1;
                    self.counters.tlp_probes += 1;
                    sent_anything = true;
                    restart_rto = true;
                    if let Some(rec) = conn.rec.as_deref_mut() {
                        rec.note_rtx(start, data_end, now);
                        rec.retransmitted();
                        rec.probe_out = true;
                    }
                }
            }
            let all_sent = conn.sndbuf.len() <= conn.unacked_data();
            if conn.fin_wanted && !conn.sent_fin && all_sent {
                let opts = conn.tx_opts(ts_now);
                self.out.send(
                    &mut self.counters,
                    ips,
                    lp,
                    rp,
                    conn.snd_nxt,
                    conn.rcv_nxt,
                    flags::FIN | flags::ACK,
                    rcv_wnd,
                    None,
                    opts,
                    (&[], &[]),
                );
                conn.sent_fin = true;
                conn.snd_nxt = conn.snd_nxt.wrapping_add(1);
                conn.acked();
                let snd_nxt = conn.snd_nxt;
                if let Some(rec) = conn.rec.as_deref_mut() {
                    rec.fin_sent = true;
                    if seq_lt(rec.snd_max, snd_nxt) {
                        rec.snd_max = snd_nxt;
                    }
                }
                conn.state = match conn.state {
                    State::Established => State::FinWait1,
                    State::CloseWait => State::LastAck,
                    other => other,
                };
                sent_anything = true;
            }
        }
        conn.probe = false;
        if conn.ack_pending {
            conn.acked();
            let opts = conn.tx_opts(ts_now);
            self.out.send(
                &mut self.counters,
                ips,
                lp,
                rp,
                conn.snd_nxt,
                conn.rcv_nxt,
                flags::ACK,
                rcv_wnd,
                None,
                opts,
                (&[], &[]),
            );
        }
        if self.counters.frames_out != frames_before {
            conn.adv_wnd = rcv_wnd;
        }
        // Data went out while the persist timer was armed: the window
        // opened, and the timer becomes the retransmission timer (or a probe
        // timeout) of the new flight.
        let persist_armed = conn.armed
            && conn
                .rec
                .as_deref()
                .is_some_and(|r| r.timer == TimerKind::Persist);
        if sent_anything && conn.outstanding() && (!conn.armed || restart_rto || persist_armed) {
            let (deadline, kind) = plan_timer(conn, now);
            arm_conn(conn, &mut self.timers, id, gen, deadline, kind);
        }
        // The persist timer (RFC 9293 section 3.8.6.1, `tcp_write_wakeup` of
        // Linux): with the window closed and nothing in flight, no ACK is
        // owed to us except the window update, which a lost frame would take
        // for good. A probe is the ACK that Linux sends, `snd_una - 1` with
        // no data: it is no loss, so it enters no log, starts no recovery,
        // and leaves the retransmission timeout and the window as they are.
        // The peer answers it with its window.
        if conn.persist_wanted() {
            // The state of the timer lives in the recovery box, which exists
            // while data waits.
            conn.rec_mut(&self.cfg);
            let due = conn.rec.as_deref().is_some_and(|r| r.zwp_due);
            if due {
                let opts = conn.tx_opts(ts_now);
                self.out.send(
                    &mut self.counters,
                    ips,
                    lp,
                    rp,
                    conn.snd_una.wrapping_sub(1),
                    conn.rcv_nxt,
                    flags::ACK,
                    rcv_wnd,
                    None,
                    opts,
                    (&[], &[]),
                );
                self.counters.zero_window_probes += 1;
                // The probe carries the acknowledgment that a delayed ACK
                // timer waited for.
                conn.acked();
                conn.adv_wnd = rcv_wnd;
                if let Some(rec) = conn.rec.as_deref_mut() {
                    rec.zwp_due = false;
                    rec.persist_backoff = rec.persist_backoff.saturating_add(1);
                }
            }
            let waiting = conn.armed
                && conn
                    .rec
                    .as_deref()
                    .is_some_and(|r| r.timer == TimerKind::Persist);
            // A delayed ACK timer that is armed runs first, and its output
            // arms this timer.
            if due || (!waiting && !conn.has(O_DELACK)) {
                let backoff = conn.rec.as_deref().map_or(0, |r| r.persist_backoff);
                let wait = recovery::persist_interval_us(conn.rto_us(), backoff, min_rto, max_rto);
                arm_conn(
                    conn,
                    &mut self.timers,
                    id,
                    gen,
                    now + wait,
                    TimerKind::Persist,
                );
            }
        } else if let Some(rec) = conn.rec.as_deref_mut() {
            rec.zwp_due = false;
        }
        if let Some(at) = pace_wait {
            if !conn.has(O_PACE) {
                conn.opts |= O_PACE;
                self.pace_timers.push(Reverse((at, id, gen)));
                self.counters.paced_waits += 1;
            }
        }
    }
}

/// Returns the `len` bytes at `from` of the ring `a` followed by `b`, as two
/// slices.
fn slices_range<'a>(a: &'a [u8], b: &'a [u8], from: usize, len: usize) -> (&'a [u8], &'a [u8]) {
    if from >= a.len() {
        let start = from - a.len();
        (&b[start..start + len], &[])
    } else if from + len <= a.len() {
        (&a[from..from + len], &[])
    } else {
        (&a[from..], &b[..from + len - a.len()])
    }
}

fn not_connected() -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, "the session was aborted")
}

#[cfg(test)]
mod recovery_tests;

#[cfg(test)]
mod profile_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ring_ranges_cross_the_wrap() {
        let a = [1u8, 2, 3];
        let b = [4u8, 5, 6];
        assert_eq!(slices_range(&a, &b, 0, 2), (&a[..2], &[][..]));
        assert_eq!(slices_range(&a, &b, 2, 3), (&a[2..], &b[..2]));
        assert_eq!(slices_range(&a, &b, 4, 2), (&b[1..3], &[][..]));
    }

    #[test]
    fn sequence_comparison_wraps() {
        assert!(seq_lt(u32::MAX, 1));
        assert!(!seq_lt(1, u32::MAX));
        assert!(seq_le(5, 5));
    }

    use crate::pools::Pools;

    /// The stations of a test and the addresses of their hosts.
    struct Built {
        client: Station,
        server: Station,
        client_ips: Vec<u32>,
        server_ips: Vec<u32>,
    }
    use fps_hosts::MacAddr;
    use std::net::Ipv4Addr;

    fn stations(clients: u32, servers: u32) -> Built {
        let pools =
            Pools::sized("10.1.0.0/16", clients, "10.2.0.0/16", servers, None).expect("pools");
        let built = pools.stations().expect("stations");
        Built {
            client: built.client,
            server: built.server,
            client_ips: pools.client.addresses().expect("addresses"),
            server_ips: pools.server.addresses().expect("addresses"),
        }
    }

    fn tuple(local_ip: u32, remote_ip: u32, local_port: u16, remote_port: u16) -> Tuple {
        Tuple {
            local_ip: wire::v4(local_ip),
            remote_ip: wire::v4(remote_ip),
            local_port,
            remote_port,
        }
    }

    #[test]
    fn the_isn_depends_on_the_tuple_the_secret_and_the_time() {
        let cfg = OwnConfig::default();
        let built = stations(2, 2);
        let host = Host::new(built.client.clone(), cfg.clone(), 1500);
        let t = tuple(1, 2, 40000, 80);
        let a = host.isn(t, 0);
        assert_ne!(a, host.isn(tuple(1, 2, 40001, 80), 0));
        assert_ne!(a, host.isn(tuple(1, 2, 40000, 81), 0));
        assert_ne!(a, host.isn(tuple(3, 2, 40000, 80), 0));
        assert_ne!(a, host.isn(tuple(1, 3, 40000, 80), 0));
        assert_eq!(host.isn(t, 4_000_000).wrapping_sub(a), 1_000_000);
        let other = Host::new(
            built.client,
            OwnConfig {
                isn_secret: 7,
                ..cfg
            },
            1500,
        );
        assert_ne!(a, other.isn(t, 0));
    }

    #[test]
    fn an_entry_of_the_table_takes_44_bytes() {
        // Two addresses of 17 bytes, which hold an IPv4 or an IPv6 address
        // (TRN-30), and two ports. The table took 16 bytes per entry while it
        // held IPv4 addresses only.
        assert_eq!(std::mem::size_of::<IpAddr>(), 17);
        assert_eq!(std::mem::size_of::<Tuple>(), 38);
        assert_eq!(std::mem::size_of::<(Tuple, u32)>(), 44);
    }

    #[test]
    fn the_largest_gap_between_receive_readings_counts_only_during_slow_start() {
        // Diagnostics only (bug #732).
        let mut d = SlowStartDiag::default();
        d.note_receive(0);
        d.note_receive(9_000);
        assert_eq!(d.max_receive_gap_us, 0, "no slow start yet");
        d.active = true;
        d.note_receive(10_000);
        d.note_receive(10_500);
        d.note_receive(13_500);
        d.note_receive(14_000);
        assert_eq!(d.max_receive_gap_us, 3_000);
        d.ended = Some((30, SlowStartEnd::AckTrain));
        d.note_receive(90_000);
        assert_eq!(d.max_receive_gap_us, 3_000, "the slow start is over");
    }

    #[test]
    fn the_hasher_spreads_tuples_that_differ_in_one_field() {
        use std::hash::{BuildHasher, BuildHasherDefault};
        let build = BuildHasherDefault::<IntHasher>::default();
        let mut seen = std::collections::HashSet::new();
        // 64 buckets of a table: the low 6 bits of the hash.
        for i in 0..64u32 {
            seen.insert(build.hash_one(tuple(i, 7, 5000, 80)) & 63);
            seen.insert(build.hash_one(tuple(7, i, 5000, 80)) & 63);
        }
        assert!(seen.len() > 40, "only {} buckets used", seen.len());
    }

    /// A SYN from client host `src` to server host `dst`, as a frame.
    fn syn(built: &Built, src: u32, dst: u32, sp: u16, dp: u16) -> Vec<u8> {
        let mut frame = Vec::new();
        assert!(built.client.head(&mut frame, src, dst));
        let header = Header {
            src_ip: wire::v4(src),
            dst_ip: wire::v4(dst),
            src_port: sp,
            dst_port: dp,
            seq: 1000,
            ack: 0,
            flags: flags::SYN,
            window: 1000,
            mss: Some(1460),
            opts: Options::default(),
        };
        wire::encode(&mut frame, &header, (&[], &[]));
        frame
    }

    fn server_with(built: &Built) -> Host {
        let mut server = Host::new(built.server.clone(), OwnConfig::default(), 1500);
        server.listen(80).expect("listen");
        server
    }

    #[test]
    fn the_table_keeps_connections_that_differ_only_by_address() {
        let built = stations(2, 2);
        let (c, s) = (&built.client_ips, &built.server_ips);
        let mut server = server_with(&built);
        // The same ports and three different address pairs.
        for (src, dst) in [(c[0], s[0]), (c[1], s[0]), (c[0], s[1])] {
            server.input(&syn(&built, src, dst, 5000, 80), 0);
        }
        assert_eq!(server.sockets(), 4, "the listener and three connections");
        server.flush_dirty(0);
        let replies: Vec<(IpAddr, IpAddr)> = server
            .out
            .queue
            .iter()
            .map(|f| {
                let h = wire::parse_frame(f).expect("frame").header;
                assert_eq!(h.flags, flags::SYN | flags::ACK);
                (h.src_ip, h.dst_ip)
            })
            .collect();
        let v4 = wire::v4;
        assert_eq!(
            replies,
            vec![
                (v4(s[0]), v4(c[0])),
                (v4(s[0]), v4(c[1])),
                (v4(s[1]), v4(c[0]))
            ]
        );
    }

    #[test]
    fn a_repeated_syn_finds_its_connection_in_the_table() {
        let built = stations(2, 1);
        let (c, s) = (&built.client_ips, &built.server_ips);
        let mut server = server_with(&built);
        let frame = syn(&built, c[1], s[0], 5000, 80);
        server.input(&frame, 0);
        server.input(&frame, 1);
        assert_eq!(server.sockets(), 2);
    }

    #[test]
    fn a_syn_to_an_address_of_no_host_is_ignored() {
        let built = stations(1, 1);
        let mut server = server_with(&built);
        let mut frame = Vec::new();
        assert!(built
            .client
            .head(&mut frame, built.client_ips[0], built.server_ips[0]));
        let header = Header {
            src_ip: wire::v4(built.client_ips[0]),
            dst_ip: wire::v4(0x0A02_0063),
            src_port: 5000,
            dst_port: 80,
            seq: 1,
            ack: 0,
            flags: flags::SYN,
            window: 1,
            mss: None,
            opts: Options::default(),
        };
        wire::encode(&mut frame, &header, (&[], &[]));
        server.input(&frame, 0);
        assert_eq!(server.sockets(), 1);
        assert!(server.out.queue.is_empty());
    }

    #[test]
    fn a_syn_from_an_unknown_neighbor_gets_no_answer() {
        let built = stations(1, 1);
        let mut server = server_with(&built);
        let mut frame = Vec::new();
        // The MAC addresses are right, the source address is in no pool.
        assert!(built
            .client
            .head(&mut frame, built.client_ips[0], built.server_ips[0]));
        let header = Header {
            src_ip: wire::v4(0x0A09_0001),
            dst_ip: wire::v4(built.server_ips[0]),
            src_port: 5000,
            dst_port: 80,
            seq: 1,
            ack: 0,
            flags: flags::SYN,
            window: 1,
            mss: None,
            opts: Options::default(),
        };
        wire::encode(&mut frame, &header, (&[], &[]));
        server.input(&frame, 0);
        assert_eq!(server.sockets(), 1);
        assert_eq!(server.counters.unresolved, 1);
    }

    #[test]
    fn open_checks_both_addresses_and_picks_ports_per_tuple() {
        let built = stations(2, 2);
        let (c, s) = (built.client_ips.clone(), built.server_ips.clone());
        let mut client = Host::new(built.client, OwnConfig::default(), 1500);
        let err = client
            .open(wire::v4(0x0A01_00FF), wire::v4(s[0]), 80, 0)
            .expect_err("local");
        assert_eq!(err.kind(), io::ErrorKind::AddrNotAvailable);
        let err = client
            .open(wire::v4(c[0]), wire::v4(0x0A02_00FF), 80, 0)
            .expect_err("remote");
        assert_eq!(err.kind(), io::ErrorKind::HostUnreachable);
        for pair in [(c[0], s[0]), (c[1], s[0]), (c[0], s[1]), (c[0], s[0])] {
            client
                .open(wire::v4(pair.0), wire::v4(pair.1), 80, 0)
                .expect("open");
        }
        assert_eq!(client.sockets(), 4);
        // Four distinct tuples in the table.
        assert_eq!(client.table.len(), 4);
        client.flush_dirty(0);
        let sources: Vec<MacAddr> = client
            .out
            .queue
            .iter()
            .map(|f| crate::net::decode_header(f).expect("eth").src)
            .collect();
        assert_eq!(sources.len(), 4);
        assert_ne!(sources[0], sources[1]);
        assert_eq!(sources[0], sources[3]);
    }

    #[test]
    fn a_host_answers_arp_for_a_host_of_its_station() {
        let built = stations(1, 2);
        let mut server = server_with(&built);
        let asker = MacAddr([0x02, 0xcc, 0, 0, 0, 1]);
        let target = Ipv4Addr::from(built.server_ips[1]);
        let request = fps_hosts::wire::arp_request(asker, Ipv4Addr::new(10, 1, 0, 99), target, &[]);
        server.input(&request, 0);
        assert_eq!(server.counters.arp_replies, 1);
        let reply = server.out.queue.pop_front().expect("reply");
        let arp = fps_hosts::wire::parse_arp(&reply).expect("arp");
        assert_eq!(
            Some(arp.sender_mac),
            built.server.local_mac(built.server_ips[1])
        );
        assert_eq!(arp.target_mac, asker);
        // A request for an address of the client pool is not ours.
        let other = fps_hosts::wire::arp_request(
            asker,
            Ipv4Addr::new(10, 1, 0, 99),
            Ipv4Addr::from(built.client_ips[0]),
            &[],
        );
        server.input(&other, 0);
        assert_eq!(server.counters.arp_replies, 1);
    }
}
