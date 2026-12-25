// SPDX-License-Identifier: GPL-3.0-only
//
// The role of each agent and the sessions that reached the servers, on the run
// page (UI-11, REST 0.15.0 of CON-42).

import { QueryClient } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import axe from "axe-core";
import { afterEach, describe, expect, it } from "vitest";
import { MOCK_TOKEN, startMockServer, type RunningMockServer } from "../../mock/server";
import type { Run } from "../api/client";
import { App } from "../App";
import { twoMachineText } from "../config/twoMachines";
import type { MockRunOptions } from "../../mock/runs";

const running: RunningMockServer[] = [];

afterEach(async () => {
  await Promise.all(running.splice(0).map((server) => server.close()));
});

const SPLIT = twoMachineText(
  { clients: { agent: "agent-a", port: "eth1" }, servers: { agent: "agent-b", port: "eth1" } },
  "http1/web_get",
);

/** Runs a configuration on the mock to its end and opens the page of the run. */
async function openFinishedRun(yaml: string | undefined, options: MockRunOptions = {}) {
  const mock = await startMockServer(0, "127.0.0.1", {
    runs: { stepMs: 1, runTicks: 5, ...options },
  });
  running.push(mock);
  async function post<T>(path: string, body: string, type: string): Promise<T> {
    const response = await fetch(`${mock.baseUrl}${path}`, {
      method: "POST",
      headers: { Authorization: `Bearer ${MOCK_TOKEN}`, "Content-Type": type },
      body,
    });
    expect(response.ok).toBe(true);
    return (await response.json()) as T;
  }
  const config =
    yaml === undefined
      ? "cfg_http_smoke"
      : (await post<{ id: string }>("/configs", yaml, "application/yaml")).id;
  const { id } = await post<Run>(
    "/runs",
    JSON.stringify({ config_id: config }),
    "application/json",
  );
  await new Promise((done) => setTimeout(done, 50));
  const run = (await (
    await fetch(`${mock.baseUrl}/runs/${id}`, {
      headers: { Authorization: `Bearer ${MOCK_TOKEN}` },
    })
  ).json()) as Run;
  window.sessionStorage.setItem("fps.token", MOCK_TOKEN);
  window.history.replaceState(null, "", `/runs/${id}`);
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<App baseUrl={mock.baseUrl} queryClient={queryClient} runSettings={{ pollMs: 20 }} />);
  await screen.findByRole("heading", { name: "Counters" });
  return run;
}

const arrived = () => screen.queryByText(/Arrived at the servers/);

describe("the run page of a test on two machines", () => {
  it("shows the role of each agent and how many sessions arrived", async () => {
    const run = await openFinishedRun(SPLIT);
    const agents = within(await screen.findByRole("list", { name: "Agents" }))
      .getAllByRole("listitem")
      .map((item) => item.textContent);
    expect(agents).toEqual(["agent-a: clients", "agent-b: servers"]);
    const summary = run.summary;
    expect(summary?.server_sessions_arrived).toBeLessThan(summary?.sessions_attempted ?? 0);
    const format = (value: number | undefined) =>
      new Intl.NumberFormat("en-US").format(value ?? -1);
    expect(arrived()?.textContent).toBe(
      `Arrived at the servers: ${format(summary?.server_sessions_arrived)} of ${format(summary?.sessions_attempted)} sessions, ${format(summary?.server_sessions_finished)} finished`,
    );
    const results = await axe.run(document.body, {
      rules: { "color-contrast": { enabled: false } },
    });
    expect(results.violations.map((violation) => violation.id)).toEqual([]);
  });

  it("has no line for a run whose agent runs both sides", async () => {
    await openFinishedRun(undefined);
    expect((await screen.findByRole("list", { name: "Agents" })).textContent).toBe("local: both");
    expect(arrived()).toBeNull();
  });

  it("shows nothing with a controller that sends no roles and no server counts", async () => {
    await openFinishedRun(SPLIT, { beforeCon42: true });
    expect(screen.queryByRole("list", { name: "Agents" })).toBeNull();
    expect(arrived()).toBeNull();
  });
});
