// SPDX-License-Identifier: GPL-3.0-only

import {
  answeredShare,
  formatMillis,
  PARTIAL_NOTE,
  RESPONSE_RULE,
  responseState,
  type ResponseValues,
} from "./responseTime";

export interface ResponseTimeProps {
  /** Undefined while the run has reported none. */
  values: ResponseValues | undefined;
  /** Whether the run counted any session. */
  sessions: boolean;
  finished: boolean;
}

/** The percentiles of the response time and the answered share of a run. */
export function ResponseTime({ values, sessions, finished }: ResponseTimeProps) {
  const state = responseState(values, sessions, finished);
  const answered = answeredShare(values);
  const partial =
    values?.succeeded !== undefined && values.succeeded < (values.attempted ?? 0) && !state;
  const items: [string, string][] =
    state === undefined && values !== undefined
      ? [
          ["p50", formatMillis(values.p50)],
          ["p90", formatMillis(values.p90)],
          ["p99", formatMillis(values.p99)],
        ]
      : [];
  if (answered !== undefined) items.push(["Answered", answered]);
  return (
    <section aria-labelledby="response-heading">
      <h2 id="response-heading">Response time</h2>
      {state !== undefined && <p>{state}</p>}
      {state === undefined && values === undefined && (
        <p className="hint">
          {finished ? "This run recorded no response time." : "Waiting for the first sample."}
        </p>
      )}
      {items.length > 0 && (
        <dl className="counters">
          {items.map(([label, value]) => (
            <div key={label} className="counter">
              <dt>{label}</dt>
              <dd>{value}</dd>
            </div>
          ))}
        </dl>
      )}
      {partial && <p>{PARTIAL_NOTE}</p>}
      {state === undefined && values !== undefined && <p className="hint">{RESPONSE_RULE}</p>}
    </section>
  );
}
