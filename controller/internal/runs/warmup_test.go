// SPDX-License-Identifier: GPL-3.0-only

package runs_test

import (
	"fmt"
	"maps"
	"slices"
	"strings"
	"sync"
	"testing"
	"time"

	"google.golang.org/protobuf/types/known/timestamppb"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// warmHarness is a harness whose test has a warm up of seconds, and which
// records the agents that got a baseline.
func warmHarness(t *testing.T, seconds float64, mutate func(*runs.Config)) (*harness, func() []string) {
	t.Helper()
	var mu sync.Mutex
	var marked []string
	h := newHarness(t, func(c *runs.Config) {
		if mutate != nil {
			mutate(c)
		}
		m, ok := c.Store.(memStore)
		if !ok {
			t.Fatal("the store is not a memStore")
		}
		cfg := strings.Replace(m["cfg-1"], "seed: 7", fmt.Sprintf("seed: 7, warmup_s: %v", seconds), 1)
		c.Store = memStore{"cfg-1": cfg}
		c.Baseline = func(agentID string, _ *agentpb.CounterSnapshot) {
			mu.Lock()
			defer mu.Unlock()
			marked = append(marked, agentID)
		}
	})
	return h, func() []string {
		mu.Lock()
		defer mu.Unlock()
		return slices.Sorted(slices.Values(marked))
	}
}

// timed is a fake agent whose snapshots carry a time after the start of its
// load.
type timed struct {
	*fakeagent.Agent
	start time.Time
	seq   uint64
}

func (a *timed) send(t *testing.T, seconds float64, counters ...*agentpb.CounterValue) {
	t.Helper()
	_, plan := a.State()
	a.seq++
	err := a.SendSnapshot(&agentpb.CounterSnapshot{
		PlanId: plan, Sequence: a.seq + 100, Phase: "steady", Aggregate: true, Counters: counters,
		Time: timestamppb.New(a.start.Add(time.Duration(seconds * float64(time.Second)))),
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := a.Heartbeat(testContext(t)); err != nil {
		t.Fatal(err)
	}
}

func (a *timed) sessions(t *testing.T, seconds float64, attempted, succeeded, failed uint64, more ...*agentpb.CounterValue) {
	t.Helper()
	a.send(t, seconds, append([]*agentpb.CounterValue{count("sessions.attempted", attempted),
		count("sessions.succeeded", succeeded), count("sessions.failed", failed)}, more...)...)
}

// single is an agent of a run on one agent. Its clock stands still, so the
// load starts at a known instant.
func (h *harness) single(t *testing.T, id string) *timed {
	t.Helper()
	clock := &fakeClock{now: h.clock.Now()}
	a, err := fakeagent.Start(testContext(t), fakeagent.Options{ID: id, Dial: h.dial, Clock: clock})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(a.Close)
	return &timed{Agent: a, start: clock.Now()}
}

func (h *harness) stopRun(t *testing.T, id string) runs.Run {
	t.Helper()
	if _, err := h.orch.Stop(id, false); err != nil {
		t.Fatal(err)
	}
	return h.wait(t, id)
}

func checkTotals(t *testing.T, run runs.Run, want map[string]float64) {
	t.Helper()
	for k, v := range want {
		if got := run.Totals[k]; got != v {
			t.Errorf("total %s = %v, want %v (reason %q)", k, got, v, run.Reason)
		}
	}
}

// Every session of the first five seconds fails, and none after.
func failThenPass(t *testing.T, a *timed) {
	t.Helper()
	a.sessions(t, 2, 40, 0, 40, count("bytes.tx", 4))
	a.sessions(t, 5.5, 100, 0, 100, count("bytes.tx", 10))
	a.sessions(t, 8, 300, 200, 100, count("bytes.tx", 30))
}

func TestWarmupIsLeftOutOfTheVerdict(t *testing.T) {
	h, marked := warmHarness(t, 5, nil)
	a := h.single(t, "agent-a")
	run := h.start(t, a.Agent)
	failThenPass(t, a)
	end := h.stopRun(t, run.ID)
	if end.State != runs.Completed || !end.Verdict.Passed {
		t.Fatalf("run ended %s: %q", end.State, end.Reason)
	}
	checkTotals(t, end, map[string]float64{"sessions.attempted": 200, "sessions.succeeded": 200, "sessions.failed": 0, "bytes.tx": 20, "sessions.failed_ratio": 0})
	// The real time, not the configured one.
	if end.WarmupExcludedS != 5.5 {
		t.Errorf("excluded %v s, want 5.5", end.WarmupExcludedS)
	}
	base := map[string]float64{}
	for _, s := range end.WarmupBase {
		base[s.Metric] = s.Value
	}
	if base["sessions.attempted"] != 100 || base["sessions.failed"] != 100 {
		t.Errorf("stored baseline %v", base)
	}
	for _, s := range end.Series {
		if s.Metric == "sessions.attempted" && s.Value != 200 {
			t.Errorf("series %+v", s)
		}
	}
	if got := marked(); !slices.Equal(got, []string{"agent-a"}) {
		t.Errorf("baselines of %v, want one of agent-a", got)
	}
}

func TestWholeRunFailsWithoutWarmup(t *testing.T) {
	h, marked := warmHarness(t, 0, nil)
	a := h.single(t, "agent-a")
	run := h.start(t, a.Agent)
	failThenPass(t, a)
	end := h.stopRun(t, run.ID)
	if end.State != runs.Failed || end.WarmupExcludedS != 0 || end.WarmupBase != nil || len(marked()) != 0 {
		t.Fatalf("run %s, excluded %v, baselines %v", end.State, end.WarmupExcludedS, marked())
	}
	checkTotals(t, end, map[string]float64{"sessions.attempted": 300, "sessions.failed": 100})
}

func TestStopBeforeTheWarmupEnds(t *testing.T) {
	h, _ := warmHarness(t, 5, nil)
	a := h.single(t, "agent-a")
	run := h.start(t, a.Agent)
	a.sessions(t, 2, 40, 40, 0)
	end := h.stopRun(t, run.ID)
	const want = "The test ended before the 5 s warm up was over, so nothing was measured."
	if end.State != runs.Failed || end.Reason != want || end.Verdict.Passed || !end.WarmupMissed {
		t.Fatalf("run %s, missed %v: %q", end.State, end.WarmupMissed, end.Reason)
	}
	if end.WarmupExcludedS != 0 {
		t.Errorf("excluded %v", end.WarmupExcludedS)
	}
	checkTotals(t, end, map[string]float64{"sessions.attempted": 40})
}

// sessions.not_started stays whole, so an agent that kept sessions from
// running in the warm up still fails the run.
func TestMemoryReasonSurvivesTheWarmup(t *testing.T) {
	h, _ := warmHarness(t, 5, nil)
	a := h.single(t, "agent-a")
	run := h.start(t, a.Agent)
	kept := []*agentpb.CounterValue{count("sessions.not_started", 7), count("sessions.accepts_refused", 3)}
	a.sessions(t, 5, 100, 100, 0, kept...)
	a.sessions(t, 8, 200, 200, 0, kept...)
	end := h.stopRun(t, run.ID)
	if end.State != runs.Failed || !strings.Contains(end.Reason, "kept 7 sessions") || !strings.Contains(end.Reason, "refused 3 connections") {
		t.Fatalf("run %s: %q", end.State, end.Reason)
	}
	checkTotals(t, end, map[string]float64{"sessions.not_started": 7, "sessions.accepts_refused": 3, "sessions.attempted": 100})
}

func TestCounterBelowItsBaselineCountsWhole(t *testing.T) {
	h, _ := warmHarness(t, 5, nil)
	a := h.single(t, "agent-a")
	run := h.start(t, a.Agent)
	a.sessions(t, 5, 100, 100, 0)
	a.sessions(t, 7, 30, 30, 0)
	a.sessions(t, 9, 150, 150, 0)
	end := h.stopRun(t, run.ID)
	checkTotals(t, end, map[string]float64{"sessions.attempted": 150, "sessions.succeeded": 150})
}

// Sessions that started in the warm up can fail after it.
func TestFailedRatioStaysBetweenZeroAndOne(t *testing.T) {
	for _, tc := range []struct {
		name             string
		attempted, ratio float64
		after            [3]uint64
	}{
		{"more failed than started", 10, 1, [3]uint64{110, 40, 70}},
		{"nothing started", 0, 1, [3]uint64{100, 40, 60}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			h, _ := warmHarness(t, 5, nil)
			a := h.single(t, "agent-a")
			run := h.start(t, a.Agent)
			a.sessions(t, 5, 100, 40, 0)
			a.sessions(t, 8, tc.after[0], tc.after[1], tc.after[2])
			end := h.stopRun(t, run.ID)
			checkTotals(t, end, map[string]float64{"sessions.attempted": tc.attempted, "sessions.failed_ratio": tc.ratio})
		})
	}
}

// Two agents give the totals and series of one agent that did the work of
// both.
func TestCoordinatedWarmupEqualsASingleAgent(t *testing.T) {
	h, _ := warmHarness(t, 5, nil)
	a := h.single(t, "agent-a")
	run := h.start(t, a.Agent)
	dns := func(n uint64) *agentpb.CounterValue {
		return &agentpb.CounterValue{Metric: "sessions.attempted", Labels: map[string]string{"scenario": "q", "side": "client"}, Value: &agentpb.CounterValue_Count{Count: n}}
	}
	a.send(t, 5, dns(20))
	a.send(t, 8, dns(220))
	one := h.stopRun(t, run.ID)

	const skew = 3 * time.Millisecond
	mh, marked := warmHarness(t, 5, func(c *runs.Config) {
		c.Clocks = multiHarnessClocks(c)
		c.StartLead = startLead
		c.Store = memStore{"cfg-1": strings.Replace(testConfig, "count: 4 }", "count: 12 }", 1)}
	})
	load := mh.clock.Now().Add(startLead)
	b := &timed{Agent: mh.skewed(t, "agent-b", skew), start: load.Add(skew)}
	c := &timed{Agent: mh.skewed(t, "agent-c", -skew), start: load.Add(-skew)}
	two := mh.start(t, b.Agent, c.Agent)
	for _, x := range []*timed{b, c} {
		x.send(t, 5, dns(10))
		x.send(t, 8, dns(110))
	}
	end := mh.stopRun(t, two.ID)
	if !maps.Equal(one.Totals, end.Totals) || fmt.Sprint(one.Series) != fmt.Sprint(end.Series) {
		t.Fatalf("one agent %v %v\ntwo agents %v %v", one.Totals, one.Series, end.Totals, end.Series)
	}
	checkTotals(t, end, map[string]float64{"sessions.attempted": 200})
	if end.WarmupExcludedS != 5 || !slices.Equal(marked(), []string{"agent-b", "agent-c"}) {
		t.Fatalf("excluded %v, baselines %v", end.WarmupExcludedS, marked())
	}
}

// An agent that failed before the warm up ended counts whole, with its open
// sessions as failed.
func TestFailedAgentWithoutABaselineCountsWhole(t *testing.T) {
	h, marked := warmHarness(t, 5, nil)
	a, b := h.single(t, "agent-a"), h.single(t, "agent-b")
	run := h.start(t, a.Agent, b.Agent)
	a.sessions(t, 5, 100, 100, 0)
	a.sessions(t, 8, 300, 300, 0)
	b.sessions(t, 2, 50, 20, 10)
	if err := b.Fail("worker panic"); err != nil {
		t.Fatal(err)
	}
	waitFor(t, "a degraded run", func() bool {
		r, _ := h.orch.Get(run.ID)
		return r.Degraded
	})
	end := h.stopRun(t, run.ID)
	checkTotals(t, end, map[string]float64{"sessions.attempted": 250, "sessions.succeeded": 220, "sessions.failed": 30})
	if got := marked(); !slices.Equal(got, []string{"agent-a"}) {
		t.Errorf("baselines %v", got)
	}
}
