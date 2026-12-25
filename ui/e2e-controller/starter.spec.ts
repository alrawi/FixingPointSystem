// SPDX-License-Identifier: GPL-3.0-only

import { expect, test } from "@playwright/test";
import { AGENT_SPARE } from "./constants";
import {
  expectAccessible,
  openFromNavigation,
  signIn,
  startFakeAgent,
  waitForAgentOnline,
} from "./helpers";

// UI-10: the starter text is made from the agents and modules of the real controller, so it is
// saved and run with no edit. The fake agents report the port `lo`. The example http1 module has
// no single_fetch and dns listens on port 53, so the rule takes the first scenario of http1.

test("New configuration, save, and run pass with no edit", async ({ page }) => {
  await waitForAgentOnline();
  await signIn(page);
  await openFromNavigation(page, "Configurations");
  await page.getByRole("link", { name: "New configuration" }).click();
  const yaml = page.getByRole("textbox", { name: "YAML" });
  await expect(yaml).toHaveValue(/location: local\/lo \}/);
  await expect(yaml).toHaveValue(/scenario: http1\/\w+,/);
  await expect(yaml).toHaveValue(/ipv4: 127\.91\.0\.0\/24/);
  await expectAccessible(page);

  await page.getByRole("button", { name: "Save as new" }).click();
  await page.getByRole("link", { name: "Run this configuration" }).click();
  await expect(page.getByRole("checkbox", { name: /^local \(online\)/ })).toBeChecked();
  await page.getByRole("button", { name: "Start run" }).click();
  await expect(page.getByRole("region", { name: "State" }).locator(".state")).toHaveText(
    "completed",
    { timeout: 60_000 },
  );

  const runId = (await page.getByRole("heading", { level: 1 }).textContent())?.replace("Run ", "");
  await page.goto(`/runs/${runId ?? ""}/report`);
  await expect(page.getByText("Passed", { exact: true }).first()).toBeVisible();
});

// UI-11: with two agents the starter offers two machines. Both fake agents report `lo` only, so
// the ports are `lo`. The text must pass the check of the real controller with no edit.
test("The test on two machines passes the check of the controller with no edit", async ({
  page,
}) => {
  await waitForAgentOnline();
  await waitForAgentOnline(AGENT_SPARE);
  await signIn(page);
  await openFromNavigation(page, "Configurations");
  await page.getByRole("link", { name: "New configuration" }).click();
  const yaml = page.getByRole("textbox", { name: "YAML" });
  await page.getByRole("radio", { name: "Two machines" }).check();
  await expect(yaml).toHaveValue(/client0, location: local\/lo \}/);
  await expect(yaml).toHaveValue(/server0, location: spare\/lo \}/);
  await expect(yaml).toHaveValue(/ipv4: 198\.18\.0\.0\/24/);
  await expect(yaml).toHaveValue(/ipv4: 198\.19\.0\.0\/24/);
  await expect(page.getByText("ip route add local 198.19.0.0/24 dev lo")).toBeVisible();
  await expectAccessible(page);
  await page.emulateMedia({ colorScheme: "dark" });
  await expectAccessible(page);
  await page.setViewportSize({ width: 360, height: 800 });
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow).toBeLessThanOrEqual(0);

  await page.getByRole("button", { name: "Validate on controller" }).click();
  await expect(page.getByText(/^The controller accepts the configuration cfg_/)).toBeVisible();
});

// The REST answer has no engine_api, so the check of the controller is what names an old agent.
test("The check of the controller names an agent that is too old for two machines", async ({
  page,
}) => {
  await waitForAgentOnline();
  const stopAgent = await startFakeAgent("older", "0.2.8");
  try {
    await signIn(page);
    await openFromNavigation(page, "Configurations");
    await page.getByRole("link", { name: "New configuration" }).click();
    await page.getByRole("radio", { name: "Two machines" }).check();
    await page.getByRole("combobox", { name: "Agent for the servers" }).selectOption("older");
    await page.getByRole("button", { name: "Validate on controller" }).click();
    await expect(page.getByText("The controller found problems")).toBeVisible();
    await expect(
      page.getByText(/agent older reports engine_api 0\.2\.8 .* upgrade the agent/).first(),
    ).toBeVisible();
    await expectAccessible(page);
  } finally {
    stopAgent();
  }
});
