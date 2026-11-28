// SPDX-License-Identifier: GPL-3.0-only
//! An in memory pair of frame queues, the fake that tests of code above
//! [`FrameIo`] use in place of a network device.

use std::collections::VecDeque;
use std::io;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

use crate::frame::{FrameIo, QueueStats};

type Wire = Arc<(Mutex<VecDeque<Vec<u8>>>, Condvar)>;

/// One end of an in memory link. Frames that one end sends arrive at the
/// other end in order, and a full link makes sends return short, as a full
/// transmit ring does.
#[derive(Debug)]
pub struct MemoryFrames {
    queue: u32,
    max_len: usize,
    depth: usize,
    rx: Wire,
    tx: Wire,
    stats: QueueStats,
    scratch: Vec<u8>,
}

/// Makes two connected ends that hold at most `depth` frames per direction of
/// at most `max_frame_len` bytes each.
#[must_use]
pub fn frame_pair(depth: usize, max_frame_len: usize) -> (MemoryFrames, MemoryFrames) {
    let a_to_b: Wire = Arc::default();
    let b_to_a: Wire = Arc::default();
    let end = |rx: &Wire, tx: &Wire| MemoryFrames {
        queue: 0,
        max_len: max_frame_len,
        depth,
        rx: Arc::clone(rx),
        tx: Arc::clone(tx),
        stats: QueueStats::default(),
        scratch: vec![0; max_frame_len],
    };
    (end(&b_to_a, &a_to_b), end(&a_to_b, &b_to_a))
}

fn lock(wire: &Wire) -> MutexGuard<'_, VecDeque<Vec<u8>>> {
    // A poisoned lock only means that another test thread panicked, and the
    // queue itself stays consistent.
    wire.0
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl MemoryFrames {
    /// Sets the number that [`FrameIo::queue_id`] returns, so tests of a
    /// worker set tell their queues apart.
    #[must_use]
    pub fn with_queue_id(mut self, queue: u32) -> Self {
        self.queue = queue;
        self
    }
}

impl FrameIo for MemoryFrames {
    fn queue_id(&self) -> u32 {
        self.queue
    }

    fn max_frame_len(&self) -> usize {
        self.max_len
    }

    fn recv_batch(&mut self, max: usize, frame: &mut dyn FnMut(&[u8])) -> io::Result<usize> {
        let mut taken = Vec::new();
        {
            let mut q = lock(&self.rx);
            while taken.len() < max {
                match q.pop_front() {
                    Some(f) => taken.push(f),
                    None => break,
                }
            }
        }
        self.rx.1.notify_all();
        for f in &taken {
            frame(f);
            self.stats.rx_frames += 1;
            self.stats.rx_bytes += f.len() as u64;
        }
        Ok(taken.len())
    }

    fn send_batch_with(
        &mut self,
        count: usize,
        fill: &mut dyn FnMut(usize, &mut [u8]) -> usize,
    ) -> io::Result<usize> {
        let room = self.depth.saturating_sub(lock(&self.tx).len());
        let want = count.min(room);
        if want < count {
            self.stats.tx_full += 1;
        }
        let mut queued = 0;
        for i in 0..want {
            let len = fill(i, &mut self.scratch);
            let Some(bytes) = self.scratch.get(..len).filter(|b| !b.is_empty()) else {
                break;
            };
            lock(&self.tx).push_back(bytes.to_vec());
            self.stats.tx_frames += 1;
            self.stats.tx_bytes += len as u64;
            queued += 1;
        }
        self.tx.1.notify_all();
        Ok(queued)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn wait_readable(&mut self, timeout: Duration) -> io::Result<bool> {
        let guard = lock(&self.rx);
        if !guard.is_empty() {
            return Ok(true);
        }
        let (guard, _) = self
            .rx
            .1
            .wait_timeout_while(guard, timeout, |q| q.is_empty())
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(!guard.is_empty())
    }

    fn stats(&self) -> QueueStats {
        self.stats
    }
}

/// Counters of one side of a [`spread_pair`], per receive queue. They stay
/// readable after the queues moved into lanes.
#[derive(Debug, Default)]
pub struct SpreadCounters {
    /// Frames that reached each receive queue.
    pub delivered: Vec<AtomicU64>,
    /// Frames that found each receive queue full and were dropped, as a device
    /// drops a frame when nobody reads the queue.
    pub dropped: Vec<AtomicU64>,
}

impl SpreadCounters {
    fn new(queues: usize) -> Self {
        Self {
            delivered: (0..queues).map(|_| AtomicU64::new(0)).collect(),
            dropped: (0..queues).map(|_| AtomicU64::new(0)).collect(),
        }
    }

    /// The frames delivered to each receive queue so far.
    #[must_use]
    pub fn delivered(&self) -> Vec<u64> {
        self.delivered
            .iter()
            .map(|c| c.load(Ordering::Relaxed))
            .collect()
    }

    /// The frames dropped at each receive queue so far.
    #[must_use]
    pub fn dropped(&self) -> Vec<u64> {
        self.dropped
            .iter()
            .map(|c| c.load(Ordering::Relaxed))
            .collect()
    }
}

/// Settings of a [`spread_pair`]. Both sides have the same layout.
#[derive(Clone, Copy, Debug)]
pub struct SpreadConfig {
    /// Receive queues per side. The device delivers each frame to one of
    /// them.
    pub rx_queues: usize,
    /// Transmit queues per side, at most `rx_queues`. Queues `0..tx_queues`
    /// send and receive, and queues `tx_queues..rx_queues` receive only, as
    /// the queues that virtio_net adds when an XDP program attaches.
    pub tx_queues: usize,
    /// Frames that each receive queue holds before it drops.
    pub depth: usize,
    /// The longest frame of a queue.
    pub max_frame_len: usize,
    /// Mixed into the hash that picks the receive queue of a frame.
    pub seed: u64,
}

/// One side of a [`spread_pair`].
#[derive(Debug)]
pub struct SpreadPort {
    /// The queues that send and receive, with queue ids `0..tx_queues`.
    pub queues: Vec<SpreadQueue>,
    /// The receive only queues, with queue ids `tx_queues..rx_queues`.
    pub rx_only: Vec<SpreadQueue>,
    /// What reached each receive queue of this side.
    pub counters: Arc<SpreadCounters>,
}

/// One queue of a [`SpreadPort`].
#[derive(Debug)]
pub struct SpreadQueue {
    queue: u32,
    can_send: bool,
    max_len: usize,
    depth: usize,
    seed: u64,
    rx: Wire,
    peer_rx: Arc<Vec<Wire>>,
    peer_counters: Arc<SpreadCounters>,
    stats: QueueStats,
    scratch: Vec<u8>,
}

/// Makes two connected sides with several queues each. A frame that one side
/// sends on any transmit queue arrives on the receive queue of the other side
/// that a hash of the addresses and ports of the frame and of the seed picks,
/// whatever queue sent it: the way a virtio_net device with vhost spreads
/// flows, which a veth pair does not. A queue that nobody reads fills up and
/// drops, so a lane that serves only its own queue loses the frames of the
/// others, which is bug 746 without KVM.
///
/// # Panics
///
/// Panics when `tx_queues` is 0 or above `rx_queues`.
#[must_use]
pub fn spread_pair(config: SpreadConfig) -> (SpreadPort, SpreadPort) {
    assert!(
        config.tx_queues >= 1 && config.tx_queues <= config.rx_queues,
        "tx_queues must be between 1 and rx_queues"
    );
    let wires =
        || -> Arc<Vec<Wire>> { Arc::new((0..config.rx_queues).map(|_| Wire::default()).collect()) };
    let (wires_a, wires_b) = (wires(), wires());
    let (counters_a, counters_b) = (
        Arc::new(SpreadCounters::new(config.rx_queues)),
        Arc::new(SpreadCounters::new(config.rx_queues)),
    );
    let side = |mine: &Arc<Vec<Wire>>,
                peer: &Arc<Vec<Wire>>,
                own: &Arc<SpreadCounters>,
                peer_c: &Arc<SpreadCounters>| {
        let mut all: Vec<SpreadQueue> = (0..config.rx_queues)
            .map(|q| SpreadQueue {
                queue: u32::try_from(q).unwrap_or(u32::MAX),
                can_send: q < config.tx_queues,
                max_len: config.max_frame_len,
                depth: config.depth,
                seed: config.seed,
                rx: Arc::clone(&mine[q]),
                peer_rx: Arc::clone(peer),
                peer_counters: Arc::clone(peer_c),
                stats: QueueStats::default(),
                scratch: vec![0; config.max_frame_len],
            })
            .collect();
        let rx_only = all.split_off(config.tx_queues);
        SpreadPort {
            queues: all,
            rx_only,
            counters: Arc::clone(own),
        }
    };
    (
        side(&wires_a, &wires_b, &counters_a, &counters_b),
        side(&wires_b, &wires_a, &counters_b, &counters_a),
    )
}

/// The receive queue that a frame goes to: a hash of its addresses and, for
/// TCP and UDP, its ports.
fn spread_hash(frame: &[u8], seed: u64) -> u64 {
    let mut h = seed ^ 0xcbf2_9ce4_8422_2325;
    let mut mix = |bytes: &[u8]| {
        for b in bytes {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
    };
    let mut pos = 12;
    let mut ethertype = frame
        .get(pos..pos + 2)
        .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]));
    pos += 2;
    while matches!(ethertype, 0x8100 | 0x88a8) {
        pos += 2;
        ethertype = frame
            .get(pos..pos + 2)
            .map_or(0, |b| u16::from_be_bytes([b[0], b[1]]));
        pos += 2;
    }
    let ip = frame.get(pos..).unwrap_or_default();
    let (addresses, l4): (&[u8], &[u8]) = match ethertype {
        0x0800 if ip.len() >= 20 => {
            let ihl = usize::from(ip[0] & 0x0f) * 4;
            let l4 = if matches!(ip[9], 6 | 17) {
                ip.get(ihl..).unwrap_or_default()
            } else {
                &[]
            };
            (&ip[12..20], l4)
        }
        0x86dd if ip.len() >= 40 => {
            let l4 = if matches!(ip[6], 6 | 17) {
                &ip[40..]
            } else {
                &[]
            };
            (&ip[8..40], l4)
        }
        _ => (frame.get(..12).unwrap_or_default(), &[]),
    };
    mix(addresses);
    mix(l4.get(..4).unwrap_or_default());
    h ^ (h >> 32)
}

impl FrameIo for SpreadQueue {
    fn queue_id(&self) -> u32 {
        self.queue
    }

    fn max_frame_len(&self) -> usize {
        self.max_len
    }

    fn recv_batch(&mut self, max: usize, frame: &mut dyn FnMut(&[u8])) -> io::Result<usize> {
        let mut taken = Vec::new();
        {
            let mut q = lock(&self.rx);
            while taken.len() < max {
                match q.pop_front() {
                    Some(f) => taken.push(f),
                    None => break,
                }
            }
        }
        self.rx.1.notify_all();
        for f in &taken {
            frame(f);
            self.stats.rx_frames += 1;
            self.stats.rx_bytes += f.len() as u64;
        }
        Ok(taken.len())
    }

    fn send_batch_with(
        &mut self,
        count: usize,
        fill: &mut dyn FnMut(usize, &mut [u8]) -> usize,
    ) -> io::Result<usize> {
        if !self.can_send {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                format!("queue {} has no transmit queue", self.queue),
            ));
        }
        let mut queued = 0;
        for i in 0..count {
            let len = fill(i, &mut self.scratch);
            let Some(bytes) = self.scratch.get(..len).filter(|b| !b.is_empty()) else {
                break;
            };
            let target = usize::try_from(spread_hash(bytes, self.seed) % self.peer_rx.len() as u64)
                .unwrap_or(0);
            if let Some(wire) = self.peer_rx.get(target) {
                let mut q = lock(wire);
                if q.len() < self.depth {
                    q.push_back(bytes.to_vec());
                    drop(q);
                    wire.1.notify_all();
                    if let Some(c) = self.peer_counters.delivered.get(target) {
                        c.fetch_add(1, Ordering::Relaxed);
                    }
                } else if let Some(c) = self.peer_counters.dropped.get(target) {
                    c.fetch_add(1, Ordering::Relaxed);
                }
            }
            self.stats.tx_frames += 1;
            self.stats.tx_bytes += len as u64;
            queued += 1;
        }
        Ok(queued)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }

    fn wait_readable(&mut self, timeout: Duration) -> io::Result<bool> {
        let guard = lock(&self.rx);
        if !guard.is_empty() {
            return Ok(true);
        }
        let (guard, _) = self
            .rx
            .1
            .wait_timeout_while(guard, timeout, |q| q.is_empty())
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        Ok(!guard.is_empty())
    }

    fn stats(&self) -> QueueStats {
        self.stats
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drain(io: &mut MemoryFrames, max: usize) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        io.recv_batch(max, &mut |f| out.push(f.to_vec())).unwrap();
        out
    }

    #[test]
    fn frames_cross_in_order_and_batches_are_bounded() {
        let (mut a, mut b) = frame_pair(8, 64);
        let frames: Vec<Vec<u8>> = (1..=5u8).map(|i| vec![i; usize::from(i)]).collect();
        let refs: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
        assert_eq!(a.send_batch(&refs).unwrap(), 5);
        assert_eq!(drain(&mut b, 3), frames[..3]);
        assert_eq!(drain(&mut b, 3), frames[3..]);
        assert_eq!(drain(&mut b, 3), Vec::<Vec<u8>>::new());
        assert_eq!(a.stats().tx_frames, 5);
        assert_eq!(b.stats().rx_bytes, 15);
    }

    #[test]
    fn a_full_link_returns_short_until_the_peer_reads() {
        let (mut a, mut b) = frame_pair(2, 16);
        let f = [7u8; 4];
        assert_eq!(a.send_batch(&[&f, &f, &f]).unwrap(), 2);
        assert_eq!(a.stats().tx_full, 1);
        assert_eq!(drain(&mut b, 8).len(), 2);
        assert_eq!(a.send_batch(&[&f]).unwrap(), 1);
    }

    #[test]
    fn send_batch_rejects_bad_frames_before_queueing_any() {
        let (mut a, mut b) = frame_pair(4, 8);
        let ok = [1u8; 8];
        let long = [1u8; 9];
        let err = a.send_batch(&[&ok, &long]).unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::InvalidInput);
        assert_eq!(
            a.send_batch(&[&ok, &[]]).unwrap_err().kind(),
            io::ErrorKind::InvalidInput
        );
        assert!(drain(&mut b, 4).is_empty());
    }

    #[test]
    fn send_batch_with_fills_in_place_and_stops_at_a_zero_length() {
        let (mut a, mut b) = frame_pair(8, 8);
        let n = a
            .send_batch_with(4, &mut |i, buf| {
                if i == 2 {
                    return 0;
                }
                buf[0] = i as u8;
                1
            })
            .unwrap();
        assert_eq!(n, 2);
        assert_eq!(drain(&mut b, 8), vec![vec![0u8], vec![1u8]]);
    }

    #[test]
    fn wait_readable_wakes_for_a_frame_and_times_out_without_one() {
        let (mut a, mut b) = frame_pair(2, 8);
        assert!(!b.wait_readable(Duration::from_millis(5)).unwrap());
        let t = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(20));
            a.send_batch(&[&[9u8]]).unwrap();
            a
        });
        assert!(b.wait_readable(Duration::from_secs(5)).unwrap());
        t.join().unwrap();
    }

    #[test]
    fn queue_ids_come_from_the_builder() {
        let (a, _) = frame_pair(1, 1);
        assert_eq!(a.queue_id(), 0);
        assert_eq!(a.with_queue_id(3).queue_id(), 3);
    }

    fn ipv4_tcp(src: [u8; 4], dst: [u8; 4], sport: u16, dport: u16) -> Vec<u8> {
        let mut f = vec![
            2, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0, 2, 8, 0, 0x45, 0, 0, 40, 0, 0, 0, 0, 64, 6, 0, 0,
        ];
        f.extend_from_slice(&src);
        f.extend_from_slice(&dst);
        f.extend_from_slice(&sport.to_be_bytes());
        f.extend_from_slice(&dport.to_be_bytes());
        f.resize(60, 0);
        f
    }

    fn config(rx: usize, tx: usize) -> SpreadConfig {
        SpreadConfig {
            rx_queues: rx,
            tx_queues: tx,
            depth: 4096,
            max_frame_len: 128,
            seed: 7,
        }
    }

    #[test]
    fn a_spread_pair_delivers_a_flow_to_one_queue_and_flows_to_all() {
        let (mut a, mut b) = spread_pair(config(8, 4));
        assert_eq!((a.queues.len(), a.rx_only.len()), (4, 4));
        assert_eq!(b.rx_only[0].queue_id(), 4);
        for sport in 1000..1400u16 {
            let f = ipv4_tcp([10, 0, 0, 1], [10, 0, 1, 1], sport, 80);
            // The sending queue does not matter.
            let q = usize::from(sport) % 4;
            assert_eq!(a.queues[q].send_batch(&[&f]).unwrap(), 1);
        }
        let per_queue = b.counters.delivered();
        assert_eq!(per_queue.iter().sum::<u64>(), 400);
        assert!(per_queue.iter().all(|n| *n > 20), "{per_queue:?}");
        // One flow always lands on the same queue.
        let f = ipv4_tcp([10, 0, 0, 1], [10, 0, 1, 1], 5555, 80);
        let before = b.counters.delivered();
        for _ in 0..5 {
            a.queues[0].send_batch(&[&f]).unwrap();
            a.queues[3].send_batch(&[&f]).unwrap();
        }
        let after = b.counters.delivered();
        let moved: Vec<_> = (0..8).filter(|i| after[*i] != before[*i]).collect();
        assert_eq!(moved.len(), 1);
        assert_eq!(after[moved[0]] - before[moved[0]], 10);
        // A receive only queue reads, and cannot send.
        let mut got = 0;
        b.rx_only[0].recv_batch(1000, &mut |_| got += 1).unwrap();
        assert!(got > 0);
        assert_eq!(
            b.rx_only[0].send_batch(&[&f]).unwrap_err().kind(),
            io::ErrorKind::Unsupported
        );
    }

    #[test]
    fn a_queue_that_nobody_reads_fills_and_drops() {
        let (mut a, b) = spread_pair(SpreadConfig {
            depth: 2,
            ..config(2, 1)
        });
        let f = ipv4_tcp([10, 0, 0, 1], [10, 0, 1, 1], 1, 80);
        for _ in 0..10 {
            a.queues[0].send_batch(&[&f]).unwrap();
        }
        assert_eq!(b.counters.delivered().iter().sum::<u64>(), 2);
        assert_eq!(b.counters.dropped().iter().sum::<u64>(), 8);
    }
}
