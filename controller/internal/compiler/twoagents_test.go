// SPDX-License-Identifier: GPL-3.0-only

package compiler

import (
	"errors"
	"fmt"
	"math"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"google.golang.org/protobuf/encoding/protojson"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
)

func poolOf(p Plan, name string) (HostPoolSlice, bool) {
	for _, s := range p.HostPools {
		if s.Name == name {
			return s, true
		}
	}
	return HostPoolSlice{}, false
}

func rateCount(p Plan) (n int) {
	for _, w := range p.Workers {
		n += len(w.Rates)
	}
	return n
}

func mixIDs(p Plan) (ids []string) {
	for _, e := range p.Mix {
		ids = append(ids, e.ID)
	}
	return ids
}

// TestSplitClientAndServerPlans checks what each side of a split test gets.
func TestSplitClientAndServerPlans(t *testing.T) {
	cases := goldenCases()
	c := cases[slices.IndexFunc(cases, func(c goldenCase) bool { return c.name == "split_two_to_one" })]
	plans := compileCase(t, c, c.agents)
	server := plans[2]
	want, ok := poolOf(server, "servers")
	if !ok || want.Count != 6 || want.Offset != 0 || want.Port != "server0" {
		t.Fatalf("server slice of agent-c %+v", want)
	}
	// Every client agent gets the whole server pool as a slice of count 0,
	// reached through its own client port.
	want.Count, want.Port = 0, "client0"
	for _, p := range plans[:2] {
		got, ok := poolOf(p, "servers")
		if !ok || got != want {
			t.Errorf("%s: server slice %+v, want %+v", p.AgentID, got, want)
		}
		if len(p.Ports) != 1 || p.Ports[0].Name != "client0" {
			t.Errorf("%s: ports %+v, want client0 only", p.AgentID, p.Ports)
		}
		if got := mixIDs(p); len(got) != 2 {
			t.Errorf("%s: mix %v, want both entries", p.AgentID, got)
		}
	}
	// It holds the client pool that dials it, without a host.
	if s, ok := poolOf(server, "clients"); !ok || s.Count != 0 || s.Offset != 0 || s.PoolCount != 600 || s.Port != "server0" ||
		rateCount(server) != 0 || len(server.Mix) != 2 {
		t.Errorf("agent-c must run servers only: pools %+v, %d rates, mix %v", server.HostPools, rateCount(server), mixIDs(server))
	}
	// Each client agent carries its share of the load and of the client pool.
	a, _ := poolOf(plans[0], "clients")
	b, _ := poolOf(plans[1], "clients")
	if a.Count != 400 || b.Offset != 400 || b.Count != 200 {
		t.Errorf("client slices %+v and %+v, want 400 and 200 hosts", a, b)
	}
	if got := []float64{plans[0].Load.ObjectiveValue, plans[1].Load.ObjectiveValue, server.Load.ObjectiveValue}; got[0] != 800 || got[1] != 400 || got[2] != 0 {
		t.Errorf("objective shares %v, want [800 400 0]", got)
	}
	for i, data := range render(t, plans) {
		if err := protojson.Unmarshal(data, &agentpb.Plan{}); err != nil {
			t.Errorf("%s: proto mapping: %v", plans[i].AgentID, err)
		}
	}
}

// twoPairs is a test with two client ports, two server ports, and one mix
// entry for each pair of them. locations are those of c0, s0, c1, and s1.
func twoPairs(t *testing.T, locations [4]string, agents ...Agent) Request {
	t.Helper()
	cfg := loadConfig(t, filepath.Join("testdata", "split_two_agents.yaml"))
	cfg.Network.Ports = []Port{
		{Name: "c0", Location: locations[0]}, {Name: "s0", Location: locations[1]},
		{Name: "c1", Location: locations[2]}, {Name: "s1", Location: locations[3]},
	}
	cfg.Network.HostPools = []HostPool{
		{Name: "users", Port: "c0", Role: "client", IPv4: "10.1.0.0/24", Count: 10},
		{Name: "web", Port: "s0", Role: "server", IPv4: "10.2.0.0/24", Count: 4},
		{Name: "staff", Port: "c1", Role: "client", IPv4: "10.3.0.0/24", Count: 10},
		{Name: "names", Port: "s1", Role: "server", IPv4: "10.4.0.0/24", Count: 4},
	}
	cfg.Profile.Mix[0].ClientPool, cfg.Profile.Mix[0].ServerPool = "users", "web"
	cfg.Profile.Mix[1].ClientPool, cfg.Profile.Mix[1].ServerPool = "staff", "names"
	return Request{RunID: "run-0001", Config: cfg, Agents: agents, Scenarios: exampleCatalog(t)}
}

func twoAgents() []Agent {
	return []Agent{{ID: "agent-a", Cores: 2, EngineAPI: "0.2.10"}, {ID: "agent-b", Cores: 2, EngineAPI: "0.2.10"}}
}

// describe lists the slices of a plan as name:port:count, in plan order.
func describe(p Plan) string {
	var out []string
	for _, s := range p.HostPools {
		out = append(out, fmt.Sprintf("%s:%s:%d", s.Name, s.Port, s.Count))
	}
	return strings.Join(out, " ")
}

func TestSplitAcrossSeveralEntries(t *testing.T) {
	for _, tt := range []struct {
		name      string
		locations [4]string
		want      [2]string // slices of agent-a and agent-b
		mix       [2]int    // mix entries of agent-a and agent-b
	}{
		{
			// web_get is split from agent-a to agent-b, and dns_lookup runs on
			// agent-a alone.
			"one entry split and one not",
			[4]string{"agent-a/eth1", "agent-b/eth1", "agent-a/eth2", "agent-a/eth3"},
			[2]string{"users:c0:10 web:c0:0 staff:c1:10 names:s1:4", "users:s0:0 web:s0:4"},
			[2]int{2, 1},
		},
		{
			"each agent is a client of one entry and a server of the other",
			[4]string{"agent-a/eth1", "agent-b/eth1", "agent-b/eth2", "agent-a/eth2"},
			[2]string{"users:c0:10 web:c0:0 staff:s1:0 names:s1:4", "users:s0:0 web:s0:4 staff:c1:10 names:c1:0"},
			[2]int{2, 2},
		},
		{
			// A client port on one agent with servers on every agent keeps the
			// behaviour of v1.0.0: no slice of count 0, and agent-b has idle
			// servers.
			"client port on one agent, servers everywhere",
			[4]string{"agent-a/eth1", "*/eth2", "agent-a/eth3", "*/eth4"},
			[2]string{"users:c0:10 web:s0:2 staff:c1:10 names:s1:2", "web:s0:2 names:s1:2"},
			[2]int{2, 2},
		},
	} {
		t.Run(tt.name, func(t *testing.T) {
			plans, err := Compile(twoPairs(t, tt.locations, twoAgents()...))
			if err != nil {
				t.Fatal(err)
			}
			var objective float64
			for i, p := range plans {
				if got := describe(p); got != tt.want[i] {
					t.Errorf("%s: slices %q, want %q", p.AgentID, got, tt.want[i])
				}
				if len(p.Mix) != tt.mix[i] {
					t.Errorf("%s: mix %v, want %d entries", p.AgentID, mixIDs(p), tt.mix[i])
				}
				objective += p.Load.ObjectiveValue
			}
			if math.Abs(objective-200) > 1e-9 {
				t.Errorf("objective shares sum to %v, want 200", objective)
			}
		})
	}
}

// TestSplitGivesTheServersTheirClientPools checks the client slices of count 0
// of the agents that serve a split entry (bug #1006): one for each client pool,
// naming the port that its servers sit on, and none when they sit on several.
func TestSplitGivesTheServersTheirClientPools(t *testing.T) {
	locations := [4]string{"agent-a/eth1", "agent-b/eth1", "agent-a/eth2", "agent-b/eth2"}
	for _, tt := range []struct {
		name                   string
		firstPool, secondPool  [2]string // client and server pool of each mix entry
		wantClient, wantServer string
	}{
		{
			"two client pools and one server pool",
			[2]string{"users", "web"}, [2]string{"staff", "web"},
			"users:c0:10 web:c0:0 staff:c1:10",
			"users:s0:0 web:s0:4 staff:s0:0 names:s1:4",
		},
		{
			"one client pool and two entries to one server pool",
			[2]string{"users", "web"}, [2]string{"users", "web"},
			"users:c0:10 web:c0:0 staff:c1:10",
			"users:s0:0 web:s0:4 names:s1:4",
		},
		{
			"the servers of one client pool on two ports",
			[2]string{"users", "web"}, [2]string{"users", "names"},
			"users:c0:10 web:c0:0 staff:c1:10 names:c0:0",
			"web:s0:4 names:s1:4",
		},
		{
			"two ports for one client pool and one port for another",
			[2]string{"users", "web"}, [2]string{"staff", "names"},
			"users:c0:10 web:c0:0 staff:c1:10 names:c1:0",
			"users:s0:0 web:s0:4 staff:s1:0 names:s1:4",
		},
	} {
		t.Run(tt.name, func(t *testing.T) {
			req := twoPairs(t, locations, twoAgents()...)
			mix := req.Config.Profile.Mix
			mix[0].ClientPool, mix[0].ServerPool = tt.firstPool[0], tt.firstPool[1]
			mix[1].ClientPool, mix[1].ServerPool = tt.secondPool[0], tt.secondPool[1]
			plans, err := Compile(req)
			if err != nil {
				t.Fatal(err)
			}
			for i, want := range []string{tt.wantClient, tt.wantServer} {
				if got := describe(plans[i]); got != want {
					t.Errorf("%s: slices %q, want %q", plans[i].AgentID, got, want)
				}
			}
			for _, e := range plans[1].Mix {
				if e.ClientPool != "" {
					t.Errorf("entry %s of the servers names client pool %s, want none", e.ID, e.ClientPool)
				}
			}
		})
	}
}

// TestSplitKeepsTheSelectedBackend checks that a split leaves the backend of
// an agent that selected AF_XDP alone. A plan that names another backend than
// the selected one is refused by the agent, and an unforced agent falls back
// to the kernel backend because of the slice of count 0.
func TestSplitKeepsTheSelectedBackend(t *testing.T) {
	cfg := loadConfig(t, filepath.Join("testdata", "split_two_agents.yaml"))
	agents := twoAgents()
	agents[0].Backend, agents[1].Backend = "af_xdp", "af_xdp"
	plans, err := Compile(Request{RunID: "r", Config: cfg, Agents: agents, Scenarios: exampleCatalog(t)})
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range plans {
		if p.Backend != "BACKEND_AF_XDP" {
			t.Errorf("%s: backend %s", p.AgentID, p.Backend)
		}
	}
}

func TestSplitRefusals(t *testing.T) {
	for _, tt := range []struct {
		name      string
		locations [4]string // empty means the split of split_two_agents on both pairs
		mutate    func(*Request)
		want      error
		text      []string
	}{
		{
			name:      "servers on one of the client agents",
			locations: [4]string{"*/eth1", "agent-a/eth2", "agent-a/eth3", "agent-a/eth4"},
			want:      ErrInvalidConfig,
			text: []string{
				"network.ports[1]: port s0 does not run on agent agent-b, which starts clients of mix entry web_get",
				"put the clients and the servers on different agents, or the server port on every agent that runs the client port",
			},
		},
		{
			name:      "sides that overlap in part",
			locations: [4]string{"*/eth1", "*/eth2", "agent-a/eth3", "agent-a/eth4"},
			mutate: func(r *Request) {
				r.Agents = append(r.Agents, Agent{ID: "agent-c", Cores: 2, Interfaces: []string{"eth2"}})
				r.Agents[0].Interfaces = []string{"eth1", "eth3", "eth4"}
				r.Agents[1].Interfaces = []string{"eth1", "eth2"}
			},
			want: ErrInvalidConfig,
			text: []string{"network.ports[1]: port s0 does not run on agent agent-a", "on different agents"},
		},
		{
			name:   "old client agent",
			mutate: func(r *Request) { r.Agents[0].EngineAPI = "0.2.9" },
			want:   ErrAgentTooOld,
			text:   []string{"network.ports[0]: port c0", "agent agent-a reports engine_api 0.2.9", "0.2.10 or later", "upgrade the agent"},
		},
		{
			name:   "old server agent",
			mutate: func(r *Request) { r.Agents[1].EngineAPI = "0.2.8" },
			want:   ErrAgentTooOld,
			text:   []string{"network.ports[1]: port s0", "agent agent-b reports engine_api 0.2.8", "upgrade the agent"},
		},
		{
			name: "forced client agent",
			mutate: func(r *Request) {
				r.Agents[0].Backend, r.Agents[0].BackendForced = "af_xdp", true
			},
			want: ErrInvalidConfig,
			text: []string{"network.ports[0]: port c0", "agent agent-a is forced to af_xdp", "without --backend af_xdp"},
		},
		{
			name: "forced server agent",
			mutate: func(r *Request) {
				r.Agents[1].Backend, r.Agents[1].BackendForced = "af_xdp", true
			},
			want: ErrInvalidConfig,
			text: []string{"network.ports[1]: port s0", "agent agent-b is forced to af_xdp"},
		},
		{
			name: "dhcp4 clients",
			mutate: func(r *Request) {
				hp := &r.Config.Network.HostPools[0]
				hp.IPv4, hp.DHCP4 = "", &struct{}{}
			},
			want: ErrInvalidConfig,
			text: []string{"network.ports[0]: port c0", "agent agent-a", "dhcp4", "users"},
		},
	} {
		t.Run(tt.name, func(t *testing.T) {
			locations := tt.locations
			if locations[0] == "" {
				locations = [4]string{"agent-a/eth1", "agent-b/eth1", "agent-a/eth2", "agent-b/eth2"}
			}
			req := twoPairs(t, locations, twoAgents()...)
			if tt.mutate != nil {
				tt.mutate(&req)
			}
			_, err := Compile(req)
			if !errors.Is(err, tt.want) {
				t.Fatalf("error %v, want %v", err, tt.want)
			}
			for _, s := range tt.text {
				if !strings.Contains(err.Error(), s) {
					t.Errorf("error %q lacks %q", err, s)
				}
			}
		})
	}
}

// TestNoSplitNoNewDemands checks that a test whose sides share their agents
// asks nothing new of an old or forced agent, and that an inventory without
// versions still compiles a split.
func TestNoSplitNoNewDemands(t *testing.T) {
	old := []Agent{{ID: "agent-a", Cores: 2, EngineAPI: "0.2.8", Backend: "af_xdp", BackendForced: true}}
	if _, err := Compile(twoPairs(t, [4]string{"eth1", "eth2", "eth3", "eth4"}, old...)); err != nil {
		t.Errorf("one agent: %v", err)
	}
	unknown := []Agent{{ID: "agent-a", Cores: 2}, {ID: "agent-b", Cores: 2}}
	cfg := loadConfig(t, filepath.Join("testdata", "split_two_agents.yaml"))
	if _, err := Compile(Request{RunID: "r", Config: cfg, Agents: unknown, Scenarios: exampleCatalog(t)}); err != nil {
		t.Errorf("unknown versions: %v", err)
	}
}
