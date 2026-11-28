// SPDX-License-Identifier: GPL-3.0-only
//! The steering layer of TRN-38 (bug 746): every frame goes to the lane that
//! owns it, whatever queue it arrived on.
//!
//! A device that chooses the receive queue itself (virtio_net with vhost, a
//! NIC with RSS) delivers a frame of a lane on any queue. A frame reaches an
//! AF_XDP socket only on the queue it arrived on, so the datapath binds every
//! receive queue and moves the frames in user space. The owner of a frame is
//! the lane that serves the host of its destination MAC address, and for a
//! broadcast or multicast frame the lane of the target of the ARP request or
//! neighbor solicitation, or of the client of the DHCP message.
//!
//! [`Steered`] wraps the queue of a lane and the receive only queues that the
//! lane polls. It keeps the frames the lane owns and copies every other frame
//! into the ring of the owning lane. There is one ring per lane and arm
//! (TRN-39): every other lane produces into it and the owner alone consumes
//! from it, so the memory of the handoff grows with the lanes and not with
//! the square of them, and a burst from one lane may use the room that the
//! others leave. The ring is built from atomics alone (a bounded queue with a
//! sequence number per slot): no lock and no unsafe code on the frame path.

use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, Ipv6Addr};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fps_backend_afxdp::{FrameIo, KernelCounters, QueueStats};
use fps_hosts::wire::{
    ethernet_payload, parse_arp, ARP_REQUEST, ETHERTYPE_ARP, ETHERTYPE_IPV4, ETHERTYPE_IPV6,
    ICMP6_NS, NEXT_HEADER_ICMP6,
};
use fps_tcp_own::{HostSlice, LeaseBoard};

/// What the steering layer of one arm of one lane did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HandoffCounters {
    /// Frames that the lane took from a queue and copied into the ring of the
    /// lane that owns them.
    pub handoff_out: u64,
    /// Frames that the lane took from the rings of other lanes.
    pub handoff_in: u64,
    /// Frames that the lane could not hand over because the ring of the owner
    /// was full (or the frame was longer than a slot).
    pub handoff_dropped: u64,
    /// Frames that no lane owns. The lane that took them gives them to its
    /// splitter, which counts and drops them as it did before TRN-38.
    pub unowned: u64,
    /// Frames that came from the receive only queues of the lane.
    pub rx_only_frames: u64,
    /// Frames taken from each queue that the lane polls, as
    /// `(queue id, frames)`: the lane queue first, then its receive only
    /// queues.
    pub rx_by_queue: Vec<(u32, u64)>,
    /// The most frames that the ring of this lane (the one that the other
    /// lanes fill) held at once, as `(this lane, frames)`. A value equal to
    /// the ring size means that the ring filled up (TRN-39).
    pub ring_high_water: Vec<(usize, u64)>,
    /// Frames dropped per owner lane, as `(owner lane, frames)`: the rings
    /// that fill are the ones with a count here.
    pub dropped_by_owner: Vec<(usize, u64)>,
    /// Drops at a moment when the owner had not begun a receive pass for at
    /// least 1 ms: the owner was descheduled or busy elsewhere. The rest of
    /// `handoff_dropped` happened while the owner polled but was slower than
    /// the producer.
    pub dropped_owner_idle: u64,
    /// The longest time in microseconds that an owner had not begun a receive
    /// pass at the moment of a drop.
    pub drop_owner_age_max_us: u64,
    /// The kernel counters of the socket of each queue that the lane polls,
    /// as `(queue id, counters)`, in the order of `rx_by_queue`. They are
    /// read by the lane thread about every 20 ms and once more when the lane
    /// stops; all 0 for a queue without a kernel socket.
    pub kernel: Vec<(u32, KernelCounters)>,
}

/// The counters of one arm of one lane, shared with the lane thread.
#[derive(Debug)]
pub(crate) struct HandoffShared {
    out: AtomicU64,
    inbound: AtomicU64,
    dropped: AtomicU64,
    unowned: AtomicU64,
    rx_only: AtomicU64,
    queues: Vec<(u32, AtomicU64)>,
    rings: Vec<(usize, Arc<Ring>)>,
    dropped_to: Vec<AtomicU64>,
    idle_drops: AtomicU64,
    age_max_us: AtomicU64,
    kernel: Vec<KernelShared>,
}

/// The kernel counters of one socket, published by the lane thread.
#[derive(Debug, Default)]
struct KernelShared {
    rx_dropped: AtomicU64,
    rx_ring_full: AtomicU64,
    rx_fill_ring_empty_descs: AtomicU64,
    rx_invalid_descs: AtomicU64,
}

/// When each lane of an arm began its latest receive pass, in nanoseconds
/// after `epoch` (plus one, so that 0 means never). A producer reads the
/// value of the owner when its ring is full.
#[derive(Debug)]
struct Beats {
    epoch: Instant,
    last: Vec<AtomicU64>,
}

impl Beats {
    fn now_ns(&self) -> u64 {
        u64::try_from(self.epoch.elapsed().as_nanos()).unwrap_or(u64::MAX)
    }
}

impl HandoffShared {
    fn new(ids: impl Iterator<Item = u32>, rings: Vec<(usize, Arc<Ring>)>, lanes: usize) -> Self {
        let queues: Vec<(u32, AtomicU64)> = ids.map(|id| (id, AtomicU64::new(0))).collect();
        Self {
            kernel: queues.iter().map(|_| KernelShared::default()).collect(),
            queues,
            rings,
            dropped_to: (0..lanes).map(|_| AtomicU64::new(0)).collect(),
            idle_drops: AtomicU64::new(0),
            age_max_us: AtomicU64::new(0),
            out: AtomicU64::new(0),
            inbound: AtomicU64::new(0),
            dropped: AtomicU64::new(0),
            unowned: AtomicU64::new(0),
            rx_only: AtomicU64::new(0),
        }
    }

    fn publish_kernel(&self, queues: &[Box<dyn FrameIo>]) {
        for (q, slot) in queues.iter().zip(&self.kernel) {
            if let Some(k) = q.kernel_counters() {
                slot.rx_dropped.store(k.rx_dropped, Ordering::Relaxed);
                slot.rx_ring_full.store(k.rx_ring_full, Ordering::Relaxed);
                slot.rx_fill_ring_empty_descs
                    .store(k.rx_fill_ring_empty_descs, Ordering::Relaxed);
                slot.rx_invalid_descs
                    .store(k.rx_invalid_descs, Ordering::Relaxed);
            }
        }
    }

    pub(crate) fn snapshot(&self) -> HandoffCounters {
        HandoffCounters {
            handoff_out: self.out.load(Ordering::Relaxed),
            handoff_in: self.inbound.load(Ordering::Relaxed),
            handoff_dropped: self.dropped.load(Ordering::Relaxed),
            unowned: self.unowned.load(Ordering::Relaxed),
            rx_only_frames: self.rx_only.load(Ordering::Relaxed),
            rx_by_queue: self
                .queues
                .iter()
                .map(|(id, n)| (*id, n.load(Ordering::Relaxed)))
                .collect(),
            ring_high_water: self
                .rings
                .iter()
                .map(|(owner, ring)| (*owner, ring.high.load(Ordering::Relaxed) as u64))
                .collect(),
            dropped_by_owner: self
                .dropped_to
                .iter()
                .enumerate()
                .map(|(owner, n)| (owner, n.load(Ordering::Relaxed)))
                .filter(|(_, n)| *n > 0)
                .collect(),
            dropped_owner_idle: self.idle_drops.load(Ordering::Relaxed),
            drop_owner_age_max_us: self.age_max_us.load(Ordering::Relaxed),
            kernel: self
                .queues
                .iter()
                .zip(&self.kernel)
                .map(|((id, _), k)| {
                    (
                        *id,
                        KernelCounters {
                            rx_dropped: k.rx_dropped.load(Ordering::Relaxed),
                            rx_ring_full: k.rx_ring_full.load(Ordering::Relaxed),
                            rx_fill_ring_empty_descs: k
                                .rx_fill_ring_empty_descs
                                .load(Ordering::Relaxed),
                            rx_invalid_descs: k.rx_invalid_descs.load(Ordering::Relaxed),
                        },
                    )
                })
                .collect(),
        }
    }
}

/// One slot of a ring: its turn, a length, and the bytes of the frame packed
/// into words.
#[derive(Debug)]
struct Slot {
    /// `pos` when the slot is free for the producer that takes position
    /// `pos`, and `pos + 1` when it holds the frame of that position.
    seq: AtomicUsize,
    len: AtomicUsize,
    words: Box<[AtomicU64]>,
}

/// A bounded ring of frames from any number of producers to one consumer,
/// made of atomics. A producer takes a position with a compare and swap on
/// `head`, writes the slot, and publishes it with a release store of the
/// sequence number of the slot. The consumer reads the slot after an acquire
/// load of the sequence number and frees it with a release store, so a slot is
/// never read while it is written. The frames of one producer keep their
/// order.
#[derive(Debug)]
struct Ring {
    slots: Box<[Slot]>,
    mask: usize,
    head: AtomicUsize,
    tail: AtomicUsize,
    slot_bytes: usize,
    /// The most frames that the ring held at once.
    high: AtomicUsize,
}

impl Ring {
    fn new(frames: usize, slot_bytes: usize) -> Self {
        let frames = frames.max(2).next_power_of_two();
        let words = slot_bytes.div_ceil(8);
        Self {
            slots: (0..frames)
                .map(|i| Slot {
                    seq: AtomicUsize::new(i),
                    len: AtomicUsize::new(0),
                    words: (0..words).map(|_| AtomicU64::new(0)).collect(),
                })
                .collect(),
            mask: frames - 1,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            slot_bytes,
            high: AtomicUsize::new(0),
        }
    }
}

/// A producing end of a ring. There is one per other lane.
#[derive(Debug)]
struct Producer(Arc<Ring>);

/// The consuming end of a ring. There is one per ring, and it is not `Clone`.
#[derive(Debug)]
struct Consumer(Arc<Ring>);

impl Producer {
    /// Copies `frame` into the ring, and returns `false` when the ring is
    /// full or the frame does not fit a slot.
    fn push(&self, frame: &[u8]) -> bool {
        let ring = &*self.0;
        if frame.len() > ring.slot_bytes {
            return false;
        }
        let mut pos = ring.head.load(Ordering::Relaxed);
        let slot = loop {
            let Some(slot) = ring.slots.get(pos & ring.mask) else {
                return false;
            };
            let seq = slot.seq.load(Ordering::Acquire);
            // Wrapping difference as a signed number: 0 means the slot is
            // free for this position, below 0 that the consumer has not
            // freed it since the last lap, so the ring is full.
            let diff = seq.wrapping_sub(pos) as isize;
            if diff == 0 {
                match ring.head.compare_exchange_weak(
                    pos,
                    pos.wrapping_add(1),
                    Ordering::Relaxed,
                    Ordering::Relaxed,
                ) {
                    Ok(_) => break slot,
                    Err(now) => pos = now,
                }
            } else if diff < 0 {
                return false;
            } else {
                pos = ring.head.load(Ordering::Relaxed);
            }
        };
        slot.len.store(frame.len(), Ordering::Relaxed);
        for (word, chunk) in slot.words.iter().zip(frame.chunks(8)) {
            let mut bytes = [0u8; 8];
            if let Some(dst) = bytes.get_mut(..chunk.len()) {
                dst.copy_from_slice(chunk);
            }
            word.store(u64::from_le_bytes(bytes), Ordering::Relaxed);
        }
        slot.seq.store(pos.wrapping_add(1), Ordering::Release);
        let depth = pos
            .wrapping_sub(ring.tail.load(Ordering::Relaxed))
            .wrapping_add(1);
        ring.high
            .fetch_max(depth.min(ring.mask + 1), Ordering::Relaxed);
        true
    }
}

impl Consumer {
    /// Copies the oldest frame into `buf` and returns its length.
    fn pop_into(&self, buf: &mut [u8]) -> Option<usize> {
        let ring = &*self.0;
        let tail = ring.tail.load(Ordering::Relaxed);
        let slot = ring.slots.get(tail & ring.mask)?;
        if slot.seq.load(Ordering::Acquire) != tail.wrapping_add(1) {
            return None;
        }
        let len = slot.len.load(Ordering::Relaxed).min(buf.len());
        for (word, chunk) in slot.words.iter().zip(buf.get_mut(..len)?.chunks_mut(8)) {
            let bytes = word.load(Ordering::Relaxed).to_le_bytes();
            let n = chunk.len();
            if let Some(src) = bytes.get(..n) {
                chunk.copy_from_slice(src);
            }
        }
        slot.seq
            .store(tail.wrapping_add(ring.mask + 1), Ordering::Release);
        ring.tail.store(tail.wrapping_add(1), Ordering::Relaxed);
        Some(len)
    }
}

/// Who owns a frame of one arm.
#[derive(Debug)]
pub(crate) struct Owners {
    macs: HashMap<[u8; 6], usize>,
    hosts: Vec<(HostSlice, Option<Arc<LeaseBoard>>)>,
}

impl Owners {
    /// `macs` lists the MAC addresses of the hosts of each lane, and `hosts`
    /// the slice and the lease board of each lane.
    pub(crate) fn new(
        macs: impl IntoIterator<Item = ([u8; 6], usize)>,
        hosts: Vec<(HostSlice, Option<Arc<LeaseBoard>>)>,
    ) -> Self {
        let mut map = HashMap::new();
        for (mac, lane) in macs {
            map.entry(mac).or_insert(lane);
        }
        Self { macs: map, hosts }
    }

    fn by_ip(&self, ip: IpAddr) -> Option<usize> {
        self.hosts
            .iter()
            .position(|(slice, board)| crate::index_in(slice, board.as_ref(), ip).is_some())
    }

    /// The lane that owns `frame`, or `None` when no lane does.
    pub(crate) fn owner_of(&self, frame: &[u8]) -> Option<usize> {
        let dst: [u8; 6] = frame.get(..6)?.try_into().ok()?;
        if let Some(lane) = self.macs.get(&dst) {
            return Some(*lane);
        }
        // Broadcast, multicast, or a unicast address of no host.
        let (pos, ethertype, _, _) = ethernet_payload(frame)?;
        match ethertype {
            ETHERTYPE_ARP => {
                let arp = parse_arp(frame)?;
                if arp.op != ARP_REQUEST {
                    return None;
                }
                self.by_ip(IpAddr::V4(arp.target_ip))
            }
            ETHERTYPE_IPV6 => {
                let ip = frame.get(pos..)?;
                if *ip.get(6)? != NEXT_HEADER_ICMP6 || *ip.get(40)? != ICMP6_NS {
                    return None;
                }
                let target: [u8; 16] = ip.get(48..64)?.try_into().ok()?;
                self.by_ip(IpAddr::V6(Ipv6Addr::from(target)))
            }
            ETHERTYPE_IPV4 => {
                // A DHCP message of a client host, which the server may send
                // to the broadcast address: the client hardware address of
                // the BOOTP header names the host.
                let ip = frame.get(pos..)?;
                if *ip.first()? >> 4 != 4 || *ip.get(9)? != 17 {
                    return None;
                }
                let udp = ip.get(usize::from(*ip.first()? & 0x0f) * 4..)?;
                let ports = [
                    u16::from_be_bytes([*udp.first()?, *udp.get(1)?]),
                    u16::from_be_bytes([*udp.get(2)?, *udp.get(3)?]),
                ];
                if !ports.iter().any(|p| matches!(p, 67 | 68)) {
                    return None;
                }
                // UDP header (8) plus the BOOTP fields up to chaddr (28).
                let chaddr: [u8; 6] = udp.get(36..42)?.try_into().ok()?;
                self.macs.get(&chaddr).copied()
            }
            _ => None,
        }
    }
}

/// The queue of a lane, the receive only queues that it polls, and the rings
/// to and from the other lanes of its arm.
pub(crate) struct Steered {
    /// `queues[0]` is the queue of the lane. It is the only one that sends.
    queues: Vec<Box<dyn FrameIo>>,
    lane: usize,
    owners: Arc<Owners>,
    out: Vec<Option<Producer>>,
    inbound: Consumer,
    shared: Arc<HandoffShared>,
    beats: Arc<Beats>,
    last_publish: u64,
    scratch: Vec<u8>,
}

/// The queues of an arm after steering, and the counters of each lane.
pub(crate) struct ArmSteering {
    pub(crate) queues: Vec<Box<dyn FrameIo>>,
    pub(crate) shared: Vec<Arc<HandoffShared>>,
}

/// Wraps the queue of each lane of an arm. Receive only queue `k` goes to
/// lane `k % lanes`, which polls it with its own queue.
pub(crate) fn steer_arm(
    lane_queues: Vec<Box<dyn FrameIo>>,
    rx_only: Vec<Box<dyn FrameIo>>,
    owners: &Arc<Owners>,
    ring_frames: usize,
) -> ArmSteering {
    let lanes = lane_queues.len();
    let slot_bytes = lane_queues
        .iter()
        .chain(rx_only.iter())
        .map(|q| q.max_frame_len())
        .max()
        .unwrap_or(0);
    let rings: Vec<Arc<Ring>> = (0..lanes)
        .map(|_| Arc::new(Ring::new(ring_frames, slot_bytes)))
        .collect();
    let out: Vec<Vec<Option<Producer>>> = (0..lanes)
        .map(|from| {
            rings
                .iter()
                .enumerate()
                .map(|(to, ring)| (from != to).then(|| Producer(Arc::clone(ring))))
                .collect()
        })
        .collect();
    let inbound: Vec<Consumer> = rings.iter().map(|r| Consumer(Arc::clone(r))).collect();
    let mut per_lane: Vec<Vec<Box<dyn FrameIo>>> =
        lane_queues.into_iter().map(|q| vec![q]).collect();
    for (k, q) in rx_only.into_iter().enumerate() {
        if let Some(list) = per_lane.get_mut(k % lanes.max(1)) {
            list.push(q);
        }
    }
    let mut queues: Vec<Box<dyn FrameIo>> = Vec::with_capacity(lanes);
    let mut shared = Vec::with_capacity(lanes);
    let beats = Arc::new(Beats {
        epoch: Instant::now(),
        last: (0..lanes).map(|_| AtomicU64::new(0)).collect(),
    });
    for (lane, ((qs, out), inbound)) in per_lane.into_iter().zip(out).zip(inbound).enumerate() {
        let own_ring = rings
            .get(lane)
            .map(|r| vec![(lane, Arc::clone(r))])
            .unwrap_or_default();
        let counters = Arc::new(HandoffShared::new(
            qs.iter().map(|q| q.queue_id()),
            own_ring,
            lanes,
        ));
        shared.push(Arc::clone(&counters));
        queues.push(Box::new(Steered {
            queues: qs,
            lane,
            owners: Arc::clone(owners),
            out,
            inbound,
            shared: counters,
            beats: Arc::clone(&beats),
            last_publish: 0,
            scratch: vec![0; slot_bytes],
        }));
    }
    ArmSteering { queues, shared }
}

/// Keeps a frame of this lane and hands any other frame over.
fn route(
    lane: usize,
    owners: &Owners,
    out: &[Option<Producer>],
    shared: &HandoffShared,
    beats: &Beats,
    frame: &[u8],
    deliver: &mut dyn FnMut(&[u8]),
) {
    match owners.owner_of(frame) {
        Some(owner) if owner != lane => {
            let pushed = out
                .get(owner)
                .and_then(Option::as_ref)
                .is_some_and(|ring| ring.push(frame));
            let counter = if pushed { &shared.out } else { &shared.dropped };
            counter.fetch_add(1, Ordering::Relaxed);
            if !pushed {
                note_drop(owner, shared, beats);
            }
        }
        Some(_) => deliver(frame),
        None => {
            shared.unowned.fetch_add(1, Ordering::Relaxed);
            deliver(frame);
        }
    }
}

/// Records which ring dropped a frame and how long its owner had been away
/// from the receive pass.
fn note_drop(owner: usize, shared: &HandoffShared, beats: &Beats) {
    if let Some(n) = shared.dropped_to.get(owner) {
        n.fetch_add(1, Ordering::Relaxed);
    }
    let began = beats
        .last
        .get(owner)
        .map_or(0, |b| b.load(Ordering::Relaxed));
    let age_us = beats.now_ns().saturating_sub(began) / 1_000;
    if age_us >= 1_000 {
        shared.idle_drops.fetch_add(1, Ordering::Relaxed);
    }
    if age_us > shared.age_max_us.load(Ordering::Relaxed) {
        shared.age_max_us.store(age_us, Ordering::Relaxed);
    }
}

/// How often the lane thread publishes the kernel counters of its sockets.
const KERNEL_PUBLISH_NS: u64 = 20_000_000;

impl Drop for Steered {
    fn drop(&mut self) {
        self.shared.publish_kernel(&self.queues);
    }
}

impl FrameIo for Steered {
    fn queue_id(&self) -> u32 {
        self.queues.first().map_or(0, |q| q.queue_id())
    }

    fn max_frame_len(&self) -> usize {
        self.queues.first().map_or(0, |q| q.max_frame_len())
    }

    /// Takes the frames that other lanes handed over, then the frames of the
    /// lane queue and of its receive only queues. Frames that the lane owns
    /// go to `frame`, and the others go to the ring of their owner. The count
    /// is the number of frames taken, handed over ones included.
    fn recv_batch(&mut self, max: usize, frame: &mut dyn FnMut(&[u8])) -> io::Result<usize> {
        let Self {
            queues,
            lane,
            owners,
            out,
            inbound,
            shared,
            beats,
            last_publish,
            scratch,
        } = self;
        let now = beats.now_ns();
        if let Some(beat) = beats.last.get(*lane) {
            beat.store(now.saturating_add(1), Ordering::Relaxed);
        }
        if now.saturating_sub(*last_publish) >= KERNEL_PUBLISH_NS {
            *last_publish = now;
            shared.publish_kernel(queues);
        }
        let mut total = 0;
        let mut n = 0;
        while n < max {
            let Some(len) = inbound.pop_into(scratch) else {
                break;
            };
            n += 1;
            shared.inbound.fetch_add(1, Ordering::Relaxed);
            if let Some(bytes) = scratch.get(..len) {
                frame(bytes);
            }
        }
        total += n;
        for (i, queue) in queues.iter_mut().enumerate() {
            let n = queue.recv_batch(max, &mut |f| {
                route(*lane, owners, out, shared, beats, f, frame);
            })?;
            if n > 0 {
                let n64 = n as u64;
                if let Some((_, count)) = shared.queues.get(i) {
                    count.fetch_add(n64, Ordering::Relaxed);
                }
                if i > 0 {
                    shared.rx_only.fetch_add(n64, Ordering::Relaxed);
                }
            }
            total += n;
        }
        Ok(total)
    }

    fn send_batch_with(
        &mut self,
        count: usize,
        fill: &mut dyn FnMut(usize, &mut [u8]) -> usize,
    ) -> io::Result<usize> {
        match self.queues.first_mut() {
            Some(q) => q.send_batch_with(count, fill),
            None => Ok(0),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self.queues.first_mut() {
            Some(q) => q.flush(),
            None => Ok(()),
        }
    }

    fn wait_readable(&mut self, timeout: Duration) -> io::Result<bool> {
        match self.queues.first_mut() {
            Some(q) => q.wait_readable(timeout),
            None => Ok(false),
        }
    }

    fn stats(&self) -> QueueStats {
        self.queues.first().map(|q| q.stats()).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_ring_keeps_order_bounds_and_odd_lengths() {
        let ring = Arc::new(Ring::new(4, 64));
        let (p, c) = (Producer(Arc::clone(&ring)), Consumer(ring));
        let mut buf = [0u8; 64];
        assert_eq!(c.pop_into(&mut buf), None);
        for len in [1usize, 7, 8, 9] {
            assert!(p.push(&vec![len as u8; len]));
        }
        assert!(!p.push(&[1]), "a full ring refuses");
        assert!(!c.0.slots.is_empty() && !p.push(&[0; 65]));
        for len in [1usize, 7, 8, 9] {
            assert_eq!(c.pop_into(&mut buf), Some(len));
            assert!(buf[..len].iter().all(|b| usize::from(*b) == len));
        }
        assert!(p.push(&[9; 64]), "room again after the reads");
        assert_eq!(c.pop_into(&mut buf), Some(64));
    }

    #[test]
    fn the_high_water_mark_and_the_drop_age_are_counted() {
        let ring = Arc::new(Ring::new(4, 16));
        let (p, c) = (Producer(Arc::clone(&ring)), Consumer(Arc::clone(&ring)));
        let shared = HandoffShared::new([0u32].into_iter(), vec![(1, ring)], 2);
        let beats = Beats {
            epoch: Instant::now(),
            last: (0..2).map(|_| AtomicU64::new(0)).collect(),
        };
        let mut buf = [0u8; 16];
        for _ in 0..3 {
            assert!(p.push(&[1; 8]));
        }
        assert_eq!(c.pop_into(&mut buf), Some(8));
        assert!(p.push(&[1; 8]) && p.push(&[1; 8]));
        assert!(!p.push(&[1; 8]));
        assert_eq!(shared.snapshot().ring_high_water, vec![(1, 4)]);
        // The owner never began a pass, so its age is the time since start.
        std::thread::sleep(Duration::from_millis(2));
        note_drop(1, &shared, &beats);
        let snap = shared.snapshot();
        assert_eq!(snap.dropped_by_owner, vec![(1, 1)]);
        assert_eq!(snap.dropped_owner_idle, 1);
        assert!(snap.drop_owner_age_max_us >= 1_000);
        // A owner that just polled is not idle.
        beats.last[1].store(beats.now_ns() + 1, Ordering::Relaxed);
        note_drop(1, &shared, &beats);
        assert_eq!(shared.snapshot().dropped_owner_idle, 1);
        assert_eq!(shared.snapshot().dropped_by_owner, vec![(1, 2)]);
    }

    #[test]
    fn several_producers_fill_one_ring_and_each_keeps_its_order() {
        let ring = Arc::new(Ring::new(64, 16));
        let c = Consumer(Arc::clone(&ring));
        let threads: Vec<_> = (0..3u8)
            .map(|id| {
                let p = Producer(Arc::clone(&ring));
                std::thread::spawn(move || {
                    let mut n = 0u32;
                    while n < 20_000 {
                        let mut frame = vec![id];
                        frame.extend_from_slice(&n.to_le_bytes());
                        if p.push(&frame) {
                            n += 1;
                        } else {
                            std::hint::spin_loop();
                        }
                    }
                })
            })
            .collect();
        let mut buf = [0u8; 16];
        let mut next = [0u32; 3];
        while next.iter().any(|n| *n < 20_000) {
            if let Some(len) = c.pop_into(&mut buf) {
                assert_eq!(len, 5);
                let id = usize::from(buf[0]);
                let n = u32::from_le_bytes([buf[1], buf[2], buf[3], buf[4]]);
                assert_eq!(n, next[id], "producer {id} lost or reordered a frame");
                next[id] += 1;
            }
        }
        for t in threads {
            assert!(t.join().is_ok());
        }
        assert_eq!(c.pop_into(&mut buf), None);
    }

    #[test]
    fn a_ring_carries_frames_between_threads_in_order() {
        let ring = Arc::new(Ring::new(8, 16));
        let (p, c) = (Producer(Arc::clone(&ring)), Consumer(ring));
        let t = std::thread::spawn(move || {
            let mut n = 0u32;
            while n < 20_000 {
                let mut frame = n.to_le_bytes().to_vec();
                frame.extend_from_slice(&n.to_be_bytes());
                if p.push(&frame) {
                    n += 1;
                } else {
                    std::hint::spin_loop();
                }
            }
        });
        let mut buf = [0u8; 16];
        let mut next = 0u32;
        while next < 20_000 {
            if let Some(len) = c.pop_into(&mut buf) {
                assert_eq!(len, 8);
                assert_eq!(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]]), next);
                assert_eq!(u32::from_be_bytes([buf[4], buf[5], buf[6], buf[7]]), next);
                next += 1;
            }
        }
        assert!(t.join().is_ok());
    }
}
