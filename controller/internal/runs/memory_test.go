// SPDX-License-Identifier: GPL-3.0-only

package runs_test

import (
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

const advice = " Lower the load, use a computer with more memory, or raise the limit of the agent (--memory-limit)."

// memoryRun runs one test on agent-a and agent-b, sends the counters of each,
// lets them end, and returns the ended run.
func memoryRun(t *testing.T, clocks bool, a, b []*agentpb.CounterValue) runs.Run {
	t.Helper()
	h := newHarness(t, func(c *runs.Config) {
		if clocks {
			c.Clocks = multiagent.HeartbeatClocks{Agents: c.Agents}
			c.StartLead = startLead
		}
		c.Store = memStore{"cfg-1": splitConfig}
	})
	start := func(id string) *fakeagent.Agent {
		caps := fakeagent.DefaultCapabilities()
		caps.EngineApi = "0.2.11"
		f, err := fakeagent.Start(testContext(t), fakeagent.Options{ID: id, Dial: h.dial, Clock: h.clock, Capabilities: caps})
		if err != nil {
			t.Fatal(err)
		}
		t.Cleanup(f.Close)
		if clocks {
			waitFor(t, "the clock offset of "+id, func() bool {
				ag, err := h.mgr.Get(id)
				return err == nil && ag.HasClockOffset
			})
		}
		return f
	}
	fa, fb := start("agent-a"), start("agent-b")
	run := h.start(t, fa, fb)
	snapshot(t, fa, a...)
	snapshot(t, fb, b...)
	if err := fa.Finish(); err != nil {
		t.Fatal(err)
	}
	if clocks {
		return h.wait(t, run.ID)
	}
	if _, err := h.orch.Stop(run.ID, false); err != nil {
		t.Fatal(err)
	}
	return h.wait(t, run.ID)
}

func passing(side string) *agentpb.CounterValue { return sided("sessions.attempted", side, 100) }

// TestMemoryLimitFailsTheRun covers issue 760: a run whose load an agent did
// not make fails although its criteria pass, and the reason names the agent.
func TestMemoryLimitFailsTheRun(t *testing.T) {
	limit := func(n uint64) *agentpb.CounterValue {
		return labeled("sessions.failed", n, scenario("client", "reason", "resource_limit"))
	}
	cases := []struct {
		name string
		a, b []*agentpb.CounterValue
		want string
	}{
		{"not started", []*agentpb.CounterValue{passing("client"), sided("sessions.not_started", "client", 380)}, nil,
			"The agent agent-a kept 380 sessions of this test from starting, to stay inside its memory limit." + advice},
		{"one refused connection", []*agentpb.CounterValue{passing("client")},
			[]*agentpb.CounterValue{sided("sessions.accepts_refused", "server", 1)},
			"The agent agent-b refused 1 connection on the server side, to stay inside its memory limit." + advice},
		{"both agents", []*agentpb.CounterValue{passing("client"), sided("sessions.not_started", "client", 1)},
			[]*agentpb.CounterValue{sided("sessions.accepts_refused", "server", 5)},
			"The agent agent-a kept 1 session of this test from starting, to stay inside its memory limit. " +
				"The agent agent-b refused 5 connections on the server side, to stay inside its memory limit." + advice},
		{"refused connects", []*agentpb.CounterValue{
			sided("sessions.attempted", "client", 1000), limit(2), sided("sessions.not_started", "client", 3)}, nil,
			"The agent agent-a kept 5 sessions of this test from starting, to stay inside its memory limit." + advice},
	}
	for _, tc := range cases {
		for _, clocks := range []bool{false, true} {
			end := memoryRun(t, clocks, tc.a, tc.b)
			if end.State != runs.Failed || end.Verdict == nil || end.Verdict.Passed || end.Reason != tc.want {
				t.Errorf("%s, clocks=%t: %s %q, want failed %q", tc.name, clocks, end.State, end.Reason, tc.want)
			}
		}
	}
}

// TestMemoryReasonFollowsTheCriteria: failed criteria stay first.
func TestMemoryReasonFollowsTheCriteria(t *testing.T) {
	failed := labeled("sessions.failed", 90, scenario("client", "reason", "resource_limit"))
	end := memoryRun(t, false, []*agentpb.CounterValue{passing("client"), failed}, nil)
	want := "The agent agent-a kept 90 sessions of this test from starting, to stay inside its memory limit." + advice
	if end.State != runs.Failed || !strings.HasPrefix(end.Reason, "criteria failed: ") ||
		!strings.HasSuffix(end.Reason, ". "+want) || len(end.Verdict.Criteria) == 0 {
		t.Fatalf("%s %q", end.State, end.Reason)
	}
}

// TestNoMemoryCountersAndZeroPass: an older agent sends no series, a newer one
// sends 0, and a controller absorbs a metric and a reason that it does not
// know. None of them fails a run.
func TestNoMemoryCountersAndZeroPass(t *testing.T) {
	for name, a := range map[string][]*agentpb.CounterValue{
		"older agent": {passing("client")},
		"zero":        {passing("client"), sided("sessions.not_started", "client", 0), sided("sessions.accepts_refused", "server", 0)},
		"unknown": {passing("client"), count("sessions.from_a_newer_agent", 7),
			labeled("sessions.failed", 1, scenario("client", "reason", "from_a_newer_agent"))},
	} {
		end := memoryRun(t, false, a, nil)
		if end.State != runs.Completed || end.Reason != "" {
			t.Errorf("%s: %s %q, want completed", name, end.State, end.Reason)
		}
	}
}
