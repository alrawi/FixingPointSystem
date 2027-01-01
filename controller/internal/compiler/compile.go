// SPDX-License-Identifier: GPL-3.0-only

// Package compiler compiles a test configuration and an agent inventory into
// one plan per agent. Compile reads no clock and does no I/O, and it draws a
// random number only when neither the configuration nor the request names a
// seed, so the same request with a seed always yields the same plans.
//
// The compiler normalizes the mix by sessions, splits every host pool across
// the workers of the agents that run its port in proportion to their cores,
// splits every rate across the workers that own hosts of the client pool of
// its mix entry, and derives the load phase fractions. When the client port and
// the server port of an entry run on different agents, the client agents get the
// server pool as a slice of count 0, and the server agents the client pool.
// Byte based mix correction arrives in CTL-12.
package compiler

import (
	"crypto/rand"
	"crypto/sha256"
	"encoding/binary"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"maps"
	"math"
	"net/netip"
	"regexp"
	"sort"
	"strconv"
	"strings"

	"go.yaml.in/yaml/v3"
)

// DefaultEngineAPI is the engine contract version that plans target when the
// request names none.
const DefaultEngineAPI = "0.2.0"

// Sentinel errors that callers test with errors.Is.
var (
	// ErrInvalidConfig reports a test configuration that breaks a rule the compiler needs.
	ErrInvalidConfig = errors.New("invalid test configuration")
	// ErrInvalidInventory reports an agent inventory that cannot run any plan.
	ErrInvalidInventory = errors.New("invalid agent inventory")
	// ErrInvalidCatalog reports a scenario catalog with duplicate or inconsistent entries.
	ErrInvalidCatalog = errors.New("invalid scenario catalog")
	// ErrUnknownScenario reports a mix entry whose scenario the catalog lacks.
	ErrUnknownScenario = errors.New("unknown scenario")
	// ErrAmbiguousScenario reports a bare scenario name that several modules export.
	ErrAmbiguousScenario = errors.New("ambiguous scenario")
	// ErrPoolTooSmall reports a host pool that cannot give every agent at least one host.
	ErrPoolTooSmall = errors.New("host pool too small for the agents")
	// ErrAgentTooOld reports an agent whose engine_api cannot apply a part of the plan. A criterion with labels needs engine_api 0.2.3 or later, because an older agent skips the labels and would count every series of the metric. Clients and servers on different agents need SplitEngineAPI.
	ErrAgentTooOld = errors.New("agent engine api is too old for the plan")
	// ErrNoByteEstimate reports a scenario that has no bytes per session estimate where the test needs one: a throughput objective, or the profile basis bytes.
	ErrNoByteEstimate = errors.New("no bytes per session estimate")
)

// Agent is one entry of the agent inventory.
type Agent struct {
	// ID is the agent identifier that the controller assigned.
	ID string
	// Cores is the number of workers that the agent can run. Worker i pins to core i.
	Cores uint32
	// Backend is kernel, af_xdp, or dpdk. Empty means kernel.
	Backend string
	// BackendForced says that the operator forced Backend. A test with the
	// clients and the servers on different agents refuses an agent that is
	// forced to af_xdp. No version of the agent protocol up to 0.2.10 reports
	// it, so it is false for every registered agent.
	BackendForced bool
	// Interfaces lists the traffic interfaces of the agent. When it is not
	// empty, a port that spreads across agents skips the agent unless the
	// port interface appears in it, and a port pinned to the agent needs it.
	Interfaces []string
	// EngineAPI is the engine_api version that the agent reported, such as
	// 0.2.3. Empty means unknown, and the compiler then applies no version
	// check, so an inventory that has no versions, such as the one that
	// validates a configuration, still compiles. The agent manager checks the
	// version again when it sends the plan.
	EngineAPI string
}

// LabelsEngineAPI is the first engine_api version whose agents apply
// Criterion.labels (CON-15).
const LabelsEngineAPI = "0.2.3"

// DrainEngineAPI is the first engine_api version whose agents read
// Plan.drainTimeout. An older agent skips the field and keeps DefaultDrainS.
const DrainEngineAPI = "0.2.11"

// DefaultDrainS is the seconds that an agent gives the sessions still open when
// the load ends, and maxDrainS the largest value of load.drain_s.
const (
	DefaultDrainS = 30
	maxDrainS     = 3600
)

// Scenario is one scenario that an installed module exports.
type Scenario struct {
	// Module pins the module that exports the scenario.
	Module ModuleRef
	// Name is the scenario name, the part of the ref after the slash.
	Name string
	// Source is the scenario file in YAML.
	Source string
	// BytesPerSession estimates the bytes that one session moves in both
	// directions. The throughput_bps objective and the profile basis bytes
	// need it.
	BytesPerSession float64
	// SettingsSchema is the settings schema of the module manifest as JSON.
	// Empty means that the module accepts no settings.
	SettingsSchema json.RawMessage
}

// Request is the input of Compile.
type Request struct {
	// RunID names the run. Plan ids are <RunID>/<agent id>.
	RunID string
	// EngineAPI is the engine contract version. Empty means DefaultEngineAPI.
	EngineAPI string
	// Seed is the run seed when the configuration sets no timeline.seed. The
	// caller may pick it at the process edge. When it is zero too, Compile
	// draws a random nonzero seed from Rand.
	Seed uint64
	// Rand is the source of the random seed. Empty means crypto/rand.Reader.
	Rand io.Reader
	// Config is the test configuration.
	Config Config
	// Agents is the inventory of agents that run the test, in any order.
	Agents []Agent
	// Scenarios is the catalog of installed scenarios, in any order.
	Scenarios []Scenario
}

var (
	namePattern     = regexp.MustCompile(`^[A-Za-z][A-Za-z0-9_.-]{0,62}$`)
	locationPattern = regexp.MustCompile(`^(?:(?:[A-Za-z0-9_.-]+|\*)/)?[A-Za-z0-9_.:-]+$`)
	scenarioPattern = regexp.MustCompile(`^[a-z][a-z0-9_]*(/[a-z][a-z0-9_]*)?$`)
	macPattern      = regexp.MustCompile(`^([0-9a-f]{2}:){5}[0-9a-f]{2}$`)
	metricPattern   = regexp.MustCompile(`^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$`)
)

var (
	topologies = map[string]bool{"app_sim": true, "client_sim": true, "server_sim": true}
	backends   = map[string]bool{"kernel": true, "af_xdp": true, "dpdk": true}
	objectives = map[string]bool{
		"concurrent_sessions": true, "sessions_per_second": true,
		"throughput_bps": true, "simulated_users": true,
	}
	criterionOps = map[string]string{
		"<": "CRITERION_OP_LT", "<=": "CRITERION_OP_LE", ">": "CRITERION_OP_GT",
		">=": "CRITERION_OP_GE", "==": "CRITERION_OP_EQ", "!=": "CRITERION_OP_NE",
	}
)

// worker is one worker of one agent in the global worker order.
type worker struct {
	agent int
	id    uint32
}

// compiled holds the parts of the plans that every agent shares, and the
// ports of each agent.
type compiled struct {
	modules   []ModuleRef
	scenarios []ScenarioSource
	mix       []MixEntry
	ports     [][]PortBinding // by agent
	portOn    map[string][]bool
	// partial is true when some port runs on fewer than all agents. The mix
	// then names its default pools, because an agent that lacks the first
	// pool of a role would otherwise default to another pool.
	partial   bool
	settings  map[string]map[string]any
	pools     []HostPoolSlice
	externals []ExternalServer
	phases    []LoadPhase
	warmup    Duration
	criteria  []Criterion
	// drain is nil unless the plans must carry Plan.drainTimeout.
	drain *Duration
}

// Compile turns a test configuration and an agent inventory into one plan per
// agent, ordered by agent id. The position of a plan in that order is its
// agent index. The result depends only on the request.
func Compile(req Request) ([]Plan, error) {
	name := req.Config.Metadata.Name
	plans, err := compile(req)
	if err != nil {
		return nil, fmt.Errorf("compile test %q: %w", name, err)
	}
	return plans, nil
}

func compile(req Request) ([]Plan, error) {
	cfg := req.Config
	if req.RunID == "" {
		return nil, errors.New("run id is empty")
	}
	agents, err := sortedAgents(req.Agents)
	if err != nil {
		return nil, err
	}
	if err := checkHeader(cfg); err != nil {
		return nil, err
	}
	var c compiled
	poolIndex, err := c.network(cfg, agents)
	if err != nil {
		return nil, err
	}
	estimates, err := c.profile(cfg, poolIndex, req.Scenarios)
	if err != nil {
		return nil, err
	}
	if err := checkServerPorts(cfg, req.Scenarios); err != nil {
		return nil, err
	}
	if err := c.loadAndCriteria(cfg); err != nil {
		return nil, err
	}
	if err := c.checkLabelSupport(agents); err != nil {
		return nil, err
	}
	if err := c.checkDrainSupport(agents); err != nil {
		return nil, err
	}
	if err := c.checkSiteNamesSupport(agents); err != nil {
		return nil, err
	}

	workers := make([]worker, 0)
	cores := make([]uint32, len(agents))
	for a, ag := range agents {
		cores[a] = ag.Cores
		for i := uint32(0); i < ag.Cores; i++ {
			workers = append(workers, worker{agent: a, id: i})
		}
	}
	onAgent := make([][]bool, len(cfg.Network.HostPools))
	for i, hp := range cfg.Network.HostPools {
		onAgent[i] = c.portOn[hp.Port]
	}
	hosts, slices, err := splitPools(cfg.Network.HostPools, workers, onAgent)
	if err != nil {
		return nil, err
	}
	eligible, err := eligibleWorkers(cfg, hosts)
	if err != nil {
		return nil, err
	}
	rates, agentValue, err := splitRates(cfg.Load.Objective, c.mix, estimates, workers, cores, eligible)
	if err != nil {
		return nil, err
	}

	engineAPI := req.EngineAPI
	if engineAPI == "" {
		engineAPI = DefaultEngineAPI
	}
	seed, err := chooseSeed(cfg, req)
	if err != nil {
		return nil, err
	}
	modules := make([]PlanModule, len(c.modules))
	for i, m := range c.modules {
		modules[i] = PlanModule{
			Name: m.Name, Version: m.Version, Digest: m.Digest,
			Signature: m.Signature, SignatureKeyID: m.SignatureKeyID,
			Settings: c.settings[m.Name],
		}
	}
	hasRate := make([][]bool, len(agents))
	for a := range hasRate {
		hasRate[a] = make([]bool, len(c.mix))
	}
	for i, el := range eligible {
		for _, g := range el {
			hasRate[workers[g].agent][i] = true
		}
	}
	remote, err := placeSides(cfg, c.mix, agents, onAgent)
	if err != nil {
		return nil, err
	}
	plans := make([]Plan, len(agents))
	var agentIndex uint32
	for a, ag := range agents {
		backend := ag.Backend
		if backend == "" {
			backend = "kernel"
		}
		p := Plan{
			PlanID:          req.RunID + "/" + ag.ID,
			RunID:           req.RunID,
			AgentID:         ag.ID,
			TestName:        cfg.Metadata.Name,
			EngineAPI:       engineAPI,
			Seed:            seed,
			Topology:        enumName("TOPOLOGY_", cfg.Topology),
			Backend:         enumName("BACKEND_", backend),
			Modules:         modules,
			Scenarios:       c.scenarios,
			Ports:           c.ports[a],
			ExternalServers: c.externals,
			Load: &LoadPlan{
				Objective:      enumName("LOAD_OBJECTIVE_", cfg.Load.Objective.Type),
				ObjectiveValue: agentValue[a],
				Phases:         c.phases,
			},
			Warmup:   c.warmup,
			Criteria: c.criteria,
			// agents is sorted by id, so the index does not depend on the
			// order of the request.
			AgentIndex:   agentIndex,
			DrainTimeout: c.drain,
		}
		agentIndex++
		for i, e := range c.mix {
			if !hasRate[a][i] && !runsServers(cfg, e, a, onAgent) {
				continue
			}
			// An agent that keeps the entry only for its servers holds no
			// host of the client pool. A plan must not name a pool that it
			// does not list (bug #888) or one that is listed with count 0
			// (bug #1006). e is a copy of the shared entry.
			if !holdsPool(cfg, e.ClientPool, a, onAgent) {
				e.ClientPool = ""
			}
			p.Mix = append(p.Mix, e)
		}
		for i, pool := range c.pools {
			s := pool
			switch {
			case onAgent[i][a]:
				s.Offset, s.Count = slices[i][a].offset, slices[i][a].count
			case remote[i][a] != "":
				// The hosts run on other agents, so the slice keeps offset
				// and count 0 and names the port that reaches them.
				s.Port = remote[i][a]
			default:
				continue
			}
			p.HostPools = append(p.HostPools, s)
		}
		for g, w := range workers {
			if w.agent != a {
				continue
			}
			p.Workers = append(p.Workers, WorkerPlan{
				WorkerID: w.id,
				Core:     w.id,
				Hosts:    hosts[g],
				Rates:    rates[g],
			})
		}
		plans[a] = p
	}
	return plans, nil
}

// runsServers reports whether agent a emulates hosts of the server pool of a
// mix entry, so that its plan needs the entry to start the servers.
func runsServers(cfg Config, e MixEntry, a int, onAgent [][]bool) bool {
	if cfg.Topology == "client_sim" {
		return false
	}
	name := e.ServerPool
	if name == "" {
		name = defaultPool(cfg.Network.HostPools, "server")
	}
	if name == "" {
		return true
	}
	for i, hp := range cfg.Network.HostPools {
		if hp.Name == name {
			return onAgent[i][a]
		}
	}
	return true
}

// holdsPool reports whether agent a holds a slice of the named host pool. An
// empty or unknown name is no pool.
func holdsPool(cfg Config, name string, a int, onAgent [][]bool) bool {
	for i, hp := range cfg.Network.HostPools {
		if hp.Name == name {
			return onAgent[i][a]
		}
	}
	return false
}

// chooseSeed returns the seed of the run. It takes the configuration first,
// then the request, and draws a random nonzero seed when both are missing.
func chooseSeed(cfg Config, req Request) (uint64, error) {
	switch {
	case cfg.Timeline.Seed != nil:
		if *cfg.Timeline.Seed == 0 {
			return 0, invalid("timeline.seed", "seed 0 is not allowed, the minimum is 1")
		}
		return *cfg.Timeline.Seed, nil
	case req.Seed != 0:
		return req.Seed, nil
	}
	src := req.Rand
	if src == nil {
		src = rand.Reader
	}
	var b [8]byte
	if _, err := io.ReadFull(src, b[:]); err != nil {
		return 0, fmt.Errorf("draw a random seed: %w", err)
	}
	// The remainder lies in 0 to MaxUint64-1, so adding one never gives zero.
	return binary.BigEndian.Uint64(b[:])%math.MaxUint64 + 1, nil
}

// defaultPool is the first pool of a role, which a mix entry without a pool
// name uses. It is empty when no pool has the role.
func defaultPool(pools []HostPool, role string) string {
	for _, hp := range pools {
		if hp.Role == role {
			return hp.Name
		}
	}
	return ""
}

// eligibleWorkers lists, for each mix entry, the global indexes of the
// workers that own hosts of the client pool of the entry. Only these workers
// can start the sessions of the entry. A configuration without a client pool
// leaves every worker eligible.
func eligibleWorkers(cfg Config, hosts [][]HostRange) ([][]int, error) {
	out := make([][]int, len(cfg.Profile.Mix))
	for i, m := range cfg.Profile.Mix {
		pool := m.ClientPool
		if pool == "" {
			pool = defaultPool(cfg.Network.HostPools, "client")
		}
		for g, ranges := range hosts {
			if pool == "" || ownsHosts(ranges, pool) {
				out[i] = append(out[i], g)
			}
		}
		if len(out[i]) == 0 {
			return nil, invalid(fmt.Sprintf("profile.mix[%d]", i), "no worker owns hosts of client pool %s", pool)
		}
	}
	return out, nil
}

func ownsHosts(ranges []HostRange, pool string) bool {
	for _, r := range ranges {
		if r.Pool == pool && r.Count > 0 {
			return true
		}
	}
	return false
}

// formatSeconds writes a number of seconds for a message.
func formatSeconds(s float64) string { return strconv.FormatFloat(s, 'f', -1, 64) }

func invalid(path, format string, args ...any) error {
	return fmt.Errorf("%w: %s: %s", ErrInvalidConfig, path, fmt.Sprintf(format, args...))
}

func sortedAgents(in []Agent) ([]Agent, error) {
	if len(in) == 0 {
		return nil, fmt.Errorf("%w: no agents", ErrInvalidInventory)
	}
	agents := append([]Agent(nil), in...)
	sort.Slice(agents, func(i, j int) bool { return agents[i].ID < agents[j].ID })
	var total uint64
	for i, ag := range agents {
		switch {
		case ag.ID == "" || strings.Contains(ag.ID, "/"):
			return nil, fmt.Errorf("%w: agent id %q is empty or contains a slash", ErrInvalidInventory, ag.ID)
		case i > 0 && agents[i-1].ID == ag.ID:
			return nil, fmt.Errorf("%w: duplicate agent %s", ErrInvalidInventory, ag.ID)
		case ag.Cores == 0:
			return nil, fmt.Errorf("%w: agent %s has no cores", ErrInvalidInventory, ag.ID)
		case ag.Backend != "" && !backends[ag.Backend]:
			return nil, fmt.Errorf("%w: agent %s has unknown backend %q", ErrInvalidInventory, ag.ID, ag.Backend)
		}
		total += uint64(ag.Cores)
	}
	if total > math.MaxUint32 {
		return nil, fmt.Errorf("%w: %d cores in total exceed the supported count", ErrInvalidInventory, total)
	}
	return agents, nil
}

func checkHeader(cfg Config) error {
	switch {
	case cfg.APIVersion != "fixingpoint.dev/v1alpha1":
		return invalid("apiVersion", "unsupported value %q", cfg.APIVersion)
	case cfg.Kind != "Test":
		return invalid("kind", "unsupported value %q", cfg.Kind)
	case !namePattern.MatchString(cfg.Metadata.Name):
		return invalid("metadata.name", "invalid name %q", cfg.Metadata.Name)
	case !topologies[cfg.Topology]:
		return invalid("topology", "unknown topology %q", cfg.Topology)
	}
	return nil
}

// network checks ports, host pools, and external servers and fills the
// shared parts of the plan. It returns the pool index by name.
func (c *compiled) network(cfg Config, agents []Agent) (map[string]int, error) {
	n := cfg.Network
	if len(n.Ports) == 0 {
		return nil, invalid("network.ports", "a test needs at least one port")
	}
	ports := make(map[string]bool, len(n.Ports))
	c.ports = make([][]PortBinding, len(agents))
	c.portOn = make(map[string][]bool, len(n.Ports))
	for i, p := range n.Ports {
		path := fmt.Sprintf("network.ports[%d]", i)
		switch {
		case !namePattern.MatchString(p.Name):
			return nil, invalid(path, "invalid name %q", p.Name)
		case ports[p.Name]:
			return nil, invalid(path, "duplicate port %s", p.Name)
		case !locationPattern.MatchString(p.Location):
			return nil, invalid(path, "location %q is not <agent>/<interface>, */<interface>, or <interface>", p.Location)
		case p.MTU != 0 && (p.MTU < 576 || p.MTU > 9216):
			return nil, invalid(path, "mtu %d is outside 576 to 9216", p.MTU)
		}
		ports[p.Name] = true
		iface := p.Location[strings.Index(p.Location, "/")+1:]
		on, err := portAgents(p.Name, strings.TrimSuffix(p.Location[:len(p.Location)-len(iface)], "/"), iface, agents)
		if err != nil {
			return nil, err
		}
		c.portOn[p.Name] = on
		for a, ok := range on {
			if !ok {
				c.partial = true
				continue
			}
			c.ports[a] = append(c.ports[a], PortBinding{Name: p.Name, InterfaceName: iface, MTU: uint32(p.MTU)}) //nolint:gosec // G115: checked against 9216 above
		}
	}

	if len(n.HostPools) == 0 {
		return nil, invalid("network.host_pools", "a test needs at least one host pool")
	}
	index := make(map[string]int, len(n.HostPools))
	roles := map[string]bool{}
	for i, hp := range n.HostPools {
		path := fmt.Sprintf("network.host_pools[%d]", i)
		slice, err := poolSlice(path, i, hp, ports)
		if err != nil {
			return nil, err
		}
		if _, dup := index[hp.Name]; dup {
			return nil, invalid(path, "duplicate host pool %s", hp.Name)
		}
		index[hp.Name] = i
		roles[hp.Role] = true
		c.pools = append(c.pools, slice)
	}
	if cfg.Topology == "app_sim" && (!roles["client"] || !roles["server"]) {
		return nil, invalid("network.host_pools", "app_sim needs a client pool and a server pool")
	}

	for i, es := range n.ExternalServers {
		path := fmt.Sprintf("network.external_servers[%d]", i)
		switch {
		case !namePattern.MatchString(es.Name):
			return nil, invalid(path, "invalid name %q", es.Name)
		case es.Address == "":
			return nil, invalid(path, "address is empty")
		case es.Port < 0 || es.Port > 65535:
			return nil, invalid(path, "port %d is outside 1 to 65535", es.Port)
		}
		c.externals = append(c.externals, ExternalServer{Name: es.Name, Address: es.Address, Port: uint32(es.Port)}) //nolint:gosec // G115: checked against 65535 above
	}
	if cfg.Topology == "client_sim" && len(c.externals) == 0 {
		return nil, invalid("network.external_servers", "client_sim needs external servers")
	}
	return index, nil
}

// portAgents returns the agents that run a port. The location <agent>/<interface>
// pins the port to that one agent, which must be in the inventory and must
// have the interface. A bare <interface> or */<interface> spreads the port
// across every agent that has the interface, where an agent with an empty
// interface list counts as having it.
func portAgents(port, agent, iface string, agents []Agent) ([]bool, error) {
	on := make([]bool, len(agents))
	if agent != "" && agent != "*" {
		for a, ag := range agents {
			if ag.ID != agent {
				continue
			}
			if len(ag.Interfaces) > 0 && !contains(ag.Interfaces, iface) {
				return nil, fmt.Errorf("%w: agent %s has no interface %s for port %s", ErrInvalidInventory, ag.ID, iface, port)
			}
			on[a] = true
			return on, nil
		}
		return nil, fmt.Errorf("%w: port %s is pinned to agent %s, which is not in the inventory", ErrInvalidInventory, port, agent)
	}
	found := false
	for a, ag := range agents {
		if len(ag.Interfaces) == 0 || contains(ag.Interfaces, iface) {
			on[a], found = true, true
		}
	}
	if !found {
		return nil, fmt.Errorf("%w: no agent has interface %s for port %s", ErrInvalidInventory, iface, port)
	}
	return on, nil
}

func contains(list []string, s string) bool {
	for _, v := range list {
		if v == s {
			return true
		}
	}
	return false
}

// poolSlice checks one host pool and returns its shared slice fields.
func poolSlice(path string, index int, hp HostPool, ports map[string]bool) (HostPoolSlice, error) {
	switch {
	case !namePattern.MatchString(hp.Name):
		return HostPoolSlice{}, invalid(path, "invalid name %q", hp.Name)
	case !ports[hp.Port]:
		return HostPoolSlice{}, invalid(path, "unknown port %q", hp.Port)
	case hp.Role != "client" && hp.Role != "server":
		return HostPoolSlice{}, invalid(path, "unknown role %q", hp.Role)
	case hp.DHCP4 != nil && hp.Role != "client":
		return HostPoolSlice{}, invalid(path, "dhcp4 needs role client, not %s", hp.Role)
	case hp.DHCP4 != nil && (hp.IPv4 != "" || hp.IPv6 != "" || hp.Gateway != ""):
		return HostPoolSlice{}, invalid(path, "dhcp4 excludes ipv4, ipv6, and gateway")
	case hp.IPv4 == "" && hp.IPv6 == "" && hp.DHCP4 == nil:
		return HostPoolSlice{}, invalid(path, "a host pool needs ipv4, ipv6, or dhcp4")
	case hp.Count < 1 || hp.Count > math.MaxUint32:
		return HostPoolSlice{}, invalid(path, "count %d is outside 1 to %d", hp.Count, uint32(math.MaxUint32))
	case hp.VLAN < 0 || hp.VLAN > 4094:
		return HostPoolSlice{}, invalid(path, "vlan %d is outside 1 to 4094", hp.VLAN)
	}
	count := uint64(hp.Count) //nolint:gosec // G115: checked to lie in 1 to MaxUint32 above
	var gw netip.Addr
	if hp.Gateway != "" {
		var err error
		if gw, err = netip.ParseAddr(hp.Gateway); err != nil {
			return HostPoolSlice{}, invalid(path, "gateway %q is not an address", hp.Gateway)
		}
	}
	for _, prefix := range []string{hp.IPv4, hp.IPv6} {
		if prefix == "" {
			continue
		}
		usable, err := usableHosts(prefix, gw)
		if err != nil {
			return HostPoolSlice{}, invalid(path, "%v", err)
		}
		if count > usable {
			return HostPoolSlice{}, invalid(path, "count %d exceeds %d usable addresses of %s", count, usable, prefix)
		}
	}
	mac := hp.MACBase
	if mac == "" {
		// A locally administered base per pool keeps MAC addresses unique
		// across pools and agents. It leaves 24 bits for the host index.
		if count > 1<<24 || index >= 1<<16 {
			return HostPoolSlice{}, invalid(path, "count %d needs an explicit mac_base", count)
		}
		mac = fmt.Sprintf("02:%02x:%02x:00:00:00", index>>8, index&0xff)
	} else {
		if !macPattern.MatchString(mac) {
			return HostPoolSlice{}, invalid(path, "mac_base %q is not lowercase colon notation", mac)
		}
		if macValue(mac)+count-1 > 1<<48-1 {
			return HostPoolSlice{}, invalid(path, "mac_base %s plus %d hosts overflows", mac, count)
		}
	}
	return HostPoolSlice{
		Name:       hp.Name,
		Port:       hp.Port,
		Role:       enumName("HOST_ROLE_", hp.Role),
		IPv4Prefix: hp.IPv4,
		IPv6Prefix: hp.IPv6,
		PoolCount:  uint32(count), //nolint:gosec // G115: checked to lie in 1 to MaxUint32 above
		Gateway:    hp.Gateway,
		VLAN:       uint32(hp.VLAN), //nolint:gosec // G115: checked against 4094 above
		MACBase:    mac,
		OSProfile:  hp.OSProfile,
		Dhcp4:      hp.DHCP4,
	}, nil
}

func macValue(mac string) uint64 {
	var v uint64
	for _, part := range strings.Split(mac, ":") {
		b, _ := hex.DecodeString(part) // the pattern guarantees two hex digits
		v = v<<8 | uint64(b[0])
	}
	return v
}

// usableHosts counts the host addresses of prefix with the rules of the plan
// contract. IPv4 loses the network and broadcast addresses, IPv6 loses the
// network address, and a gateway inside the prefix loses one more.
func usableHosts(prefix string, gw netip.Addr) (uint64, error) {
	p, err := netip.ParsePrefix(prefix)
	if err != nil {
		return 0, fmt.Errorf("prefix %q: %w", prefix, err)
	}
	if p.Masked() != p {
		return 0, fmt.Errorf("prefix %s has host bits set", prefix)
	}
	hostBits := p.Addr().BitLen() - p.Bits()
	if hostBits >= 63 {
		return math.MaxInt64, nil
	}
	usable := uint64(1)<<hostBits - 1
	if p.Addr().Is4() && p.Bits() < 31 {
		usable--
	}
	if gw.IsValid() && gw.Is4() == p.Addr().Is4() {
		if !p.Contains(gw) {
			return 0, fmt.Errorf("gateway %s is outside %s", gw, prefix)
		}
		usable--
	}
	return usable, nil
}

// profile resolves the mix against the catalog and normalizes the weights.
// It returns the bytes per session estimate of each mix entry.
//
// The Weight of a compiled mix entry is always its session share, because the
// worker rates divide the session rate by it. With the basis sessions it is
// the configured weight over the total. With the basis bytes the configured
// weight is the share of the bytes, and the session share of entry i is
// proportional to weight_i over its bytes per session, so that sessions at
// these shares move the configured byte shares. A scenario without a positive
// finite estimate cannot be converted, and the compiler refuses the test with
// ErrNoByteEstimate, because a silent fallback to session shares would run
// another mix than the one that the test asks for.
func (c *compiled) profile(cfg Config, pools map[string]int, catalog []Scenario) ([]float64, error) {
	prof := cfg.Profile
	if prof.Basis != "sessions" && prof.Basis != "bytes" {
		return nil, invalid("profile.basis", "unknown basis %q", prof.Basis)
	}
	if len(prof.Mix) == 0 {
		return nil, invalid("profile.mix", "a test needs at least one mix entry")
	}
	byRef, byName, err := indexCatalog(catalog)
	if err != nil {
		return nil, err
	}
	var total float64
	for i, m := range prof.Mix {
		if math.IsNaN(m.Weight) || math.IsInf(m.Weight, 0) || m.Weight <= 0 {
			return nil, invalid(fmt.Sprintf("profile.mix[%d]", i), "weight %v is not positive", m.Weight)
		}
		total += m.Weight
	}
	modules := map[string]ModuleRef{}
	used := map[string]ScenarioSource{}
	ids := map[string]bool{}
	estimates := make([]float64, len(prof.Mix))
	for i, m := range prof.Mix {
		path := fmt.Sprintf("profile.mix[%d]", i)
		sc, err := resolve(path, m.Scenario, byRef, byName)
		if err != nil {
			return nil, err
		}
		for _, link := range []struct{ field, pool, role string }{
			{"client_pool", m.ClientPool, "client"}, {"server_pool", m.ServerPool, "server"},
		} {
			if link.pool == "" {
				continue
			}
			pi, ok := pools[link.pool]
			if !ok {
				return nil, invalid(path+"."+link.field, "unknown host pool %q", link.pool)
			}
			if role := cfg.Network.HostPools[pi].Role; role != link.role {
				return nil, invalid(path+"."+link.field, "host pool %s has role %s", link.pool, role)
			}
		}
		ref := sc.Module.Name + "/" + sc.Name
		if prev, ok := modules[sc.Module.Name]; ok && prev != sc.Module {
			return nil, fmt.Errorf("%w: module %s appears with two versions or digests", ErrInvalidCatalog, sc.Module.Name)
		}
		modules[sc.Module.Name] = sc.Module
		sum := sha256.Sum256([]byte(sc.Source))
		used[ref] = ScenarioSource{Ref: ref, Module: sc.Module.Name, Source: sc.Source, Digest: "sha256:" + hex.EncodeToString(sum[:])}
		estimates[i] = sc.BytesPerSession

		id := sc.Name
		for n := 2; ids[id]; n++ {
			id = fmt.Sprintf("%s_%d", sc.Name, n)
		}
		ids[id] = true
		entry := MixEntry{
			ID:         id,
			Scenario:   ref,
			Weight:     m.Weight / total,
			Params:     m.Params,
			ClientPool: m.ClientPool,
			ServerPool: m.ServerPool,
		}
		if c.partial {
			if entry.ClientPool == "" {
				entry.ClientPool = defaultPool(cfg.Network.HostPools, "client")
			}
			if entry.ServerPool == "" {
				entry.ServerPool = defaultPool(cfg.Network.HostPools, "server")
			}
		}
		c.mix = append(c.mix, entry)
	}
	if prof.Basis == "bytes" {
		if err := c.bytesToSessions(estimates); err != nil {
			return nil, err
		}
	}
	settings, err := moduleSettings(cfg, catalog, modules)
	if err != nil {
		return nil, err
	}
	c.settings = settings
	for _, name := range sortedKeys(modules) {
		c.modules = append(c.modules, modules[name])
	}
	for _, ref := range sortedKeys(used) {
		c.scenarios = append(c.scenarios, used[ref])
	}
	return estimates, nil
}

func indexCatalog(catalog []Scenario) (map[string]Scenario, map[string][]Scenario, error) {
	byRef := make(map[string]Scenario, len(catalog))
	byName := make(map[string][]Scenario, len(catalog))
	for _, sc := range catalog {
		ref := sc.Module.Name + "/" + sc.Name
		if !scenarioPattern.MatchString(ref) || !strings.Contains(ref, "/") {
			return nil, nil, fmt.Errorf("%w: invalid scenario ref %q", ErrInvalidCatalog, ref)
		}
		if _, dup := byRef[ref]; dup {
			return nil, nil, fmt.Errorf("%w: duplicate scenario %s", ErrInvalidCatalog, ref)
		}
		byRef[ref] = sc
		byName[sc.Name] = append(byName[sc.Name], sc)
	}
	return byRef, byName, nil
}

func resolve(path, ref string, byRef map[string]Scenario, byName map[string][]Scenario) (Scenario, error) {
	if !scenarioPattern.MatchString(ref) {
		return Scenario{}, invalid(path+".scenario", "invalid scenario reference %q", ref)
	}
	if strings.Contains(ref, "/") {
		sc, ok := byRef[ref]
		if !ok {
			return Scenario{}, fmt.Errorf("%s.scenario: %w %s", path, ErrUnknownScenario, ref)
		}
		return sc, nil
	}
	switch found := byName[ref]; len(found) {
	case 0:
		return Scenario{}, fmt.Errorf("%s.scenario: %w %s", path, ErrUnknownScenario, ref)
	case 1:
		return found[0], nil
	default:
		mods := make([]string, len(found))
		for i, sc := range found {
			mods[i] = sc.Module.Name
		}
		sort.Strings(mods)
		return Scenario{}, fmt.Errorf("%s.scenario: %w %s in modules %s", path, ErrAmbiguousScenario, ref, strings.Join(mods, ", "))
	}
}

func sortedKeys[V any](m map[string]V) []string {
	keys := make([]string, 0, len(m))
	for k := range m {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	return keys
}

// bytesToSessions replaces the byte shares in c.mix with the session shares
// that carry them, share_i = (weight_i / bytes_i) / sum_j (weight_j / bytes_j).
func (c *compiled) bytesToSessions(estimates []float64) error {
	var sum float64
	per := make([]float64, len(c.mix))
	for i, e := range c.mix {
		if !(estimates[i] > 0) || math.IsInf(estimates[i], 0) {
			return fmt.Errorf("%w: scenario %s has no positive bytes per session estimate, which profile.basis bytes needs to turn byte weights into session shares", ErrNoByteEstimate, e.Scenario)
		}
		per[i] = e.Weight / estimates[i]
		sum += per[i]
	}
	for i := range c.mix {
		c.mix[i].Weight = per[i] / sum
	}
	return nil
}

// loadAndCriteria checks the objective, derives the phase fractions, and
// converts the warm up period and the criteria.
func (c *compiled) loadAndCriteria(cfg Config) error {
	obj := cfg.Load.Objective
	if !objectives[obj.Type] {
		return invalid("load.objective.type", "unknown objective %q", obj.Type)
	}
	if math.IsNaN(obj.Value) || math.IsInf(obj.Value, 0) || obj.Value <= 0 {
		return invalid("load.objective.value", "value %v is not positive", obj.Value)
	}
	if len(cfg.Load.Phases) == 0 {
		return invalid("load.phases", "a test needs at least one load phase")
	}
	names := map[string]bool{}
	fraction := 0.0
	for i, ph := range cfg.Load.Phases {
		path := fmt.Sprintf("load.phases[%d]", i)
		if !namePattern.MatchString(ph.Name) || names[ph.Name] {
			return invalid(path, "invalid or duplicate name %q", ph.Name)
		}
		names[ph.Name] = true
		if !(ph.DurationS > 0) {
			return invalid(path, "duration_s %v is not positive", ph.DurationS)
		}
		d, err := durationFromSeconds(ph.DurationS)
		if err != nil || d == "" {
			return invalid(path, "duration_s %v is out of range", ph.DurationS)
		}
		phase := LoadPhase{Name: ph.Name, Duration: d}
		switch ph.Shape {
		case "", "hold":
			// A hold phase runs at the steady target.
			phase.Shape, phase.StartFraction, phase.EndFraction = "PHASE_SHAPE_HOLD", 1, 1
		case "linear", "step":
			// A ramp moves toward the steady target from below and back to
			// zero from the target.
			phase.Shape = enumName("PHASE_SHAPE_", ph.Shape)
			phase.StartFraction, phase.EndFraction = fraction, 1
			if fraction >= 1 {
				phase.EndFraction = 0
			}
			if ph.Shape == "step" {
				phase.Steps = uint32(math.Min(math.Max(1, math.Ceil(ph.DurationS)), math.MaxUint32))
			}
		default:
			return invalid(path, "unknown shape %q", ph.Shape)
		}
		fraction = phase.EndFraction
		c.phases = append(c.phases, phase)
	}
	if s := cfg.Load.DrainS; s != nil {
		if *s < 0 || *s > maxDrainS {
			return invalid("load.drain_s", "drain_s %d is not between 0 and %d", *s, maxDrainS)
		}
		if *s != DefaultDrainS {
			d := Duration(strconv.Itoa(*s) + "s")
			c.drain = &d
		}
	}
	warmup, err := durationFromSeconds(cfg.Timeline.WarmupS)
	if err != nil {
		return invalid("timeline.warmup_s", "%v", err)
	}
	c.warmup = warmup
	// The warm up is left out of every result, so it must end before the
	// load does.
	load := 0.0
	for _, ph := range cfg.Load.Phases {
		load += ph.DurationS
	}
	if w := cfg.Timeline.WarmupS; w >= load {
		return invalid("timeline.warmup_s", "the warm up of %s s does not end before the load of %s s does, so nothing would be measured. Make the warm up shorter than the load, or make the load longer.", formatSeconds(w), formatSeconds(load))
	}
	for i, cr := range cfg.Criteria {
		path := fmt.Sprintf("criteria[%d]", i)
		op, ok := criterionOps[cr.Op]
		switch {
		case !metricPattern.MatchString(cr.Metric):
			return invalid(path, "invalid metric %q", cr.Metric)
		case !ok:
			return invalid(path, "unknown op %q", cr.Op)
		case math.IsNaN(cr.Value) || math.IsInf(cr.Value, 0):
			return invalid(path, "value is not finite")
		}
		crit := Criterion{Metric: cr.Metric, Op: op, Value: cr.Value}
		if len(cr.Where) > 0 {
			// The filter reaches the agent as labels, and the metrics layer
			// of the controller applies it to the series as before.
			crit.Labels = maps.Clone(cr.Where)
		}
		c.criteria = append(c.criteria, crit)
	}
	return nil
}

// checkLabelSupport refuses a plan with a labeled criterion when an agent
// reports an engine_api older than LabelsEngineAPI. An agent of 0.2.2 or
// earlier skips the labels and would measure another rule, so the compiler
// fails with a message that names the criterion and the agent, and nothing
// drops the labels silently.
func (c *compiled) checkLabelSupport(agents []Agent) error {
	for i, cr := range c.criteria {
		if len(cr.Labels) == 0 {
			continue
		}
		for _, ag := range agents {
			if ag.EngineAPI != "" && !engineAtLeast(ag.EngineAPI, LabelsEngineAPI) {
				return fmt.Errorf("%w: criteria[%d] filters %s by labels (where), which needs engine_api %s or later, and agent %s reports %s; remove the where filter or upgrade the agent",
					ErrAgentTooOld, i, cr.Metric, LabelsEngineAPI, ag.ID, ag.EngineAPI)
			}
		}
	}
	return nil
}

// checkDrainSupport refuses a test with its own drain time when an agent of
// the run reports an engine_api older than DrainEngineAPI, also one that only
// serves. Such an agent would skip the field and cut the sessions off after
// DefaultDrainS without a word. An agent that names no version passes, as in
// the other version checks: the controller admits no agent without one.
func (c *compiled) checkDrainSupport(agents []Agent) error {
	if c.drain == nil {
		return nil
	}
	for _, ag := range agents {
		if ag.EngineAPI != "" && !engineAtLeast(ag.EngineAPI, DrainEngineAPI) {
			return fmt.Errorf("%w: load.drain_s needs engine_api %s or later, and agent %s reports %s; remove load.drain_s or upgrade the agent",
				ErrAgentTooOld, DrainEngineAPI, ag.ID, ag.EngineAPI)
		}
	}
	return nil
}

// SiteNamesEngineAPI is the first engine_api version whose agents run the
// scenario contract v0.7: a server_name that is a template, session.server_ip,
// and pick() (CON-43), and the action assert (CON-44).
const SiteNamesEngineAPI = "0.2.15"

var (
	placeholders = regexp.MustCompile(`(?s)\{\{(.*?)\}\}`)
	quotedText   = regexp.MustCompile(`'[^']*'`)
	// siteNames matches the two new names of the contract in a placeholder.
	// A function of a module, such as x.pick(), is another one.
	siteNames = regexp.MustCompile(`(?:^|[^\w.])(pick\s*\(|session\s*\.\s*server_ip\b)`)
)

// usesSiteNames returns what the decoded scenario uses of contract v0.7, or "".
func usesSiteNames(v any) string {
	switch v := v.(type) {
	case string:
		for _, p := range placeholders.FindAllStringSubmatch(v, -1) {
			if m := siteNames.FindStringSubmatch(quotedText.ReplaceAllString(p[1], "''")); m != nil {
				if strings.HasPrefix(m[1], "pick") {
					return "pick()"
				}
				return "session.server_ip"
			}
		}
	case []any:
		for _, e := range v {
			if found := usesSiteNames(e); found != "" {
				return found
			}
		}
	case map[string]any:
		if name, ok := v["server_name"].(string); ok && strings.Contains(name, "{{") {
			return "a server_name with a placeholder"
		}
		if body, ok := v["assert"].(map[string]any); ok && body["value"] != nil {
			return "the action assert"
		}
		for _, k := range sortedKeys(v) {
			if found := usesSiteNames(v[k]); found != "" {
				return found
			}
		}
	}
	return ""
}

// checkSiteNamesSupport refuses a scenario of contract v0.7 when an agent of
// the run reports an older engine_api. Such an agent takes the server_name as
// it stands, so its clients would send the text of the placeholder as SNI and
// every handshake would fail with no word about the version.
func (c *compiled) checkSiteNamesSupport(agents []Agent) error {
	for _, sc := range c.scenarios {
		var doc map[string]any
		if yaml.Unmarshal([]byte(sc.Source), &doc) != nil {
			continue // the agent reports a file that does not parse
		}
		feature := usesSiteNames(doc)
		if feature == "" {
			continue
		}
		for _, ag := range agents {
			if ag.EngineAPI != "" && !engineAtLeast(ag.EngineAPI, SiteNamesEngineAPI) {
				return fmt.Errorf("%w: scenario %s uses %s, which needs engine_api %s or later, and agent %s reports %s; remove the scenario from the mix or upgrade the agent",
					ErrAgentTooOld, sc.Ref, feature, SiteNamesEngineAPI, ag.ID, ag.EngineAPI)
			}
		}
	}
	return nil
}

// engineAtLeast reports whether the version v, such as 0.2.3, is at least
// floor. A version that does not parse is older than every floor.
func engineAtLeast(v, floor string) bool {
	have, ok1 := parseVersion(v)
	want, ok2 := parseVersion(floor)
	if !ok1 || !ok2 {
		return false
	}
	for i := range have {
		if have[i] != want[i] {
			return have[i] > want[i]
		}
	}
	return true
}

func parseVersion(v string) ([3]int, bool) {
	var out [3]int
	parts := strings.SplitN(v, ".", 3)
	if len(parts) != 3 {
		return out, false
	}
	for i, p := range parts {
		// Drop a pre-release or build suffix.
		if j := strings.IndexAny(p, "-+"); j >= 0 {
			p = p[:j]
		}
		n, err := strconv.Atoi(p)
		if err != nil || n < 0 {
			return out, false
		}
		out[i] = n
	}
	return out, true
}
