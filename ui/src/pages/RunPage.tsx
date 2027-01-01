// SPDX-License-Identifier: GPL-3.0-only

import { useQueryClient } from "@tanstack/react-query";
import "../runs/runs.css";
import { useEffect, useState } from "react";
import { Link, useParams } from "react-router";
import { ApiError, isFinalRunState, type Run, type RunState } from "../api/client";
import {
  formatBitsPerSecond,
  formatBytes,
  formatCount,
  formatDecimal,
  formatMicros,
  formatPercent,
  formatTimestamp,
} from "../runs/format";
import { LineChart } from "../runs/LineChart";
import { warmupEnd, warmupSentence } from "../runs/warmup";
import { RUN_VIEW, type MetricsStore, type Totals } from "../runs/metricsStore";
import { ResponseTime } from "../runs/ResponseTime";
import {
  formatMillis,
  NO_ANSWERS,
  NO_REQUESTS,
  NOT_MEASURED,
  responseOfSummary,
  responseState,
  SINCE_START,
} from "../runs/responseTime";
import { useRunMetrics, type FeedStatus } from "../runs/useRunMetrics";
import { useSignOutWhenUnauthorized } from "./modulesQuery";
import { runKey, useRun, useStopRun } from "./runsQuery";
import { FailureSamples } from "./FailureSamples";
import { StateBadge } from "./StateBadge";
import { useHeadingFocus } from "./useHeadingFocus";

/** The live view of one run. The run id keys the view, so a new id starts with an empty store. */
export function RunPage() {
  const { id = "" } = useParams();
  return <RunView key={id} id={id} />;
}

const FEED_TEXT: Record<FeedStatus, string> = {
  connecting: "Connecting to the metrics stream.",
  live: "Live. One sample arrives every second.",
  reconnecting: "The connection dropped. Reconnecting and filling the gap.",
  polling: "The controller has no metrics stream, so the view polls once per second.",
  ended: "The run ended and the metrics are complete.",
  failed: "The metrics are not available.",
};

/** The states in which a stop request still has an effect. */
function canStop(state: RunState): boolean {
  return state === "pending" || state === "preparing" || state === "running";
}

/** The states after which a run records nothing more. */
function isFinished(state: RunState): boolean {
  return state === "completed" || state === "failed" || state === "aborted";
}

function RunView({ id }: { id: string }) {
  const heading = useHeadingFocus<HTMLHeadingElement>();
  const queryClient = useQueryClient();
  const run = useRun(id);
  const unauthorized = useSignOutWhenUnauthorized(run.error);
  const metrics = useRunMetrics(id, run.data);
  const history = useStateHistory(run.data?.state);
  const { status } = metrics;

  // The end event may arrive before the next poll, so refresh the run at once.
  useEffect(() => {
    if (status === "ended") void queryClient.invalidateQueries({ queryKey: runKey(id) });
  }, [status, queryClient, id]);

  return (
    <>
      <h1 ref={heading} tabIndex={-1}>
        {`Run ${id}`}
      </h1>
      <p>
        <Link to="/runs">All runs</Link> |{" "}
        <Link to={`/runs/${encodeURIComponent(id)}/report`}>Report</Link>
      </p>
      {run.isPending && (
        <p role="status" aria-live="polite">
          Loading the run
        </p>
      )}
      {run.isError && !unauthorized && (
        <p role="alert" className="notice">
          {run.error instanceof ApiError && run.error.status === 404
            ? "No run has this id."
            : `The run could not be loaded. ${run.error.message}`}
        </p>
      )}
      {run.data && (
        <>
          <RunHeader run={run.data} history={history} />
          <Sides run={run.data} />
          <FailureSamples run={run.data} />
          <p role="status" aria-live="polite" className="feed-status">
            {FEED_TEXT[status]}
            {metrics.error !== undefined && ` ${metrics.error}`}
          </p>
          <Counters run={run.data} store={metrics.store} />
          <ResponseSection run={run.data} store={metrics.store} />
          <Charts run={run.data} store={metrics.store} />
        </>
      )}
    </>
  );
}

/** The states that the view saw, oldest first. The API has no transition log, so the view keeps its own. */
function useStateHistory(state: RunState | undefined): RunState[] {
  const [history, setHistory] = useState<RunState[]>([]);
  // Derived from the polled state during render, guarded so it settles after one pass.
  if (state !== undefined && history[history.length - 1] !== state) {
    setHistory([...history, state]);
  }
  return history;
}

function RunHeader({ run, history }: { run: Run; history: RunState[] }) {
  const stop = useStopRun(run.id);
  const [force, setForce] = useState(false);
  return (
    <section aria-labelledby="state-heading">
      <h2 id="state-heading">State</h2>
      <p>
        <StateBadge state={run.state} />
        {run.degraded === true && (
          <span className="notice">
            {" "}
            An agent failed during the run, so the results are degraded.
          </span>
        )}
      </p>
      {run.reason !== undefined && (
        <p role="status">
          <strong>Reason:</strong> {run.reason}
        </p>
      )}
      <ol aria-label="State transitions" className="transitions">
        {history.map((state, index) => (
          <li key={`${String(index)}-${state}`}>
            {state}
            {index === history.length - 1 && !isFinalRunState(state) ? " (current)" : ""}
            {index === history.length - 1 && isFinalRunState(state) ? " (final)" : ""}
          </li>
        ))}
      </ol>
      <dl className="facts">
        <dt>Configuration</dt>
        <dd>
          <Link to={`/configs/${encodeURIComponent(run.config_id)}`}>{run.config_id}</Link>
        </dd>
        <dt>Created (UTC)</dt>
        <dd>{formatTimestamp(run.created_at)}</dd>
        {run.started_at !== undefined && (
          <>
            <dt>Started (UTC)</dt>
            <dd>{formatTimestamp(run.started_at)}</dd>
          </>
        )}
        {run.ended_at !== undefined && (
          <>
            <dt>Ended (UTC)</dt>
            <dd>{formatTimestamp(run.ended_at)}</dd>
          </>
        )}
      </dl>
      {canStop(run.state) && (
        <div className="editor-actions">
          <button
            type="button"
            disabled={stop.isPending}
            onClick={() => {
              stop.mutate(force);
            }}
          >
            Stop run
          </button>
          <label>
            <input
              type="checkbox"
              checked={force}
              onChange={(event) => {
                setForce(event.target.checked);
              }}
            />{" "}
            Force: abort at once and skip ramp down
          </label>
        </div>
      )}
      {run.state === "stopping" && (
        <p role="status" aria-live="polite">
          The run is stopping.
        </p>
      )}
      {stop.isError && (
        <p role="alert" className="notice">
          The run was not stopped. {stop.error instanceof ApiError ? stop.error.message : ""}
        </p>
      )}
    </section>
  );
}

/**
 * The role of each agent, and for clients and servers on different agents how many sessions
 * arrived. A controller older than 0.15.0 sends neither, and then this shows nothing.
 */
function Sides({ run }: { run: Run }) {
  const agents = (run.agents ?? []).filter((agent) => agent.role !== undefined);
  // A role of one side only on each: an agent with both sides keeps its sessions to itself.
  const split =
    agents.some((agent) => agent.role === "clients") &&
    agents.some((agent) => agent.role === "servers");
  const {
    sessions_attempted: attempted,
    server_sessions_arrived: arrived,
    server_sessions_finished: finished,
  } = run.summary ?? {};
  if (agents.length === 0) return null;
  return (
    <section aria-labelledby="agents-heading">
      <h2 id="agents-heading">Agents</h2>
      <ul aria-label="Agents">
        {agents.map(({ agent, role }) => (
          <li key={agent}>
            {agent}: {role}
          </li>
        ))}
      </ul>
      {split && attempted !== undefined && arrived !== undefined && finished !== undefined && (
        <p>
          {warmupSentence(run) === undefined
            ? `Arrived at the servers: ${formatCount(arrived)} of ${formatCount(attempted)} sessions, ${formatCount(finished)} finished`
            : // The servers count the whole run, so the two are not compared.
              `Arrived at the servers: ${formatCount(arrived)} sessions, ${formatCount(finished)} finished, warm up included`}
        </p>
      )}
    </section>
  );
}

/** The totals of the newest tick, or the summary of the run until the first sample arrives. */
function currentTotals(run: Run, store: MetricsStore): Partial<Totals> {
  const latest = store.latest();
  const summary = run.summary;
  // The samples hold the whole run, so a finished run that left its warm up out shows its summary.
  const whole = warmupSentence(run) === undefined;
  // The last sample of a finished run is from the drain, where the rates are 0, so a finished run
  // shows the means of the summary.
  if (latest !== undefined && isFinished(run.state) && whole) {
    return {
      ...latest,
      rate: summary?.sessions_per_second,
      throughputBps: summary?.throughput_bps,
    };
  }
  if (latest !== undefined && (whole || !isFinished(run.state))) return latest;
  if (summary === undefined) return {};
  return {
    attempted: summary.sessions_attempted,
    succeeded: summary.sessions_succeeded,
    failed: summary.sessions_failed,
    rate: summary.sessions_per_second,
    concurrent: summary.concurrent_sessions,
    throughputBps: summary.throughput_bps,
    bytesTx: summary.bytes_tx,
    bytesRx: summary.bytes_rx,
  };
}

function Counters({ run, store }: { run: Run; store: MetricsStore }) {
  const totals = currentTotals(run, store);
  const ratio =
    totals.attempted !== undefined && totals.failed !== undefined && totals.attempted > 0
      ? totals.failed / totals.attempted
      : undefined;
  const items: [string, string][] = [
    ["Sessions attempted", formatCount(totals.attempted)],
    ["Sessions succeeded", formatCount(totals.succeeded)],
    ["Sessions failed", formatCount(totals.failed)],
    ["Failed ratio", formatPercent(ratio)],
    ["Sessions per second", formatDecimal(totals.rate)],
    ["Concurrent sessions", formatCount(totals.concurrent)],
    ["Throughput", formatBitsPerSecond(totals.throughputBps)],
    ["Bytes sent", formatBytes(totals.bytesTx)],
    ["Bytes received", formatBytes(totals.bytesRx)],
  ];
  return (
    <section aria-labelledby="counters-heading">
      <h2 id="counters-heading">Counters</h2>
      {warmupSentence(run) !== undefined && <p>{warmupSentence(run)}</p>}
      <dl className="counters">
        {items.map(([label, value]) => (
          <div key={label} className="counter">
            <dt>{label}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </section>
  );
}

/** The response time: the samples while the run is active, its summary once it ended. */
function ResponseSection({ run, store }: { run: Run; store: MetricsStore }) {
  const finished = isFinished(run.state);
  const summary = finished ? responseOfSummary(run.summary) : undefined;
  const sessions = (currentTotals(run, store).attempted ?? 0) > 0;
  return (
    <ResponseTime
      values={summary ?? store.response()}
      sessions={sessions}
      finished={finished}
      applications={store.keys().length}
    />
  );
}

function Charts({ run, store }: { run: Run; store: MetricsStore }) {
  const finished = isFinished(run.state);
  const sentence = warmupSentence(run);
  const mark = warmupEnd(run);
  const [chosen, setChosen] = useState("");
  const keys = store.keys();
  const key = keys.includes(chosen) ? chosen : (keys[0] ?? "");
  const latency = (prefix: string) =>
    (["p50", "p90", "p99"] as const).map((stat) => ({
      id: `${prefix}.${stat}`,
      label: stat,
      points: store.of(key, `${prefix}.${stat}`),
    }));
  const latencyTitle = (title: string) => (key === "" ? title : `${title}, ${key}`);
  const empty = finished || store.size > 0 ? "none" : "waiting";
  // Why the application has no response time, when it has none.
  const why = responseState(
    store.response(key),
    store.of(key, "sessions.attempted").length > 0,
    finished,
  );
  const noResponse =
    why === NOT_MEASURED
      ? "not_measured"
      : why === NO_REQUESTS
        ? "no_requests"
        : why === NO_ANSWERS
          ? "no_answers"
          : empty;
  return (
    <section aria-labelledby="charts-heading">
      <h2 id="charts-heading">Charts</h2>
      <p className="hint">{`Samples of the ${RUN_VIEW} view, client side. Counters and rates add up over applications. Latencies belong to one application.`}</p>
      {sentence !== undefined && (
        <p className="hint">{`${sentence} The charts show the whole run.`}</p>
      )}
      {keys.length > 1 && (
        <div className="field">
          <label htmlFor="latency-app">Application for the latency charts</label>
          <select
            id="latency-app"
            value={key}
            onChange={(event) => {
              setChosen(event.target.value);
            }}
          >
            {keys.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </div>
      )}
      <div className="charts">
        <LineChart
          mark={mark}
          title={latencyTitle("Session duration")}
          note={SINCE_START}
          series={latency("sessions.duration")}
          format={formatMicros}
          empty={empty}
        />
        <LineChart
          mark={mark}
          title="Sessions per second"
          series={[{ id: "rate", label: "rate", points: store.total("sessions.rate") }]}
          format={formatDecimal}
          empty={empty}
        />
        <LineChart
          mark={mark}
          title="Concurrent sessions"
          series={[{ id: "concurrent", label: "open", points: store.total("sessions.concurrent") }]}
          format={formatCount}
          empty={empty}
        />
        <LineChart
          mark={mark}
          title="Throughput"
          series={[{ id: "bps", label: "payload", points: store.total("throughput.bps") }]}
          format={formatBitsPerSecond}
          empty={empty}
        />
        <LineChart
          mark={mark}
          title={latencyTitle("Response time")}
          note={SINCE_START}
          series={latency("sessions.response_time")}
          format={formatMillis}
          empty={noResponse}
        />
      </div>
    </section>
  );
}
