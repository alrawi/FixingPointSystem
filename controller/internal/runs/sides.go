// SPDX-License-Identifier: GPL-3.0-only

package runs

import (
	"math"
	"slices"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
)

// SessionCounts are the sessions of a run by where they were counted.
type SessionCounts struct {
	// Started and Succeeded are sessions.attempted and sessions.succeeded of
	// the client side.
	Started, Succeeded uint64
	// Arrived and Finished are the same counters of the server side. A server
	// counts a session as attempted when it accepts the TCP connection of the
	// entry flow or receives its first datagram (CON-42).
	Arrived, Finished uint64
}

// CountSessions counts the sessions of both sides in series. It reports false
// when no plan runs servers, as in a run that a controller before CTL-63
// stored, so that the server side counts have no meaning. A run whose servers
// have no series counts zero there.
func CountSessions(plans []AgentPlan, series []Series) (SessionCounts, bool) {
	serves := func(p AgentPlan) bool { return p.Role == multiagent.RoleServers || p.Role == multiagent.RoleBoth }
	var n SessionCounts
	if !slices.ContainsFunc(plans, serves) {
		return n, false
	}
	for _, s := range series {
		var at *uint64
		switch side := s.Labels[LabelSide]; {
		case s.Metric == MetricSessionsAttempted && side == SideClient:
			at = &n.Started
		case s.Metric == MetricSessionsSucceeded && side == SideClient:
			at = &n.Succeeded
		case s.Metric == MetricSessionsAttempted && side == SideServer:
			at = &n.Arrived
		case s.Metric == MetricSessionsSucceeded && side == SideServer:
			at = &n.Finished
		default:
			continue
		}
		if s.Value > 0 && s.Value < math.MaxInt64 {
			*at += uint64(s.Value)
		}
	}
	return n, true
}

// AddServerSessions writes the server side counts of n into the summary.
func AddServerSessions(s *api.RunSummary, n SessionCounts) {
	s.ServerSessionsArrived = ptr(int(n.Arrived))   //nolint:gosec // G115: a sum of counters below 2^63
	s.ServerSessionsFinished = ptr(int(n.Finished)) //nolint:gosec // G115: a sum of counters below 2^63
}
