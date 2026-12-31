// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"slices"
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// splitRun is a finished run with the clients on agent-a and the servers on
// agent-b, with the given session counts.
func splitRun(started, succeeded, arrived, finished float64) runs.Run {
	series := func(metric, side string, v float64) runs.Series {
		return runs.Series{Metric: metric, Labels: map[string]string{"application": "http1", "scenario": "web_get", "side": side}, Value: v}
	}
	run := runs.Run{
		ID: "run-split", ConfigID: "cfg-1", State: runs.Completed,
		Agents: []string{"agent-a", "agent-b"},
		AgentPlans: []runs.AgentPlan{
			{Agent: "agent-a", Role: multiagent.RoleClients, Split: true},
			{Agent: "agent-b", Role: multiagent.RoleServers, Split: true},
		},
		Series: []runs.Series{
			series("sessions.attempted", "client", started), series("sessions.succeeded", "client", succeeded),
			series("sessions.failed", "client", started-succeeded),
			series("sessions.attempted", "server", arrived), series("sessions.succeeded", "server", finished),
		},
	}
	return run
}

func splitCSV(t *testing.T, run runs.Run) string {
	t.Helper()
	e, err := NewEvaluator(nil)
	if err != nil {
		t.Fatal(err)
	}
	out, err := e.BuildSeries(run, nil).CSV()
	if err != nil {
		t.Fatal(err)
	}
	return string(out)
}

func TestSplitReportSaysHowManyArrived(t *testing.T) {
	csv := splitCSV(t, splitRun(100, 60, 60, 60))
	for _, want := range []string{
		"run,role.agent-a,,,clients,,\n",
		"run,role.agent-b,,,servers,,\n",
		"run,arrived_at_servers,,,60 of 100 sessions,,\n",
		"run,finished_at_servers,,,60 sessions,,\n",
		"40 of 100 sessions did not arrive at the servers",
		"metric,sessions.attempted,,,100,,\n",
	} {
		if !strings.Contains(csv, want) {
			t.Errorf("csv lacks %q:\n%s", want, csv)
		}
	}
}

func TestSplitReportDrawsTheConclusion(t *testing.T) {
	failedAgent := splitRun(100, 0, 0, 0)
	failedAgent.FailedAgents = []string{"agent-b"}
	running := splitRun(100, 0, 0, 0)
	running.State = runs.Running
	for name, tt := range map[string]struct {
		run  runs.Run
		want string
	}{
		"nothing arrived":            {splitRun(100, 0, 0, 0), "Nothing arrived at the servers"},
		"handshake passes":           {splitRun(100, 0, 100, 0), "none finished there"},
		"answers lost":               {splitRun(100, 0, 100, 100), "the answers did not come back"},
		"all is well":                {splitRun(100, 100, 100, 100), ""},
		"the server agent failed":    {failedAgent, "may be too low"},
		"a run that is under way":    {running, ""},
		"a run that started nothing": {splitRun(0, 0, 0, 0), ""},
	} {
		csv := splitCSV(t, tt.run)
		_, row, found := strings.Cut(csv, "run,arrival,,,")
		if found != (tt.want != "") || !strings.Contains(strings.SplitN(row, "\n", 2)[0], tt.want) {
			t.Errorf("%s: conclusion %q, want %q", name, strings.SplitN(row, "\n", 2)[0], tt.want)
		}
	}
}

func TestSplitReportJSONCountsBothSides(t *testing.T) {
	e, err := NewEvaluator(nil)
	if err != nil {
		t.Fatal(err)
	}
	s := e.BuildSeries(splitRun(100, 0, 0, 0), nil).API().Run.Summary
	if s == nil || s.SessionsAttempted == nil || *s.SessionsAttempted != 100 ||
		s.ServerSessionsArrived == nil || *s.ServerSessionsArrived != 0 ||
		s.ServerSessionsFinished == nil || *s.ServerSessionsFinished != 0 {
		t.Fatalf("summary %+v, want 100 attempted and 0 at the servers", s)
	}
}

func TestPlannedFallbackOfASplitIsNoMismatch(t *testing.T) {
	run := splitRun(1, 1, 1, 1)
	run.AgentRuns = []runs.AgentRun{
		{Agent: "agent-a", Backend: "kernel", SelectedBackend: "af_xdp", Role: multiagent.RoleClients, Split: true},
	}
	csv := splitCSV(t, run)
	for _, want := range []string{"run,backend_mismatch.agent-a,,,false,,\n", "which is planned"} {
		if !strings.Contains(csv, want) {
			t.Errorf("csv lacks %q:\n%s", want, csv)
		}
	}
	a := (*Report{Run: run}.API().Run.Agents)[0]
	if a.Role == nil || *a.Role != api.AgentRunRoleClients {
		t.Errorf("role %v, want clients", a.Role)
	}
}

func TestTheKernelBackendSaysWhatAnOSProfileLacks(t *testing.T) {
	run := splitRun(1, 1, 1, 1)
	run.AgentRuns = []runs.AgentRun{{Agent: "agent-a", Backend: "kernel"}, {Agent: "agent-b", Backend: "kernel"}}
	run.AgentPlans[0].OSProfiles = []string{"linux6", "windows11"}
	run.AgentPlans[1].OSProfiles = []string{"linux6"}
	want := "Hosts with an OS profile ran on the kernel backend: agent agent-a (windows11). It applies only the TTL"
	if csv := splitCSV(t, run); !strings.Contains(csv, "run,os_profile_note,") || !strings.Contains(csv, want) {
		t.Errorf("csv lacks the note:\n%s", csv)
	}
	for name, change := range map[string]func(*runs.Run){
		"af_xdp":          func(r *runs.Run) { r.AgentRuns[0].Backend = "af_xdp" },
		"linux6 only":     func(r *runs.Run) { r.AgentPlans[0].OSProfiles = []string{"linux6"} },
		"no profile":      func(r *runs.Run) { r.AgentPlans[0].OSProfiles = nil },
		"unknown backend": func(r *runs.Run) { r.AgentRuns = nil },
	} {
		r := run
		r.AgentRuns, r.AgentPlans = slices.Clone(run.AgentRuns), slices.Clone(run.AgentPlans)
		change(&r)
		if note := OSProfileNote(r); note != "" {
			t.Errorf("%s: note %q, want none", name, note)
		}
	}
}
