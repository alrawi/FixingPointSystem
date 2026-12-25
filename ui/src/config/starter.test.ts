// SPDX-License-Identifier: GPL-3.0-only

import { describe, expect, it } from "vitest";
import { parse } from "yaml";
import type { Agent, ModuleManifest, ModuleSummary } from "../api/client";
import { checkConfig } from "./schema";
import { newPoolRange } from "./sections";
import {
  BLANK_TEXT,
  NO_MODULE,
  NO_SIMPLE_MODULE,
  pickScenario,
  pickTarget,
  needsNoSetUp,
  starterText,
} from "./starter";

function agent(id: string, extra: Partial<Agent> = {}): Agent {
  return { id, state: "online", backend: "kernel", ports: [{ name: "eth0" }], ...extra };
}

function module(name: string, scenarios: string[], type = "app"): ModuleSummary {
  return { name, version: "0.1.0", type: type as ModuleSummary["type"], license: "x", scenarios };
}

/** A manifest whose server listens on the port by default. */
function listensOn(port: number): ModuleManifest {
  return {
    parameters: { properties: { server_port: { default: port } } },
  } as unknown as ModuleManifest;
}

const manifests = (ports: Record<string, number>) => (name: string) =>
  Promise.resolve(listensOn(ports[name] ?? 0));

describe("the agent and the port", () => {
  it("takes an online agent before a reserved or busy one, and its first port", () => {
    expect(
      pickTarget([
        agent("a", { state: "busy" }),
        agent("c"),
        agent("b", { state: "reserved" }),
        agent("d", { ports: [{ name: "ens3" }, { name: "ens4" }] }),
      ]),
    ).toEqual({ agent: "c", port: "eth0" });
    expect(pickTarget([agent("d", { ports: [{ name: "ens3" }, { name: "ens4" }] })])).toEqual({
      agent: "d",
      port: "ens3",
    });
  });

  it("counts an agent without a backend, of an older controller, as a kernel agent", () => {
    const older: Agent = { id: "a", state: "online", ports: [{ name: "eth0" }] };
    expect(pickTarget([older])).toEqual({ agent: "a", port: "eth0" });
  });

  it.each([
    ["no agent", [], /No agent is online/],
    ["only offline agents", [agent("a", { state: "offline" })], /No agent is online/],
    ["only AF_XDP agents", [agent("a", { backend: "af_xdp" })], /kernel backend/],
    ["no port", [agent("a", { ports: [] })], /reports a network port/],
  ])("names what is missing with %s", (_, agents, what) => {
    expect(pickTarget(agents)).toMatchObject({ what: expect.stringMatching(what) as string });
  });
});

describe("the scenario", () => {
  it("prefers http1/single_fetch", async () => {
    const found = await pickScenario(
      [module("hls", ["vod"]), module("http1", ["keepalive_browse", "single_fetch"])],
      () => Promise.reject(new Error("no manifest is needed")),
    );
    expect(found).toBe("http1/single_fetch");
  });

  it("else takes the first scenario of the first app module by name that needs no root", async () => {
    const found = await pickScenario(
      [
        module("mqtt", ["keepalive"]),
        module("dns", ["lookup_a"]),
        module("aaa", ["x"], "strike"),
        module("hls", ["vod", "live"]),
      ],
      manifests({ dns: 53, hls: 8090, mqtt: 1883 }),
    );
    expect(found).toBe("hls/vod");
  });

  it("says when no application module is installed, or each one needs root", async () => {
    expect(await pickScenario([module("content", [], "content")], manifests({}))).toBe(NO_MODULE);
    expect(await pickScenario([module("dns", ["lookup_a"])], manifests({ dns: 53 }))).toBe(
      NO_SIMPLE_MODULE,
    );
  });

  it("passes over a module that builds on another application module, but not on content", () => {
    const requires = (name: string) =>
      ({ requires: [{ module: name, version: ">=0.1" }] }) as unknown as ModuleManifest;
    const installed = [module("content", [], "content"), module("http1", ["a"])];
    expect(needsNoSetUp(requires("content"), installed)).toBe(true);
    expect(needsNoSetUp(requires("http1"), installed)).toBe(false);
    expect(needsNoSetUp(requires("absent"), installed)).toBe(false);
  });

  it("reads the port from provides when the manifest has no server_port", () => {
    const provides = (port: number) =>
      ({ provides: [{ protocol: "sip", transport: "udp", port }] }) as unknown as ModuleManifest;
    expect(needsNoSetUp(provides(5060), [])).toBe(true);
    expect(needsNoSetUp(provides(25), [])).toBe(false);
  });
});

describe("the text", () => {
  const text = starterText({ agent: "agent-1", port: "eth0" }, "http1/single_fetch");

  it("passes the schema and names the agent, the port, loopback pools, and the scenario", () => {
    const value = parse(text) as Record<string, unknown>;
    expect(checkConfig(value)).toEqual([]);
    expect(value).toMatchObject({
      network: {
        ports: [
          { name: "client0", location: "agent-1/eth0" },
          { name: "server0", location: "agent-1/eth0" },
        ],
        host_pools: [{ ipv4: "127.91.0.0/24" }, { ipv4: "127.92.0.0/24" }],
      },
      profile: { mix: [{ scenario: "http1/single_fetch" }] },
    });
  });

  it("leaves the fields of a hand written test empty, which the check reports", () => {
    expect(checkConfig(parse(BLANK_TEXT)).map((issue) => issue.pointer)).toEqual(
      expect.arrayContaining(["/network/ports/0/location", "/profile/mix/0/scenario"]),
    );
  });

  it("gives an added pool the next loopback range only among loopback pools", () => {
    expect(newPoolRange([{ ipv4: "127.91.0.0/24" }, { ipv4: "127.92.0.0/24" }])).toBe(
      "127.93.0.0/24",
    );
    expect(newPoolRange([{ ipv4: "16.0.0.0/24" }])).toBe("10.0.0.0/24");
    expect(newPoolRange(undefined)).toBe("10.0.0.0/24");
  });
});
