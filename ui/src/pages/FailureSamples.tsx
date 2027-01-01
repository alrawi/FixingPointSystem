// SPDX-License-Identifier: GPL-3.0-only
import type { Run } from "../api/client";

/** The scenario, and the mix entry when another entry runs the same scenario. */
function entryName({ scenario, mix_entry: entry }: { scenario: string; mix_entry: string }) {
  return scenario.endsWith(`/${entry}`) ? scenario : `${scenario} (${entry})`;
}

/**
 * What the first failed sessions of a run saw (REST 0.22.0), or nothing when none failed. The
 * clients come first, because the servers often see only what follows from them.
 */
export function FailureSamples({ run }: { run: Run }) {
  const samples = (run.agents ?? [])
    .flatMap((agent) =>
      (agent.failure_samples ?? []).map((sample) => ({ ...sample, agent: agent.agent })),
    )
    .sort((a, b) => a.side.localeCompare(b.side) || b.count - a.count);
  if (samples.length === 0) return null;
  return (
    <section aria-labelledby="failures-heading">
      <h2 id="failures-heading">Why sessions failed</h2>
      <p>
        Each worker of an agent looked at the first 32 failures of its side. The counts divide those
        and are not the number of failed sessions.
      </p>
      <table aria-label="Why sessions failed">
        <thead>
          <tr>
            <th scope="col">Scenario</th>
            <th scope="col">Side</th>
            <th scope="col">Where</th>
            <th scope="col">What it saw</th>
            <th scope="col">Reason</th>
            <th scope="col">Count</th>
          </tr>
        </thead>
        <tbody>
          {samples.map((s) => (
            <tr key={[s.agent, s.mix_entry, s.flow, s.side, s.action, s.reason].join("#")}>
              <th scope="row">{entryName(s)}</th>
              <td>{s.side}</td>
              <td>
                flow {s.flow}, {s.action}
              </td>
              <td>{s.detail}</td>
              <td>{s.reason}</td>
              <td className="num">{s.count}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </section>
  );
}
