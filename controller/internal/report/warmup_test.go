// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

func labeled(metric, side string, v float64) runs.Series {
	return runs.Series{Metric: metric, Labels: map[string]string{"application": "http1", "scenario": "web_get", "side": side}, Value: v}
}

func warmedRun(series ...runs.Series) runs.Run {
	return runs.Run{
		ID: "run_1", State: runs.Failed, Agents: []string{"a"}, Series: series, WarmupExcludedS: 5,
		Verdict: &runs.Verdict{Criteria: []runs.CriterionResult{{Criterion: crit(runs.MetricSessionsFailedRatio, "==", 0)}}},
	}
}

func TestWarmupRatioNeedsAStartedSession(t *testing.T) {
	e := newEvaluator(t)
	for _, tc := range []struct {
		name              string
		attempted, failed float64
		status            Status
		noValue           bool
		ratio             float64
	}{
		{"nothing started", 0, 0, Fail, true, -1},
		{"only open sessions failed", 0, 4, Fail, true, 1},
		{"more failed than started", 2, 4, Fail, false, 1},
		{"all good", 10, 0, Pass, false, 0},
	} {
		t.Run(tc.name, func(t *testing.T) {
			run := warmedRun(labeled(runs.MetricSessionsAttempted, "client", tc.attempted),
				labeled(runs.MetricSessionsFailed, "client", tc.failed))
			rep := e.BuildSeries(run, nil)
			res := rep.Evaluation.Results[0]
			if res.Status != tc.status || res.NoValue != tc.noValue {
				t.Fatalf("result %+v", res)
			}
			if tc.noValue && res.Reason != "no session started after the warm up" {
				t.Errorf("reason %q", res.Reason)
			}
			if got, ok := rep.Totals[runs.MetricSessionsFailedRatio]; tc.ratio < 0 && ok && got != 0 || tc.ratio >= 0 && got != tc.ratio {
				t.Errorf("ratio %v %v, want %v", got, ok, tc.ratio)
			}
		})
	}
}

func TestWarmupAnsweredShareIsAtMostWhole(t *testing.T) {
	run := warmedRun(labeled(runs.MetricTransactionsAttempted, "client", 9), labeled(runs.MetricTransactionsSucceeded, "client", 10))
	if got := newEvaluator(t).BuildSeries(run, nil).Totals[runs.MetricTransactionsSucceeded]; got != 9 {
		t.Fatalf("answered %v of 9", got)
	}
}

// The arrival compares whole counts, so a server that saw the warm up sessions
// is not taken to have lost any.
func TestWarmupArrivalStaysWhole(t *testing.T) {
	run := warmedRun(labeled(runs.MetricSessionsAttempted, "client", 20), labeled(runs.MetricSessionsAttempted, "server", 20))
	run.Verdict = nil
	run.WarmupBase = []runs.Series{labeled(runs.MetricSessionsAttempted, "client", 7), labeled(runs.MetricSessionsAttempted, "server", 3)}
	run.AgentPlans = []runs.AgentPlan{{Agent: "a", Role: "clients", Split: true}, {Agent: "b", Role: "servers", Split: true}}
	rep := newEvaluator(t).BuildSeries(run, nil)
	if a := rep.Arrival; a == nil || a.Started != 27 || a.Arrived != 23 {
		t.Fatalf("arrival %+v", a)
	}
	s := rep.API().Run.Summary
	if *s.ServerSessionsArrived != 23 || *s.SessionsAttempted != 20 {
		t.Fatalf("summary arrived %d, attempted %d", *s.ServerSessionsArrived, *s.SessionsAttempted)
	}
}

// A run that ended before its warm up fails in the report as in the run.
func TestWarmupMissedFailsTheReport(t *testing.T) {
	run := warmedRun(labeled(runs.MetricSessionsAttempted, "client", 10), labeled(runs.MetricSessionsFailed, "client", 0))
	run.WarmupExcludedS, run.WarmupMissed = 0, true
	rep := newEvaluator(t).BuildSeries(run, nil)
	if rep.Passed || rep.Run.Verdict.Passed {
		t.Fatalf("passed: %+v", rep.Run.Verdict)
	}
}

func TestWarmupNote(t *testing.T) {
	for seconds, want := range map[float64]string{
		0:     "",
		5:     "The first 5 s were warm up and do not count.",
		5.537: "The first 5.5 s were warm up and do not count.",
	} {
		if got := WarmupNote(seconds); got != want {
			t.Errorf("%v: %q", seconds, got)
		}
	}
}
