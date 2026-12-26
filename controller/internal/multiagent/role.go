// SPDX-License-Identifier: GPL-3.0-only

package multiagent

import (
	"slices"
	"strings"

	"github.com/alrawi/FixingPointSystem/controller/internal/compiler"
)

// Role says which sides of the sessions an agent runs.
type Role string

// The roles of an agent in a run.
const (
	RoleClients Role = "clients"
	RoleServers Role = "servers"
	RoleBoth    Role = "both"
)

const (
	hostRoleClient = "HOST_ROLE_CLIENT"
	hostRoleServer = "HOST_ROLE_SERVER"
)

// PlanRole returns the role of the agent that runs p. An agent starts sessions
// when a worker has a rate or it emulates client hosts, and it serves them when
// it emulates server hosts. A slice of count 0 emulates none. A plan that shows
// neither counts as clients, so that nothing waits for it.
func PlanRole(p compiler.Plan) Role {
	clients := slices.ContainsFunc(p.Workers, func(w compiler.WorkerPlan) bool { return len(w.Rates) > 0 })
	servers := false
	for _, s := range p.HostPools {
		switch {
		case s.Count == 0:
		case s.Role == hostRoleClient:
			clients = true
		case s.Role == hostRoleServer:
			servers = true
		}
	}
	switch {
	case clients && servers:
		return RoleBoth
	case servers:
		return RoleServers
	}
	return RoleClients
}

// SplitAgents returns the ids of the agents that take part in a mix entry whose
// clients and servers run on different agents (CON-41): those whose plan has a
// server pool slice of count 0, which dial servers elsewhere, and those that
// emulate hosts of such a pool. It is empty when no entry is split.
func SplitAgents(plans []compiler.Plan) map[string]bool {
	remote := map[string]bool{}
	out := map[string]bool{}
	for _, p := range plans {
		for _, s := range p.HostPools {
			if s.Role == hostRoleServer && s.Count == 0 {
				remote[s.Name] = true
				out[p.AgentID] = true
			}
		}
	}
	for _, p := range plans {
		for _, s := range p.HostPools {
			if s.Role == hostRoleServer && s.Count > 0 && remote[s.Name] {
				out[p.AgentID] = true
			}
		}
	}
	return out
}

// sideMetrics are the prefixes of the catalog metrics that carry the label
// side. A test compares them with contracts/metrics/catalog.yaml.
var sideMetrics = []string{"sessions.", "transactions.", "bytes.", "throughput.", "actions.", "tcp.", "tls."}

// sidelessMetrics are the metrics under those prefixes that have no label side.
// Each names its side itself, so an agent that only serves must keep them.
var sidelessMetrics = []string{"sessions.not_started", "sessions.accepts_refused"}

// HasSide reports whether the catalog metric name has the label side, so that
// the client side alone counts it in the totals of a run.
func HasSide(name string) bool {
	return !slices.Contains(sidelessMetrics, name) && slices.ContainsFunc(sideMetrics, func(p string) bool { return strings.HasPrefix(name, p) })
}
