// SPDX-License-Identifier: GPL-3.0-only

package multiagent_test

import (
	"context"
	"slices"
	"strings"
	"sync"
	"testing"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/compiler"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
)

// splitPlans are two client agents and one server agent of a split entry.
func splitPlans(ids ...string) []compiler.Plan {
	var out []compiler.Plan
	rate := 10.0
	for i, id := range ids {
		p := plan(id)
		p.AgentIndex = uint32(i) //nolint:gosec // G115: three agents
		if strings.HasPrefix(id, "server") {
			p.HostPools = []compiler.HostPoolSlice{{Name: "servers", Role: "HOST_ROLE_SERVER", Count: 2}}
		} else {
			p.HostPools = []compiler.HostPoolSlice{
				{Name: "clients", Role: "HOST_ROLE_CLIENT", Count: 2}, {Name: "servers", Role: "HOST_ROLE_SERVER"},
			}
			p.Workers = []compiler.WorkerPlan{{Rates: []compiler.WorkerRate{{MixEntry: "web_get", SessionsPerSecond: &rate}}}}
		}
		out = append(out, p)
	}
	return out
}

// stopLog records the stop commands that the fake agents received, in the order
// in which each agent finished handling its own.
type stopLog struct {
	mu    sync.Mutex
	order []string
}

func (l *stopLog) add(id string) {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.order = append(l.order, id)
}

func (l *stopLog) ids() []string {
	l.mu.Lock()
	defer l.mu.Unlock()
	return slices.Clone(l.order)
}

func splitRun(t *testing.T, failStop string) (*multiagent.Run, []*fakeagent.Agent, *stopLog) {
	t.Helper()
	h := newHarness(t)
	ids := []string{"client-a", "client-b", "server-c"}
	ctx, cancel := context.WithTimeout(context.Background(), 20*time.Second)
	t.Cleanup(cancel)
	log := &stopLog{}
	var fakes []*fakeagent.Agent
	for _, id := range ids {
		a, err := fakeagent.Start(ctx, fakeagent.Options{ID: id, Dial: h.dial, OnCommand: func(cmd *agentpb.SessionResponse) *agentpb.CommandError {
			if _, ok := cmd.GetBody().(*agentpb.SessionResponse_Stop); !ok {
				return nil
			}
			if strings.HasPrefix(id, "client") {
				// The clients drain for a while.
				time.Sleep(200 * time.Millisecond)
			}
			log.add(id)
			if id == failStop {
				return &agentpb.CommandError{Code: agentpb.ErrorCode_ERROR_CODE_INTERNAL, Message: "boom"}
			}
			return nil
		}})
		if err != nil {
			t.Fatal(err)
		}
		t.Cleanup(a.Close)
		fakes = append(fakes, a)
	}
	waitFor(t, "every fake agent to be online", func() bool {
		for _, id := range ids {
			if a, err := h.mgr.Get(id); err != nil || a.State != "online" {
				return false
			}
		}
		return true
	})
	c, err := multiagent.New(multiagent.Config{
		Agents: h.mgr, Clocks: offsets{"client-a": 0, "client-b": 0, "server-c": 0},
		Compiler: compiled(splitPlans(ids...)...), Clock: fixedClock{epoch},
		StartLead: 2 * time.Second, CommandTimeout: 10 * time.Second, DrainTimeout: time.Second,
	})
	if err != nil {
		t.Fatal(err)
	}
	run, err := c.Start(ctx, multiagent.Request{RunID: "run-1", Agents: ids})
	if err != nil {
		t.Fatal(err)
	}
	h.run.Store(run)
	return run, fakes, log
}

func TestServersStartHalfALeadEarlier(t *testing.T) {
	_, fakes, _ := splitRun(t, "")
	want := map[string]time.Duration{"client-a": 2 * time.Second, "client-b": 2 * time.Second, "server-c": time.Second}
	for _, f := range fakes {
		var at time.Time
		for _, c := range f.Commands() {
			if s := c.GetStart(); s != nil {
				at = s.GetStartAt().AsTime()
			}
		}
		if got := at.Sub(epoch); got != want[f.ID()] {
			t.Errorf("%s starts %s after now, want %s", f.ID(), got, want[f.ID()])
		}
	}
}

func TestClientsStopBeforeServers(t *testing.T) {
	for _, failStop := range []string{"", "client-a"} {
		run, _, log := splitRun(t, failStop)
		_, err := run.Stop(context.Background(), agentpb.StopMode_STOP_MODE_RAMP_DOWN)
		if (err != nil) != (failStop != "") {
			t.Fatalf("Stop with failing %q: %v", failStop, err)
		}
		got := log.ids()
		// An error of one client still stops the servers, after the clients.
		if len(got) != 3 || got[2] != "server-c" {
			t.Fatalf("stop order %v with failing %q, want both clients before server-c", got, failStop)
		}
	}
}

// TestUnlabeledCountersOfAServerAgentCountOnce uses real metric names. A
// total over both sides counts each session twice, so a run total of an agent
// that only serves leaves out the metrics that have a side.
func TestUnlabeledCountersOfAServerAgentCountOnce(t *testing.T) {
	run, fakes, _ := splitRun(t, "")
	send := func(f *fakeagent.Agent, cs ...*agentpb.CounterValue) {
		t.Helper()
		if _, err := f.Snapshot(cs...); err != nil {
			t.Fatal(err)
		}
	}
	send(fakes[0], counter("sessions.attempted", 70))
	send(fakes[1], counter("sessions.attempted", 30))
	send(fakes[2], counter("sessions.attempted", 60), counter("bytes.rx", 5), counter("port.packets.rx", 9))
	waitFor(t, "the snapshots", func() bool {
		tot, err := run.Collector().Totals()
		return err == nil && tot["port.packets.rx"] == 9
	})
	res, err := run.Stop(context.Background(), agentpb.StopMode_STOP_MODE_RAMP_DOWN)
	if err != nil {
		t.Fatal(err)
	}
	if res.Totals["sessions.attempted"] != 100 || res.Totals["bytes.rx"] != 0 || res.Totals["port.packets.rx"] != 9 {
		t.Fatalf("totals %v, want 100 sessions, no bytes of the servers, and their port counters", res.Totals)
	}
}

func TestClockErrorSaysWhatToDo(t *testing.T) {
	_, err := multiagent.CheckClocks(context.Background(),
		offsets{"agent-a": 0, "agent-b": 25 * time.Millisecond}, []string{"agent-a", "agent-b"}, 20*time.Millisecond)
	if err == nil {
		t.Fatal("no error")
	}
	for _, want := range []string{"agent-b 25ms", "20ms", "max_clock_offset", "NTP", "chrony"} {
		if !strings.Contains(err.Error(), want) {
			t.Errorf("error %q lacks %q", err, want)
		}
	}
}
