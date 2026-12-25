// SPDX-License-Identifier: GPL-3.0-only

package runs_test

import (
	"slices"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

var splitConfig = strings.NewReplacer(
	"client0, location: eth1", "client0, location: agent-a/eth1",
	"server0, location: eth1", "server0, location: agent-b/eth1",
).Replace(testConfig)

// stopOrder records which agents handled a stop command, in order.
type stopOrder struct {
	mu  sync.Mutex
	ids []string
}

func (s *stopOrder) seen() []string {
	s.mu.Lock()
	defer s.mu.Unlock()
	return slices.Clone(s.ids)
}

// splitHarness starts a run with the clients on agent-a and the servers on
// agent-b, with or without the common start instant of the clock check.
func splitHarness(t *testing.T, clocks bool) (*harness, runs.Run, *fakeagent.Agent, *fakeagent.Agent, *stopOrder) {
	t.Helper()
	h := newHarness(t, func(c *runs.Config) {
		if clocks {
			c.Clocks = multiagent.HeartbeatClocks{Agents: c.Agents}
			c.StartLead = startLead
		}
		c.Store = memStore{"cfg-1": splitConfig}
	})
	order := &stopOrder{}
	start := func(id string) *fakeagent.Agent {
		caps := fakeagent.DefaultCapabilities()
		caps.EngineApi = "0.2.10"
		a, err := fakeagent.Start(testContext(t), fakeagent.Options{
			ID: id, Dial: h.dial, Clock: h.clock, Capabilities: caps,
			OnCommand: func(cmd *agentpb.SessionResponse) *agentpb.CommandError {
				if _, ok := cmd.GetBody().(*agentpb.SessionResponse_Stop); ok {
					if id == "agent-a" {
						time.Sleep(100 * time.Millisecond)
					}
					order.mu.Lock()
					order.ids = append(order.ids, id)
					order.mu.Unlock()
				}
				return nil
			},
		})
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
	return h, run, a, b, order
}

func sided(metric, side string, n uint64) *agentpb.CounterValue {
	v := count(metric, n)
	v.Labels = map[string]string{"application": "http1", "scenario": "web_get", "side": side}
	return v
}

func report(t *testing.T, a *fakeagent.Agent, cs ...*agentpb.CounterValue) {
	t.Helper()
	if _, err := a.Snapshot(cs...); err != nil {
		t.Fatal(err)
	}
	if err := a.Heartbeat(testContext(t)); err != nil {
		t.Fatal(err)
	}
}

func TestSplitRunRecordsRolesAndCountsEachSessionOnce(t *testing.T) {
	for _, clocks := range []bool{true, false} {
		for name, server := range map[string]func(metric string, n uint64) *agentpb.CounterValue{
			// The real agent labels every session counter with its side.
			"labeled": func(m string, n uint64) *agentpb.CounterValue { return sided(m, "server", n) },
			// A run total without labels of an agent that only serves.
			"unlabeled": count,
		} {
			h, run, a, b, order := splitHarness(t, clocks)
			want := []runs.AgentPlan{
				{Agent: "agent-a", Role: multiagent.RoleClients, Split: true, Ports: []string{"client0"}},
				{Agent: "agent-b", Role: multiagent.RoleServers, Split: true, Ports: []string{"server0"}},
			}
			got, err := h.orch.Get(run.ID)
			if err != nil || !slices.EqualFunc(got.AgentPlans, want, func(x, y runs.AgentPlan) bool {
				return x.Agent == y.Agent && x.Role == y.Role && x.Split == y.Split && slices.Equal(x.Ports, y.Ports)
			}) {
				t.Fatalf("agent plans %+v, %v, want %+v", got.AgentPlans, err, want)
			}
			report(t, a, sided("sessions.attempted", "client", 100), sided("sessions.succeeded", "client", 100))
			report(t, b, server("sessions.attempted", 60), server("sessions.succeeded", 60))
			// The clients finish by themselves, and the servers would run on
			// until a stop command, so the run stops them.
			if err := a.Finish(); err != nil {
				t.Fatal(err)
			}
			end := h.wait(t, run.ID)
			if end.State != runs.Completed || end.Degraded {
				t.Fatalf("%s clocks=%t: run %s degraded=%t (%s)", name, clocks, end.State, end.Degraded, end.Reason)
			}
			if end.Totals["sessions.attempted"] != 100 || end.Totals["sessions.succeeded"] != 100 {
				t.Errorf("%s clocks=%t: totals %v, want 100 sessions", name, clocks, end.Totals)
			}
			sum := runs.ToAPI(end).Summary
			// A run total without labels says no side, so only the labeled
			// counters of the real agent reach the server side counts.
			arrived := 60
			if name == "unlabeled" {
				arrived = 0
			}
			if sum == nil || sum.ServerSessionsArrived == nil || *sum.ServerSessionsArrived != arrived ||
				sum.ServerSessionsFinished == nil || *sum.ServerSessionsFinished != arrived {
				t.Errorf("%s clocks=%t: summary %+v, want %d at the servers", name, clocks, sum, arrived)
			}
			if ids := order.seen(); len(ids) == 0 || ids[len(ids)-1] != "agent-b" {
				t.Errorf("%s clocks=%t: stop order %v, want agent-b last", name, clocks, ids)
			}
		}
	}
}

// TestSplitRunStopsClientsFirst covers a stop by request while both run.
func TestSplitRunStopsClientsFirst(t *testing.T) {
	for _, clocks := range []bool{true, false} {
		h, run, _, _, order := splitHarness(t, clocks)
		if _, err := h.orch.Stop(run.ID, false); err != nil {
			t.Fatal(err)
		}
		h.wait(t, run.ID)
		if ids := order.seen(); !slices.Equal(ids, []string{"agent-a", "agent-b"}) {
			t.Errorf("clocks=%t: stop order %v, want the clients first", clocks, ids)
		}
	}
}

// TestSplitRunWithNothingArrivingFails is the second acceptance case: a device
// that blocks everything gives a failed verdict and no error.
func TestSplitRunWithNothingArrivingFails(t *testing.T) {
	h, run, a, b, _ := splitHarness(t, true)
	report(t, a, sided("sessions.attempted", "client", 100), sided("sessions.failed", "client", 100))
	report(t, b, sided("sessions.attempted", "server", 0))
	if err := a.Finish(); err != nil {
		t.Fatal(err)
	}
	end := h.wait(t, run.ID)
	if end.State != runs.Failed || end.Degraded || end.Verdict == nil || end.Verdict.Passed {
		t.Fatalf("run %s degraded=%t verdict %+v (%s), want failed by its criterion", end.State, end.Degraded, end.Verdict, end.Reason)
	}
	if !strings.Contains(end.Reason, "sessions.failed_ratio") {
		t.Errorf("reason %q does not name the criterion", end.Reason)
	}
}

// TestOneAgentRunHasRoleBoth covers CON-42: a run on one agent gets the role
// both and both server side counters, zero when the servers have no series.
func TestOneAgentRunHasRoleBoth(t *testing.T) {
	h := newHarness(t, nil)
	a, err := fakeagent.Start(testContext(t), fakeagent.Options{ID: "agent-a", Dial: h.dial, RunBackend: agentpb.Backend_BACKEND_KERNEL})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(a.Close)
	run := h.start(t, a)
	report(t, a, sided("sessions.attempted", "client", 3))
	if err := a.Finish(); err != nil {
		t.Fatal(err)
	}
	out := runs.ToAPI(h.wait(t, run.ID))
	if out.Agents == nil || len(*out.Agents) != 1 || (*out.Agents)[0].Role == nil || *(*out.Agents)[0].Role != "both" {
		t.Fatalf("agents %+v, want one of role both", out.Agents)
	}
	if s := out.Summary; s == nil || s.ServerSessionsArrived == nil || *s.ServerSessionsArrived != 0 || s.ServerSessionsFinished == nil {
		t.Fatalf("summary %+v, want both server counters", s)
	}
}
