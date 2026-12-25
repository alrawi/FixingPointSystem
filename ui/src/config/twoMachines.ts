// SPDX-License-Identifier: GPL-3.0-only
//
// The starter test with the clients on one agent and the servers on another
// (UI-11). The user writes the two locations and no other key (CTL-62). The
// pools come from 198.18.0.0/15, which RFC 2544 reserves for benchmarks, as the
// gate tests of the repository do: a loopback address cannot leave a machine.
// The agent configures no address, so the page also gives the routes that each
// machine needs (docs/wiki/Agent.md).

import type { Agent } from "../api/client";
import { configText, connectedAgents, describeLoad, usesKernel } from "./starter";
import type { StarterTarget } from "./starter";

export const POOLS = { clients: "198.18.0.0/24", servers: "198.19.0.0/24" } as const;

/** Stands for an address that only the person knows. `ip` rejects it if it is left in place. */
export const GATEWAY_PLACEHOLDER = "REPLACE_WITH_GATEWAY";

export type Side = keyof typeof POOLS;

/** The agent and the port of each side. */
export type SplitChoice = Record<Side, StarterTarget>;

/** An agent that can take one side of the test. */
export interface Candidate {
  id: string;
  ports: string[];
  /**
   * True when the agent selected AF_XDP. It runs one side of a test on the kernel backend, unless
   * it was started with --backend af_xdp (CON-35).
   */
  afXdp?: true;
}

/**
 * The connected agents that report a port, whichever of the kernel and AF_XDP backends they
 * selected. Loopback counts only without another port.
 */
export function splitCandidates(agents: readonly Agent[]): Candidate[] {
  return connectedAgents(agents)
    .filter((agent) => usesKernel(agent) || agent.backend === "af_xdp")
    .flatMap((agent) => {
      const names = (agent.ports ?? []).map((port) => port.name);
      const others = names.filter((name) => name !== "lo");
      const ports = others.length > 0 ? others : names;
      if (ports.length === 0) return [];
      return [{ id: agent.id, ports, ...(usesKernel(agent) ? {} : { afXdp: true as const }) }];
    });
}

/** The first two agents and their first ports. */
export function presetChoice(candidates: readonly Candidate[]): SplitChoice | undefined {
  const [clients, servers] = candidates;
  if (clients === undefined || servers === undefined) return undefined;
  return {
    clients: { agent: clients.id, port: clients.ports[0] ?? "" },
    servers: { agent: servers.id, port: servers.ports[0] ?? "" },
  };
}

/** A location as a YAML flow value, quoted when the name could end or change it. */
function yamlLocation({ agent, port }: StarterTarget): string {
  const location = `${agent}/${port}`;
  return /^[\w.@/-]+$/.test(location) ? location : JSON.stringify(location);
}

/** The starter test on two machines. It passes the check of the controller as it is. */
export function twoMachineText(choice: SplitChoice, scenario: string): string {
  return configText(
    `# A starter test on two machines, made from what this system has.
# The clients run on the agent ${choice.clients.agent}, the servers on the agent ${choice.servers.agent}.
# Each machine needs routes before the run. The page that made this text lists them.`,
    describeLoad(scenario),
    {
      clients: { location: yamlLocation(choice.clients), prefix: POOLS.clients },
      servers: { location: yamlLocation(choice.servers), prefix: POOLS.servers },
    },
    scenario,
  );
}

/** A word of a shell command. Interface names come from agents, and root runs these commands. */
function shellWord(word: string): string {
  return /^[\w.@-]+$/.test(word) ? word : `'${word.replaceAll("'", "'\\''")}'`;
}

/** The commands for the machine of one side. */
export function routeCommands(choice: SplitChoice, side: Side) {
  const other = POOLS[side === "clients" ? "servers" : "clients"];
  const port = shellWord(choice[side].port);
  return {
    local: `ip route add local ${POOLS[side]} dev lo`,
    gateway: `ip route add ${other} via ${GATEWAY_PLACEHOLDER} dev ${port}`,
    direct: `ip route add ${other} dev ${port}`,
  };
}
