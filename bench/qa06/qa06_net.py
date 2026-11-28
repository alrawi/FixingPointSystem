# SPDX-License-Identifier: GPL-3.0-only
"""The network layouts of QA-06.

The guest has two data ports, `eth1` for the client arm and `eth2` for the
server arm, joined outside the guest by an isolated L2 bridge. Nothing routes
between them.

* AF_XDP: one agent process runs both sides in the namespace of the ports. The
  AF_XDP sockets take the frames before the kernel sees them, so the kernel
  never short cuts the path.
* Kernel: a kernel socket that connects to an address of the same host goes
  through the loopback, whatever the ports are. So the runner moves each port
  into a namespace of its own for the run (`fpsq6c` holds the client port,
  `fpsq6s` the server port) and runs a server process and a client process, one
  in each. The pool addresses are local routes on the loopback of their
  namespace (AnyIP), and each namespace reaches the other pool on its port
  directly, with ARP over the bridge.

The runner moves the two ports back when it ends, and restores their link state
and addresses. It touches no other interface. The smoke layout builds a veth
pair of its own for each port, joined by a bridge, so the logic runs in a sandbox.
"""

from __future__ import annotations

import json
import os
import subprocess
from dataclasses import dataclass, field
from typing import Any

NS_CLIENT = "fpsq6c"
NS_SERVER = "fpsq6s"
SMOKE_CLIENT = "q6e1"
SMOKE_SERVER = "q6e2"
SMOKE_WIRES = ("q6w1", "q6w2")
SMOKE_BRIDGE = "q6br"


class NetError(RuntimeError):
    """A command of the network setup failed."""


def sh(argv: list[str], check: bool = True) -> str:
    done = subprocess.run(argv, capture_output=True, text=True, check=False)
    if check and done.returncode != 0:
        raise NetError(f"{' '.join(argv)} failed: {done.stderr.strip()}")
    return done.stdout


def link_state(interface: str) -> dict[str, Any]:
    """What the runner restores for a port: whether it is up, and its addresses."""
    docs = json.loads(sh(["ip", "-j", "link", "show", "dev", interface]))
    addrs = json.loads(sh(["ip", "-j", "addr", "show", "dev", interface]))
    flags = docs[0].get("flags", [])
    infos = addrs[0].get("addr_info", []) if addrs else []
    return {
        "up": "UP" in flags,
        "mtu": docs[0].get("mtu"),
        "addresses": [f"{a['local']}/{a['prefixlen']}" for a in infos if "local" in a],
    }


def namespace_exists(name: str) -> bool:
    return name in sh(["ip", "netns", "list"], check=False).split()


@dataclass
class Layout:
    """A layout that the runner sets up for one backend and tears down after it."""

    client_if: str
    server_if: str
    client_pool: str
    server_pool: str
    use_namespaces: bool
    saved: dict[str, dict[str, Any]] = field(default_factory=dict)
    active: bool = False

    def prefix(self, side: str) -> list[str]:
        """The command prefix that runs a process on the `client` or `server` side."""
        if not self.use_namespaces:
            return []
        return ["ip", "netns", "exec", NS_CLIENT if side == "client" else NS_SERVER]

    def setup(self) -> None:
        for interface in (self.client_if, self.server_if):
            self.saved[interface] = link_state(interface)
        if not self.use_namespaces:
            for interface in (self.client_if, self.server_if):
                sh(["ip", "link", "set", "dev", interface, "up"])
            self.active = True
            return
        for name in (NS_CLIENT, NS_SERVER):
            if namespace_exists(name):
                raise NetError(f"the namespace {name} exists, a run left it behind")
        self.active = True
        try:
            for name in (NS_CLIENT, NS_SERVER):
                sh(["ip", "netns", "add", name])
            sh(["ip", "link", "set", "dev", self.client_if, "netns", NS_CLIENT])
            sh(["ip", "link", "set", "dev", self.server_if, "netns", NS_SERVER])
            self._configure(
                NS_CLIENT, self.client_if, self.client_pool, self.server_pool
            )
            self._configure(
                NS_SERVER, self.server_if, self.server_pool, self.client_pool
            )
        except Exception:
            self.teardown()
            raise

    def _configure(self, ns: str, interface: str, own: str, other: str) -> None:
        def ip(*args: str) -> None:
            sh(["ip", "-n", ns, *args])

        ip("link", "set", "dev", "lo", "up")
        ip("link", "set", "dev", interface, "up")
        # The pool addresses are local on the loopback, so the agent binds any of them.
        ip("route", "add", "local", own, "dev", "lo")
        ip("route", "add", other, "dev", interface)
        # Thousands of pool hosts talk over one port: the default neighbor table
        # (1024 entries) would drop frames. The namespace is the runner's own.
        for name, value in (
            ("gc_thresh1", 8192),
            ("gc_thresh2", 32768),
            ("gc_thresh3", 65536),
        ):
            sh(
                ["ip", "netns", "exec", ns, "sysctl", "-qw",
                 f"net.ipv4.neigh.default.{name}={value}"],
                check=False,
            )  # fmt: skip
        for key in ("all", "default", interface):
            sh(
                ["ip", "netns", "exec", ns, "sysctl", "-qw",
                 f"net.ipv4.conf.{key}.rp_filter=0"],
                check=False,
            )  # fmt: skip

    def teardown(self) -> None:
        """Moves the ports back and restores them. Safe to call twice."""
        if not self.active:
            return
        self.active = False
        if self.use_namespaces:
            for ns, interface in (
                (NS_CLIENT, self.client_if),
                (NS_SERVER, self.server_if),
            ):
                if namespace_exists(ns):
                    sh(
                        ["ip", "-n", ns, "link", "set", "dev", interface,
                         "netns", str(os.getpid())],
                        check=False,
                    )  # fmt: skip
                    sh(["ip", "netns", "del", ns], check=False)
        for interface, state in self.saved.items():
            for address in state["addresses"]:
                sh(["ip", "addr", "add", address, "dev", interface], check=False)
            if not state["up"]:
                sh(["ip", "link", "set", "dev", interface, "down"], check=False)


def xdp_attached(interface: str) -> bool:
    """True when an XDP program sits on the port, which a run would collide with."""
    docs = json.loads(sh(["ip", "-j", "-d", "link", "show", "dev", interface]))
    return bool(docs and docs[0].get("xdp"))


def smoke_up() -> tuple[str, str]:
    """Builds the veth pairs and the bridge of the smoke layout. Returns the port names."""
    w1, w2 = SMOKE_WIRES
    for ours, theirs in ((SMOKE_CLIENT, w1), (SMOKE_SERVER, w2)):
        sh(["ip", "link", "add", ours, "type", "veth", "peer", "name", theirs])
    sh(["ip", "link", "add", SMOKE_BRIDGE, "type", "bridge"])
    for wire in (w1, w2):
        sh(["ip", "link", "set", wire, "master", SMOKE_BRIDGE])
    for name in (SMOKE_CLIENT, SMOKE_SERVER, w1, w2):
        # The agent writes whole frames and checks every checksum itself.
        sh(["ethtool", "-K", name, "tx", "off", "rx", "off"], check=False)
        sh(["ip", "link", "set", name, "up"])
    sh(["ip", "link", "set", SMOKE_BRIDGE, "up"])
    return SMOKE_CLIENT, SMOKE_SERVER


def smoke_down() -> None:
    for name in (SMOKE_CLIENT, SMOKE_SERVER, SMOKE_BRIDGE):
        sh(["ip", "link", "del", name], check=False)
