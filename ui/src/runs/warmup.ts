// SPDX-License-Identifier: GPL-3.0-only
//
// The warm up that a run left out of its verdict and its totals (REST 0.19.0).
// The words are those of the controller (controller/internal/report/warmup.go).

import type { Run } from "../api/client";

/** The sentence about the warm up, or undefined when the run left nothing out. */
export function warmupSentence(run: Run): string | undefined {
  const seconds = run.warmup_excluded_s ?? 0;
  if (seconds <= 0) return undefined;
  return `The first ${String(Math.round(seconds * 10) / 10)} s were warm up and do not count.`;
}

/** When the warm up of the run ended, as a time of the charts in milliseconds. */
export function warmupEnd(run: Run): number | undefined {
  const seconds = run.warmup_excluded_s ?? 0;
  if (seconds <= 0 || run.started_at === undefined) return undefined;
  return Date.parse(run.started_at) + seconds * 1000;
}
