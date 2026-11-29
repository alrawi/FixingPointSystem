#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""TRN-41: splits the samples of `perf report --no-children --sort comm,dso,sym
--stdio` (the file perf-by-thread.txt of threads.sh) into the parts that the
package names: the copy mode send and receive of the kernel, the own stack,
the handoff, the splitter, the rest of the lane loop, the session layer (the
workers), and the hub. Idle spinning shows up as the own stack (an empty pass
runs `receive` and `transmit`), so it is estimated from the counters instead:
(`passes` - `busy_passes`) times the cost of an empty pass, which the ignored
test `empty_pass_cost` of fps-tcp-own measures.

    python3 -I perf_split.py perf-by-thread.txt

The rules are patterns on the symbol and the object, listed in RULES, first
match wins; edit them when a symbol lands in `other`. A line of perf has the
form `  3.21%  fps-dp3  [kernel.kallsyms]  [k] xsk_generic_xmit`.
"""

import collections
import re
import sys

LINE = re.compile(r"^\s*([\d.]+)%\s+(\S+)\s+(\S+)\s+\[([.k])\]\s+(.*?)\s*$")

# (part, regex on "dso symbol")
RULES = [
    ("kernel tx (copy mode send)", r"sendto|sendmsg|xsk_generic_xmit|xsk_sendmsg|xsk_tx|__dev_direct_xmit|dev_queue_xmit|start_xmit|virtnet_xdp_xmit|xmit_skb|skb_xmit"),
    ("kernel rx (copy mode receive)", r"recvfrom|recvmsg|xsk_rcv|xsk_recvmsg|xdp_do_|xskq_|__xsk|napi|net_rx_action|virtnet_poll|receive_buf|netif_receive|bpf_prog|run_xdp"),
    ("kernel scheduler and locks", r"futex|schedule|__switch_to|try_to_wake|ttwu|hrtimer|nanosleep|epoll|clock_gettime|entry_SYSCALL|do_syscall|syscall_exit|native_queued|_raw_spin|mutex"),
    ("kernel other", r"kernel\.kallsyms|\[kernel\]"),
    ("handoff", r"fps_datapath::steer|Ring::(push|pop)|handoff"),
    ("splitter", r"fps_datapath::(split|classify)|Splitter|classify"),
    ("own stack", r"fps_tcp_own|fps_tcp::|OwnStack|Host::"),
    ("lane loop (other datapath)", r"fps_datapath|fps_backend_afxdp|run_lane"),
    ("session layer", r"fps_runtime|fps_io|fps_hosts|fps_scenario|fps_agent|tokio|http1|alloc|malloc|memcpy|libc|std::"),
]


def part_of(comm, dso, sym):
    if comm.startswith("fps-dp-hub"):
        return "hub"
    text = f"{dso} {sym}"
    for part, rx in RULES:
        if re.search(rx, text):
            return part
    return "other"


def group(comm):
    if re.match(r"fps-dp\d+$", comm):
        return "lanes"
    if comm.startswith("fps-worker"):
        return "workers"
    if comm.startswith("fps-dp-hub"):
        return "hub"
    return comm


def main(path):
    tot = collections.Counter()
    by = collections.defaultdict(collections.Counter)
    for l in open(path):
        m = LINE.match(l)
        if not m:
            continue
        pct, comm, dso, _, sym = float(m[1]), m[2], m[3], m[4], m[5]
        g, p = group(comm), part_of(comm, dso, sym)
        by[g][p] += pct
        tot[p] += pct
    allp = sum(tot.values()) or 1.0
    print(f"samples covered: {allp:.1f}% of the process")
    print("part                              % of process   (lanes / workers / hub)")
    for p, v in tot.most_common():
        print(f"{p:32s} {v:9.1f}   ({by['lanes'][p]:.1f} / {by['workers'][p]:.1f} / {by['hub'][p]:.1f})")
    for g in sorted(by):
        if g not in ("lanes", "workers", "hub"):
            print(f"thread group {g}: {sum(by[g].values()):.1f}%")


if __name__ == "__main__":
    main(sys.argv[1])
