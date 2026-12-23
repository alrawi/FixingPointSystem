# SPDX-License-Identifier: GPL-3.0-only
"""Host facts of a QA-06 run: kernel, CPU, NIC driver, queues, offloads, load."""

from __future__ import annotations

import json
import os
import platform
import re
import struct
import subprocess
from pathlib import Path
from typing import Any

import qa06_parse

# The target of the agent that ships (release.yml, the image, the container).
SHIPPED_TARGET_DIR = "x86_64-unknown-linux-musl"
SHIPPED_TARGET = "x86_64 static musl"
# Every glibc program that is linked statically holds one of these.
GLIBC_MARKS = (b"GNU C Library", b"GLIBC_TUNABLES")

# The offload features that matter for a packet path, by the name that
# `ethtool -k` prints.
OFFLOADS = (
    "rx-checksumming",
    "tx-checksumming",
    "scatter-gather",
    "tcp-segmentation-offload",
    "tx-tcp-segmentation",
    "tx-tcp6-segmentation",
    "tx-tcp-ecn-segmentation",
    "udp-fragmentation-offload",
    "generic-segmentation-offload",
    "generic-receive-offload",
    "large-receive-offload",
    "rx-vlan-offload",
    "tx-vlan-offload",
    "rx-gro-list",
)
SYSCTLS = (
    "net.core.somaxconn",
    "net.core.rmem_max",
    "net.core.wmem_max",
    "net.ipv4.ip_local_port_range",
    "net.ipv4.tcp_tw_reuse",
    "net.ipv4.tcp_max_tw_buckets",
    "net.ipv4.tcp_max_syn_backlog",
    "net.ipv4.tcp_congestion_control",
    "net.ipv4.tcp_syncookies",
    "fs.nr_open",
    "fs.file-max",
    "net.netfilter.nf_conntrack_max",
)


def run(argv: list[str]) -> str:
    """Runs a command and returns its output, or an empty string when it fails."""
    try:
        done = subprocess.run(
            argv, capture_output=True, text=True, timeout=20, check=False
        )
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return done.stdout


def parse_ethtool_i(text: str) -> dict[str, str]:
    """`ethtool -i`: driver, version, firmware-version, bus-info."""
    out: dict[str, str] = {}
    for line in text.splitlines():
        key, sep, value = line.partition(":")
        if sep and key.strip() in ("driver", "version", "firmware-version", "bus-info"):
            out[key.strip()] = value.strip()
    return out


def parse_ethtool_l(text: str) -> dict[str, dict[str, int | None]]:
    """`ethtool -l`: the maximum and the current channel counts."""
    out: dict[str, dict[str, int | None]] = {"max": {}, "current": {}}
    section = ""
    for line in text.splitlines():
        if line.startswith("Pre-set maximums"):
            section = "max"
        elif line.startswith("Current hardware settings"):
            section = "current"
        elif section and ":" in line:
            key, _, value = line.partition(":")
            value = value.strip()
            out[section][key.strip().lower()] = int(value) if value.isdigit() else None
    return out


def parse_ethtool_k(text: str) -> dict[str, bool]:
    """`ethtool -k`: the state of the features in OFFLOADS, `[fixed]` ignored."""
    out: dict[str, bool] = {}
    for line in text.splitlines():
        key, sep, value = line.partition(":")
        key = key.strip()
        if sep and key in OFFLOADS:
            out[key] = value.strip().startswith("on")
    return out


def parse_ip_link(text: str) -> dict[str, Any]:
    """`ip -j -d link show dev IF`: MTU, state, and the XDP program that is attached."""
    try:
        docs = json.loads(text)
    except json.JSONDecodeError:
        return {}
    if not docs:
        return {}
    link = docs[0]
    xdp = link.get("xdp")
    prog = None
    mode = None
    if isinstance(xdp, dict):
        prog = (xdp.get("prog") or {}).get("id")
        mode = xdp.get("mode")
    return {
        "mtu": link.get("mtu"),
        "operstate": link.get("operstate"),
        "flags": link.get("flags", []),
        "address": link.get("address"),
        "xdp_attached": bool(xdp) and (prog is not None or mode not in (None, "none")),
        "xdp_mode": mode,
        "xdp_prog_id": prog,
    }


def agent_target(agent: Path) -> str:
    """What an agent binary was built for, read from its ELF file.

    A program without an interpreter is static, and a static one without a mark
    of glibc is taken for musl. A file that is no ELF file gives "unknown".
    """
    try:
        data = agent.read_bytes()
        if data[:6] != b"\x7fELF\x02\x01":
            return "unknown"
        machine, phoff = struct.unpack_from("<H12xQ", data, 18)
        size, count = struct.unpack_from("<HH", data, 54)
        interpreted = any(
            struct.unpack_from("<I", data, phoff + i * size)[0] == 3  # PT_INTERP
            for i in range(count)
        )
    except (OSError, struct.error):
        return "unknown"
    arch = {62: "x86_64", 183: "aarch64"}.get(machine, f"machine {machine}")
    if interpreted:
        return f"{arch} dynamically linked"
    libc = "glibc" if any(mark in data for mark in GLIBC_MARKS) else "musl"
    return f"{arch} static {libc}"


def target_warning(agent: Path, target: str) -> str:
    """Why a run with this agent does not measure what ships, or ""."""
    if target == SHIPPED_TARGET:
        return ""
    return (
        f"WARNING: {agent} is {target} and the agent that ships is {SHIPPED_TARGET}: "
        "these figures are not those of the shipped agent"
    )


def cpu_model() -> str:
    for line in Path("/proc/cpuinfo").read_text(encoding="utf-8").splitlines():
        if line.startswith("model name"):
            return line.split(":", 1)[1].strip()
    return platform.processor() or "unknown"


def vcpus() -> int:
    return len(os.sched_getaffinity(0))


def loadavg() -> list[float]:
    parts = Path("/proc/loadavg").read_text(encoding="utf-8").split()
    return [float(p) for p in parts[:3]]


def parse_cpu_line(line: str) -> dict[str, int]:
    """The first line of /proc/stat, in jiffies."""
    names = (
        "user", "nice", "system", "idle", "iowait", "irq", "softirq", "steal",
    )  # fmt: skip
    values = [int(v) for v in line.split()[1:]]
    return dict(zip(names, values))


def cpu_times() -> dict[str, int]:
    first = Path("/proc/stat").read_text(encoding="utf-8").splitlines()[0]
    return parse_cpu_line(first)


def cpu_usage(before: dict[str, int], after: dict[str, int]) -> dict[str, float]:
    """Percent of the CPU time of all vCPUs over an interval."""
    delta = {k: after[k] - before.get(k, 0) for k in after}
    total = sum(delta.values())
    if total <= 0:
        return {"busy_pct": 0.0, "steal_pct": 0.0, "softirq_pct": 0.0}
    busy = total - delta.get("idle", 0) - delta.get("iowait", 0)
    return {
        "busy_pct": round(100.0 * busy / total, 1),
        "steal_pct": round(100.0 * delta.get("steal", 0) / total, 1),
        "softirq_pct": round(100.0 * delta.get("softirq", 0) / total, 1),
    }


def meminfo_gib() -> float:
    for line in Path("/proc/meminfo").read_text(encoding="utf-8").splitlines():
        if line.startswith("MemTotal:"):
            return round(int(line.split()[1]) / 1024 / 1024, 1)
    return 0.0


def sysctl_values(prefix: list[str]) -> dict[str, str]:
    """Reads the sysctls of SYSCTLS in the namespace that `prefix` runs in."""
    out: dict[str, str] = {}
    for name in SYSCTLS:
        value = run([*prefix, "sysctl", "-n", name]).strip()
        if value:
            out[name] = re.sub(r"\s+", " ", value)
    return out


def read_nstat(prefix: list[str]) -> dict[str, int]:
    """The listen queue counters of the namespace that `prefix` runs in, absolute values.

    ListenOverflows counts SYNs that found a full accept queue, ListenDrops all
    SYNs that a listener dropped. `nstat -az` prints zeros too and keeps no history.
    """
    return qa06_parse.parse_nstat(
        run([*prefix, "nstat", "-az", *qa06_parse.NSTAT_KEYS])
    )


def port_info(interface: str, prefix: list[str]) -> dict[str, Any]:
    """The facts about one data port. `prefix` runs the command in its namespace."""
    info: dict[str, Any] = {"interface": interface}
    info.update(
        parse_ip_link(
            run([*prefix, "ip", "-j", "-d", "link", "show", "dev", interface])
        )
    )
    info["driver"] = parse_ethtool_i(run([*prefix, "ethtool", "-i", interface]))
    info["channels"] = parse_ethtool_l(run([*prefix, "ethtool", "-l", interface]))
    info["offloads"] = parse_ethtool_k(run([*prefix, "ethtool", "-k", interface]))
    return info


def host_info(
    client_if: str, server_if: str, prefix: list[str] | None = None
) -> dict[str, Any]:
    """Collects the host facts that the result files carry."""
    prefix = prefix or []
    uname = platform.uname()
    return {
        "cpu": cpu_model(),
        "vcpus": vcpus(),
        "memory_gib": meminfo_gib(),
        "kernel": uname.release,
        "hostname": uname.node,
        "loadavg": loadavg(),
        "sysctl": sysctl_values(prefix),
        # One namespace holds both ports unless the runner splits them.
        "sysctl_server": sysctl_values(prefix),
        "ports": {
            "client": port_info(client_if, prefix),
            "server": port_info(server_if, prefix),
        },
    }
