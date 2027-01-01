// SPDX-License-Identifier: GPL-3.0-only
import { render, screen, within } from "@testing-library/react";
import axe from "axe-core";
import { describe, expect, it } from "vitest";
import type { Run } from "../api/client";
import { FailureSamples } from "./FailureSamples";

const sample = {
  scenario: "web/visit",
  mix_entry: "visit",
  flow: "page",
  reason: "pattern_mismatch",
};

const run = {
  agents: [
    { agent: "old", backend: "kernel" },
    {
      agent: "b",
      backend: "kernel",
      failure_samples: [
        {
          ...sample,
          side: "server",
          action: "action 3: expect",
          detail: "nothing came",
          count: 60,
        },
        {
          ...sample,
          mix_entry: "visit_2",
          side: "client",
          action: "action 2: send",
          detail: "rare",
          count: 2,
        },
        {
          ...sample,
          side: "client",
          action: "action 5: assert",
          detail: 'the value is "<b>403</b>" and must equal "200"',
          count: 40,
        },
      ],
    },
  ],
} as unknown as Run;

describe("the failure samples of a run", () => {
  it("puts the clients first and shows what a peer sent as text", async () => {
    const { container } = render(<FailureSamples run={run} />);
    const rows = within(screen.getByRole("table", { name: "Why sessions failed" }))
      .getAllByRole("row")
      .slice(1)
      .map((row) => row.textContent);
    expect(rows).toEqual([
      'web/visitclientflow page, action 5: assertthe value is "<b>403</b>" and must equal "200"pattern_mismatch40',
      "web/visit (visit_2)clientflow page, action 2: sendrarepattern_mismatch2",
      "web/visitserverflow page, action 3: expectnothing camepattern_mismatch60",
    ]);
    expect(container.querySelector("b")).toBeNull();
    expect((await axe.run(container)).violations).toEqual([]);
  });

  it("shows nothing for a run without samples", () => {
    const { container } = render(<FailureSamples run={{} as Run} />);
    expect(container.childElementCount).toBe(0);
  });
});
