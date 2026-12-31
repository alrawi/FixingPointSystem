// SPDX-License-Identifier: GPL-3.0-only

package html

import (
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

func TestSplitPageShowsRolesAndArrival(t *testing.T) {
	run := runs.Run{
		ID: "run-split", State: runs.Completed, Agents: []string{"agent-a", "agent-b"},
		AgentPlans: []runs.AgentPlan{
			{Agent: "agent-a", Role: multiagent.RoleClients, Split: true, OSProfiles: []string{"windows11"}},
			{Agent: "agent-b", Role: multiagent.RoleServers, Split: true},
		},
		AgentRuns: []runs.AgentRun{{Agent: "agent-a", Backend: "kernel", SelectedBackend: "af_xdp", Split: true}},
	}
	r := report.Report{Run: run, Arrival: &report.Arrival{Started: 100, Arrived: 60, Finished: 60, Conclusion: "40 of 100 sessions did not arrive at the servers."}}
	out, err := Render(FromReport(r, Options{}))
	if err != nil {
		t.Fatal(err)
	}
	page := string(out)
	for _, want := range []string{
		"<code>agent-a</code> (clients)", "<code>agent-b</code> (servers)",
		"Arrived at the servers: 60 of 100 sessions", "Finished at the servers: 60 sessions",
		"40 of 100 sessions did not arrive at the servers.", "which is planned", "ran on the kernel backend: agent agent-a (windows11)",
	} {
		if !strings.Contains(page, want) {
			t.Errorf("page lacks %q", want)
		}
	}
	if strings.Contains(page, "MISMATCH") {
		t.Error("page shows a mismatch for a planned fallback")
	}
}
