// SPDX-License-Identifier: GPL-3.0-only
//
// The text of a new configuration (UI-10). It names only things that exist: an
// agent that is online, a port that this agent reports, and a scenario of an
// installed module. Both host pools are loopback ranges, so the test runs
// inside the computer of the agent with the kernel backend and needs no set up.
//
// The scenario is http1/single_fetch when it is installed. Otherwise it is the
// first scenario of the first application module, in name order, that needs no
// set up: its server ports are all above 1023, because the kernel backend needs
// root below that, and it builds on no other application module. Such a module,
// as hls on http1, plays longer sessions than the 20 seconds of this test.

import type { Agent, ModuleManifest, ModuleSummary } from "../api/client";

export const PREFERRED_SCENARIO = { module: "http1", scenario: "single_fetch" } as const;

/** The lowest port that a program without root can listen on. */
const FIRST_FREE_PORT = 1024;

/** Where the starter test runs. */
export interface StarterTarget {
  agent: string;
  port: string;
}

/** Something that the system lacks, in words for a person who does not program. */
export interface Missing {
  what: string;
  todo: string;
  /** The page of this UI that shows the state. */
  page: "/agents" | "/modules";
}

// An online agent comes before one that is reserved or busy with a test.
const PREFERENCE: readonly Agent["state"][] = ["online", "reserved", "busy"];

/** The agents that are connected: an online one first, then in the order of their ids. */
export function connectedAgents(agents: readonly Agent[]): Agent[] {
  return agents
    .filter((agent) => agent.state !== "offline")
    .toSorted(
      (a, b) => PREFERENCE.indexOf(a.state) - PREFERENCE.indexOf(b.state) || (a.id < b.id ? -1 : 1),
    );
}

/** An older controller names no backend. Its agents then count as kernel agents. */
export function usesKernel(agent: Agent): boolean {
  return (agent.backend ?? "kernel") === "kernel";
}

/** An agent that is online, uses the kernel backend, and reports a port. */
export function pickTarget(agents: readonly Agent[]): StarterTarget | Missing {
  const connected = connectedAgents(agents);
  if (connected.length === 0) {
    return {
      what: "No agent is online. An agent is the program that makes the test traffic.",
      todo: "Start an agent and connect it to this controller. The install steps of the release show how.",
      page: "/agents",
    };
  }
  const kernel = connected.filter(usesKernel);
  if (kernel.length === 0) {
    return {
      what: "No online agent uses the kernel backend. The starter test runs inside one computer, which needs it.",
      todo: "Start the agent again with the option --backend kernel.",
      page: "/agents",
    };
  }
  for (const agent of kernel) {
    const port = agent.ports?.[0]?.name;
    if (port !== undefined) return { agent: agent.id, port };
  }
  return {
    what: "No online agent reports a network port.",
    todo: "Give the computer of the agent a network interface besides loopback, and start the agent again.",
    page: "/agents",
  };
}

export const NO_MODULE: Missing = {
  what: "No application module is installed. A module holds the traffic of one application, such as the web.",
  todo: "Install a module, for example http1. The install steps of the release show how.",
  page: "/modules",
};

export const NO_SIMPLE_MODULE: Missing = {
  what: "Every installed application module needs extra set up, such as a port below 1024.",
  todo: "Install a module that needs none, for example http1. The install steps of the release show how.",
  page: "/modules",
};

/** The application modules by name, one entry each. The last listed version counts. */
export function appModules(modules: readonly ModuleSummary[]): ModuleSummary[] {
  const byName = new Map<string, ModuleSummary>();
  for (const module of modules) if (module.type === "app") byName.set(module.name, module);
  return [...byName.values()].toSorted((a, b) => (a.name < b.name ? -1 : 1));
}

/** True when the module builds on no application module and listens only above port 1023. */
export function needsNoSetUp(manifest: ModuleManifest, modules: readonly ModuleSummary[]): boolean {
  const onlyContent = (manifest.requires ?? []).every((required) =>
    modules.some((module) => module.name === required.module && module.type !== "app"),
  );
  const parameters = manifest.parameters as
    { properties?: { server_port?: { default?: unknown } } } | undefined;
  const serverPort = parameters?.properties?.server_port?.default;
  const ports =
    typeof serverPort === "number"
      ? [serverPort]
      : (manifest.provides ?? []).map((provided) => provided.port ?? FIRST_FREE_PORT);
  return onlyContent && ports.every((port) => port >= FIRST_FREE_PORT);
}

/** The scenario of the starter test as `module/scenario`, by the rule at the top of this file. */
export async function pickScenario(
  modules: readonly ModuleSummary[],
  manifestOf: (name: string, version: string) => Promise<ModuleManifest>,
): Promise<string | Missing> {
  const apps = appModules(modules).filter((module) => (module.scenarios?.length ?? 0) > 0);
  const { module: name, scenario } = PREFERRED_SCENARIO;
  if (apps.some((module) => module.name === name && module.scenarios?.includes(scenario))) {
    return `${name}/${scenario}`;
  }
  if (apps.length === 0) return NO_MODULE;
  for (const module of apps) {
    if (needsNoSetUp(await manifestOf(module.name, module.version), modules)) {
      return `${module.name}/${module.scenarios?.[0] ?? ""}`;
    }
  }
  return NO_SIMPLE_MODULE;
}

/** Where the two ports of a test are, and the address pool behind each of them. */
export interface Layout {
  clients: { location: string; prefix: string };
  servers: { location: string; prefix: string };
}

export function configText(
  comment: string,
  description: string,
  { clients, servers }: Layout,
  scenario: string,
): string {
  return `${comment}
apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata:
  name: new_test
  description: ${description}
topology: app_sim
network:
  ports:
    - { name: client0, location: ${clients.location} }
    - { name: server0, location: ${servers.location} }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: ${clients.prefix}, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: ${servers.prefix}, count: 1 }
profile:
  basis: sessions
  mix:
    - { scenario: ${scenario}, weight: 1 }
load:
  objective: { type: sessions_per_second, value: 100 }
  phases:
    - { name: steady, duration_s: 20, shape: hold }
timeline: { seed: 1 }
criteria:
  - { metric: sessions.failed_ratio, op: "<", value: 0.01 }
`;
}

/** The loopback ranges of a test inside one computer, or what a hand written test starts with. */
function loopback(location: string): Layout {
  return {
    clients: { location, prefix: "127.91.0.0/24" },
    servers: { location, prefix: "127.92.0.0/24" },
  };
}

export function describeLoad(scenario: string): string {
  return `100 sessions a second of ${scenario} for 20 seconds.`;
}

/** The starter test for the target and the scenario. It can be saved and run as it is. */
export function starterText(target: StarterTarget, scenario: string): string {
  return configText(
    `# A starter test, made from what this system has. You can save and run it as it is.
# Its traffic stays inside the computer of the agent ${target.agent} (loopback addresses).`,
    describeLoad(scenario),
    loopback(`${target.agent}/${target.port}`),
    scenario,
  );
}

/** For a person who writes a test while something is missing. The empty fields show as problems. */
export const BLANK_TEXT = configText(
  "# A new test. Fill in the empty fields: the port locations (agent/interface) and the scenario.",
  "Describe what the test shows.",
  loopback('""'),
  '""',
);
