## [2026-12-23] ingest | BUG-823: ports without a driver name are skipped at boot and judged at prepare

An interface without a device in sysfs (bridge, bond, VLAN, veth end, `docker0`) has no driver name, and one such interface kept a whole host on the kernel backend and refused `--backend af_xdp`. The boot selection now folds over the ports that have a driver name (none but some port: generic XDP). An agent that selected AF_XDP reads the ports again at `prepare` and judges those of the plan: a port without a driver name falls back (unforced) or is refused (forced), and a port with generic XDP only falls back (unforced) and runs (forced). The standalone mode checks no port. See [Agent](../Agent.md#backend-selection).

## Shared page notes

For the coordinator, `docs/wiki/Transport.md`, section Backend selection, two places that describe the old answer.

1. Replace the bullet that starts "A host without AF_XDP sockets, with a port that offers only the generic hook" with:

   "- A host without AF_XDP sockets selects the kernel backend, and so does a host where a port with a driver name offers only the generic hook, or where no port has a driver name, with the cause in the reason. Every interface but the loopback is a port here, the management interface too. An interface without a device in sysfs (a bridge, a bond, a VLAN interface, a veth end) has no driver name and is skipped at boot; the agent judges the ports of each plan at `prepare` instead (bug #823, [Agent](Agent.md#backend-selection)). `--backend af_xdp` is refused on a host without any port, with `the driver takes no XDP program`."

2. In the paragraph that starts "An operator who forces AF_XDP gets it on a host", replace "or without a driver that takes XDP is refused with the cause" with "or without any port is refused with the cause", and "a driver without XDP" with "ports without a driver name".
