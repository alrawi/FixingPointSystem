// SPDX-License-Identifier: GPL-3.0-only

package runs

import (
	"fmt"
	"maps"
	"slices"
	"strings"
)

// The counters and the reason that say that an agent did not make the load, to
// stay inside its memory limit (metric catalog 0.10.0).
const (
	metricNotStarted     = "sessions.not_started"
	metricAcceptsRefused = "sessions.accepts_refused"
	reasonResourceLimit  = "resource_limit"
)

// maxMemoryAgents bounds the agents that a failure reason names.
const maxMemoryAgents = 3

// memoryReason names each agent that kept sessions from running to stay inside
// its memory limit, or is empty when none did. It reads the counters of one
// agent at a time, because a sum hides which agent it was. An agent that does
// not report a series adds nothing, which does not say that it kept nothing.
func memoryReason(perAgent map[string]map[string]Series) string {
	var items []string
	for _, id := range slices.Sorted(maps.Keys(perAgent)) {
		var kept, refused float64
		for _, s := range perAgent[id] {
			switch {
			case s.Metric == metricNotStarted && len(s.Labels) == 0,
				s.Metric == MetricSessionsFailed && s.Labels[LabelReason] == reasonResourceLimit:
				kept += s.Value
			case s.Metric == metricAcceptsRefused && len(s.Labels) == 0:
				refused += s.Value
			}
		}
		var did []string
		if kept > 0 {
			did = append(did, fmt.Sprintf("kept %s of this test from starting", plural(kept, "session")))
		}
		if refused > 0 {
			did = append(did, "refused "+plural(refused, "connection")+" on the server side")
		}
		if len(did) > 0 {
			items = append(items, fmt.Sprintf("The agent %s %s, to stay inside its memory limit.", id, strings.Join(did, " and ")))
		}
	}
	if len(items) == 0 {
		return ""
	}
	if more := len(items) - maxMemoryAgents; more > 0 {
		items = append(items[:maxMemoryAgents], fmt.Sprintf("%s more did the same.", plural(float64(more), "agent")))
	}
	return strings.Join(items, " ") +
		" Lower the load, use a computer with more memory, or raise the limit of the agent (--memory-limit)."
}

// plural writes n things, such as "1 session" or "380 sessions".
func plural(n float64, thing string) string {
	if n != 1 {
		thing += "s"
	}
	return fmt.Sprintf("%.0f %s", n, thing)
}
