// SPDX-License-Identifier: GPL-3.0-only

package compiler

import (
	"fmt"
	"slices"
)

// SplitEngineAPI is the first engine_api version whose agents run both sides of
// a split test: a server slice of count 0 (CON-41) and a client slice of count 0
// (bug #1006), with which the servers' agent checks the way back.
const SplitEngineAPI = "0.2.10"

// sideFix says how to repair a mix entry whose sides overlap without the
// server port covering the client port.
const sideFix = "put the clients and the servers on different agents, or the server port on every agent that runs the client port"

// placeSides decides for every mix entry of an app_sim test how the clients
// reach the servers. With C the agents of the client port of the entry and S
// those of its server port:
//
//   - C inside S: every client agent holds a slice of the server pool, and
//     nothing is added.
//   - C and S without a common agent: the entry is split, and every agent of C
//     gets the server pool as a slice of count 0.
//   - Anything else is refused, because a client agent would have no slice of
//     the server pool (bug #904) while another one runs both sides.
//
// It returns, by pool index and agent index, the port that the slice of count
// 0 of a pool names, and the empty string where the agent gets no such slice.
// For a server pool that is the client port of the first entry that needs the
// slice. For a client pool of a split entry, on an agent of S, it is the port
// of the server pool, and there is no slice when the servers that the pool
// dials sit on several ports of the agent, because a slice names one.
func placeSides(cfg Config, mix []MixEntry, agents []Agent, onAgent [][]bool) ([][]string, error) {
	remote := make([][]string, len(cfg.Network.HostPools))
	for i := range remote {
		remote[i] = make([]string, len(agents))
	}
	if cfg.Topology != "app_sim" {
		return remote, nil
	}
	// By client pool and agent index, the ports of the servers that answer it.
	answers := make([]map[int]map[string]bool, len(cfg.Network.HostPools))
	for _, e := range mix {
		client := poolNamed(cfg, e.ClientPool, "client")
		server := poolNamed(cfg, e.ServerPool, "server")
		var alone []int // agents of C that are not in S
		shared := false // some agent is in both
		for a := range agents {
			switch {
			case !onAgent[client][a]:
			case onAgent[server][a]:
				shared = true
			default:
				alone = append(alone, a)
			}
		}
		if len(alone) == 0 {
			continue
		}
		if shared {
			hp := cfg.Network.HostPools[server]
			return nil, invalid(portPath(cfg, hp.Port),
				"port %s does not run on agent %s, which starts clients of mix entry %s and so needs server pool %s on that port, "+
					"while another agent of the client port runs both sides; %s",
				hp.Port, agents[alone[0]].ID, e.ID, hp.Name, sideFix)
		}
		if err := checkSplit(cfg, e, agents, onAgent, client, server); err != nil {
			return nil, err
		}
		for _, a := range alone {
			if remote[server][a] == "" {
				remote[server][a] = cfg.Network.HostPools[client].Port
			}
		}
		for a := range agents {
			if !onAgent[server][a] {
				continue
			}
			if answers[client] == nil {
				answers[client] = map[int]map[string]bool{}
			}
			if answers[client][a] == nil {
				answers[client][a] = map[string]bool{}
			}
			answers[client][a][cfg.Network.HostPools[server].Port] = true
		}
	}
	for client, byAgent := range answers {
		for a, ports := range byAgent {
			if len(ports) != 1 {
				continue
			}
			for port := range ports {
				remote[client][a] = port
			}
		}
	}
	return remote, nil
}

// checkSplit refuses a split entry that an agent of either side cannot run. It
// judges only what the inventory says: an empty engine_api passes, as it does
// for criterion labels, and the agent refuses the plan itself then.
func checkSplit(cfg Config, e MixEntry, agents []Agent, onAgent [][]bool, client, server int) error {
	for a, ag := range agents {
		var port string
		switch {
		case onAgent[client][a]:
			port = cfg.Network.HostPools[client].Port
		case onAgent[server][a]:
			port = cfg.Network.HostPools[server].Port
		default:
			continue
		}
		// Every refusal starts with the port, the agent, and why the entry
		// is one of clients and servers on different agents.
		where := fmt.Sprintf("port %s runs on agent %s for mix entry %s, whose clients and servers run on different agents", port, ag.ID, e.ID)
		if ag.EngineAPI != "" && !engineAtLeast(ag.EngineAPI, SplitEngineAPI) {
			return fmt.Errorf("%w: %s: %s, but agent %s reports engine_api %s and that needs %s or later; upgrade the agent, or put both ports on the same agents",
				ErrAgentTooOld, portPath(cfg, port), where, ag.ID, ag.EngineAPI, SplitEngineAPI)
		}
		if ag.BackendForced && ag.Backend == "af_xdp" {
			return invalid(portPath(cfg, port),
				"%s, but agent %s is forced to af_xdp, which holds both sides in one process; start the agent without --backend af_xdp, or put both ports on the same agents",
				where, ag.ID)
		}
		if !onAgent[client][a] {
			continue
		}
		// Only the kernel backend runs a split, and it leases no address.
		for i, hp := range cfg.Network.HostPools {
			if hp.DHCP4 != nil && onAgent[i][a] {
				return invalid(portPath(cfg, port),
					"%s, but host pool %s of agent %s asks for dhcp4, and only the kernel backend runs such a test, which leases no address; give the pool ipv4, or put both ports on the same agents",
					where, hp.Name, ag.ID)
			}
		}
	}
	return nil
}

// poolNamed returns the index of the pool that a mix entry names, or of the
// first pool of the role when the name is empty. The profile and the network
// checks have made sure that it exists in an app_sim test.
func poolNamed(cfg Config, name, role string) int {
	if name == "" {
		name = defaultPool(cfg.Network.HostPools, role)
	}
	return slices.IndexFunc(cfg.Network.HostPools, func(hp HostPool) bool { return hp.Name == name })
}

// portPath is the configuration path of the named port.
func portPath(cfg Config, name string) string {
	return fmt.Sprintf("network.ports[%d]", slices.IndexFunc(cfg.Network.Ports, func(p Port) bool { return p.Name == name }))
}
