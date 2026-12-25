// SPDX-License-Identifier: GPL-3.0-only
//
// The choice between one and two machines on the new configuration page.

import { QueryClient } from "@tanstack/react-query";
import { fireEvent, render, screen, within } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it } from "vitest";
import { MOCK_TOKEN, startMockServer, type RunningMockServer } from "../../mock/server";
import { App } from "../App";

const running: RunningMockServer[] = [];

afterEach(async () => {
  await Promise.all(running.splice(0).map((server) => server.close()));
});

interface Extra {
  id: string;
  ports?: string[];
  engine_api?: string;
}

/** Opens the page with the agent of the mock, which has client0 and server0, and more. */
async function open(...extra: Extra[]) {
  const mock = await startMockServer(0, "127.0.0.1");
  running.push(mock);
  for (const { id, ports = ["lo", "eth1"], engine_api } of extra) {
    const agent = {
      id,
      state: "online" as const,
      backend: "kernel" as const,
      ports: ports.map((name) => ({ name })),
      ...(engine_api === undefined ? {} : { engine_api }),
    };
    mock.agents.push(agent);
  }
  window.sessionStorage.setItem("fps.token", MOCK_TOKEN);
  window.history.replaceState(null, "", "/configs/new");
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<App baseUrl={mock.baseUrl} queryClient={queryClient} runSettings={{ pollMs: 20 }} />);
  await screen.findByRole("textbox", { name: "YAML" });
  return { mock, user: userEvent.setup() };
}

const yaml = () => screen.getByRole<HTMLTextAreaElement>("textbox", { name: "YAML" }).value;
const two = () => screen.findByRole("radio", { name: "Two machines" });
const select = (name: string) => screen.getByRole<HTMLSelectElement>("combobox", { name });
const options = (name: string) =>
  within(select(name))
    .getAllByRole<HTMLOptionElement>("option")
    .map((option) => option.value);
const commands = () => [...document.querySelectorAll("pre")].map((pre) => pre.textContent);

async function expectNoAxeViolations() {
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((violation) => `${violation.id}: ${violation.help}`)).toEqual([]);
}

describe("the starter with one agent", () => {
  it("does not change", async () => {
    await open();
    expect(screen.queryByRole("radio")).toBeNull();
    expect(yaml()).toContain("127.91.0.0/24");
  });
});

describe("the starter with two agents", () => {
  it("starts on one machine and puts the test on the first two agents on request", async () => {
    const { user } = await open({ id: "b" });
    const one = await screen.findByRole<HTMLInputElement>("radio", { name: "One machine" });
    expect(one.checked).toBe(true);
    const start = yaml();
    await user.click(await two());

    expect(yaml()).toContain("location: agent-local/client0");
    expect(yaml()).toContain("location: b/eth1");
    expect(yaml()).toContain("198.18.0.0/24");
    expect(yaml()).not.toContain("127.");
    expect(options("Port for the servers")).toEqual(["eth1"]);
    expect(commands()).toEqual([
      "ip route add local 198.18.0.0/24 dev lo",
      "ip route add 198.19.0.0/24 via REPLACE_WITH_GATEWAY dev client0",
      "ip route add 198.19.0.0/24 dev client0",
      "ip route add local 198.19.0.0/24 dev lo",
      "ip route add 198.18.0.0/24 via REPLACE_WITH_GATEWAY dev eth1",
      "ip route add 198.18.0.0/24 dev eth1",
    ]);
    expect(screen.getByText(/A firewall between the machines that blocks/)).toBeDefined();
    await expectNoAxeViolations();

    await user.click(one);
    expect(yaml()).toBe(start);
    expect(commands()).toEqual([]);
  });

  it("chooses the agents and the ports, and never one agent for both sides", async () => {
    const { user } = await open({ id: "b", ports: ["eth1", "eth2"] }, { id: "c" });
    await user.click(await two());
    await user.selectOptions(select("Port for the servers"), "eth2");
    expect(yaml()).toContain("location: b/eth2");

    await user.selectOptions(select("Agent for the clients"), "c");
    expect(yaml()).toContain("location: c/eth1");
    expect(options("Agent for the servers")).not.toContain("");

    // Choosing the agent of the servers for the clients swaps the two.
    await user.selectOptions(select("Agent for the clients"), "b");
    expect(select("Agent for the servers").value).toBe("c");
    expect(yaml()).toMatch(/client0, location: b\/eth2[\s\S]*server0, location: c\/eth1/);
  });

  it("works with the keyboard", async () => {
    const { user } = await open({ id: "b" });
    const one = await screen.findByRole("radio", { name: "One machine" });
    one.focus();
    await user.keyboard("{ArrowDown}");
    expect(yaml()).toContain("198.18.0.0/24");
  });

  it("does not replace a text that was edited unless the person asks", async () => {
    const { user } = await open({ id: "b" });
    await screen.findByRole("radio", { name: "Two machines" });
    const box = screen.getByRole<HTMLTextAreaElement>("textbox", { name: "YAML" });
    fireEvent.change(box, { target: { value: `${box.value}# mine\n` } });
    const typed = yaml();
    await user.click(await two());
    expect(yaml()).toBe(typed);
    await user.click(screen.getByRole("button", { name: /Replace my changes/ }));
    expect(yaml()).toContain("location: b/eth1");
    expect(yaml()).not.toContain("# mine");
  });

  it("names the agent that is too old and does not offer the text", async () => {
    const { user } = await open({ id: "old-one", engine_api: "0.2.8" });
    const start = yaml();
    await user.click(await two());
    expect(screen.getByText(/old-one reports engine_api 0\.2\.8/)).toBeDefined();
    expect(yaml()).toBe(start);
    expect(commands()).toEqual([]);
    expect(screen.queryByRole("button", { name: /Replace my changes/ })).toBeNull();
    await expectNoAxeViolations();
  });

  it("says when a chosen agent goes offline", async () => {
    const { mock, user } = await open({ id: "b" });
    await user.click(await two());
    const before = yaml();
    for (const agent of mock.agents) if (agent.id === "b") agent.state = "offline";
    expect(await screen.findByText(/b is not online/)).toBeDefined();
    expect(yaml()).toBe(before);
    expect(commands()).toEqual([]);
  });
});
