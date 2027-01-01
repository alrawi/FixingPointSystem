// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

func failedRun() runs.Run {
	run := fallbackRun()
	sample := func(side, action, detail string, n uint32) agents.FailureSample {
		return agents.FailureSample{Scenario: "web/visit", Flow: "page", Side: side, Action: action, Reason: "pattern_mismatch", Detail: detail, Count: n}
	}
	run.AgentRuns[0].Failures = []agents.FailureSample{
		sample("server", "action 3: expect", "waited for 9 bytes and received nothing", 60),
		sample("client", "action 2: send", "rare", 2),
		sample("client", "action 5: assert", "=the value is <b>", 40),
	}
	return run
}

// TestFailuresPutTheClientsFirst checks the order and the row of the CSV, in
// which a detail cannot start a formula.
func TestFailuresPutTheClientsFirst(t *testing.T) {
	run := failedRun()
	got := Failures(run)
	if len(got) != 3 || got[0].Count != 40 || got[1].Count != 2 || got[2].Side != "server" {
		t.Fatalf("failures %+v", got)
	}
	if got[0].Where != "flow page, action 5: assert" {
		t.Errorf("where %q", got[0].Where)
	}
	out, err := Report{Run: run}.CSV()
	if err != nil {
		t.Fatal(err)
	}
	want := `failure,web/visit client,,,40,pattern_mismatch,"agent-a: flow page, action 5: assert: =the value is <b>"`
	if !strings.Contains(string(out), want) {
		t.Errorf("csv lacks %s:\n%s", want, out)
	}
	if len(Failures(fallbackRun())) != 0 {
		t.Error("a run without samples has failures")
	}
}
