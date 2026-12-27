// SPDX-License-Identifier: GPL-3.0-only
//
// The captures of a run on the report page (issue #1023, REST 0.20.0).

import { QueryClient } from "@tanstack/react-query";
import { render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { MOCK_TOKEN, startMockServer, type RunningMockServer } from "../../mock/server";
import type { Capture } from "../api/client";
import { App } from "../App";
import { twoMachineText } from "../config/twoMachines";

const running: RunningMockServer[] = [];

afterEach(async () => {
  await Promise.all(running.splice(0).map((server) => server.close()));
});

const TEST = twoMachineText(
  { clients: { agent: "agent-a", port: "eth1" }, servers: { agent: "agent-b", port: "eth1" } },
  "http1/web_get",
);
const NOTE = "It ran until the test ended. 2 sessions were still open.";

async function open(captures: Capture[] | undefined) {
  const mock = await startMockServer(0, "127.0.0.1", {
    runs: { stepMs: 1, runTicks: 5, ...(captures === undefined ? {} : { captures }) },
  });
  running.push(mock);
  const headers = { Authorization: `Bearer ${MOCK_TOKEN}` };
  const post = async (path: string, body: string, type: string) => {
    const response = await fetch(`${mock.baseUrl}${path}`, {
      method: "POST",
      body,
      headers: { ...headers, "Content-Type": type },
    });
    return (await response.json()) as { id: string };
  };
  const config = await post("/configs", TEST, "application/yaml");
  const { id } = await post("/runs", JSON.stringify({ config_id: config.id }), "application/json");
  window.sessionStorage.setItem("fps.token", MOCK_TOKEN);
  window.history.replaceState(null, "", `/runs/${id}/report`);
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<App baseUrl={mock.baseUrl} queryClient={queryClient} />);
  await screen.findByRole("heading", { name: "Totals" });
}

describe("the captures on the report page", () => {
  it("prints the line and the note of each file", async () => {
    await open([
      {
        id: "cap-1",
        port: "18681",
        state: "completed",
        files: [
          { agent: "local", packets: 40, bytes: 2048, note: NOTE },
          { agent: "other", started: false, error: "no such port" },
        ],
      },
    ]);
    const section = within(
      screen.getByRole("heading", { name: "Captures" }).parentElement as HTMLElement,
    );
    const items = section.getAllByRole("listitem");
    expect(items.map((item) => item.firstElementChild?.textContent)).toEqual([
      "cap-1, port 18681, agent local: completed, 40 packets, 2.05 kB",
      "cap-1, port 18681, agent other: not started: no such port",
    ]);
    expect(section.getByText(NOTE)).toBeDefined();
  });

  it("has no section for a run without captures", async () => {
    await open(undefined);
    expect(screen.queryByRole("heading", { name: "Captures" })).toBeNull();
  });
});
