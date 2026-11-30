// SPDX-License-Identifier: GPL-3.0-only
//! TRN-41, round 4: a pass sends without the stack lock.
//!
//! The copy mode `sendto` and its kick ran inside the lock of the stack, so a
//! send that took long (a full socket buffer, a vCPU taken away) held up the
//! hub, the workers, and the monitor. The hosts now hand the frames of a pass
//! to the lane, which sends them after the release. These tests give a stack a
//! link whose send blocks until the test opens a gate, and ask for the
//! statistics and the listener of the stack from other threads while it
//! blocks. They need no root and no clock but the wall clock.

use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::{frame_pair, MemoryFrames};
use fps_backend_afxdp::{FrameIo, QueueStats};
use fps_tcp_own::clock::MonotonicClock;
use fps_tcp_own::{OwnConfig, OwnStack};

/// A gate that holds a call of the link until the test opens it.
#[derive(Default)]
struct Gate {
    open: Mutex<bool>,
    changed: Condvar,
    /// Set when a call arrived at the gate.
    entered: AtomicBool,
}

impl Gate {
    fn pass(&self) {
        self.entered.store(true, Ordering::SeqCst);
        let mut open = self.open.lock().unwrap_or_else(PoisonError::into_inner);
        let until = Instant::now() + Duration::from_secs(60);
        while !*open {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return;
            }
            open = self
                .changed
                .wait_timeout(open, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }

    fn open(&self) {
        *self.open.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_all();
    }

    fn wait_entered(&self) -> bool {
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until {
            if self.entered.load(Ordering::SeqCst) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }
}

/// Which call of the link blocks.
#[derive(Clone, Copy, Debug)]
enum Blocks {
    Send,
    Flush,
}

/// The client end of the link, whose send or kick waits at the gate.
struct SlowLink {
    inner: MemoryFrames,
    gate: Arc<Gate>,
    blocks: Blocks,
}

impl FrameIo for SlowLink {
    fn queue_id(&self) -> u32 {
        self.inner.queue_id()
    }
    fn max_frame_len(&self) -> usize {
        self.inner.max_frame_len()
    }
    fn recv_batch(&mut self, max: usize, frame: &mut dyn FnMut(&[u8])) -> io::Result<usize> {
        self.inner.recv_batch(max, frame)
    }
    fn send_batch_with(
        &mut self,
        count: usize,
        fill: &mut dyn FnMut(usize, &mut [u8]) -> usize,
    ) -> io::Result<usize> {
        if matches!(self.blocks, Blocks::Send) {
            self.gate.pass();
        }
        self.inner.send_batch_with(count, fill)
    }
    fn flush(&mut self) -> io::Result<()> {
        if matches!(self.blocks, Blocks::Flush) {
            self.gate.pass();
        }
        self.inner.flush()
    }
    fn wait_readable(&mut self, timeout: Duration) -> io::Result<bool> {
        self.inner.wait_readable(timeout)
    }
    fn stats(&self) -> QueueStats {
        self.inner.stats()
    }
}

/// Runs `call` on a thread of its own and says whether it returned within 3 s.
/// The thread is not joined, so a call that waits for the lock does not keep
/// the test from opening the gate and reporting.
fn returns_soon<T: Send + 'static>(call: impl FnOnce() -> T + Send + 'static) -> bool {
    let (done, answer) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(call());
    });
    answer.recv_timeout(Duration::from_secs(3)).is_ok()
}

/// Stops the lane thread when the test ends, by a panic as well.
struct Halt(Arc<AtomicBool>);

impl Drop for Halt {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// The stack and its lane thread, with a gate in the link of the client.
fn check(blocks: Blocks) {
    let gate = Arc::new(Gate::default());
    let config = OwnConfig::default();
    let (client, server) = frame_pair(config.link_depth, config.mtu + 18);
    let stack = OwnStack::with_links(
        Box::new(SlowLink {
            inner: client,
            gate: Arc::clone(&gate),
            blocks,
        }),
        Box::new(server),
        config,
        Arc::new(MonotonicClock::new()),
    );
    stack.listen(8080).expect("listen");
    let stop = Arc::new(AtomicBool::new(false));

    std::thread::scope(|scope| {
        let _halt = Halt(Arc::clone(&stop));
        // The lane thread.
        let lane = stack.clone();
        let halt = Arc::clone(&stop);
        scope.spawn(move || {
            while !halt.load(Ordering::Acquire) {
                if !lane.pump() {
                    std::thread::sleep(Duration::from_micros(50));
                }
            }
        });
        // A connect, which gives the client host a SYN to send.
        let caller = stack.clone();
        let connecting = scope.spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
                .expect("a runtime");
            runtime.block_on(async {
                let (client, server) = tokio::time::timeout(Duration::from_secs(30), async {
                    tokio::join!(caller.connect(8080), caller.accept(8080))
                })
                .await
                .expect("the handshake finishes once the gate is open");
                (client.expect("connect"), server.expect("accept"))
            })
        });

        assert!(gate.wait_entered(), "the lane sent a frame ({blocks:?})");
        // The send of the lane is stuck at the gate now. The calls that take
        // the lock of the stack must not wait for it.
        let statistics = {
            let s = stack.clone();
            returns_soon(move || s.stats().frames)
        };
        let counters = {
            let s = stack.clone();
            returns_soon(move || s.counters().client.frames_out)
        };
        let state = {
            let s = stack.clone();
            returns_soon(move || s.state().client.sizes.live)
        };
        let listening = {
            let s = stack.clone();
            returns_soon(move || s.listen(8081).is_ok())
        };
        // Open the gate before the verdict, so that a failure shows as the
        // assertions below and not as a hang of the scope.
        gate.open();
        assert!(
            statistics,
            "stats() waited for a send that blocks ({blocks:?})"
        );
        assert!(
            counters,
            "counters() waited for a send that blocks ({blocks:?})"
        );
        assert!(state, "state() waited for a send that blocks ({blocks:?})");
        assert!(
            listening,
            "listen() waited for a send that blocks ({blocks:?})"
        );

        // The frames that waited at the gate went out in order, so the
        // handshake finishes and the pair of sessions carries no error.
        let (client, server) = connecting.join().expect("the connect task");
        // The send that waited at the gate is in the figures next to the hold.
        let send = stack.stats().send;
        assert!(
            send.sends > 0 && send.frames > 0,
            "sends were counted: {send:?}"
        );
        assert!(send.max_ns >= send.ns / send.sends.max(1));
        assert!(
            stack.take_send_max_ns() > 0 && stack.take_send_max_ns() == 0,
            "the longest send of a second is read once"
        );
        assert_eq!(
            client.peer_addr().expect("peer"),
            server.local_addr().expect("local")
        );
    });
}

#[test]
fn a_send_that_blocks_does_not_hold_the_stack_lock() {
    check(Blocks::Send);
}

#[test]
fn a_kick_that_blocks_does_not_hold_the_stack_lock() {
    check(Blocks::Flush);
}
