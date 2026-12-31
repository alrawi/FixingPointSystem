// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"fmt"
	"slices"
	"strings"

	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// Arrival says how many sessions of a run reached the servers.
type Arrival struct {
	// Started counts the sessions that the clients started, Arrived those
	// that reached the servers, and Finished those that the servers finished.
	Started, Arrived, Finished uint64
	// Conclusion says in one sentence what the counts of a run that ended
	// show, or is empty when they show nothing to report.
	Conclusion string
}

// Split reports whether clients and servers of a mix entry of the run are on
// different agents, which is when the report names roles and arrivals.
func Split(run runs.Run) bool {
	return slices.ContainsFunc(run.AgentPlans, func(a runs.AgentPlan) bool { return a.Split })
}

// PlannedFallbackNote returns the sentence about the agents of run that ran
// the kernel backend as planned for a split, or "".
func PlannedFallbackNote(run runs.Run) string {
	var ids []string
	for _, a := range run.AgentRuns {
		if a.PlannedFallback() {
			ids = append(ids, a.Agent)
		}
	}
	if len(ids) == 0 {
		return ""
	}
	return fmt.Sprintf("Agent %s selected af_xdp and ran the kernel backend, which is planned: a test with clients and servers on different agents runs on the kernel backend only.",
		strings.Join(ids, ", "))
}

// OSProfileNote returns the sentence about the agents of run that ran another
// operating system profile than that of Linux on the kernel backend, or "".
// Linux takes the TTL, the MSS, and the window limit of a profile for each
// socket and writes the rest of a SYN in its own way (bug #1056).
func OSProfileNote(run runs.Run) string {
	var ids, profiles []string
	for _, a := range run.AgentRuns {
		if a.Backend != "kernel" {
			continue
		}
		for _, p := range run.AgentPlans {
			if p.Agent != a.Agent {
				continue
			}
			other := slices.DeleteFunc(slices.Clone(p.OSProfiles), func(name string) bool { return name == "linux6" })
			if len(other) > 0 {
				ids = append(ids, a.Agent)
				profiles = append(profiles, other...)
			}
		}
	}
	if len(ids) == 0 {
		return ""
	}
	slices.Sort(profiles)
	return fmt.Sprintf("Agent %s ran the kernel backend, which applies only a part of the OS profile %s: the TTL, the MSS, and the window limit. The TCP options of its handshakes still look like Linux. The af_xdp backend applies the whole profile.",
		strings.Join(ids, ", "), strings.Join(slices.Compact(profiles), ", "))
}

// arrival returns the arrival of a split run over series, or nil for a run
// without a split.
func arrival(run runs.Run, series []runs.Series) *Arrival {
	if !Split(run) {
		return nil
	}
	n, ok := runs.CountSessions(run.AgentPlans, series)
	if !ok {
		return nil
	}
	return &Arrival{Started: n.Started, Arrived: n.Arrived, Finished: n.Finished, Conclusion: conclusion(run, n)}
}

// conclusion words what the counts of an ended run show.
func conclusion(run runs.Run, n runs.SessionCounts) string {
	if !runs.Final(run.State) || n.Started == 0 {
		return ""
	}
	failedServers := slices.ContainsFunc(run.AgentPlans, func(a runs.AgentPlan) bool {
		return a.Role != multiagent.RoleClients && slices.Contains(run.FailedAgents, a.Agent)
	})
	switch {
	case failedServers:
		return "An agent that runs servers failed, so the counts at the servers may be too low."
	case n.Arrived == 0:
		return "Nothing arrived at the servers: the traffic is dropped on the way, or there is no route."
	case n.Finished == 0:
		return "Sessions arrived at the servers and none finished there: the handshake passed and the data was dropped."
	case n.Finished > n.Succeeded:
		return fmt.Sprintf("%d sessions finished on the servers and failed on the clients: the answers did not come back.", n.Finished-n.Succeeded)
	case n.Arrived < n.Started:
		return fmt.Sprintf("%d of %d sessions did not arrive at the servers.", n.Started-n.Arrived, n.Started)
	}
	return ""
}

// sessionSeries returns the two session counters of the merged series in the
// form of the orchestrator.
func sessionSeries(series []*metrics.Series) []runs.Series {
	var out []runs.Series
	for _, s := range series {
		if name := s.Metric.Name; name == runs.MetricSessionsAttempted || name == runs.MetricSessionsSucceeded {
			out = append(out, runs.Series{Metric: name, Labels: s.LabelMap(), Value: float64(s.Count)})
		}
	}
	return out
}
