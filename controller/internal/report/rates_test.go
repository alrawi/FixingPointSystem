// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"testing"
	"time"

	"google.golang.org/protobuf/types/known/timestamppb"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// TestRateCriteriaAndSummaryUseTheLoadMean: after ten seconds at 100
// sessions per second and two of the drain, a criterion, the report summary,
// and the run totals hold 100, and a run with one snapshot has no rate.
func TestRateCriteriaAndSummaryUseTheLoadMean(t *testing.T) {
	e := newEvaluator(t)
	agg, err := metrics.New(metrics.Config{})
	if err != nil {
		t.Fatal(err)
	}
	labels := seriesLabels("http1", "web_get", "client")
	server := seriesLabels("http1", "web_get", "server")
	add := func(run string, seq int, n uint64, phase string) {
		agg.Add("agent-a", t0, &agentpb.CounterSnapshot{
			PlanId: run + "/agent-a", Sequence: uint64(seq), Aggregate: true, Phase: phase, //nolint:gosec // G115: a small test number
			Time:     timestamppb.New(t0.Add(time.Duration(seq) * time.Second)),
			Counters: []*agentpb.CounterValue{counter("sessions.attempted", n, labels), counter("sessions.attempted", n, server)},
		})
	}
	var n uint64
	for i := range 12 {
		phase := "steady"
		if i >= 10 {
			phase = ""
		}
		if i < 10 {
			n += 100
		}
		add("mean", i+1, n, phase)
	}
	add("short", 1, 100, "steady")
	NewAPI(e, fakeRuns{}, agg)

	criteria := []runs.Criterion{crit("sessions.rate", ">", 90)}
	o := runs.Outcome{RunID: "mean", Criteria: criteria, Agents: 1}
	v := e.RunEvaluator()(o)
	if c := v.Criteria[0]; !c.Passed || c.Observed != 100 {
		t.Errorf("criterion %+v", c)
	}
	if got := e.RunMeans()(o); got["sessions.rate"] != 100 {
		t.Errorf("run means %v", got)
	}
	series, err := agg.Series("mean")
	if err != nil {
		t.Fatal(err)
	}
	rep := e.BuildSeries(runs.Run{ID: "mean"}, series).API()
	if s := rep.Run.Summary; s.SessionsPerSecond == nil || *s.SessionsPerSecond != 100 {
		t.Errorf("summary %+v", s)
	}

	o = runs.Outcome{RunID: "short", Criteria: criteria, Agents: 1}
	v = e.RunEvaluator()(o)
	if c := v.Criteria[0]; c.Evaluated || c.Invalid {
		t.Errorf("one snapshot: %+v, want missing", c)
	}
	if got := e.RunMeans()(o); len(got) != 0 {
		t.Errorf("one snapshot: means %v", got)
	}
}
