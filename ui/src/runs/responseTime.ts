// SPDX-License-Identifier: GPL-3.0-only
//
// The response time of a run in words: the percentiles of the answered
// requests, the answered share, or why there is nothing to show. The report of
// the controller and `fps` use the same words.

import type { Run } from "../api/client";

/** The counts and percentiles of the response time, in microseconds. */
export interface ResponseValues {
  attempted: number | undefined;
  succeeded: number | undefined;
  p50: number | undefined;
  p90: number | undefined;
  p99: number | undefined;
}

export const NOT_MEASURED = "Not measured by this agent";
export const NO_REQUESTS = "No requests in this test";
export const NO_REQUESTS_YET = "No requests yet";
export const NO_ANSWERS = "No request was answered";
export const PARTIAL_NOTE = "The percentiles cover the answered requests only.";
export const PERCENTILE_NOTE =
  "p50: half of the answers came at least this fast. p99: 99 of 100 did.";
export const RESPONSE_RULE =
  "Only answered requests count. A stalled device can hold back or drop requests " +
  "without raising these numbers, so check Answered too.";
export const SINCE_START = "Each point covers the run up to that moment.";

/** The values of the summary of a run, or undefined when it names none. */
export function responseOfSummary(summary: Run["summary"]): ResponseValues | undefined {
  const values = {
    attempted: summary?.transactions_attempted,
    succeeded: summary?.transactions_succeeded,
    p50: summary?.response_time_p50_us,
    p90: summary?.response_time_p90_us,
    p99: summary?.response_time_p99_us,
  };
  return Object.values(values).some((value) => value !== undefined) ? values : undefined;
}

/**
 * Why there are no percentiles, or undefined when there are some or when the run
 * has not said yet. `sessions` tells whether the run counted any session.
 */
export function responseState(
  values: ResponseValues | undefined,
  sessions: boolean,
  finished: boolean,
): string | undefined {
  if (values?.attempted === undefined) {
    const some = values?.p50 !== undefined;
    return sessions && !some ? NOT_MEASURED : undefined;
  }
  if (values.attempted === 0) return finished ? NO_REQUESTS : NO_REQUESTS_YET;
  return values.succeeded === 0 ? NO_ANSWERS : undefined;
}

/**
 * The share of the requests that were answered, with one decimal. It rounds
 * down, so that a run with a lost answer never reads as 100 %.
 */
export function answeredShare(values: ResponseValues | undefined): string | undefined {
  const { attempted, succeeded } = values ?? {};
  if (attempted === undefined || succeeded === undefined || attempted === 0) return undefined;
  const share = Math.floor((1000 * succeeded) / attempted) / 10;
  return share === 0 && succeeded > 0 ? "below 0.1 %" : `${String(share)} %`;
}

/** Microseconds as milliseconds with three significant digits, such as `12.3 ms`. */
export function formatMillis(us: number | undefined): string {
  if (us === undefined) return "-";
  const ms = new Intl.NumberFormat("en-US", {
    maximumSignificantDigits: 3,
    useGrouping: false,
  }).format(us / 1000);
  return `${ms} ms`;
}
