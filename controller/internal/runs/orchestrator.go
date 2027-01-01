// SPDX-License-Identifier: GPL-3.0-only

// Package runs drives test runs. The orchestrator moves each run through the
// run state machine from pending to preparing, running, and stopping, and
// ends it as completed, failed, or aborted. It reserves the agents of a run,
// compiles one plan per agent, sends the prepare, start, and stop commands,
// and contains agent faults. An agent that fails while the run is under way
// ends only its own sessions. The orchestrator marks the run degraded, keeps
// the other agents running, and lets the pass and fail criteria decide the
// outcome when the run stops.
//
// The orchestrator reaches the configuration store, the compiler, the
// scenario catalog, and the agent manager through interfaces, so tests pass
// fakes or the real packages with fake agents.
package runs

import (
	"cmp"
	"context"
	"crypto/rand"
	"encoding/hex"
	"errors"
	"fmt"
	"log/slog"
	"maps"
	"slices"
	"strings"
	"sync"
	"time"

	"google.golang.org/protobuf/encoding/protojson"
	"google.golang.org/protobuf/types/known/durationpb"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/compiler"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/store"
)

// Default timeouts of the agent commands.
const (
	DefaultCommandTimeout = 30 * time.Second
	DefaultDrainTimeout   = 10 * time.Second
)

// Errors that callers test with errors.Is.
var (
	// ErrRunNotFound reports that no run has the requested id.
	ErrRunNotFound = errors.New("run not found")
	// ErrRunFinished reports a stop of a run that already ended.
	ErrRunFinished = errors.New("run already finished")
	// ErrInvalidRequest reports a start request that names a configuration
	// or agents that cannot form a run.
	ErrInvalidRequest = errors.New("invalid run request")
	// ErrNoAgents reports a start request without agents when no agent is
	// reserved by the operator.
	ErrNoAgents = errors.New("no agents for the run")
	// ErrClosed reports that Close ran.
	ErrClosed = errors.New("run orchestrator closed")
)

// ConfigStore returns stored test configurations. *store.SQLite satisfies it.
type ConfigStore interface {
	Get(ctx context.Context, id string) (store.Record, error)
}

// Compiler compiles a run into one plan per agent.
type Compiler interface {
	Compile(req compiler.Request) ([]compiler.Plan, error)
}

// CompilerFunc adapts a function such as compiler.Compile to Compiler.
type CompilerFunc func(req compiler.Request) ([]compiler.Plan, error)

// Compile calls f.
func (f CompilerFunc) Compile(req compiler.Request) ([]compiler.Plan, error) { return f(req) }

// Catalog lists the scenarios of the installed modules.
type Catalog interface {
	Scenarios(ctx context.Context) ([]compiler.Scenario, error)
}

// AgentManager is the part of the agent manager that runs need.
// *agents.Manager satisfies it.
type AgentManager interface {
	List() []agents.Agent
	Get(id string) (agents.Agent, error)
	Reserve(id, holder string) (agents.Agent, error)
	Release(id, holder string) (agents.Agent, error)
	Prepare(ctx context.Context, id string, cmd *agentpb.PrepareCommand) (*agentpb.PrepareResult, error)
	Start(ctx context.Context, id string, cmd *agentpb.StartCommand) (*agentpb.StartResult, error)
	Stop(ctx context.Context, id string, cmd *agentpb.StopCommand) (*agentpb.StopResult, error)
}

var _ AgentManager = (*agents.Manager)(nil)

// Config configures an Orchestrator. Store and Agents are required, and
// zero fields of the others take the defaults that New names.
type Config struct {
	// Store returns the test configurations.
	Store ConfigStore
	// Agents is the agent manager.
	Agents AgentManager
	// Compiler defaults to compiler.Compile.
	Compiler Compiler
	// Catalog lists the installed scenarios. Nil means an empty catalog.
	Catalog Catalog
	// Evaluator decides the verdict of a stopped run. It defaults to
	// EvaluateTotals.
	Evaluator Evaluator
	// Means returns the run totals of a stopped run that the counters of the
	// orchestrator cannot give, the load means of sessions.rate and
	// throughput.bps, which join the totals of the run. Nil adds none.
	Means func(Outcome) map[string]float64
	// Clock tells the time. It defaults to agents.SystemClock.
	Clock agents.Clock
	// NewID returns a fresh run id. It defaults to RandomID.
	NewID func() (string, error)
	// Seed returns the seed that the compiler uses for a configuration
	// without timeline.seed. It defaults to nil, and then the compiler draws
	// a random nonzero seed. The run records the seed of its compiled plans
	// in either case.
	Seed func() uint64
	// CommandTimeout bounds every prepare, start, and stop command.
	CommandTimeout time.Duration
	// DrainTimeout bounds the ramp down of a graceful stop.
	DrainTimeout time.Duration
	// Calibration configures the correction of throughput_bps objectives
	// during a run. It needs an Agents value that implements RateUpdater.
	Calibration CalibrationConfig
	// Clocks measures the clock offsets of the agents. With it, a run on two
	// or more agents checks the clocks before it reserves anything, refuses
	// to start when an agent is more than MaxClockOffset off, and then
	// starts, stops, and sums its counters through a multiagent.Coordinator,
	// so every agent starts at one instant. A run on one agent never uses it.
	// Nil leaves a run on several agents to start each agent in turn without a
	// clock check, which only tests that do not model clocks rely on. The
	// controller sets multiagent.HeartbeatClocks.
	Clocks multiagent.ClockSource
	// MaxClockOffset and StartLead tune the coordinator. They default to
	// multiagent.MaxClockOffset and multiagent.DefaultStartLead.
	MaxClockOffset time.Duration
	StartLead      time.Duration
	// History keeps the runs beyond the life of the process. New loads it.
	// Nil keeps the runs in memory only.
	History History
	// KeptRuns bounds the finished runs when History is set. The run that
	// ended first is deleted first. Zero or less keeps every run.
	KeptRuns int
	// Logger receives structured logs. The default discards them.
	Logger *slog.Logger
	// Baseline is called once for each agent, at the snapshot that ends its
	// warm up, so that the metrics of the run take their baseline at the same
	// snapshot. Nil ignores it. It must not call the orchestrator.
	Baseline func(agentID string, snap *agentpb.CounterSnapshot)
}

// AgentPlan is what the compiled plan of one agent asks of it.
type AgentPlan struct {
	Agent string
	// Role says which sides of the sessions the agent runs.
	Role multiagent.Role
	// Split is true when the agent takes part in a mix entry whose clients
	// and servers run on different agents.
	Split bool
	// Ports names the test ports of the plan.
	Ports []string
	// OSProfiles names the operating system profiles of the hosts that the
	// agent runs, each once and in alphabetical order. It is empty for a run
	// that an earlier controller stored.
	OSProfiles []string
}

// StartRequest is the body of POST /v1/runs.
type StartRequest struct {
	// ConfigID names the stored test configuration.
	ConfigID string
	// Agents names the agents of the run. When empty, the run takes every
	// agent that the operator reserved.
	Agents []string
	// Labels annotate the run.
	Labels map[string]string
}

// Run is a copy of the state of one run.
type Run struct {
	ID       string
	ConfigID string
	State    State
	// Degraded is true when an agent failed during the run.
	Degraded bool
	// Phase is the load phase of the run, from the agent heartbeats.
	Phase     string
	Labels    map[string]string
	CreatedAt time.Time
	StartedAt time.Time
	EndedAt   time.Time
	Seed      uint64
	// EngineVersion and ModuleVersions come from the compiled plans.
	EngineVersion  string
	ModuleVersions map[string]string
	// Agents names the agents of the run, ordered by id, and FailedAgents
	// the ones that failed during the run.
	Agents       []string
	FailedAgents []string
	// AgentPlans holds what the plan of each agent asks of it, ordered by
	// agent id. A run that a controller before CTL-63 stored has none.
	AgentPlans []AgentPlan
	// Reason says in words why the run failed or was aborted, such as the
	// criteria that failed, the failure of every agent, or the stop request.
	// It is set for every run that ends as failed or aborted, and empty in
	// any other state.
	Reason string
	// Calibration lists the changes of the calibration factor of a run with
	// a throughput_bps objective, oldest first. It is empty for any other
	// objective and while the factor stays at one.
	Calibration []CalibrationStep
	// AgentRuns holds what each agent that reported it ran, ordered by agent
	// id: the backend that started its plan and the XDP mode that each port
	// bound in. An agent appears once its heartbeat carried the backend, so an
	// agent that does not report it (agent protocol 0.2.6 or earlier) never
	// appears, and a reader shows that agent's backend as unknown and never as
	// the kernel backend.
	AgentRuns []AgentRun
	// Totals, Series, and Verdict are set when the run stopped and its
	// criteria were evaluated. Series holds the counters of the agents with
	// their labels, which a report merges with the metrics aggregator.
	Totals  map[string]float64
	Series  []Series
	Verdict *Verdict
	// WarmupExcludedS is the time at the start of the load that the verdict,
	// Totals, and Series leave out, as measured, and 0 when nothing was left
	// out. WarmupBase holds what was subtracted, summed over the agents, and
	// WarmupMissed says that the run ended before any agent was past its warm
	// up.
	WarmupExcludedS float64
	WarmupBase      []Series
	WarmupMissed    bool
}

// AgentRun is what one agent ran for a run, from the run_backend and run_ports
// of its heartbeats (agent protocol 0.2.7).
type AgentRun struct {
	// Agent is the identity of the agent.
	Agent string
	// Version is the version of the agent program at the start of the run, or
	// empty when the agent sent none.
	Version string
	// Backend is the backend that started the plan: kernel, af_xdp, or dpdk.
	Backend string
	// SelectedBackend is the backend that the inventory listed for the agent
	// when the run started, or empty when the controller did not hold one.
	SelectedBackend string
	// Ports has one entry for each port of the plan, in plan order.
	Ports []AgentRunPort
	// Failures says what the first failed sessions saw, the most frequent
	// kind of each mix entry first (agent protocol 0.2.16).
	Failures []agents.FailureSample
	// Role and Split are those of the AgentPlan of the agent.
	Role  multiagent.Role
	Split bool
}

// PlannedFallback reports an agent that selected AF_XDP and ran the kernel
// backend because its plan is split between agents, which only the kernel
// backend can run.
func (a AgentRun) PlannedFallback() bool {
	return a.Split && a.SelectedBackend == "af_xdp" && a.Backend == "kernel"
}

// Mismatch reports a run that did not measure the backend that the inventory
// promised: both backends are known and they differ. It is false while the
// inventory backend is unknown, because nothing then says what was promised.
func (a AgentRun) Mismatch() bool {
	return a.Backend != "" && a.SelectedBackend != "" && a.Backend != a.SelectedBackend && !a.PlannedFallback()
}

// AgentRunPort is the XDP mode that one port of a plan bound in.
type AgentRunPort struct {
	// Name is the port name of the test configuration and InterfaceName the
	// interface of the agent that it is bound to.
	Name          string
	InterfaceName string
	// XdpMode is generic, native, or zero_copy, and empty unless the backend
	// is af_xdp.
	XdpMode string
}

// xdpModeNames maps the proto XDP modes to the contract names. The
// unspecified mode has no entry, so the name stays empty.
var xdpModeNames = map[agentpb.XdpMode]string{
	agentpb.XdpMode_XDP_MODE_GENERIC:   "generic",
	agentpb.XdpMode_XDP_MODE_NATIVE:    "native",
	agentpb.XdpMode_XDP_MODE_ZERO_COPY: "zero_copy",
}

// stopRequest is the strongest stop request a run received.
type stopRequest int

const (
	stopNone stopRequest = iota
	stopGraceful
	stopForce
)

// agentStatus tracks one agent within one run.
type agentStatus int

const (
	agentActive agentStatus = iota
	agentFinished
	agentFailed
)

// runAgent is one agent of a run. The orchestrator lock guards it.
type runAgent struct {
	id          string
	plan        compiler.Plan
	priorHolder string
	status      agentStatus
	prepared    bool
	started     bool
	// selected is the backend that the inventory listed at the start of the
	// run. runBackend and runPorts are the newest ones that a heartbeat of the
	// plan reported, and runBackend stays empty until one did, which is
	// unknown and never the kernel backend.
	selected   string
	version    string
	runBackend string
	runPorts   []AgentRunPort
	failures   []agents.FailureSample
	// serversOnly is true when the agent only serves while others start
	// sessions.
	serversOnly bool
	// seq is the sequence of the newest snapshot, and counters holds the
	// newest value of every unlabeled counter and gauge. series holds the
	// newest value of every counter by metric and labels. Counters are
	// cumulative, so a final snapshot without counters loses nothing.
	seq      uint64
	counters map[string]float64
	series   map[string]Series
	// The calibration of the run keeps its state of the agent here. calSent
	// says that an UpdateRates succeeded and calApplied holds the factor that
	// it set, calFailed holds the factor of the last failed attempt that the
	// log reported, and calSkip leaves the agent out of the calibration.
	calSent    bool
	calApplied float64
	calFailed  float64
	calSkip    bool
	// loadStart is when the load of the agent began, on its clock, and warmup
	// the warm up of the test. base holds the series at the end of the warm up,
	// excluded after loadStart, and is nil before. baseline is
	// Config.Baseline.
	loadStart time.Time
	warmup    time.Duration
	base      map[string]Series
	excluded  time.Duration
	baseline  func(string, *agentpb.CounterSnapshot)
}

// absorb takes the counters of snap when it is newer than every earlier
// snapshot of a, and reports whether it was. The caller holds the lock.
func (a *runAgent) absorb(snap *agentpb.CounterSnapshot) bool {
	if snap.GetSequence() <= a.seq {
		return false
	}
	a.seq = snap.GetSequence()
	if a.counters == nil {
		a.counters = map[string]float64{}
		a.series = map[string]Series{}
	}
	for _, c := range snap.GetCounters() {
		switch c.GetValue().(type) {
		case *agentpb.CounterValue_Count:
			if len(c.GetLabels()) == 0 && !a.countsRunTotal(c.GetMetric()) {
				continue
			}
			s := Series{Metric: c.GetMetric(), Labels: maps.Clone(c.GetLabels()), Value: float64(c.GetCount())}
			a.series[seriesKey(s.Metric, s.Labels)] = s
			if len(c.GetLabels()) == 0 {
				a.counters[c.GetMetric()] = s.Value
			}
		case *agentpb.CounterValue_Gauge:
			if len(c.GetLabels()) == 0 && a.countsRunTotal(c.GetMetric()) {
				a.counters[c.GetMetric()] = c.GetGauge()
			}
		}
	}
	a.pastWarmup(snap)
	return true
}

// countsRunTotal reports whether a value of metric without labels counts in
// the totals of the run. A total over both sides counts each session twice, so
// an agent that only serves adds nothing to a metric that has a side.
func (a *runAgent) countsRunTotal(metric string) bool {
	return !a.serversOnly || !multiagent.HasSide(metric)
}

// absorbRun takes the run backend and the bound ports of a heartbeat of the
// plan of a. A heartbeat that reports no known backend leaves what an earlier
// one reported. The caller holds the lock.
func (a *runAgent) absorbRun(ev agents.Event) {
	name, ok := backendNames[ev.RunBackend]
	if !ok {
		return
	}
	a.runBackend = name
	if len(ev.Failures) > 0 {
		// The samples of a plan only grow, so an empty list is the one of a
		// released plan.
		a.failures = slices.Clone(ev.Failures)
	}
	a.runPorts = nil
	for _, p := range ev.RunPorts {
		a.runPorts = append(a.runPorts, AgentRunPort{Name: p.Name, InterfaceName: p.InterfaceName, XdpMode: xdpModeNames[p.XdpMode]})
	}
}

// run is the state of one run. The orchestrator lock guards every field
// except the channels and the cancel function, which are set at creation.
type run struct {
	Run
	// seq orders the runs by creation. The orchestrator assigns it under its
	// lock, starting at one, so it is unique and never changes.
	seq uint64
	// saved says that the final record was handed to the history. A run that
	// the history loaded has no agents, criteria, or channel to wake, and its
	// done channel is closed.
	saved    bool
	criteria []Criterion
	agents   map[string]*runAgent
	// serversOnly names the agents of agents that only serve.
	serversOnly map[string]bool
	stop        stopRequest
	// cal is the throughput calibration, or nil for another objective.
	cal *calibrator
	// cfg and scenarios are what the plans were compiled from, and multi is
	// the run that the multiagent coordinator started. A run on one agent,
	// or without Config.Clocks, has no multi.
	cfg       compiler.Config
	scenarios []compiler.Scenario
	multi     *multiagent.Run

	// force ends when a forced stop arrives or the orchestrator closes, and
	// cancels the commands that a forced stop skips.
	force       context.Context
	forceCancel context.CancelFunc
	wake        chan struct{}
	done        chan struct{}
	// ending holds the functions of BeforeRelease, and released is true once
	// finish took them.
	ending   []func()
	released bool
}

// Orchestrator drives runs. It is safe for concurrent use.
type Orchestrator struct {
	cfg Config
	log *slog.Logger

	ctx    context.Context
	cancel context.CancelFunc
	wg     sync.WaitGroup

	mu      sync.Mutex
	runs    map[string]*run
	byAgent map[string]*run
	lastSeq uint64
	closed  bool
}

// New returns an Orchestrator. Call Observe with every event of the agent
// manager, for example through agents.Config.Observer, and Close at the end.
func New(cfg Config) (*Orchestrator, error) {
	if cfg.Store == nil || cfg.Agents == nil {
		return nil, errors.New("run orchestrator config: store and agents are required")
	}
	if cfg.Compiler == nil {
		cfg.Compiler = CompilerFunc(compiler.Compile)
	}
	if cfg.Evaluator == nil {
		cfg.Evaluator = EvaluateTotals
	}
	if cfg.Clock == nil {
		cfg.Clock = agents.SystemClock{}
	}
	if cfg.NewID == nil {
		cfg.NewID = RandomID
	}
	if cfg.CommandTimeout <= 0 {
		cfg.CommandTimeout = DefaultCommandTimeout
	}
	if cfg.DrainTimeout <= 0 {
		cfg.DrainTimeout = DefaultDrainTimeout
	}
	if cfg.Logger == nil {
		cfg.Logger = slog.New(slog.DiscardHandler)
	}
	ctx, cancel := context.WithCancel(context.Background())
	o := &Orchestrator{
		cfg: cfg, log: cfg.Logger, ctx: ctx, cancel: cancel,
		runs: map[string]*run{}, byAgent: map[string]*run{},
	}
	if cfg.History != nil {
		if err := o.load(); err != nil {
			cancel()
			return nil, err
		}
	}
	return o, nil
}

// RunIDPrefix starts every run id that RandomID returns, so run ids differ
// from the cfg_ ids of configurations.
const RunIDPrefix = "run_"

// RandomID returns run_ and 24 random hex digits, which matches the contract
// id pattern ^[A-Za-z0-9_-]{1,64}$.
func RandomID() (string, error) {
	var b [12]byte
	if _, err := rand.Read(b[:]); err != nil {
		return "", fmt.Errorf("new run id: %w", err)
	}
	return RunIDPrefix + hex.EncodeToString(b[:]), nil
}

// Close aborts every run that has not ended and waits for them.
func (o *Orchestrator) Close() {
	o.mu.Lock()
	o.closed = true
	o.mu.Unlock()
	o.cancel()
	o.wg.Wait()
}

// Create loads the configuration, reserves the agents, compiles the plans,
// and starts a run in pending. The run proceeds in the background.
func (o *Orchestrator) Create(ctx context.Context, req StartRequest) (Run, error) {
	o.mu.Lock()
	closed := o.closed
	o.mu.Unlock()
	if closed {
		return Run{}, ErrClosed
	}
	if req.ConfigID == "" {
		return Run{}, fmt.Errorf("start run: %w: empty config_id", ErrInvalidRequest)
	}
	rec, err := o.cfg.Store.Get(ctx, req.ConfigID)
	if err != nil {
		return Run{}, fmt.Errorf("start run of config %s: %w", req.ConfigID, err)
	}
	cfg, err := compiler.ParseConfig(rec.Body)
	if err != nil {
		return Run{}, fmt.Errorf("start run of config %s: %w: %w", req.ConfigID, ErrInvalidRequest, err)
	}
	id, err := o.cfg.NewID()
	if err != nil {
		return Run{}, fmt.Errorf("start run of config %s: %w", req.ConfigID, err)
	}
	ids, err := o.pickAgents(req.Agents)
	if err != nil {
		return Run{}, fmt.Errorf("start run %s: %w", id, err)
	}
	reserved, err := o.reserve(id, ids)
	if err != nil {
		return Run{}, fmt.Errorf("start run %s: %w", id, err)
	}
	plans, scenarios, err := o.compile(ctx, id, cfg, reserved)
	if err != nil {
		o.release(id, reserved)
		return Run{}, fmt.Errorf("start run %s: %w", id, err)
	}
	if o.coordinated(len(reserved)) {
		// Nothing is prepared yet, so a refusal leaves no trace on an agent.
		names := make([]string, len(reserved))
		for i, x := range reserved {
			names[i] = x.agent.ID
		}
		if _, err := multiagent.CheckClocks(ctx, o.cfg.Clocks, names, o.cfg.MaxClockOffset); err != nil {
			o.release(id, reserved)
			o.log.Warn("run refused", "run_id", id, "error", err)
			return Run{}, fmt.Errorf("start run %s: %w", id, err)
		}
	}
	r := o.newRun(id, req, cfg, reserved, plans)
	r.cfg, r.scenarios = cfg, scenarios
	cal, err := newCalibrator(o.cfg.Calibration, plans, scenarios)
	if err != nil {
		// The run still meets its objective with the compiled rates.
		o.log.Warn("throughput calibration is off", "run_id", id, "error", err)
	}
	o.attachByteMix(id, cfg, cal, plans, scenarios)
	r.cal = cal

	o.mu.Lock()
	if o.closed {
		o.mu.Unlock()
		o.release(id, reserved)
		return Run{}, ErrClosed
	}
	o.lastSeq++
	r.seq = o.lastSeq
	o.runs[id] = r
	for aid := range r.agents {
		o.byAgent[aid] = r
	}
	o.wg.Add(1)
	out := r.copy()
	o.mu.Unlock()
	o.log.Info("run created", "run_id", id, "config_id", req.ConfigID, "agents", strings.Join(r.Agents, ","))
	o.save(r)
	go o.drive(r)
	return out, nil
}

// coordinated reports whether a run on n agents starts through a
// multiagent.Coordinator: it needs a clock source and at least two agents.
func (o *Orchestrator) coordinated(n int) bool { return o.cfg.Clocks != nil && n >= 2 }

// pickAgents returns the requested agent ids, sorted and without
// duplicates, or every agent that the operator reserved.
func (o *Orchestrator) pickAgents(requested []string) ([]string, error) {
	var ids []string
	if len(requested) > 0 {
		ids = slices.Clone(requested)
	} else {
		for _, ag := range o.cfg.Agents.List() {
			if ag.ReservedBy == agents.OperatorHolder {
				ids = append(ids, ag.ID)
			}
		}
	}
	slices.Sort(ids)
	ids = slices.Compact(ids)
	if len(ids) == 0 {
		return nil, ErrNoAgents
	}
	return ids, nil
}

// reserved is one agent that a run reserved, with the holder it had before.
type reserved struct {
	agent       agents.Agent
	priorHolder string
}

// reserve reserves every agent for the run id. An operator reservation
// passes to the run and returns to the operator when the run ends. On error
// it restores the agents that it already took.
func (o *Orchestrator) reserve(id string, ids []string) ([]reserved, error) {
	var out []reserved
	for _, aid := range ids {
		ag, err := o.cfg.Agents.Get(aid)
		if err != nil {
			o.release(id, out)
			return nil, fmt.Errorf("%w: %w", ErrInvalidRequest, err)
		}
		prior := ag.ReservedBy
		if prior == agents.OperatorHolder {
			if _, err := o.cfg.Agents.Release(aid, agents.OperatorHolder); err != nil {
				o.release(id, out)
				return nil, err
			}
		}
		ag, err = o.cfg.Agents.Reserve(aid, id)
		if err != nil {
			if prior == agents.OperatorHolder {
				o.restore(aid, prior)
			}
			o.release(id, out)
			return nil, err
		}
		out = append(out, reserved{agent: ag, priorHolder: prior})
	}
	return out, nil
}

// release ends the reservations of the run id and restores the operator
// reservations that the run took.
func (o *Orchestrator) release(id string, rs []reserved) {
	for _, r := range rs {
		if _, err := o.cfg.Agents.Release(r.agent.ID, id); err != nil {
			o.log.Warn("agent release failed", "run_id", id, "agent_id", r.agent.ID, "error", err)
		}
		if r.priorHolder == agents.OperatorHolder {
			o.restore(r.agent.ID, r.priorHolder)
		}
	}
}

func (o *Orchestrator) restore(agentID, holder string) {
	if _, err := o.cfg.Agents.Reserve(agentID, holder); err != nil {
		o.log.Warn("agent reservation not restored", "agent_id", agentID, "holder", holder, "error", err)
	}
}

// backendNames maps the proto backends to the configuration names.
var backendNames = map[agentpb.Backend]string{
	agentpb.Backend_BACKEND_KERNEL: "kernel",
	agentpb.Backend_BACKEND_AF_XDP: "af_xdp",
	agentpb.Backend_BACKEND_DPDK:   "dpdk",
}

// compile builds the compiler request from the reserved agents and the
// catalog and compiles it.
func (o *Orchestrator) compile(ctx context.Context, id string, cfg compiler.Config, rs []reserved) ([]compiler.Plan, []compiler.Scenario, error) {
	inv := make([]compiler.Agent, 0, len(rs))
	for _, r := range rs {
		c := r.agent.Capabilities
		ca := compiler.Agent{ID: r.agent.ID, Cores: c.GetCores(), EngineAPI: c.GetEngineApi()}
		if name, ok := backendNames[agents.SelectedBackend(c)]; ok {
			ca.Backend = name
		}
		for _, p := range c.GetPorts() {
			ca.Interfaces = append(ca.Interfaces, p.GetName())
		}
		inv = append(inv, ca)
	}
	var scenarios []compiler.Scenario
	if o.cfg.Catalog != nil {
		var err error
		if scenarios, err = o.cfg.Catalog.Scenarios(ctx); err != nil {
			return nil, nil, fmt.Errorf("scenario catalog: %w", err)
		}
	}
	plans, err := o.cfg.Compiler.Compile(compiler.Request{RunID: id, Seed: o.requestSeed(), Config: cfg, Agents: inv, Scenarios: scenarios})
	if err != nil {
		return nil, nil, fmt.Errorf("%w: %w", ErrInvalidRequest, err)
	}
	byAgent := map[string]bool{}
	for _, p := range plans {
		// Every plan of a run carries the seed of the run, and the run
		// record takes it from the plans, so it is never 0.
		if p.Seed == 0 {
			return nil, nil, fmt.Errorf("compiler returned plan %s without a seed", p.PlanID)
		}
		byAgent[p.AgentID] = true
	}
	for _, r := range rs {
		if !byAgent[r.agent.ID] {
			return nil, nil, fmt.Errorf("compiler returned no plan for agent %s", r.agent.ID)
		}
	}
	return plans, scenarios, nil
}

// requestSeed returns the seed that the configuration of the orchestrator
// offers to the compiler, which is 0 when the compiler is to draw one.
func (o *Orchestrator) requestSeed() uint64 {
	if o.cfg.Seed == nil {
		return 0
	}
	return o.cfg.Seed()
}

func (o *Orchestrator) newRun(id string, req StartRequest, cfg compiler.Config, rs []reserved, plans []compiler.Plan) *run {
	force, cancel := context.WithCancel(o.ctx)
	r := &run{
		Run: Run{
			ID: id, ConfigID: req.ConfigID, State: Pending,
			Labels: maps.Clone(req.Labels), CreatedAt: o.cfg.Clock.Now().UTC(),
		},
		criteria:    criteriaOf(cfg.Criteria),
		agents:      map[string]*runAgent{},
		force:       force,
		forceCancel: cancel,
		wake:        make(chan struct{}, 1),
		done:        make(chan struct{}),
	}
	prior := map[string]string{}
	selected := map[string]string{}
	versions := map[string]string{}
	for _, x := range rs {
		versions[x.agent.ID] = x.agent.Capabilities.GetAgentVersion()
		prior[x.agent.ID] = x.priorHolder
		if b := agents.ToAPI(x.agent).Backend; b != nil {
			selected[x.agent.ID] = string(*b)
		}
	}
	for _, p := range plans {
		if _, ok := prior[p.AgentID]; !ok {
			continue
		}
		r.agents[p.AgentID] = &runAgent{id: p.AgentID, plan: p, priorHolder: prior[p.AgentID], selected: selected[p.AgentID], version: versions[p.AgentID],
			warmup: time.Duration(cfg.Timeline.WarmupS * float64(time.Second)), baseline: o.cfg.Baseline}
		r.Agents = append(r.Agents, p.AgentID)
	}
	slices.Sort(r.Agents)
	r.AgentPlans, r.serversOnly = agentPlans(plans, r.Agents)
	for id := range r.serversOnly {
		if a := r.agents[id]; a != nil {
			a.serversOnly = true
		}
	}
	if len(plans) > 0 {
		r.Seed = plans[0].Seed
		r.EngineVersion = plans[0].EngineAPI
		r.ModuleVersions = map[string]string{}
		for _, m := range plans[0].Modules {
			r.ModuleVersions[m.Name] = m.Version
		}
	}
	return r
}

// agentPlans returns what the plans ask of the agents of ids, in that order,
// and the agents that only serve while others start sessions.
func agentPlans(plans []compiler.Plan, ids []string) ([]AgentPlan, map[string]bool) {
	byAgent := map[string]compiler.Plan{}
	for _, p := range plans {
		byAgent[p.AgentID] = p
	}
	split := multiagent.SplitAgents(plans)
	var out []AgentPlan
	servers := map[string]bool{}
	for _, id := range ids {
		p, ok := byAgent[id]
		if !ok {
			continue
		}
		a := AgentPlan{Agent: id, Role: multiagent.PlanRole(p), Split: split[id]}
		for _, b := range p.Ports {
			a.Ports = append(a.Ports, b.Name)
		}
		for _, h := range p.HostPools {
			if h.OSProfile != "" && h.Count > 0 {
				a.OSProfiles = append(a.OSProfiles, h.OSProfile)
			}
		}
		slices.Sort(a.OSProfiles)
		a.OSProfiles = slices.Compact(a.OSProfiles)
		if a.Role == multiagent.RoleServers {
			servers[id] = true
		}
		out = append(out, a)
	}
	if len(servers) == len(out) {
		servers = nil
	}
	return out, servers
}

// copy returns a deep copy of the public state. The caller holds the lock.
func (r *run) copy() Run {
	out := r.Run
	out.Labels = maps.Clone(r.Labels)
	out.ModuleVersions = maps.Clone(r.ModuleVersions)
	out.Agents = slices.Clone(r.Agents)
	out.FailedAgents = slices.Clone(r.FailedAgents)
	out.AgentPlans = slices.Clone(r.AgentPlans)
	for i := range out.AgentPlans {
		out.AgentPlans[i].Ports = slices.Clone(out.AgentPlans[i].Ports)
		out.AgentPlans[i].OSProfiles = slices.Clone(out.AgentPlans[i].OSProfiles)
	}
	out.Calibration = slices.Clone(r.Calibration)
	out.AgentRuns = nil
	if r.agents == nil {
		// A loaded run holds what its agents ran in the record itself.
		out.AgentRuns = slices.Clone(r.AgentRuns)
		for i := range out.AgentRuns {
			out.AgentRuns[i].Ports = slices.Clone(out.AgentRuns[i].Ports)
			out.AgentRuns[i].Failures = slices.Clone(out.AgentRuns[i].Failures)
		}
	}
	for _, id := range r.Agents {
		a := r.agents[id]
		if a == nil || a.runBackend == "" {
			continue
		}
		run := AgentRun{Agent: id, Version: a.version, Backend: a.runBackend, SelectedBackend: a.selected, Ports: slices.Clone(a.runPorts), Failures: slices.Clone(a.failures)}
		if i := slices.IndexFunc(r.AgentPlans, func(p AgentPlan) bool { return p.Agent == id }); i >= 0 {
			run.Role, run.Split = r.AgentPlans[i].Role, r.AgentPlans[i].Split
		}
		out.AgentRuns = append(out.AgentRuns, run)
	}
	out.Totals = maps.Clone(r.Totals)
	out.Series = slices.Clone(r.Series)
	out.WarmupBase = slices.Clone(r.WarmupBase)
	if r.Verdict != nil {
		v := *r.Verdict
		v.Criteria = slices.Clone(r.Verdict.Criteria)
		out.Verdict = &v
	}
	return out
}

// Get returns the run with id.
func (o *Orchestrator) Get(id string) (Run, error) {
	o.mu.Lock()
	defer o.mu.Unlock()
	r := o.runs[id]
	if r == nil {
		return Run{}, fmt.Errorf("get run %s: %w", id, ErrRunNotFound)
	}
	return r.copy(), nil
}

// ListOptions selects the runs that List returns.
type ListOptions struct {
	// State keeps only the runs in this state. Empty keeps every run.
	State State
	// Limit is the page size. List returns every match when it is not positive.
	Limit int
	// After is the Next value of the previous page, and zero starts at the
	// newest run.
	After uint64
}

// RunPage is one page of List.
type RunPage struct {
	// Runs are copies of the matching runs, newest first.
	Runs []Run
	// Next is the After value of the following page, or zero on the last page.
	Next uint64
}

// List returns the runs newest first. The order follows the creation sequence
// of the orchestrator and not the clock, so it is total and stable. A page
// continues below the last sequence of the page before it, so a run created
// between two requests, which gets a higher sequence, never shifts or repeats
// an item of a later page.
func (o *Orchestrator) List(opt ListOptions) RunPage {
	o.mu.Lock()
	defer o.mu.Unlock()
	match := make([]*run, 0, len(o.runs))
	for _, r := range o.runs {
		if opt.State != "" && r.State != opt.State {
			continue
		}
		if opt.After != 0 && r.seq >= opt.After {
			continue
		}
		match = append(match, r)
	}
	slices.SortFunc(match, func(a, b *run) int { return cmp.Compare(b.seq, a.seq) })
	var page RunPage
	if opt.Limit > 0 && len(match) > opt.Limit {
		match = match[:opt.Limit]
		page.Next = match[len(match)-1].seq
	}
	page.Runs = make([]Run, len(match))
	for i, r := range match {
		page.Runs[i] = r.copy()
	}
	return page
}

// Wait blocks until the run with id ends or ctx ends, and returns the run.
func (o *Orchestrator) Wait(ctx context.Context, id string) (Run, error) {
	o.mu.Lock()
	r := o.runs[id]
	o.mu.Unlock()
	if r == nil {
		return Run{}, fmt.Errorf("wait for run %s: %w", id, ErrRunNotFound)
	}
	select {
	case <-r.done:
	case <-ctx.Done():
		return o.Get(id)
	}
	return o.Get(id)
}

// Stop asks the run with id to stop. A graceful stop ramps the load down and
// still evaluates the criteria. A forced stop aborts at once and ends the run
// as aborted. A stop before the run starts aborts it. Stop returns the run as
// it stands, and the run reaches its end state in the background.
func (o *Orchestrator) Stop(id string, force bool) (Run, error) {
	o.mu.Lock()
	defer o.mu.Unlock()
	r := o.runs[id]
	switch {
	case r == nil:
		return Run{}, fmt.Errorf("stop run %s: %w", id, ErrRunNotFound)
	case Final(r.State):
		return Run{}, fmt.Errorf("stop run %s in state %s: %w", id, r.State, ErrRunFinished)
	}
	if force {
		r.stop = stopForce
		r.forceCancel()
	} else if r.stop == stopNone {
		r.stop = stopGraceful
	}
	o.log.Info("run stop requested", "run_id", id, "force", force, "state", r.State)
	r.signal()
	return r.copy(), nil
}

// signal wakes the run goroutine without blocking.
func (r *run) signal() {
	select {
	case r.wake <- struct{}{}:
	default:
	}
}

// Observe takes one event of the agent manager. It marks an agent finished
// when it reports AGENT_STATE_STOPPED for its plan, and failed when it
// reports AGENT_STATE_FAILED, loses its plan, or goes offline, which
// marks the run degraded. It keeps the newest counter snapshot of every
// agent. Observe returns quickly, as agents.Config.Observer requires.
func (o *Orchestrator) Observe(ev agents.Event) {
	o.mu.Lock()
	defer o.mu.Unlock()
	r := o.byAgent[ev.AgentID]
	if r == nil || Final(r.State) {
		return
	}
	a := r.agents[ev.AgentID]
	if a == nil {
		return
	}
	switch ev.Kind {
	case agents.EventSnapshot:
		snap := ev.Snapshot
		if r.multi != nil {
			// The collector of the coordinator drops snapshots of other plans
			// and old sequences by itself.
			r.multi.Observe(ev)
		}
		if snap.GetPlanId() == a.plan.PlanID && a.absorb(snap) {
			if p := snap.GetPhase(); p != "" {
				r.Phase = p
			}
		}
	case agents.EventStateChanged, agents.EventRegistered:
		if ev.Kind == agents.EventStateChanged && ev.PlanID == a.plan.PlanID {
			a.absorbRun(ev)
		}
		if a.status != agentActive || !a.prepared {
			break
		}
		switch ev.AgentState {
		case agentpb.AgentState_AGENT_STATE_FAILED:
			o.markFailed(r, a, "agent reported failed")
		case agentpb.AgentState_AGENT_STATE_STOPPED:
			if a.started && ev.PlanID == a.plan.PlanID {
				a.status = agentFinished
			}
		case agentpb.AgentState_AGENT_STATE_IDLE:
			if ev.PlanID != a.plan.PlanID {
				o.markFailed(r, a, "agent lost its plan")
			}
		default:
			if ev.PlanID != "" && ev.PlanID != a.plan.PlanID {
				o.markFailed(r, a, "agent runs another plan")
			}
		}
	case agents.EventOffline:
		if a.status == agentActive && r.State != Pending {
			o.markFailed(r, a, "agent offline: "+ev.Reason)
		}
	case agents.EventOnline:
	}
	r.signal()
}

// markFailed marks agent a of run r failed and the run degraded. The caller
// holds the lock.
func (o *Orchestrator) markFailed(r *run, a *runAgent, reason string) {
	if a.status == agentFailed {
		return
	}
	a.status = agentFailed
	r.Degraded = true
	r.FailedAgents = append(r.FailedAgents, a.id)
	slices.Sort(r.FailedAgents)
	o.log.Warn("run degraded", "run_id", r.ID, "agent_id", a.id, "reason", reason)
}

// transition moves run r to state to. The caller holds no lock.
func (o *Orchestrator) transition(r *run, to State) error {
	o.mu.Lock()
	from := r.State
	next, err := Transition(from, to)
	if err == nil {
		r.State = next
		if to == Running {
			r.StartedAt = o.cfg.Clock.Now().UTC()
		}
	}
	o.mu.Unlock()
	if err != nil {
		o.log.Error("run transition rejected", "run_id", r.ID, "from", from, "to", to, "error", err)
		return err
	}
	o.log.Info("run state changed", "run_id", r.ID, "from", from, "to", to)
	return nil
}

// stopState returns the stop request of r and whether the orchestrator closed.
func (o *Orchestrator) stopState(r *run) stopRequest {
	o.mu.Lock()
	defer o.mu.Unlock()
	if o.ctx.Err() != nil {
		return stopForce
	}
	return r.stop
}

// drive runs r from pending to an end state.
func (o *Orchestrator) drive(r *run) {
	defer o.wg.Done()
	if o.stopState(r) != stopNone {
		o.finish(r, Aborted, o.abortReason("stopped before preparing"))
		return
	}
	if o.transition(r, Preparing) != nil {
		return
	}
	var started bool
	if o.coordinated(len(r.Agents)) {
		started = o.startCoordinated(r)
	} else {
		started = o.startEach(r)
	}
	if !started {
		return
	}
	// From here on, a forced stop ends the run with the reason "stopped by
	// request", and before it, with a reason that names the phase.
	o.log.Info("run started on every agent", "run_id", r.ID)
	// Saved after the start, so the disk never delays a start command.
	o.save(r)
	// The calibration must end before the run leaves the running state,
	// because an agent accepts UpdateRates only while it runs.
	stopCalibration := o.startCalibration(r)
	for {
		stop, active, failed := o.progress(r)
		switch {
		case stop == stopForce:
			stopCalibration()
			o.abort(r, o.abortReason("stopped by request"))
			return
		case active == 0 && failed == len(r.agents):
			stopCalibration()
			o.finish(r, Failed, "every agent failed")
			return
		case stop == stopGraceful || active == 0 || o.onlyServersLeft(r):
			stopCalibration()
			o.stopping(r)
			return
		}
		select {
		case <-r.wake:
		case <-r.force.Done():
		}
	}
}

// startEach prepares every agent of r, moves r to running, and starts every
// agent, each in parallel and without a common start instant. It reports
// whether the run is running, and otherwise it has ended the run.
func (o *Orchestrator) startEach(r *run) bool {
	err := o.forEach(r, everyAgent, o.prepareAgent)
	if o.stopState(r) != stopNone {
		o.abort(r, o.abortReason("stopped while preparing"))
		return false
	}
	if err != nil {
		o.fail(r, "prepare: "+err.Error())
		return false
	}
	if o.transition(r, Running) != nil {
		return false
	}
	// The servers listen before the first client dials.
	err = o.forEach(r, func(a *runAgent) bool { return a.serversOnly }, o.startAgent)
	if err == nil {
		err = o.forEach(r, func(a *runAgent) bool { return !a.serversOnly }, o.startAgent)
	}
	if err != nil {
		if o.stopState(r) == stopForce {
			o.abort(r, o.abortReason("stopped while starting"))
			return false
		}
		o.fail(r, "start: "+err.Error())
		return false
	}
	return true
}

// coordinator returns a multiagent.Coordinator for r. Create compiled the
// plans of r already, and the orchestrator watches the agents by their plan
// ids, so the coordinator splits the test into exactly those plans instead of
// compiling again.
func (o *Orchestrator) coordinator(r *run) (*multiagent.Coordinator, error) {
	plans := make([]compiler.Plan, 0, len(r.Agents))
	for _, id := range r.Agents {
		plans = append(plans, r.agents[id].plan)
	}
	return multiagent.New(multiagent.Config{
		Agents:         o.cfg.Agents,
		Clocks:         o.cfg.Clocks,
		Compiler:       multiagent.CompilerFunc(func(compiler.Request) ([]compiler.Plan, error) { return slices.Clone(plans), nil }),
		Clock:          o.cfg.Clock,
		MaxClockOffset: o.cfg.MaxClockOffset,
		StartLead:      o.cfg.StartLead,
		CommandTimeout: o.cfg.CommandTimeout,
		DrainTimeout:   o.cfg.DrainTimeout,
		Logger:         o.log,
	})
}

// startCoordinated checks the clocks again, prepares every agent of r, and
// starts all of them at one instant through the multiagent coordinator, and
// then moves r to running. It reports whether the run is running, and
// otherwise it has ended the run. A failed start has aborted every agent and
// released the reservations, so the run only has to end.
func (o *Orchestrator) startCoordinated(r *run) bool {
	c, err := o.coordinator(r)
	if err != nil {
		o.finish(r, Failed, "start: "+err.Error())
		return false
	}
	o.mu.Lock()
	for _, a := range r.agents {
		// An agent that does not answer may hold its plan, so the observer
		// treats every agent as prepared and started from here on.
		a.prepared, a.started = true, true
	}
	o.mu.Unlock()
	mr, err := c.Start(r.force, multiagent.Request{
		RunID: r.ID, Config: r.cfg, Agents: r.Agents, Scenarios: r.scenarios, Seed: r.Seed,
	})
	if err != nil {
		o.mu.Lock()
		for _, a := range r.agents {
			a.prepared, a.started = false, false
		}
		o.mu.Unlock()
		if o.stopState(r) != stopNone {
			o.finish(r, Aborted, o.abortReason("stopped while starting"))
			return false
		}
		o.finish(r, Failed, "start: "+err.Error())
		return false
	}
	// The run keeps the multi agent run before the state becomes running, so
	// a snapshot that follows the state reaches its collector.
	o.mu.Lock()
	r.multi = mr
	// Every agent starts its load at one instant, which its own clock names.
	for _, off := range mr.Offsets() {
		if a := r.agents[off.AgentID]; a != nil {
			a.loadStart = mr.StartAt().Add(off.Offset)
		}
	}
	o.mu.Unlock()
	return o.transition(r, Running) == nil
}

// everyAgent selects every agent of a run for forEach.
func everyAgent(*runAgent) bool { return true }

// abortReason names the cause of an abort, which is the shutdown of the
// orchestrator or else the stop request that reason describes.
func (o *Orchestrator) abortReason(reason string) string {
	if o.ctx.Err() != nil {
		return "controller shutdown"
	}
	return reason
}

// progress returns the stop request and the number of active and failed
// agents of r.
func (o *Orchestrator) progress(r *run) (stop stopRequest, active, failed int) {
	o.mu.Lock()
	defer o.mu.Unlock()
	for _, a := range r.agents {
		switch a.status {
		case agentActive:
			active++
		case agentFailed:
			failed++
		case agentFinished:
		}
	}
	stop = r.stop
	if o.ctx.Err() != nil {
		stop = stopForce
	}
	return stop, active, failed
}

// onlyServersLeft reports whether every agent that starts sessions has ended.
// The agents that only serve listen until a stop command, so the run stops
// them then.
func (o *Orchestrator) onlyServersLeft(r *run) bool {
	o.mu.Lock()
	defer o.mu.Unlock()
	if len(r.serversOnly) == 0 {
		return false
	}
	for id, a := range r.agents {
		if a.status == agentActive && !r.serversOnly[id] {
			return false
		}
	}
	return true
}

// stopping ramps down the active agents of r, evaluates the criteria, and
// ends the run. A forced stop during the ramp down aborts the run.
func (o *Orchestrator) stopping(r *run) {
	if o.transition(r, Stopping) != nil {
		return
	}
	o.mu.Lock()
	mr := r.multi
	o.mu.Unlock()
	var res *multiagent.Result
	if mr != nil {
		// The coordinator stops every agent, takes the final snapshots into
		// its collector, and releases the reservations. An agent that cannot
		// answer, such as one that failed, only costs its final snapshot.
		out, err := mr.Stop(r.force, agentpb.StopMode_STOP_MODE_RAMP_DOWN)
		if err != nil {
			o.log.Warn("multi agent stop", "run_id", r.ID, "error", err)
		}
		if out.Totals == nil {
			// The sum failed, and criteria on a missing sum would pass.
			o.finish(r, Failed, fmt.Sprintf("counter totals: %v", err))
			return
		}
		res = &out
	} else {
		active := func(servers bool) func(*runAgent) bool {
			return func(a *runAgent) bool { return a.status == agentActive && a.started && a.serversOnly == servers }
		}
		rampDown := func(ctx context.Context, a *runAgent) error {
			return o.stopAgent(ctx, a, r, agentpb.StopMode_STOP_MODE_RAMP_DOWN)
		}
		// The clients finish their sessions while the servers still answer.
		_ = o.forEach(r, active(false), rampDown)
		_ = o.forEach(r, active(true), rampDown)
	}
	if o.stopState(r) == stopForce {
		o.abort(r, o.abortReason("stopped by request"))
		return
	}
	o.mu.Lock()
	counters := map[string]map[string]float64{}
	perAgent := map[string]map[string]Series{}
	failed := map[string]bool{}
	nFailed := 0
	for id, a := range r.agents {
		counters[id] = a.counters
		perAgent[id] = a.series
		if a.status == agentFailed {
			failed[id] = true
			nFailed++
		}
	}
	var series []Series
	var sums map[string]float64
	if res != nil {
		// The collector holds the final snapshots, which the newest periodic
		// snapshot of an agent can be behind.
		for id, list := range res.ByAgent {
			merged := maps.Clone(perAgent[id])
			if merged == nil {
				merged = map[string]Series{}
			}
			for _, s := range list {
				if !s.Gauge {
					merged[seriesKey(s.Metric, s.Labels)] = Series{Metric: s.Metric, Labels: s.Labels, Value: float64(s.Count)}
				}
			}
			perAgent[id] = merged
		}
		series, sums = fromResult(r, *res)
	} else {
		series = sumSeries(perAgent, failed)
		sums = totals(counters, series, failed)
	}
	memory := memoryReason(perAgent)
	m := leaveOutWarmup(r, series, sums)
	missed := r.cfg.Timeline.WarmupS > 0 && m.base == nil
	out := Outcome{
		RunID: r.ID, Criteria: slices.Clone(r.criteria), Series: m.series, Totals: m.totals,
		Agents: len(r.agents), FailedAgents: nFailed, WarmupExcluded: m.base != nil,
	}
	o.mu.Unlock()
	v := o.cfg.Evaluator(out)
	// A run whose load an agent did not make never passes, whatever the
	// criteria say.
	criteriaPassed := v.Passed
	if memory != "" || missed {
		v.Passed = false
	}
	var means map[string]float64
	if o.cfg.Means != nil {
		means = o.cfg.Means(out)
	}
	o.mu.Lock()
	maps.Copy(out.Totals, means)
	r.Totals, r.Series = out.Totals, out.Series
	r.Verdict = &v
	r.WarmupExcludedS, r.WarmupBase, r.WarmupMissed = m.excluded.Seconds(), m.base, missed
	o.mu.Unlock()
	if v.Passed {
		o.finish(r, Completed, "")
		return
	}
	if missed {
		o.finish(r, Failed, strings.TrimSpace(warmupMissed(r.cfg.Timeline.WarmupS)+" "+memory))
		return
	}
	reason := memory
	if !criteriaPassed {
		reason = failureReason(v, out)
		if memory != "" {
			reason += ". " + memory
		}
	}
	// A stop by request and a failed agent leave open sessions too, and more
	// time after the load would not save those.
	if o.stopState(r) == stopNone && nFailed == 0 {
		if hint := drainHint(out.Totals, out.Series, r.cfg.Load.DrainS); hint != "" {
			reason = strings.TrimSuffix(reason, ".") + ". " + hint
		}
	}
	o.finish(r, Failed, reason)
}

// drainHint says how many of the failed client sessions were still open when
// the load ended and the agents reset them, which is the reason aborted, and
// which field of the test gives them more time. It is empty when there are
// none or the counters do not prove the number.
func drainHint(totals map[string]float64, series []Series, drain *int) string {
	failed, open := totals[MetricSessionsFailed], 0.0
	for _, s := range series {
		if s.Metric == MetricSessionsFailed && s.Labels[LabelReason] == ReasonAborted && s.Labels[LabelSide] != SideServer {
			open += s.Value
		}
	}
	if open < 1 || open > failed {
		return ""
	}
	seconds := compiler.DefaultDrainS
	if drain != nil {
		seconds = *drain
	}
	var what string
	switch {
	case open == 1 && failed == 1:
		what = "The 1 failed session was still running"
	case open == failed:
		what = fmt.Sprintf("All %.0f failed sessions were still running", open)
	case open == 1:
		what = fmt.Sprintf("1 of %.0f failed sessions was still running", failed)
	default:
		what = fmt.Sprintf("%.0f of %.0f failed sessions were still running", open, failed)
	}
	them := "them"
	if open == 1 {
		them = "it"
	}
	return fmt.Sprintf("%s when the test ended. Give %s more time with load.drain_s, now %d s.", what, them, seconds)
}

// maxReasonCriteria bounds the criteria that a failure reason names.
const maxReasonCriteria = 3

// failureReason words why a stopped run failed. It names the criteria that
// failed, each with its reason, which states the label filter. It falls back
// to the failure of every agent when no criterion failed.
func failureReason(v Verdict, o Outcome) string {
	var items []string
	for _, c := range v.Criteria {
		failing := c.Invalid || (c.Evaluated && !c.Passed)
		if !failing {
			continue
		}
		item := c.Metric
		if c.Reason != "" {
			item += ": " + c.Reason
		}
		items = append(items, item)
	}
	switch {
	case len(items) > maxReasonCriteria:
		more := len(items) - maxReasonCriteria
		return fmt.Sprintf("criteria failed: %s; and %d more", strings.Join(items[:maxReasonCriteria], "; "), more)
	case len(items) > 0:
		return "criteria failed: " + strings.Join(items, "; ")
	case o.Agents > 0 && o.FailedAgents == o.Agents:
		return "every agent failed"
	}
	return "criteria failed"
}

// abort sends an abort to every prepared agent of r that has not ended and
// ends the run as aborted.
func (o *Orchestrator) abort(r *run, reason string) {
	o.abortAgents(r)
	o.finish(r, Aborted, reason)
}

// fail sends an abort to every prepared agent of r and ends the run as failed.
func (o *Orchestrator) fail(r *run, reason string) {
	o.abortAgents(r)
	o.finish(r, Failed, reason)
}

func (o *Orchestrator) abortAgents(r *run) {
	live := func(a *runAgent) bool { return a.prepared && a.status == agentActive }
	abort := func(ctx context.Context, a *runAgent) error {
		return o.stopAgent(ctx, a, r, agentpb.StopMode_STOP_MODE_ABORT)
	}
	// An abort must reach the agents even after a forced stop or a
	// shutdown, so it runs outside the run context.
	_ = o.forEachIn(context.WithoutCancel(r.force), r, live, abort)
}

// forEach runs fn for every agent of r that keep selects, in parallel, each
// under the command timeout and the run context, and joins the errors.
func (o *Orchestrator) forEach(r *run, keep func(*runAgent) bool, fn func(context.Context, *runAgent) error) error {
	return o.forEachIn(r.force, r, keep, fn)
}

// forEachIn is forEach under the context base in place of the run context.
func (o *Orchestrator) forEachIn(base context.Context, r *run, keep func(*runAgent) bool, fn func(context.Context, *runAgent) error) error {
	o.mu.Lock()
	var sel []*runAgent
	for _, id := range r.Agents {
		if a := r.agents[id]; keep(a) {
			sel = append(sel, a)
		}
	}
	o.mu.Unlock()
	errs := make([]error, len(sel))
	var wg sync.WaitGroup
	for i, a := range sel {
		wg.Add(1)
		go func() {
			defer wg.Done()
			ctx, cancel := context.WithTimeout(base, o.cfg.CommandTimeout)
			defer cancel()
			errs[i] = fn(ctx, a)
		}()
	}
	wg.Wait()
	return errors.Join(errs...)
}

// prepareAgent sends the plan of a to its agent.
func (o *Orchestrator) prepareAgent(ctx context.Context, a *runAgent) error {
	data, err := a.plan.MarshalCanonical()
	if err != nil {
		return err
	}
	plan := &agentpb.Plan{}
	if err := protojson.Unmarshal(data, plan); err != nil {
		return fmt.Errorf("plan %s: proto mapping: %w", a.plan.PlanID, err)
	}
	o.mu.Lock()
	a.prepared = true
	o.mu.Unlock()
	if _, err := o.cfg.Agents.Prepare(ctx, a.id, &agentpb.PrepareCommand{Plan: plan}); err != nil {
		// An agent that answers with an error keeps its earlier state, so
		// it holds no plan to abort. Without an answer it may hold one.
		var cerr *agents.CommandError
		if errors.As(err, &cerr) {
			o.mu.Lock()
			a.prepared = false
			o.mu.Unlock()
		}
		return fmt.Errorf("agent %s: %w", a.id, err)
	}
	return nil
}

// startAgent starts the prepared plan of a.
func (o *Orchestrator) startAgent(ctx context.Context, a *runAgent) error {
	o.mu.Lock()
	a.started = true
	o.mu.Unlock()
	res, err := o.cfg.Agents.Start(ctx, a.id, &agentpb.StartCommand{PlanId: a.plan.PlanID})
	if err != nil {
		return fmt.Errorf("agent %s: %w", a.id, err)
	}
	if at := res.GetStartedAt(); at != nil {
		o.mu.Lock()
		a.loadStart = at.AsTime()
		o.mu.Unlock()
	}
	return nil
}

// stopAgent stops the plan of a in mode, keeps its final snapshot, and
// marks it finished. An agent that cannot answer is marked failed.
func (o *Orchestrator) stopAgent(ctx context.Context, a *runAgent, r *run, mode agentpb.StopMode) error {
	cmd := &agentpb.StopCommand{PlanId: a.plan.PlanID, Mode: mode}
	if mode == agentpb.StopMode_STOP_MODE_RAMP_DOWN {
		cmd.DrainTimeout = durationpb.New(o.cfg.DrainTimeout)
	}
	res, err := o.cfg.Agents.Stop(ctx, a.id, cmd)
	o.mu.Lock()
	defer o.mu.Unlock()
	if err != nil {
		if errors.Is(err, agents.ErrAgentOffline) || errors.Is(err, agents.ErrSessionLost) {
			o.markFailed(r, a, "stop: "+err.Error())
		} else {
			o.log.Warn("agent stop failed", "run_id", r.ID, "agent_id", a.id, "error", err)
		}
		return fmt.Errorf("agent %s: %w", a.id, err)
	}
	if snap := res.GetFinalSnapshot(); snap != nil {
		a.absorb(snap)
	}
	if a.status == agentActive {
		a.status = agentFinished
	}
	return nil
}

// BeforeRelease registers f to run once, when the run with id ends and while
// it still holds its agents, so that no other run can load a plan on them
// before f returns. The end of the run waits for f. It returns false, and
// keeps nothing, when the run is unknown or is ending already.
func (o *Orchestrator) BeforeRelease(id string, f func()) bool {
	o.mu.Lock()
	defer o.mu.Unlock()
	r := o.runs[id]
	if r == nil || r.released || Final(r.State) {
		return false
	}
	r.ending = append(r.ending, f)
	return true
}

// finish ends r in state to, releases its agents, and wakes the waiters.
func (o *Orchestrator) finish(r *run, to State, reason string) {
	o.mu.Lock()
	ending := r.ending
	r.ending, r.released = nil, true
	o.mu.Unlock()
	for _, f := range ending {
		f()
	}
	o.mu.Lock()
	from := r.State
	next, err := Transition(from, to)
	if err != nil {
		// The run must still end, so a rejected end state becomes failed.
		o.log.Error("run transition rejected", "run_id", r.ID, "from", from, "to", to, "error", err)
		next = Failed
		if reason != "" {
			reason = err.Error() + ": " + reason
		} else {
			reason = err.Error()
		}
	}
	switch {
	case next == Completed:
		reason = ""
	case reason == "" && next == Aborted:
		reason = "aborted"
	case reason == "":
		reason = "failed"
	}
	r.State = next
	r.Reason = reason
	r.EndedAt = o.cfg.Clock.Now().UTC()
	var rs []reserved
	for _, id := range r.Agents {
		a := r.agents[id]
		rs = append(rs, reserved{agent: agents.Agent{ID: id}, priorHolder: a.priorHolder})
		if o.byAgent[id] == r {
			delete(o.byAgent, id)
		}
	}
	degraded := r.Degraded
	o.mu.Unlock()
	o.release(r.ID, rs)
	o.log.Info("run ended", "run_id", r.ID, "from", from, "state", next, "degraded", degraded, "reason", reason)
	// The agents are free before the write, which may take a moment for a
	// long run.
	o.save(r)
	o.prune()
	r.forceCancel()
	close(r.done)
}
