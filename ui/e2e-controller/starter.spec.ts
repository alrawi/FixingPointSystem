// SPDX-License-Identifier: GPL-3.0-only

import { expect, test } from "@playwright/test";
import { expectAccessible, openFromNavigation, signIn, waitForAgentOnline } from "./helpers";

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
