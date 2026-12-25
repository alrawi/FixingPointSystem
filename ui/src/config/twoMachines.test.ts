// SPDX-License-Identifier: GPL-3.0-only

import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import type { Agent } from "../api/client";
import { checkConfig } from "./schema";
import {
  isOlderThan,
  presetChoice,
  routeCommands,
  splitCandidates,
  twoMachineText,
  type SplitChoice,
} from "./twoMachines";

function agent(id: string, ports: string[] = ["lo", "eth1"], extra: object = {}): Agent {
  return {
    id,
    state: "online",
    backend: "kernel",
    ports: ports.map((name) => ({ name })),
    ...extra,
  };
}

const choice: SplitChoice = {
  clients: { agent: "a", port: "eth1" },
  servers: { agent: "b", port: "ens3" },
};

describe("the agents for two machines", () => {
  it("lists the connected kernel agents with a port, an online one first", () => {
    const found = splitCandidates([
      agent("e", []),
      agent("d", ["eth1"], { state: "offline" }),
      agent("c", ["eth1"], { backend: "af_xdp" }),
      agent("b", ["eth1"], { state: "busy" }),
      agent("z"),
    ]);
    expect(found.map((candidate) => candidate.id)).toEqual(["z", "b"]);
  });

  it("offers lo only when the agent has nothing else", () => {
    const [a, b] = splitCandidates([agent("a", ["lo", "eth1", "eth2"]), agent("b", ["lo"])]);
    expect(a?.ports).toEqual(["eth1", "eth2"]);
    expect(b?.ports).toEqual(["lo"]);
  });

  it("presets the first two agents and their first ports", () => {
    const candidates = splitCandidates([agent("c"), agent("a"), agent("b", ["ens3"])]);
    expect(presetChoice(candidates)).toEqual({
      clients: { agent: "a", port: "eth1" },
      servers: { agent: "b", port: "ens3" },
    });
    expect(presetChoice(candidates.slice(0, 1))).toBeUndefined();
  });

  it("presets agents that are new enough before one that is too old", () => {
    const candidates = splitCandidates([
      agent("a", ["eth1"], { engine_api: "0.2.8" }),
      agent("b", ["eth1"], { engine_api: "0.2.9" }),
      agent("c", ["eth1"]),
    ]);
    expect(presetChoice(candidates)?.clients.agent).toBe("b");
    expect(presetChoice(candidates)?.servers.agent).toBe("c");
  });
});

describe("the engine_api of an agent", () => {
  it.each([
    ["0.2.8", true],
    ["0.1.99", true],
    ["0.2.9", false],
    ["0.2.10", false],
    ["0.10.0", false],
    ["1.0.0", false],
    ["0.2.9-rc.1", false],
    ["0.2.8+build", true],
    ["0.3", true],
    ["new", true],
    ["", false],
    [undefined, false],
  ])("%s is below 0.2.9: %s, as the compiler of the controller decides", (version, older) => {
    expect(isOlderThan(version, "0.2.9")).toBe(older);
  });
});

describe("the text for two machines", () => {
  const value = parse(twoMachineText(choice, "http1/single_fetch")) as Record<string, unknown>;

  it("passes the schema and has the two locations and benchmarking pools", () => {
    expect(checkConfig(value)).toEqual([]);
    expect(value).toMatchObject({
      network: {
        ports: [
          { name: "client0", location: "a/eth1" },
          { name: "server0", location: "b/ens3" },
        ],
        host_pools: [{ ipv4: "198.18.0.0/24" }, { ipv4: "198.19.0.0/24" }],
      },
      profile: { mix: [{ scenario: "http1/single_fetch" }] },
    });
  });

  it("has no loopback address, which cannot work between two machines", () => {
    expect(JSON.stringify(value)).not.toContain("127.");
  });

  it("quotes a port name that YAML would read otherwise", () => {
    const odd = { ...choice, clients: { agent: "a", port: "e}1," } };
    expect(parse(twoMachineText(odd, "http1/single_fetch"))).toMatchObject({
      network: { ports: [{ location: "a/e}1," }, { location: "b/ens3" }] },
    });
  });
});

describe("the commands of a machine", () => {
  it("adds its own pool as local and routes the other pool", () => {
    expect(routeCommands(choice, "clients")).toEqual({
      local: "ip route add local 198.18.0.0/24 dev lo",
      gateway: "ip route add 198.19.0.0/24 via REPLACE_WITH_GATEWAY dev eth1",
      direct: "ip route add 198.19.0.0/24 dev eth1",
    });
    expect(routeCommands(choice, "servers")).toEqual({
      local: "ip route add local 198.19.0.0/24 dev lo",
      gateway: "ip route add 198.18.0.0/24 via REPLACE_WITH_GATEWAY dev ens3",
      direct: "ip route add 198.18.0.0/24 dev ens3",
    });
  });

  // The names come from an agent, and a person runs the commands as root.
  it("quotes an interface name that a shell would read as more than a name", () => {
    const odd = { ...choice, clients: { agent: "a", port: "e;id'x" } };
    expect(routeCommands(odd, "clients").direct).toBe(
      "ip route add 198.19.0.0/24 dev 'e;id'\\''x'",
    );
  });
});
