// SPDX-License-Identifier: GPL-3.0-only
//! The lock figures of a lane (TRN-41): the longest pass and the longest wait
//! and hold of the lock of a stack are those of one second, the stack counts
//! its callers apart, and a lane pass is split into its lock wait and hold.

use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use fps_backend_afxdp::memory::frame_pair;
use fps_datapath::{Datapath, DatapathConfig, Lane, LockCaller};
use fps_tcp_own::Pools;

fn v4(addr: u32) -> IpAddr {
    IpAddr::V4(Ipv4Addr::from(addr))
}

#[tokio::test(flavor = "current_thread")]
async fn the_maxima_are_of_a_second_and_the_callers_are_apart() {
    let pools = Pools::counts(2, 2, None).unwrap();
    let source = v4(pools.client.address(0).unwrap());
    let destination = SocketAddr::new(v4(pools.server.address(0).unwrap()), 9200);
    let (client, server) = frame_pair(512, 1600);
    let lane = Lane {
        client: Box::new(client),
        server: Box::new(server),
        pools,
    };
    let dp = Datapath::start(vec![lane], DatapathConfig::default()).unwrap();
    let monitor = dp.monitor();
    let mut listener = dp.listen(9200).unwrap();
    let connector = dp.connector();
    for _ in 0..50 {
        let (accepted, client) =
            tokio::join!(listener.accept(), connector.connect(source, destination));
        drop((accepted.unwrap(), client.unwrap()));
    }

    // The first read holds the maxima of everything so far.
    let first = monitor.lock_maxima();
    assert_eq!(first.len(), 1);
    assert!(first[0].pass_max_us > 0, "50 sessions made busy passes");
    assert!(first[0].locks[LockCaller::Pass as usize].hold_ns > 0);
    // Only the timers of the closed sessions run now (the lane still has
    // busy passes for them): no session call and no accept happen, so those
    // maxima are not those of the first read.
    let idle = monitor.lock_maxima();
    assert_eq!(idle[0].locks[LockCaller::Session as usize].hold_ns, 0);
    assert_eq!(idle[0].locks[LockCaller::Accept as usize].hold_ns, 0);

    // The totals keep counting by caller, and the busy passes of the lane
    // add up to the time of the pass.
    let stats = monitor.stats();
    let lane = &stats[0];
    let book = &lane.stack.locks;
    assert!(book.of(LockCaller::Pass).holds > 0);
    assert!(book.of(LockCaller::Accept).calls >= 50);
    assert!(book.of(LockCaller::Connect).calls >= 100);
    assert!(book.of(LockCaller::Session).calls > 0);
    assert!(lane.lane_loop.busy_ns > 0);
    // The send outside the lock is a figure next to the hold (round 4).
    assert!(lane.stack.send.sends > 0 && lane.stack.send.frames > 0 && lane.stack.send.ns > 0);
    assert!(first[0].send_max_ns > 0);
    // The receive outside the lock is one too (round 4, change 3): the lane
    // took frames off its queues and the hooks ran, with no lock held.
    assert!(lane.stack.recv.recvs > 0 && lane.stack.recv.ns > 0);
    assert!(lane.stack.recv.max_ns > 0);
    assert!(first[0].recv_max_ns > 0);
    // The passes that took no lock are counted (round 4, change 3): the lane
    // passes millions of times a second with nothing to do, and every pass is
    // a lane pass.
    assert!(lane.stack.pass_free > 0, "empty passes took no lock");
    assert!(lane.stack.pass_free <= lane.loop_passes);
    assert!(
        book.of(LockCaller::Pass).hold_ns + book.of(LockCaller::Pass).wait_ns
            <= lane.lane_loop.busy_ns + lane.lane_loop.busy_ns / 2,
        "wait and hold are parts of the pass"
    );
    drop(listener);
    assert!(dp.stop().iter().all(|r| !r.panicked));
}
