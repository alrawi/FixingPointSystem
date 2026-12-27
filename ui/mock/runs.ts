// SPDX-License-Identifier: GPL-3.0-only
//
// The run and metrics operations of the mock server. A run follows a fixed
// script on a clock that tests can control: pending, preparing, running for a
// set number of ticks, then completed. A stop request moves it through
// stopping to aborted, and a forced stop aborts it at once. Every metric value
// is a function of the tick number, so a test can compute the expected numbers.
// Sample timestamps derive from the tick number as well, never from the clock.

import type {
  Agent,
  MetricSample,
  MetricView,
  Run,
  RunReport,
  RunState,
  RunSummary,
  RunVerdict,
  ScenarioTotals,
  TestConfig,
} from "../src/api/client";
import type { StoredConfig } from "./fixtures";
import { evaluateCriteria, failureReason, realismResults } from "./reports";

/** One criterion of a stored configuration. */
type Criterion = NonNullable<TestConfig["criteria"]>[number];

/** Every how many attempted sessions one fails, unless the options say otherwise. */
const DEFAULT_FAILED_EVERY = 50;

/** The time of tick 0. Tick t carries the timestamp that lies t seconds later. */
export const MOCK_RUN_EPOCH_MS = Date.UTC(2026, 10, 1, 10, 0, 0);

/** The session rate of the whole mix once the ramp is over. */
const TOTAL_RATE = 100;
/** The number of ticks in which the rate ramps up. */
const RAMP_TICKS = 5;

/** A run that the mock holds. */
interface MockRole {
  agent: string;
  role: "clients" | "servers" | "both";
}

interface MockRun {
  id: string;
  configId: string;
  /** The tick in which the run was created. */
  createdTick: number;
  /** The key and the share of each application of the configuration. */
  apps: {
    key: string;
    scenario: string;
    /** The scenarios of the application in the mix, with their weights. */
    scenarios: { name: string; weight: number }[];
    rate: number;
    failedEvery: number;
  }[];
  /** The criteria of the configuration, in order. */
  criteria: Criterion[];
  /** The sides of each agent. */
  roles: MockRole[];
  /** The tick of a stop request and whether it was forced. */
  stop?: { tick: number; force: boolean };
  /** How many ticks the run lasts when nobody stops it. */
  duration: number;
}

export interface MockRunOptions {
  /** The clock in milliseconds. Tests pass a manual one. */
  now?: () => number;
  /** The length of one tick in milliseconds, one second as in the contract. */
  stepMs?: number;
  /** How many ticks a run keeps running when nobody stops it. */
  runTicks?: number;
  /**
   * Every how many attempted sessions one fails, for the run with the given ordinal (1 for the
   * first run of the server) of the given configuration. 0 means that no session fails. The
   * default is 50, which is a failed ratio of 2 percent.
   */
  failedEvery?: (ordinal: number, configId: string) => number;
  /**
   * When true, a finished run whose criteria fail ends in `failed` with the reason of the
   * controller, and not in `completed`. Off by default, so scripts that expect `completed` hold.
   */
  verdictStates?: boolean;
  /** When true, a run names no role and counts no server side, as before REST 0.15.0. */
  beforeCon42?: boolean;
  /**
   * The warm up in ticks that a finished run leaves out of its summary, as the controller does from
   * REST 0.19.0. None by default.
   */
  warmupExcludedS?: number;
  /** The captures that the report of every run names, from REST 0.20.0. None by default. */
  captures?: NonNullable<RunReport["captures"]>;
}

/** The values of one application at a tick, keyed by the names of the metric catalog. */
export function applicationValues(
  app: { rate: number; failedEvery?: number },
  tick: number,
): Record<string, number> {
  let attempted = 0;
  for (let s = 1; s <= tick; s += 1) attempted += rateAt(app.rate, s);
  const rate = rateAt(app.rate, tick);
  const concurrent = Math.round(rate / 2);
  const failedEvery = app.failedEvery ?? DEFAULT_FAILED_EVERY;
  const failed = failedEvery === 0 ? 0 : Math.floor(attempted / failedEvery);
  const p50 = 12_000 + 100 * (tick % 5) + 10 * app.rate;
  const duration50 = 3 * p50;
  return {
    "sessions.attempted": attempted,
    "sessions.succeeded": attempted - failed - concurrent,
    "sessions.failed": failed,
    "sessions.concurrent": concurrent,
    "sessions.duration.p50": duration50,
    "sessions.duration.p90": 2 * duration50,
    "sessions.duration.p99": 4 * duration50,
    // Two requests a session, and every answered one in three, five, and ten milliseconds or so.
    "transactions.attempted": 2 * attempted,
    "transactions.succeeded": 2 * (attempted - failed - concurrent),
    "sessions.response_time.p50": p50 / 4,
    "sessions.response_time.p90": p50 / 2,
    "sessions.response_time.p99": p50,
    "bytes.tx": attempted * 2048,
    "bytes.rx": attempted * 8192,
    // The controller derives the rates from two snapshots, so the first tick has none.
    ...(tick > 1 ? { "sessions.rate": rate, "throughput.bps": rate * 8 * 4096 } : {}),
  };
}

/**
 * The samples of one application at a tick of a run that lasts `duration` ticks. The tick after
 * the last one is the drain: the counters stay, and the rates of the last interval are 0.
 */
function sampleValues(
  app: MockRun["apps"][number],
  tick: number,
  duration: number,
): Record<string, number> {
  const values = applicationValues(app, Math.min(tick, duration));
  if (tick > duration) Object.assign(values, { "sessions.rate": 0, "throughput.bps": 0 });
  return values;
}

function rateAt(rate: number, tick: number): number {
  return Math.round((rate * Math.min(tick, RAMP_TICKS)) / RAMP_TICKS);
}

/** The timestamp of a tick. */
export function tickTime(tick: number): string {
  return new Date(MOCK_RUN_EPOCH_MS + tick * 1000).toISOString();
}

/**
 * The load mean of the session rate of one application up to a tick: the growth since the first
 * tick, one second apart, as the controller derives it.
 */
function meanRateAt(app: MockRun["apps"][number], tick: number): number {
  const attempted = (at: number) => applicationValues(app, at)["sessions.attempted"] ?? 0;
  return (attempted(tick) - attempted(1)) / (tick - 1);
}

/** The sum of the application values that the run summary reports. */
function summaryAt(apps: MockRun["apps"], tick: number): RunSummary {
  const sum = (name: string) =>
    apps.reduce((total, app) => total + (applicationValues(app, tick)[name] ?? 0), 0);
  // A percentile of the whole run is a merge, for which the mock takes the slowest application.
  const highest = (name: string) =>
    Math.max(...apps.map((app) => applicationValues(app, tick)[name] ?? 0));
  const mean = tick > 1 ? apps.reduce((total, app) => total + meanRateAt(app, tick), 0) : 0;
  return {
    sessions_attempted: sum("sessions.attempted"),
    sessions_succeeded: sum("sessions.succeeded"),
    sessions_failed: sum("sessions.failed"),
    bytes_tx: sum("bytes.tx"),
    bytes_rx: sum("bytes.rx"),
    ...(tick > 1
      ? {
          // The samples of the mock take 4096 bytes for each new session.
          throughput_bps: 8 * 4096 * mean,
          sessions_per_second: mean,
        }
      : {}),
    concurrent_sessions: sum("sessions.concurrent"),
    transactions_attempted: sum("transactions.attempted"),
    transactions_succeeded: sum("transactions.succeeded"),
    response_time_p50_us: highest("sessions.response_time.p50"),
    response_time_p90_us: highest("sessions.response_time.p90"),
    response_time_p99_us: highest("sessions.response_time.p99"),
  };
}

/** The summary without the sessions and bytes of the first `ticks` ticks. */
function withoutWarmup(summary: RunSummary, apps: MockRun["apps"], ticks: number): RunSummary {
  const first = summaryAt(apps, ticks);
  const out = { ...summary };
  for (const key of [
    "sessions_attempted",
    "sessions_succeeded",
    "sessions_failed",
    "bytes_tx",
    "bytes_rx",
  ] as const) {
    out[key] = (summary[key] ?? 0) - (first[key] ?? 0);
  }
  return out;
}

/** The scenario name of a reference such as `http1/web_get`, which is `web_get`. */
function scenarioName(ref: string): string {
  return ref.includes("/") ? ref.slice(ref.indexOf("/") + 1) : ref;
}

/**
 * The counts of each scenario at a tick, ordered by application and then by scenario name. The
 * values of an application divide among its scenarios by their weights in whole numbers, and the
 * last scenario of the application takes the remainder, so the sum over all scenarios equals the
 * run summary. A run at tick 0 has recorded no counter and so has no scenario.
 */
export function scenarioTotalsAt(apps: MockRun["apps"], tick: number): ScenarioTotals[] {
  if (tick <= 0) return [];
  const totals: ScenarioTotals[] = [];
  for (const app of apps) {
    const values = applicationValues(app, tick);
    const scenarios = [...app.scenarios].sort((a, b) => a.name.localeCompare(b.name));
    const weight = scenarios.reduce((sum, entry) => sum + entry.weight, 0);
    const given = { attempted: 0, succeeded: 0, failed: 0, tx: 0, rx: 0 };
    scenarios.forEach((entry, index) => {
      const last = index === scenarios.length - 1;
      const share = (value: number | undefined, taken: number) =>
        last ? (value ?? 0) - taken : Math.floor(((value ?? 0) * entry.weight) / weight);
      const counts = {
        attempted: share(values["sessions.attempted"], given.attempted),
        succeeded: share(values["sessions.succeeded"], given.succeeded),
        failed: share(values["sessions.failed"], given.failed),
        tx: share(values["bytes.tx"], given.tx),
        rx: share(values["bytes.rx"], given.rx),
      };
      given.attempted += counts.attempted;
      given.succeeded += counts.succeeded;
      given.failed += counts.failed;
      given.tx += counts.tx;
      given.rx += counts.rx;
      totals.push({
        application: app.key,
        scenario: entry.name,
        sessions_attempted: counts.attempted,
        sessions_succeeded: counts.succeeded,
        sessions_failed: counts.failed,
        bytes_tx: counts.tx,
        bytes_rx: counts.rx,
      });
    });
  }
  return totals;
}

/**
 * The sides that each agent of a configuration runs, ordered by agent id. A location without an
 * agent counts as the agent of the examples.
 */
function rolesOf(config: StoredConfig): MockRole[] {
  const { ports, host_pools: pools } = config.body.network as {
    ports: { name: string; location: string }[];
    host_pools: { port: string; role: string }[];
  };
  const agentsOf = (side: "client" | "server") =>
    pools
      .filter((pool) => pool.role === side)
      .map((pool) => ports.find((port) => port.name === pool.port)?.location ?? "")
      .map((location) => (location.includes("/") ? location.split("/")[0] : undefined))
      .map((agent) => (agent === undefined || agent === "*" ? "agent-local" : agent));
  const clients = new Set(agentsOf("client"));
  const servers = new Set(agentsOf("server"));
  return [...new Set([...clients, ...servers])].sort().map((agent) => ({
    agent,
    role: !servers.has(agent) ? "clients" : !clients.has(agent) ? "servers" : "both",
  }));
}

/** The runs of one mock server. */
export class MockRuns {
  private readonly runs: MockRun[] = [];
  private readonly now: () => number;
  readonly stepMs: number;
  private readonly runTicks: number;
  private readonly origin: number;
  private readonly failedEvery: (ordinal: number, configId: string) => number;
  private readonly verdictStates: boolean;
  private readonly beforeCon42: boolean;
  private readonly warmupExcludedS: number;
  private readonly captures: RunReport["captures"];

  constructor(options: MockRunOptions = {}) {
    this.now = options.now ?? (() => Date.now());
    this.stepMs = options.stepMs ?? 1000;
    this.runTicks = options.runTicks ?? 30;
    this.failedEvery = options.failedEvery ?? (() => DEFAULT_FAILED_EVERY);
    this.verdictStates = options.verdictStates ?? false;
    this.beforeCon42 = options.beforeCon42 ?? false;
    this.warmupExcludedS = options.warmupExcludedS ?? 0;
    this.captures = options.captures;
    this.origin = this.now();
  }

  /** The number of whole ticks since the server started. */
  private clockTick(): number {
    return Math.floor((this.now() - this.origin) / this.stepMs);
  }

  /** Creates a run for a stored configuration. */
  create(config: StoredConfig, moduleOf: (scenario: string) => string): Run {
    const roles = rolesOf(config);
    const mix = config.body.profile.mix;
    const total = mix.reduce((sum, entry) => sum + entry.weight, 0);
    const byModule = new Map<
      string,
      { scenario: string; weight: number; scenarios: { name: string; weight: number }[] }
    >();
    for (const entry of mix) {
      const key = moduleOf(entry.scenario);
      const known = byModule.get(key);
      const name = scenarioName(entry.scenario);
      const scenarios = known?.scenarios ?? [];
      const same = scenarios.find((candidate) => candidate.name === name);
      if (same === undefined) scenarios.push({ name, weight: entry.weight });
      else same.weight += entry.weight;
      byModule.set(key, {
        scenario: entry.scenario,
        weight: (known?.weight ?? 0) + entry.weight,
        scenarios,
      });
    }
    const failedEvery = this.failedEvery(this.runs.length + 1, config.id);
    const apps = [...byModule.entries()]
      .sort(([a], [b]) => a.localeCompare(b))
      .map(([key, value]) => ({
        key,
        scenario: value.scenario,
        scenarios: value.scenarios,
        rate: Math.max(1, Math.round((TOTAL_RATE * value.weight) / total)),
        failedEvery,
      }));
    const run: MockRun = {
      id: `run_mock${String(this.runs.length + 1).padStart(4, "0")}`,
      configId: config.id,
      createdTick: this.clockTick(),
      apps,
      criteria: config.body.criteria ?? [],
      roles,
      duration: this.runTicks,
    };
    this.runs.push(run);
    return this.view(run);
  }

  find(id: string): MockRun | undefined {
    return this.runs.find((run) => run.id === id);
  }

  /** The run state and the newest tick that has samples, from the script. */
  private status(run: MockRun): { state: RunState; lastTick: number } {
    const elapsed = this.clockTick() - run.createdTick;
    // Tick 1 is the first second of traffic, which starts after pending and preparing.
    const traffic = Math.max(0, elapsed - 1);
    // One more tick after the load holds the drain.
    let lastTick = Math.min(traffic, run.duration + 1);
    let state: RunState = elapsed < 1 ? "pending" : elapsed < 2 ? "preparing" : "running";
    if (traffic > run.duration) state = "completed";
    if (run.stop) {
      const stopTraffic = Math.max(0, run.stop.tick - run.createdTick - 1);
      if (stopTraffic < run.duration) {
        const stoppedAt = this.clockTick() - run.stop.tick;
        if (run.stop.force || stoppedAt >= 1) {
          state = "aborted";
          lastTick = Math.min(lastTick, stopTraffic + (run.stop.force ? 0 : 1));
        } else {
          state = "stopping";
          lastTick = Math.min(lastTick, stopTraffic);
        }
      }
    }
    return { state, lastTick };
  }

  /** The verdict of a finished run, or undefined while the run is active. */
  private verdict(
    run: MockRun,
    state: RunState,
    summary: RunSummary | undefined,
    scenarios: readonly ScenarioTotals[],
  ) {
    if (state !== "completed" && state !== "failed") return undefined;
    const criteria = evaluateCriteria(run.criteria, summary, scenarios);
    const passed = criteria.every((result) => result.passed !== false);
    const verdict: RunVerdict = { passed, criteria };
    return verdict;
  }

  /** The Run object of the contract. */
  view(run: MockRun): Run {
    const { state: scripted, lastTick } = this.status(run);
    const loadTick = Math.min(lastTick, run.duration);
    const summary = lastTick > 0 ? summaryAt(run.apps, loadTick) : undefined;
    const verdict = this.verdict(run, scripted, summary, scenarioTotalsAt(run.apps, loadTick));
    const failedVerdict =
      this.verdictStates && scripted === "completed" && verdict?.passed === false;
    const state: RunState = failedVerdict ? "failed" : scripted;
    const final = state === "completed" || state === "aborted" || state === "failed";
    const out: Run = {
      id: run.id,
      config_id: run.configId,
      state,
      phase: state === "running" ? "steady" : state,
      created_at: tickTime(-2),
      seed: 4711,
      engine_version: "0.1.0",
    };
    if (state === "running" || state === "stopping" || final) out.started_at = tickTime(0);
    if (final) out.ended_at = tickTime(loadTick);
    if (state === "aborted") out.reason = "stopped by request";
    if (failedVerdict) out.reason = failureReason(verdict.criteria ?? []);
    if (summary !== undefined) out.summary = summary;
    // REST 0.19.0. The counts of the servers below stay whole.
    if (final && summary !== undefined && this.warmupExcludedS > 0) {
      out.summary = withoutWarmup(summary, run.apps, this.warmupExcludedS);
      out.warmup_excluded_s = this.warmupExcludedS;
    }
    // REST 0.15.0 (CON-42). The sessions that failed never reached a server here.
    if (summary !== undefined && !this.beforeCon42) {
      out.summary = {
        ...out.summary,
        server_sessions_arrived: (summary.sessions_attempted ?? 0) - (summary.sessions_failed ?? 0),
        server_sessions_finished: summary.sessions_succeeded ?? 0,
      };
      out.agents = run.roles.map(({ agent, role }) => ({ agent, role, backend: "kernel" }));
    }
    return out;
  }

  /** The report of the contract: the run with its verdict once it ended, and the realism results. */
  report(run: MockRun): RunReport {
    const view = this.view(run);
    const { lastTick } = this.status(run);
    const scenarios = scenarioTotalsAt(run.apps, Math.min(lastTick, run.duration));
    const verdict = this.verdict(run, this.status(run).state, view.summary, scenarios);
    const final = view.state === "completed" || view.state === "failed";
    const failures = (view.summary?.sessions_failed ?? 0) > 0;
    return {
      run: verdict === undefined ? view : { ...view, verdict },
      scenarios,
      realism: final ? realismResults(failures) : [],
      ...(this.captures === undefined ? {} : { captures: this.captures }),
    };
  }

  list(state: string | null): Run[] {
    return [...this.runs]
      .reverse()
      .map((run) => this.view(run))
      .filter((run) => state === null || run.state === state);
  }

  /** Records a stop request. Returns the changed run, or undefined when the run already ended. */
  stop(run: MockRun, force: boolean): Run | undefined {
    const { state } = this.status(run);
    if (state === "completed" || state === "aborted" || state === "failed") return undefined;
    run.stop ??= { tick: this.clockTick(), force };
    return this.view(run);
  }

  /** The samples of a tick for the views that the mock fills. */
  samplesAt(run: MockRun, views: readonly MetricView[], tick: number): MetricSample[] {
    const samples: MetricSample[] = [];
    for (const view of views) {
      if (view !== "application" && view !== "scenario") continue;
      for (const app of run.apps) {
        samples.push({
          ts: tickTime(tick),
          view,
          key: view === "application" ? app.key : app.scenario,
          values: sampleValues(app, tick, run.duration),
        });
      }
    }
    return samples;
  }

  /** The samples of the newest tick, as the stream sends them. */
  latest(run: MockRun, views: readonly MetricView[]): MetricSample[] {
    const { lastTick } = this.status(run);
    return lastTick > 0 ? this.samplesAt(run, views, lastTick) : [];
  }

  /** The samples of every tick after `after` up to the newest, oldest first, as a stream owes them. */
  ticksSince(
    run: MockRun,
    views: readonly MetricView[],
    after: number,
  ): { tick: number; samples: MetricSample[] }[] {
    const { lastTick } = this.status(run);
    const ticks: { tick: number; samples: MetricSample[] }[] = [];
    for (let tick = after + 1; tick <= lastTick; tick += 1) {
      ticks.push({ tick, samples: this.samplesAt(run, views, tick) });
    }
    return ticks;
  }

  /** The number of the newest tick that has samples, 0 before the first. */
  newestTick(run: MockRun): number {
    return this.status(run).lastTick;
  }

  /** The samples from a time on, one per tick, as getRunMetrics answers. */
  series(run: MockRun, view: MetricView, from: string | null): MetricSample[] {
    const { lastTick } = this.status(run);
    const start = from === null ? 0 : Date.parse(from);
    const samples: MetricSample[] = [];
    for (let tick = 1; tick <= lastTick; tick += 1) {
      if (MOCK_RUN_EPOCH_MS + tick * 1000 < start) continue;
      samples.push(...this.samplesAt(run, [view], tick));
    }
    return samples;
  }

  /** The state of a run for the end event of the stream. */
  stateOf(run: MockRun): { state: RunState; final: boolean } {
    const { state } = this.view(run);
    return { state, final: state === "completed" || state === "aborted" || state === "failed" };
  }
}

/** The agents that a start request may name. */
export function unknownAgents(requested: string[], known: Agent[]): string[] {
  return requested.filter((id) => !known.some((agent) => agent.id === id));
}
