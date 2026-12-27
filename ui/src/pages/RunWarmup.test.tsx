// SPDX-License-Identifier: GPL-3.0-only
//
// The warm up on the run page and the report page (issue #1038, REST 0.19.0).

import { QueryClient } from "@tanstack/react-query";
import { render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { MOCK_TOKEN, startMockServer, type RunningMockServer } from "../../mock/server";
import type { MockRunOptions } from "../../mock/runs";
import type { Run } from "../api/client";
import { App } from "../App";
import { twoMachineText } from "../config/twoMachines";

const running: RunningMockServer[] = [];

afterEach(async () => {
  await Promise.all(running.splice(0).map((server) => server.close()));
});

const SENTENCE = "The first 2 s were warm up and do not count.";
const SPLIT = twoMachineText(
  { clients: { agent: "agent-a", port: "eth1" }, servers: { agent: "agent-b", port: "eth1" } },
  "http1/web_get",
);

/** Runs the split test on the mock to its end and opens a page of the run. */
async function open(page: "" | "/report", options: MockRunOptions) {
  const mock = await startMockServer(0, "127.0.0.1", {
    runs: { stepMs: 1, runTicks: 5, ...options },
  });
  running.push(mock);
  const headers = { Authorization: `Bearer ${MOCK_TOKEN}` };
  async function send<T>(path: string, body?: string, type?: string): Promise<T> {
    const response = await fetch(`${mock.baseUrl}${path}`, {
      ...(body === undefined ? {} : { method: "POST", body }),
      headers: { ...headers, ...(type === undefined ? {} : { "Content-Type": type }) },
    });
    expect(response.ok).toBe(true);
    return (await response.json()) as T;
  }
  const config = await send<{ id: string }>("/configs", SPLIT, "application/yaml");
  const { id } = await send<Run>(
    "/runs",
    JSON.stringify({ config_id: config.id }),
    "application/json",
  );
  await new Promise((done) => setTimeout(done, 50));
  const run = await send<Run>(`/runs/${id}`);
  window.sessionStorage.setItem("fps.token", MOCK_TOKEN);
  window.history.replaceState(null, "", `/runs/${id}${page}`);
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<App baseUrl={mock.baseUrl} queryClient={queryClient} runSettings={{ pollMs: 20 }} />);
  await screen.findByRole("heading", { name: page === "" ? "Counters" : "Totals" });
  return run;
}

const count = (value: number | undefined) => new Intl.NumberFormat("en-US").format(value ?? -1);
const section = (name: string) =>
  within(screen.getByRole("heading", { name }).parentElement as HTMLElement);

describe("a run that left its warm up out", () => {
  it("says so beside the counters and the charts, and marks the end", async () => {
    const run = await open("", { warmupExcludedS: 2 });
    expect(section("Counters").getByText(SENTENCE)).toBeDefined();
    expect(section("Charts").getByText(new RegExp(SENTENCE))).toBeDefined();
    // The counters are those of the summary, not of the last sample, which holds the whole run.
    await waitFor(() => {
      expect(section("Charts").getAllByText("warm up ends").length).toBeGreaterThan(0);
    });
    const counter = section("Counters").getByText("Sessions attempted").parentElement;
    expect(counter?.textContent).toBe(
      `Sessions attempted${count(run.summary?.sessions_attempted)}`,
    );
    expect(screen.getByText(/Arrived at the servers/).textContent).toBe(
      `Arrived at the servers: ${count(run.summary?.server_sessions_arrived)} sessions, ${count(run.summary?.server_sessions_finished)} finished, warm up included`,
    );
  });

  it("says so on the report page", async () => {
    await open("/report", { warmupExcludedS: 2 });
    expect(section("Totals").getByText(SENTENCE)).toBeDefined();
  });

  it("says nothing for a run that left nothing out", async () => {
    await open("", {});
    expect(screen.queryByText(/warm up/)).toBeNull();
  });
});
