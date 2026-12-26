// SPDX-License-Identifier: GPL-3.0-only

package runs_test

import (
	"strings"
	"testing"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

var drainSplitConfig = strings.Replace(splitConfig, "load:\n", "load:\n  drain_s: 300\n", 1)

func aborted(n uint64) *agentpb.CounterValue {
	v := sided("sessions.failed", "client", n)
	v.Labels["reason"] = "aborted"
	return v
}

// TestLongDrainOfASplitRun covers BUG-1007: with load.drain_s 300 the
// controller stops nothing while the clients still drain, however long that
// takes, the servers stop after the clients, and the reason of the run says
// how many failed sessions were still open and names the field.
func TestLongDrainOfASplitRun(t *testing.T) {
	if drainSplitConfig == splitConfig {
		t.Fatal("the configuration has no load block to extend")
	}
	for _, clocks := range []bool{true, false} {
		h := newHarness(t, func(c *runs.Config) {
			if clocks {
				c.Clocks = multiagent.HeartbeatClocks{Agents: c.Agents}
				c.StartLead = startLead
			}
			c.Store = memStore{"cfg-1": drainSplitConfig}
		})
		start := func(id string) *fakeagent.Agent {
			caps := fakeagent.DefaultCapabilities()
			caps.EngineApi = "0.2.11"
			a, err := fakeagent.Start(testContext(t), fakeagent.Options{ID: id, Dial: h.dial, Clock: h.clock, Capabilities: caps})
			if err != nil {
				t.Fatal(err)
			}
			t.Cleanup(a.Close)
			if clocks {
				waitFor(t, "the clock offset of "+id, func() bool {
					ag, err := h.mgr.Get(id)
					return err == nil && ag.HasClockOffset
				})
			}
			return a
		}
		a, b := start("agent-a"), start("agent-b")
		run := h.start(t, a, b)
		for _, f := range []*fakeagent.Agent{a, b} {
			var got time.Duration
			for _, c := range f.Commands() {
				if p := c.GetPrepare().GetPlan(); p != nil {
					got = p.GetDrainTimeout().AsDuration()
				}
			}
			if got != 300*time.Second {
				t.Fatalf("clocks=%t: %s prepared drain %v, want 300s", clocks, f.ID(), got)
			}
		}
		report(t, a, sided("sessions.attempted", "client", 12), aborted(12))
		report(t, b, sided("sessions.attempted", "server", 12))
		time.Sleep(50 * time.Millisecond)
		if len(stops(a))+len(stops(b)) != 0 {
			t.Fatalf("clocks=%t: stops %v %v while the clients drain", clocks, stops(a), stops(b))
		}
		if err := a.Finish(); err != nil {
			t.Fatal(err)
		}
		end := h.wait(t, run.ID)
		want := ". All 12 failed sessions were still running when the test ended. Give them more time with load.drain_s, now 300 s."
		if end.State != runs.Failed || !strings.HasSuffix(end.Reason, want) {
			t.Fatalf("clocks=%t: run %s reason %q, want the suffix %q", clocks, end.State, end.Reason, want)
		}
	}
}

// TestStopByRequestGetsNoDrainHint: the user ended those sessions, so more
// time after the load would not have saved them.
func TestStopByRequestGetsNoDrainHint(t *testing.T) {
	h := newHarness(t, nil)
	a := h.agent(t, "agent-a", nil)
	run := h.start(t, a)
	report(t, a, sided("sessions.attempted", "client", 12), aborted(12))
	if _, err := h.orch.Stop(run.ID, false); err != nil {
		t.Fatal(err)
	}
	end := h.wait(t, run.ID)
	if end.State != runs.Failed || strings.Contains(end.Reason, "drain_s") {
		t.Fatalf("run %s reason %q, want failed with no hint", end.State, end.Reason)
	}
}
