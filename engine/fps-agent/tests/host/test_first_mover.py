# SPDX-License-Identifier: GPL-3.0-only
"""AGT-32: the reader of the `stack second` lines finds the figure that moves first.

    python3 -I -m pytest engine/fps-agent/tests/host/test_first_mover.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))
import first_mover as fm  # noqa: E402


def line(t, **kw):
    base = dict(lanes=8, passes=0, busy_passes=0, slow_passes=0, lane_runq_wait_ns=0,
                lane_cpu_ns=0, pass_max_us=10, hub_threads=1, hub_runq_wait_ns=0,
                hub_cpu_ns=0, sworker_threads=8, sworker_runq_wait_ns=0,
                cworker_threads=8, cworker_runq_wait_ns=0, hub_lag_max_us=100,
                hub_queue_depth_max=0, hub_reset_queue_full=0, hub_reset_no_call=0,
                hub_routed=0, server_accept_queued=0)
    base.update(kw)
    return "fps-agent: stack second %.3f " % t + " ".join(f"{k} {v}" for k, v in base.items())


def log(per_second):
    return "\n".join(["fps-agent: stack settings lane_spin_passes 256"] + [line(t, **kw) for t, kw in enumerate(per_second)])


def test_the_hub_lag_that_rises_before_the_queue_is_the_first_mover():
    rows = fm.read(log([
        {}, {}, {}, {"hub_lag_max_us": 45000}, {"hub_lag_max_us": 60000, "server_accept_queued": 4000},
    ]))
    ref, first = fm.analyse(rows, 1000, 20000, 100, 8)
    assert ref == 4
    assert first["hub_lag"] == 3
    assert first["hub_runq"] is None and first["worker_runq"] is None and first["lane_slow"] is None


def test_a_worker_run_queue_wait_is_per_thread_and_a_change_not_a_total():
    # 8 workers wait 0.4 s in total in the second: 50 ms each, under 100 ms.
    quiet = [{"sworker_runq_wait_ns": 400_000_000 * i} for i in range(4)]
    rows = fm.read(log(quiet + [{"sworker_runq_wait_ns": 4 * 400_000_000 + 1_000_000_000,
                                 "server_accept_queued": 5000}]))
    ref, first = fm.analyse(rows, 1000, 20000, 100, 8)
    assert ref == 4
    assert first["worker_runq"] == 4  # 1.4 s over 8 threads in the last second
    assert all(first[k] is None for k in ("hub_lag", "hub_runq", "lane_runq"))


def test_a_lane_counter_is_the_first_mover_when_nothing_else_moves():
    rows = fm.read(log([{}, {"slow_passes": 3}, {"slow_passes": 3, "server_accept_queued": 2000}]))
    ref, first = fm.analyse(rows, 1000, 20000, 100, 8)
    assert (ref, first["lane_slow"]) == (2, 1)


def test_a_run_without_the_queue_event_has_no_reference():
    rows = fm.read(log([{}, {}, {}]))
    assert fm.analyse(rows, 1000, 20000, 100, 8) == (None, {})
