// SPDX-License-Identifier: GPL-3.0-only
//! The spin of a lane thread (TRN-41 round 4, step 2): the default is 64 empty
//! passes, and a lane with nothing to do sleeps after exactly that many. No
//! root: the lane runs on memory ports.

use std::time::{Duration, Instant};

use fps_backend_afxdp::memory::frame_pair;
use fps_datapath::{Datapath, DatapathConfig, Lane};
use fps_tcp_own::Pools;

fn idle_lane() -> Lane {
    let (client, server) = frame_pair(64, 1600);
    Lane {
        client: Box::new(client),
        server: Box::new(server),
        pools: Pools::counts(2, 2, None).unwrap(),
    }
}

/// Runs one idle lane until it has slept `sleeps` times, stops it, and returns
/// the passes that it spun and its busy passes. A lane spins `spin_passes`
/// empty passes and then every empty pass sleeps, until a busy pass resets it.
fn spun(config: DatapathConfig, sleeps: u64) -> (u64, u64) {
    let dp = Datapath::start(vec![idle_lane()], config).unwrap();
    let began = Instant::now();
    while dp.stats()[0].lane_loop.sleeps < sleeps {
        assert!(
            began.elapsed() < Duration::from_secs(20),
            "the idle lane did not sleep {sleeps} times: {:?}",
            dp.stats()[0].lane_loop
        );
        std::thread::sleep(Duration::from_millis(2));
    }
    let reports = dp.stop();
    assert!(reports.iter().all(|r| !r.panicked));
    let l = reports[0].stats.lane_loop;
    assert_eq!(l.passes, reports[0].stats.loop_passes);
    let empty = l.passes - l.busy_passes;
    assert!(empty >= l.sleeps, "{l:?}");
    (empty - l.sleeps, l.busy_passes)
}

#[test]
fn the_default_is_64_spin_passes() {
    assert_eq!(DatapathConfig::default().spin_passes, 64);
}

#[test]
fn an_idle_lane_sleeps_after_the_default_spin() {
    let config = DatapathConfig::default();
    let spin = u64::from(config.spin_passes);
    let (spins, busy) = spun(config, 50);
    // An idle lane has no busy pass, so it spun once, exactly `spin` passes,
    // and every later empty pass slept.
    assert_eq!(busy, 0, "an idle lane had busy passes");
    assert_eq!(spins, spin, "spun {spins} of {spin}");
    assert_eq!(
        spin, 64,
        "the default lane spins 64 empty passes before it sleeps"
    );
}

#[test]
fn a_set_spin_is_the_number_of_passes_before_the_sleep() {
    let config = DatapathConfig {
        spin_passes: 7,
        ..DatapathConfig::default()
    };
    let (spins, busy) = spun(config, 20);
    assert_eq!(busy, 0, "an idle lane had busy passes");
    assert_eq!(spins, 7, "{spins} {busy}");
}
