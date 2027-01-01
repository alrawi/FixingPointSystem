// SPDX-License-Identifier: GPL-3.0-only

// Package wiring builds the controller from its packages. It opens the
// configuration store and the module registry, creates the agent manager and
// the run orchestrator, adapts them to the interfaces that the other packages
// read, and combines every REST handler into one api.ServerInterface.
//
//	ctl, err := wiring.New(ctx, wiring.Options{Config: cfg, Logger: logger})
//	defer ctl.Close()
//	ctl.Mount(a)                 // a is the *app.App
//	gln, err := ctl.ListenGRPC(ctx)
//	go ctl.Run(ctx, gln)         // agent gRPC service and heartbeat sweeps
//	eln, err := ctl.ListenEnroll(ctx)
//	aln, err := ctl.ListenAdmin(ctx)
//	go ctl.RunPKI(ctx, eln, aln) // enrollment service and admin socket
//	a.Run(ctx, ln)               // REST API
//
// The agent gRPC service requires mutual TLS. New opens the certificate
// authority of internal/pki from the PKI directory, and the enrollment
// service lets an agent exchange a one time token for a certificate. Only the
// controller process writes the PKI state: operators mint tokens and revoke
// identities through the admin socket, see AdminHandler. Options.Config sets
// InsecurePlainGRPC to serve plain gRPC for development and tests.
package wiring

import (
	"context"
	"crypto/tls"
	"errors"
	"fmt"
	"log/slog"
	"net"
	"os"
	"path/filepath"
	"sync"
	"sync/atomic"
	"time"

	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials"
	"google.golang.org/grpc/peer"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/app"
	"github.com/alrawi/FixingPointSystem/controller/internal/captures"
	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/pki"
	"github.com/alrawi/FixingPointSystem/controller/internal/registry"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
	"github.com/alrawi/FixingPointSystem/controller/internal/report/html"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
	"github.com/alrawi/FixingPointSystem/controller/internal/runstore"
	"github.com/alrawi/FixingPointSystem/controller/internal/store"
)

// ControllerID names this controller in every RegisterResponse.
const ControllerID = "fps-controller"

// Options configures New.
type Options struct {
	// Config is the validated controller configuration.
	Config app.Config
	// Logger receives structured logs. Nil discards them.
	Logger *slog.Logger
	// Clock tells the time to the agent manager and the certificate
	// authority. Nil reads the wall clock. Tests move it to expire
	// certificates.
	Clock agents.Clock
	// HeartbeatInterval and HeartbeatTimeout override the heartbeat settings
	// of the agent manager. Zero keeps the defaults. Tests set long values to
	// keep the sweep of the heartbeat timeout out of the way.
	HeartbeatInterval time.Duration
	HeartbeatTimeout  time.Duration
	// Version is the version of the controller build, which GET
	// /v1/capabilities reports as controller_version. Empty leaves the field
	// out.
	Version string
}

// Controller owns every component of one controller process. Its exported
// fields let later packages, such as the metrics package of CTL-08, read the
// components that they build on.
type Controller struct {
	// Store holds the test configurations.
	Store *store.SQLite
	// Registry holds the installed modules.
	Registry *registry.Registry
	// Agents is the agent manager, which serves ControllerService.
	Agents *agents.Manager
	// Runs is the run orchestrator.
	Runs *runs.Orchestrator
	// Evaluator decides the criteria of every run with the formulas of the
	// embedded metrics catalog. The orchestrator calls it when a run stops,
	// and the report handler calls it again over the merged metrics.
	Evaluator *report.Evaluator
	// API is the combined REST server.
	API *Server
	// PKI is the certificate authority. It is nil with InsecurePlainGRPC.
	PKI *pki.Authority

	cfg      app.Config
	logger   *slog.Logger
	auth     api.Authenticator
	grpc     *grpc.Server
	tempDir  string
	captures *captures.Service
	// history keeps the runs below data_dir. It is nil without data_dir.
	history *runstore.Store
	// metrics is the aggregator of UseMetrics, which takes the baseline of a
	// run at the end of its warm up.
	metrics atomic.Pointer[metrics.Aggregator]

	grpcTLS   *tls.Config
	enrollTLS *tls.Config

	mu        sync.RWMutex
	observers []func(agents.Event)
}

// New opens the store and the registry, creates the agent manager and the
// run orchestrator, and builds the REST server. The caller calls Close when
// New succeeds.
func New(ctx context.Context, opts Options) (_ *Controller, err error) {
	cfg := opts.Config
	logger := opts.Logger
	if logger == nil {
		logger = slog.New(slog.DiscardHandler)
	}
	c := &Controller{cfg: cfg, logger: logger}
	defer func() {
		if err != nil {
			err = errors.Join(err, c.Close())
		}
	}()

	if c.auth, err = authenticator(cfg); err != nil {
		return nil, err
	}

	storePath := cfg.ResolvedStorePath()
	if storePath != app.MemoryStorePath {
		if err := os.MkdirAll(filepath.Dir(storePath), 0o750); err != nil {
			return nil, fmt.Errorf("open store %s: %w", storePath, err)
		}
	}
	if c.Store, err = store.Open(ctx, storePath); err != nil {
		return nil, err
	}

	regDir := cfg.RegistryDir()
	if regDir == "" {
		if c.tempDir, err = os.MkdirTemp("", "fps-registry-"); err != nil {
			return nil, fmt.Errorf("create temporary registry: %w", err)
		}
		regDir = c.tempDir
		logger.Warn("data_dir is not set, so configurations and modules end with the process", "registry", regDir)
	}
	if c.Registry, err = registry.Open(regDir, registry.Limits{},
		registry.WithTrust(registry.TrustPolicy{StorePath: cfg.TrustStoreFile, AllowUnsigned: cfg.AllowUnsignedModules}),
		registry.WithLogger(logger)); err != nil {
		return nil, err
	}

	var clock agents.Clock = agents.SystemClock{}
	if opts.Clock != nil {
		clock = opts.Clock
	}
	// With mutual TLS the identity of an agent is the common name of its
	// verified client certificate. Only the explicit plain mode trusts the
	// agent_id of the request.
	var identity agents.IdentityFunc
	if cfg.InsecurePlainGRPC {
		logger.Warn("insecure_plain_grpc is set: the agent service has no TLS and trusts the agent_id of every request; use it only for development and tests")
		identity = c.claimedIdentity
	} else if err = c.openPKI(clock); err != nil {
		return nil, err
	} else {
		identity = c.certIdentity
	}
	if c.Agents, err = agents.New(agents.Config{
		ControllerID:      ControllerID,
		HeartbeatInterval: opts.HeartbeatInterval,
		HeartbeatTimeout:  opts.HeartbeatTimeout,
		AutoEnroll:        cfg.AgentAutoEnroll,
		Identity:          identity,
		Clock:             clock,
		Logger:            logger,
		Observer:          c.observe,
		Module:            c.Registry.Proof,
	}); err != nil {
		return nil, fmt.Errorf("create agent manager: %w", err)
	}
	if c.PKI != nil {
		c.Agents.Seed(c.PKI.ValidIdentities())
	}

	if c.Evaluator, err = report.NewEvaluator(nil); err != nil {
		return nil, fmt.Errorf("create criteria evaluator: %w", err)
	}
	catalog := Catalog{Registry: c.Registry}
	inventory := Inventory{Agents: c.Agents}
	var history runs.History
	if path := cfg.RunsPath(); path != "" {
		if err := os.MkdirAll(cfg.DataDir, 0o750); err != nil {
			return nil, fmt.Errorf("open run store %s: %w", path, err)
		}
		if c.history, err = runstore.Open(ctx, path, logger); err != nil {
			return nil, err
		}
		history = c.history
	}
	if c.Runs, err = runs.New(runs.Config{
		History:   history,
		KeptRuns:  cfg.KeptRuns,
		Store:     c.Store,
		Agents:    c.Agents,
		Catalog:   catalog,
		Evaluator: c.Evaluator.RunEvaluator(),
		Means:     c.Evaluator.RunMeans(),
		// A run on two or more agents refuses a clock that differs from the
		// controller clock by more than max_clock_offset, as measured from
		// heartbeats.
		Clocks:         multiagent.HeartbeatClocks{Agents: c.Agents},
		MaxClockOffset: time.Duration(cfg.MaxClockOffset),
		Logger:         logger,
		Baseline: func(agentID string, snap *agentpb.CounterSnapshot) {
			if agg := c.metrics.Load(); agg != nil {
				agg.Mark(agentID, snap)
			}
		},
	}); err != nil {
		return nil, fmt.Errorf("create run orchestrator: %w", err)
	}
	c.Observe(c.Runs.Observe)

	configs, err := store.NewHandler(c.Store, store.Options{Modules: catalog, Agents: inventory, Logger: logger})
	if err != nil {
		return nil, fmt.Errorf("create config handler: %w", err)
	}
	captureConfig := captures.Config{
		Agents: c.Agents, Runs: c.Runs, Dir: c.captureDir(), Logger: logger,
		Retention: time.Duration(cfg.CaptureRetention), Clock: clock,
	}
	if c.history != nil {
		captureConfig.Records = c.history
	}
	if c.captures, err = captures.New(captureConfig); err != nil {
		return nil, fmt.Errorf("create captures service: %w", err)
	}
	c.API = NewServer(Handlers{
		Agents:       agents.NewAPI(c.Agents),
		Capabilities: api.NewCapabilitiesAPI(catalog, inventory, api.WithControllerVersion(opts.Version)),
		Configs:      configs,
		Modules:      registry.NewAPI(c.Registry, logger),
		Runs:         runs.NewAPI(c.Runs),
		Report:       c.htmlReport(report.NewAPI(c.Evaluator, c.Runs, nil)),
		Captures:     captures.NewAPI(c.captures),
	})
	return c, nil
}

// captureDir returns the directory of the capture files: captures under the
// data directory, or under the temporary directory that ends with the process
// when no data directory is set.
func (c *Controller) captureDir() string {
	if c.cfg.DataDir != "" {
		return filepath.Join(c.cfg.DataDir, "captures")
	}
	return filepath.Join(c.tempDir, "captures")
}

// claimedIdentity trusts the agent_id of the request, and logs every use of
// it, so that nobody mistakes the plain mode for a secured one.
func (c *Controller) claimedIdentity(ctx context.Context, claimed string) (string, error) {
	c.logger.Warn("INSECURE: accepted an unverified agent identity", "agent_id", claimed, "setting", "insecure_plain_grpc")
	return agents.ClaimedIdentity(ctx, claimed)
}

// certIdentity is agents.PeerCertIdentity, and it refuses a revoked identity.
// The handshake checks a certificate once, so without this an agent whose
// connection was open at the revocation could register again on it. An
// expired certificate is left to the manager, which lets a running plan
// finish.
func (c *Controller) certIdentity(ctx context.Context, claimed string) (string, error) {
	id, err := agents.PeerCertIdentity(ctx, claimed)
	if err != nil {
		return "", err
	}
	if p, ok := peer.FromContext(ctx); ok {
		if info, ok := p.AuthInfo.(credentials.TLSInfo); ok && len(info.State.VerifiedChains) > 0 && c.PKI.Revoked(info.State.VerifiedChains[0][0]) {
			return "", pki.ErrRevoked
		}
	}
	return id, nil
}

// openPKI opens the certificate authority and builds the two server TLS
// configurations. The authority calls endSession when an operator revokes an
// identity.
func (c *Controller) openPKI(clock agents.Clock) error {
	dir := c.cfg.ResolvedPKIDir()
	if dir == "" {
		c.logger.Warn("neither pki_dir nor data_dir is set, so the certificate authority ends with the process and every agent must enroll again")
	}
	pa, err := pki.Open(pki.Config{Dir: dir, Now: clock.Now, OnRevoke: c.endSession, OnEnroll: c.admitEnrolled})
	if err != nil {
		return fmt.Errorf("open certificate authority: %w", err)
	}
	names := c.cfg.ServerNames()
	if c.grpcTLS, err = pa.ServerTLSConfig(names...); err != nil {
		return fmt.Errorf("agent service TLS: %w", err)
	}
	if c.enrollTLS, err = pa.EnrollTLSConfig(names...); err != nil {
		return fmt.Errorf("enrollment service TLS: %w", err)
	}
	c.PKI = pa
	c.logger.Info("certificate authority open", "dir", dir, "ca_sha256", pa.CAFingerprint(), "names", names)
	return nil
}

// endSession ends the open session of a revoked identity.
func (c *Controller) endSession(agentID string) {
	if c.Agents != nil && c.Agents.EndSession(agentID) {
		c.logger.Warn("ended the session of a revoked agent", "agent_id", agentID)
	}
}

// admitEnrolled adds an identity that just enrolled to the inventory. Minting
// its token added it too, but the inventory lives in memory, so a restart
// between the two lost it (bug #1031). Seed leaves a known agent as it is. The
// authority holds its lock here, so this takes only the lock of the agent
// manager, which never calls the authority while it holds that lock.
func (c *Controller) admitEnrolled(agentID string) {
	c.Agents.Seed([]string{agentID})
}

// authenticator builds the token check from the token settings.
func authenticator(cfg app.Config) (api.Authenticator, error) {
	secrets, err := cfg.LoadTokens()
	if err != nil {
		return nil, err
	}
	tokens := make(map[string]api.Scope, len(secrets))
	for secret, name := range secrets {
		scope, err := api.ParseScope(name)
		if err != nil {
			return nil, fmt.Errorf("%w: %w", app.ErrInvalidConfig, err)
		}
		tokens[secret] = scope
	}
	st, err := api.NewStaticTokens(tokens)
	if err != nil {
		return nil, fmt.Errorf("%w: %w", app.ErrInvalidConfig, err)
	}
	return st, nil
}

// Observe adds fn to the observers of agent manager events. The run
// orchestrator is the first observer, and the metrics package of CTL-08 can
// add its own. fn runs on the goroutine of the event and must return quickly.
func (c *Controller) Observe(fn func(agents.Event)) {
	c.mu.Lock()
	defer c.mu.Unlock()
	c.observers = append(c.observers, fn)
}

func (c *Controller) observe(ev agents.Event) {
	c.mu.RLock()
	obs := c.observers
	c.mu.RUnlock()
	for _, fn := range obs {
		fn(ev)
	}
}

// SetMetrics routes the two metrics operations of a run to h. Call it before
// Mount. It is the hook for the metrics package of CTL-08.
func (c *Controller) SetMetrics(h MetricsHandler) {
	c.API.metrics = h
}

// UseMetrics gives agg the baseline of every run with a warm up, and, when
// data_dir is set, stores the metrics of every ended run with the run and lets
// agg read them back. Call it after agg.Observe was added to the observers.
func (c *Controller) UseMetrics(agg *metrics.Aggregator) {
	c.metrics.Store(agg)
	if c.history == nil {
		return
	}
	c.history.SetMetrics(agg)
	agg.SetLoader(c.history.Metrics)
	c.Observe(c.history.Observe)
}

// SetReport routes the report operation of a run to h. Call it before Mount.
// New routes it to a report.API without merged metrics, and the binary
// replaces that handler with one that reads the metrics aggregator.
func (c *Controller) SetReport(h ReportHandler) {
	if a, ok := h.(*report.API); ok {
		c.htmlReport(a)
	}
	c.API.report = h
}

// htmlReport makes a serve format=html. It sets the page renderer of
// report/html and the objective source over the stored test configurations.
// With data_dir it keeps the realism reports in the run store.
func (c *Controller) htmlReport(a *report.API) *report.API {
	a.UseHTML(html.Renderer)
	if c.captures != nil {
		a.UseCaptures(c.captures)
	}
	if c.history != nil {
		a.UseRealism(c.history)
	}
	if c.Store != nil {
		a.UseObjectives(report.ConfigObjectives{Store: c.Store})
	}
	return a
}

// Mount registers the REST API on m with the token check of the settings.
func (c *Controller) Mount(m api.Mux) {
	if len(c.cfg.Tokens) == 0 {
		c.logger.Warn("no API tokens are configured, so every /v1 operation answers 401")
	}
	api.New(c.API, c.auth, c.logger).Mount(m)
}

// ListenGRPC opens the TCP listener of the agent gRPC service.
func (c *Controller) ListenGRPC(ctx context.Context) (net.Listener, error) {
	var lc net.ListenConfig
	ln, err := lc.Listen(ctx, "tcp", c.cfg.GRPCListen)
	if err != nil {
		return nil, fmt.Errorf("listen on %s: %w", c.cfg.GRPCListen, err)
	}
	return ln, nil
}

// Run serves ControllerService on ln and sweeps heartbeat timeouts until ctx
// ends. Then it aborts the open runs, ends every agent session, and stops the
// gRPC server within the shutdown timeout. It closes ln in every case.
func (c *Controller) Run(ctx context.Context, ln net.Listener) error {
	var opts []grpc.ServerOption
	if c.grpcTLS != nil {
		opts = append(opts, grpc.Creds(credentials.NewTLS(c.grpcTLS)))
	}
	c.grpc = grpc.NewServer(opts...)
	agentpb.RegisterControllerServiceServer(c.grpc, c.Agents)

	serveErr := make(chan error, 1)
	go func() { serveErr <- c.grpc.Serve(ln) }()
	sweepCtx, stopSweep := context.WithCancel(ctx)
	sweepDone := make(chan struct{})
	go func() {
		defer close(sweepDone)
		_ = c.Agents.Run(sweepCtx)
	}()
	if c.grpcTLS != nil {
		c.logger.Info("agent service listening", "addr", ln.Addr().String(), "transport", "mutual tls")
	} else {
		c.logger.Info("agent service listening", "addr", ln.Addr().String(), "transport", "plain tcp")
		c.logger.Warn("INSECURE: the agent service has no TLS, so agent identities are not verified")
	}

	var err error
	select {
	case err = <-serveErr:
		err = fmt.Errorf("serve agent service: %w", err)
	case <-ctx.Done():
	}
	stopSweep()
	<-sweepDone

	c.logger.Info("agent service shutting down")
	c.Runs.Close()
	c.Agents.Shutdown()
	stopped := make(chan struct{})
	go func() {
		c.grpc.GracefulStop()
		close(stopped)
	}()
	select {
	case <-stopped:
	case <-time.After(time.Duration(c.cfg.ShutdownTimeout)):
		c.grpc.Stop()
		<-stopped
	}
	if err == nil {
		c.logger.Info("agent service stopped")
	}
	return err
}

// Close aborts the open runs, ends every agent session, releases the store,
// and removes the temporary registry. It is safe to call more than once.
func (c *Controller) Close() error {
	if c.captures != nil {
		c.captures.Close()
	}
	if c.Runs != nil {
		c.Runs.Close()
	}
	if c.Agents != nil {
		c.Agents.Shutdown()
	}
	var errs []error
	if c.history != nil {
		if err := c.history.Close(); err != nil {
			errs = append(errs, err)
		}
		c.history = nil
	}
	if c.Store != nil {
		if err := c.Store.Close(); err != nil {
			errs = append(errs, fmt.Errorf("close store: %w", err))
		}
		c.Store = nil
	}
	if c.tempDir != "" {
		if err := os.RemoveAll(c.tempDir); err != nil {
			errs = append(errs, fmt.Errorf("remove temporary registry: %w", err))
		}
		c.tempDir = ""
	}
	return errors.Join(errs...)
}
