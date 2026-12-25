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

/** The first engine_api whose agents run one side of a test (CON-41). */
export const SPLIT_ENGINE_API = "0.2.9";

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
  /** Absent when the controller does not say. */
  engineApi?: string;
}

/** The three numbers of a version, without a pre-release or build suffix. */
function versionNumbers(version: string): number[] | undefined {
  // As in the compiler, the third part keeps the dots of a suffix such as `-rc.1`.
  const [major, minor, ...rest] = version.split(".");
  if (major === undefined || minor === undefined || rest.length === 0) return undefined;
  const parts = [major, minor, rest.join(".")];
  const numbers = parts.map((part) => /^(\d+)([-+].*)?$/.exec(part)?.[1]);
  return numbers.every((number) => number !== undefined) ? numbers.map(Number) : undefined;
}

/**
 * True when the version is below the floor, part by part as numbers. It decides as the compiler of
 * the controller does: an empty version means unknown and passes, and one that does not parse
 * counts as too old.
 */
export function isOlderThan(version: string | undefined, floor: string): boolean {
  if (version === undefined || version === "") return false;
  const have = versionNumbers(version);
  const want = versionNumbers(floor) ?? [];
  if (have === undefined) return true;
  const differs = have.findIndex((number, i) => number !== want[i]);
  return differs >= 0 && (have[differs] ?? 0) < (want[differs] ?? 0);
}

/**
 * The engine_api of an agent. The Agent of the REST API has no such property yet, so this is
 * undefined with a controller of today, and the controller alone refuses an old agent.
 */
function engineApiOf(agent: Agent): string | undefined {
  const value = (agent as { engine_api?: unknown }).engine_api;
  return typeof value === "string" ? value : undefined;
}

export function isTooOld(candidate: Candidate): boolean {
  return isOlderThan(candidate.engineApi, SPLIT_ENGINE_API);
}

/** The connected kernel agents that report a port. Loopback counts only without another port. */
export function splitCandidates(agents: readonly Agent[]): Candidate[] {
  return connectedAgents(agents)
    .filter(usesKernel)
    .flatMap((agent) => {
      const names = (agent.ports ?? []).map((port) => port.name);
      const others = names.filter((name) => name !== "lo");
      const ports = others.length > 0 ? others : names;
      const engineApi = engineApiOf(agent);
      if (ports.length === 0) return [];
      return [{ id: agent.id, ports, ...(engineApi === undefined ? {} : { engineApi }) }];
    });
}

/** The first two agents and their first ports, the ones that are new enough before the others. */
export function presetChoice(candidates: readonly Candidate[]): SplitChoice | undefined {
  const [clients, servers] = candidates.toSorted(
    (a, b) => Number(isTooOld(a)) - Number(isTooOld(b)),
  );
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
