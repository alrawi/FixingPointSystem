// SPDX-License-Identifier: GPL-3.0-only
//
// The new configuration page when something is missing, and the safety of typed text.

import { QueryClient } from "@tanstack/react-query";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import axe from "axe-core";
import { afterEach, describe, expect, it } from "vitest";
import { loadMockData, withoutModules } from "../../mock/fixtures";
import { MOCK_TOKEN, startMockServer, type RunningMockServer } from "../../mock/server";
import { App } from "../App";

const running: RunningMockServer[] = [];

afterEach(async () => {
  await Promise.all(running.splice(0).map((server) => server.close()));
});

async function open(options: { offline?: boolean; data?: ReturnType<typeof loadMockData> } = {}) {
  const mock = await startMockServer(0, "127.0.0.1", options.data ? { data: options.data } : {});
  running.push(mock);
  if (options.offline === true) for (const agent of mock.agents) agent.state = "offline";
  window.sessionStorage.setItem("fps.token", MOCK_TOKEN);
  window.history.replaceState(null, "", "/configs/new");
  const queryClient = new QueryClient({ defaultOptions: { queries: { retry: false } } });
  render(<App baseUrl={mock.baseUrl} queryClient={queryClient} runSettings={{ pollMs: 20 }} />);
  return { mock, user: userEvent.setup() };
}

const missingHeading = () => screen.findByRole("heading", { name: "No test can run yet" });
const yamlBox = () => screen.findByRole<HTMLTextAreaElement>("textbox", { name: "YAML" });

async function expectNoAxeViolations() {
  const results = await axe.run(document.body, { rules: { "color-contrast": { enabled: false } } });
  expect(results.violations.map((violation) => `${violation.id}: ${violation.help}`)).toEqual([]);
}

describe("new configuration", () => {
  it("names the missing agent, offers no run, and fills in when the agent comes", async () => {
    const { mock } = await open({ offline: true });
    await missingHeading();
    expect(screen.getByText(/No agent is online/)).toBeDefined();
    expect(screen.getByRole("link", { name: "See the agents" })).toBeDefined();
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("button", { name: "Save as new" })).toBeNull();
    expect(screen.queryByRole("link", { name: /Run this/ })).toBeNull();
    await expectNoAxeViolations();

    for (const agent of mock.agents) agent.state = "online";
    expect((await yamlBox()).value).toContain("location: agent-local/client0");
  });

  it("names the missing module", async () => {
    await open({ data: withoutModules(loadMockData()) });
    await missingHeading();
    expect(screen.getByText(/No application module is installed/)).toBeDefined();
    expect(screen.getByRole("link", { name: "See the modules" })).toBeDefined();
    expect(screen.queryByRole("textbox")).toBeNull();
  });

  it("never replaces what the user typed when the agents change", async () => {
    const { mock } = await open();
    const box = await yamlBox();
    fireEvent.change(box, { target: { value: `${box.value}# mine\n` } });
    const typed = box.value;
    for (const agent of mock.agents) agent.state = "offline";
    // Many polls of the other views would have passed by now.
    await new Promise((done) => setTimeout(done, 400));
    expect((await yamlBox()).value).toBe(typed);
  });

  it("keeps a hand written test when the agent comes later", async () => {
    const { mock, user } = await open({ offline: true });
    await missingHeading();
    await user.click(screen.getByRole("button", { name: "Write a test by hand" }));
    const box = await yamlBox();
    expect(screen.getByRole("button", { name: "Save as new" })).toHaveProperty("disabled", true);
    fireEvent.change(box, { target: { value: "# mine\n" } });
    for (const agent of mock.agents) agent.state = "online";
    await new Promise((done) => setTimeout(done, 400));
    expect((await yamlBox()).value).toBe("# mine\n");
  });

  it("links a saved configuration to the run form with its agent chosen", async () => {
    const { user } = await open();
    await yamlBox();
    await user.click(screen.getByRole("button", { name: "Save as new" }));
    await user.click(await screen.findByRole("link", { name: "Run this configuration" }));
    expect(await screen.findByRole("checkbox", { name: /^agent-local/ })).toHaveProperty(
      "checked",
      true,
    );
    // The options load after the form, and the chosen one shows when it is there.
    await waitFor(() => {
      expect(screen.getByLabelText<HTMLSelectElement>("Configuration").value).toBe("cfg_mock0001");
    });
  });
});
