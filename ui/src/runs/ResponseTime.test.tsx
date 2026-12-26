// SPDX-License-Identifier: GPL-3.0-only

import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { ResponseTime } from "./ResponseTime";
import { answeredShare, formatMillis, type ResponseValues } from "./responseTime";

afterEach(cleanup);

const values = (attempted: number, succeeded: number): ResponseValues => ({
  attempted,
  succeeded,
  p50: succeeded > 0 ? 12345.678901234567 : undefined,
  p90: succeeded > 0 ? 20000 : undefined,
  p99: succeeded > 0 ? 1234567 : undefined,
});

const text = () => screen.getByRole("region", { name: "Response time" }).textContent;

describe("response time", () => {
  it("shows milliseconds with three digits and the answered share", () => {
    expect(formatMillis(121)).toBe("0.121 ms");
    expect(answeredShare(values(100000, 99999))).toBe("99.9 %");
    render(<ResponseTime values={values(1000, 998)} sessions finished={false} />);
    expect(text()).toContain("p5012.3 ms");
    expect(text()).toContain("p991230 ms");
    expect(text()).toContain("Answered99.8 %");
    expect(text()).toContain("cover the answered requests only.");
  });

  it("says once what a percentile is, and names a mix", () => {
    render(<ResponseTime values={values(10, 10)} sessions finished applications={2} />);
    const all = screen.getByRole("region", { name: "Response time, all applications" });
    expect(all.textContent.split("p50: half of the answers came at least this fast.")).toHaveLength(
      2,
    );
    expect(all.textContent).toContain("p99: 99 of 100 did.");
  });

  it("leaves the short note out when every request was answered", () => {
    render(<ResponseTime values={values(10, 10)} sessions finished />);
    expect(text()).toContain("Answered100 %");
    expect(text()).not.toContain("The percentiles cover");
  });

  it.each([
    ["no request was answered", values(5, 0), true, "No request was answered"],
    ["the test sends no request", values(0, 0), true, "No requests in this test"],
    ["the agent is older", undefined, true, "Not measured by this agent"],
  ])("says why when %s", (_, given, sessions, want) => {
    render(<ResponseTime values={given} sessions={sessions} finished />);
    expect(text()).toContain(want);
    expect(text()).not.toContain("ms");
  });
});
