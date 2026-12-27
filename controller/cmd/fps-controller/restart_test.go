// SPDX-License-Identifier: GPL-3.0-only

package main

import (
	"bytes"
	"context"
	"crypto/tls"
	"encoding/binary"
	"encoding/json"
	"encoding/pem"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
	"testing"
	"time"

	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/pki"
)

// The restart tests (bug #945) run the built binary twice over one data
// directory and compare what the REST API answers before and after.

// restartSetup is a built binary, its configuration, and the ids of two test
// configurations, one whose criteria pass and one whose criteria fail.
type restartSetup struct {
	bin, cfgPath, dataDir string
	passing, failing      string
}

func newRestartSetup(t *testing.T, extra string) *restartSetup {
	t.Helper()
	if runtime.GOOS == "windows" {
		t.Skip("SIGTERM is not deliverable on Windows")
	}
	if testing.Short() {
		t.Skip("builds the binary")
	}
	s := &restartSetup{bin: filepath.Join(t.TempDir(), "fps-controller"), dataDir: filepath.Join(t.TempDir(), "data")}
	if out, err := exec.Command("go", "build", "-o", s.bin, ".").CombinedOutput(); err != nil {
		t.Fatalf("go build: %v\n%s", err, out)
	}
	s.cfgPath = writeConfig(t, fmt.Sprintf(`listen: 127.0.0.1:0
grpc_listen: 127.0.0.1:0
insecure_plain_grpc: true
agent_auto_enroll: true
shutdown_timeout: 10s
data_dir: %s
%stokens:
  - { name: admin, scope: admin, token: %s }
  - { name: ci, scope: run, token: %s }
  - { name: viewer, scope: read, token: %s }
`, s.dataDir, extra, e2eAdminToken, e2eRunToken, e2eReadToken))
	return s
}

// install installs the example modules and stores the two configurations.
func (s *restartSetup) install(t *testing.T, p *controllerProcess) {
	t.Helper()
	for _, name := range []string{"http1", "dns"} {
		p.call(t, http.MethodPost, "/v1/modules", e2eAdminToken, "application/gzip",
			bytes.NewReader(moduleArchive(t, filepath.Join(examplesDir, "modules", name))), http.StatusCreated, nil)
	}
	smoke, err := os.ReadFile(filepath.Join(examplesDir, "tests", "http_smoke.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	store := func(criterion string) string {
		var ref struct {
			ID string `json:"id"`
		}
		body := append(slices.Clone(smoke), []byte(criterion+"\n")...)
		p.call(t, http.MethodPost, "/v1/configs", e2eRunToken, "application/yaml", bytes.NewReader(body), http.StatusCreated, &ref)
		return ref.ID
	}
	s.passing = store(`  - { metric: tls.resumption_ratio, op: ">=", value: 0.5 }`)
	s.failing = store(`  - { metric: tls.handshake_time.p99, op: "<", value: 1, where: { port: client0 } }`)
}

// restartAgent starts the fake agent "local" against p.
func restartAgent(t *testing.T, p *controllerProcess) *fakeagent.Agent {
	t.Helper()
	ctx, cancel := context.WithTimeout(context.Background(), time.Minute)
	t.Cleanup(cancel)
	caps := fakeagent.DefaultCapabilities()
	caps.EngineApi = "0.2.7"
	caps.Ports = []*agentpb.PortInfo{{Name: "lo", Driver: "loopback", SpeedMbps: 10000, Mtu: 65536}}
	ag, err := fakeagent.Start(ctx, fakeagent.Options{
		ID: "local", Capabilities: caps, AutoHeartbeat: true, RunBackend: agentpb.Backend_BACKEND_KERNEL,
		RunPorts: []*agentpb.RunPort{{Name: "client0", InterfaceName: "lo"}},
		Dial: func(context.Context) (*grpc.ClientConn, error) {
			return grpc.NewClient(p.grpcAddr, grpc.WithTransportCredentials(insecure.NewCredentials()))
		},
	})
	if err != nil {
		t.Fatalf("fake agent registration: %v\nlogs:\n%s", err, p.logs.String())
	}
	t.Cleanup(ag.Close)
	return ag
}

// start starts a run and waits until it and its agent run.
func (s *restartSetup) start(t *testing.T, p *controllerProcess, ag *fakeagent.Agent, config string) string {
	t.Helper()
	var run api.Run
	p.postJSON(t, "/v1/runs", e2eRunToken, fmt.Sprintf(`{"config_id":%q,"agents":["local"],"labels":{"case":"restart"}}`, config), http.StatusAccepted, &run)
	waitRunState(t, p, run.Id, api.RunStateRunning)
	waitFakeAgentState(t, ag, agentpb.AgentState_AGENT_STATE_RUNNING)
	return run.Id
}

// histogram encodes a histogram of three values in the uncompressed V2 form:
// a zero run of 100 buckets and a count of 3 in the next one.
func histogram() []byte {
	payload := []byte{199, 1, 6} // zigzag LEB128 of -100 and 3
	var b bytes.Buffer
	for _, v := range []any{uint32(0x1c849303 | 0x10), uint32(len(payload)), uint32(0), uint32(3), uint64(1), uint64(3_600_000_000), float64(1)} { //nolint:gosec // G115: the payload is 3 bytes
		_ = binary.Write(&b, binary.BigEndian, v)
	}
	b.Write(payload)
	return b.Bytes()
}

// feed sends n snapshots, one second apart from the start time, and waits
// until the run metrics carry the last one.
func feed(t *testing.T, p *controllerProcess, ag *fakeagent.Agent, runID string, n int) {
	t.Helper()
	count := func(metric string, v uint64, labels map[string]string) *agentpb.CounterValue {
		return &agentpb.CounterValue{Metric: metric, Labels: labels, Value: &agentpb.CounterValue_Count{Count: v}}
	}
	scenario := map[string]string{"application": "http1", "scenario": "web_get", "side": "client"}
	server := map[string]string{"application": "http1", "scenario": "web_get", "side": "server"}
	port := map[string]string{"port": "client0"}
	for i := 1; i <= n; i++ {
		u := uint64(i) //nolint:gosec // G115: i is positive
		if i > 1 {
			time.Sleep(1100 * time.Millisecond)
		}
		if _, err := ag.Snapshot(
			count("sessions.attempted", 7*u, scenario), count("sessions.attempted", 7*u, nil),
			count("sessions.succeeded", 7*u, scenario), count("sessions.succeeded", 7*u, nil),
			count("sessions.attempted", 6*u, server),
			count("sessions.failed", 0, scenario), count("sessions.failed", 0, nil),
			count("bytes.tx", 1000*u, scenario), count("bytes.rx", 3000*u, scenario),
			count("port.packets.tx", 50*u, port),
			count("tls.handshakes", 4*u, port), count("tls.handshakes", 4*u, nil),
			count("tls.resumptions", 2*u, port), count("tls.resumptions", 2*u, nil),
		); err != nil {
			t.Fatalf("fake agent snapshot: %v", err)
		}
	}
	wait := func(path, want string) {
		t.Helper()
		deadline := time.Now().Add(20 * time.Second)
		for !strings.Contains(p.body(t, path), want) {
			if time.Now().After(deadline) {
				t.Fatalf("GET %s lacks %s: %s", path, want, p.body(t, path))
			}
			time.Sleep(20 * time.Millisecond)
		}
	}
	wait("/v1/runs/"+runID+"/metrics?view=application", fmt.Sprintf(`"sessions.attempted":%d`, 7*n))
	// The fake agent sends no histograms, so one goes in a snapshot of its
	// own, with a sequence far above the ones of the agent.
	if err := ag.SendSnapshot(&agentpb.CounterSnapshot{
		PlanId: runID + "/local", Sequence: 1000, Aggregate: true,
		Histograms: []*agentpb.HistogramValue{{Metric: "tls.handshake_time", Labels: map[string]string{"port": "client0", "side": "client"}, HdrV2: histogram()}},
	}); err != nil {
		t.Fatalf("fake agent histogram: %v", err)
	}
	wait("/v1/runs/"+runID+"/metrics?view=tls", `"tls.handshake_time.count":3`)
}

// body returns the body of GET path, which must answer 200.
func (p *controllerProcess) body(t *testing.T, path string) string {
	t.Helper()
	resp, err := p.authGet(path, e2eReadToken)
	if err != nil {
		t.Fatalf("GET %s: %v", path, err)
	}
	defer func() { _ = resp.Body.Close() }()
	data, err := io.ReadAll(resp.Body)
	if err != nil {
		t.Fatal(err)
	}
	if resp.StatusCode != http.StatusOK {
		t.Fatalf("GET %s: status %d: %s\nlogs:\n%s", path, resp.StatusCode, data, p.logs.String())
	}
	return string(data)
}

// runPaths lists every read of the run that the web UI and the CLI make.
func runPaths(id string) []string {
	base := "/v1/runs/" + id
	paths := []string{base, base + "/report", base + "/report?format=json", base + "/report?format=csv", base + "/report?format=html"}
	for _, view := range []string{"application", "scenario", "port", "tcp", "tls", "realism"} {
		for _, side := range []string{"", "&side=client", "&side=server"} {
			paths = append(paths, base+"/metrics?view="+view+side)
		}
	}
	return append(paths,
		base+"/metrics?view=application&step_s=2",
		base+"/metrics:stream", base+"/metrics:stream?view=scenario&side=server")
}

// answers returns the body of every path.
func (p *controllerProcess) answers(t *testing.T, paths []string) map[string]string {
	t.Helper()
	out := map[string]string{}
	for _, path := range paths {
		out[path] = p.body(t, path)
	}
	return out
}

func compareAnswers(t *testing.T, before, after map[string]string) {
	t.Helper()
	for path, want := range before {
		if got := after[path]; got != want {
			t.Errorf("GET %s differs after the restart\nbefore: %s\nafter:  %s", path, want, got)
		}
	}
}

func TestFinishedRunsSurviveARestart(t *testing.T) {
	s := newRestartSetup(t, "")
	p := startController(t, s.bin, s.cfgPath)
	s.install(t, p)
	ag := restartAgent(t, p)

	completed := s.start(t, p, ag, s.passing)
	feed(t, p, ag, completed, 3)
	p.postJSON(t, "/v1/runs/"+completed+":stop", e2eRunToken, "{}", http.StatusAccepted, nil)
	waitRunState(t, p, completed, api.RunStateCompleted)

	failed := s.start(t, p, ag, s.failing)
	feed(t, p, ag, failed, 1)
	p.postJSON(t, "/v1/runs/"+failed+":stop", e2eRunToken, "{}", http.StatusAccepted, nil)
	waitRunState(t, p, failed, api.RunStateFailed)

	aborted := s.start(t, p, ag, s.passing)
	p.postJSON(t, "/v1/runs/"+aborted+":stop", e2eRunToken, `{"force":true}`, http.StatusAccepted, nil)
	waitRunState(t, p, aborted, api.RunStateAborted)

	realism, err := os.ReadFile("../../internal/report/testdata/realism-report.json")
	if err != nil {
		t.Fatal(err)
	}
	p.call(t, http.MethodPut, "/v1/runs/"+completed+"/realism", e2eRunToken, "application/json", bytes.NewReader(realism), http.StatusOK, nil)

	var paths []string
	for _, id := range []string{completed, failed, aborted} {
		paths = append(paths, runPaths(id)...)
	}
	var page struct {
		NextPageToken string `json:"next_page_token"`
	}
	p.getJSON(t, "/v1/runs?page_size=2", e2eReadToken, &page)
	paths = append(paths, "/v1/runs", "/v1/runs?page_size=2", "/v1/runs?page_size=2&page_token="+page.NextPageToken,
		"/v1/runs?state=completed", "/v1/runs?state=aborted")
	// A later snapshot of an ended run may still arrive. Wait past it.
	time.Sleep(1500 * time.Millisecond)
	before := p.answers(t, paths)
	if rep := before["/v1/runs/"+completed+"/report"]; !strings.Contains(rep, "realism.conformance_ratio") || !strings.Contains(rep, "web_get") {
		t.Fatalf("report before the restart lacks the realism results or the scenarios: %s", rep)
	}
	p.stop(t)

	p2 := startController(t, s.bin, s.cfgPath)
	compareAnswers(t, before, p2.answers(t, paths))

	// New runs sort before the old ones, and the old page token still works.
	ag2 := restartAgent(t, p2)
	next := s.start(t, p2, ag2, s.passing)
	list := p2.body(t, "/v1/runs")
	if i, j := strings.Index(list, next), strings.Index(list, aborted); i < 0 || j < 0 || i > j {
		t.Errorf("new run %s does not sort before %s: %s", next, aborted, list)
	}
	old := "/v1/runs?page_size=2&page_token=" + page.NextPageToken
	if got := p2.body(t, old); got != before[old] {
		t.Errorf("GET %s after a new run = %s, want %s", old, got, before[old])
	}
	p2.stop(t)
}

// TestOpenRunsAfterAStopAndAKill covers a run that was under way. An orderly
// stop ends it as aborted, as without a run store, and a kill leaves it open,
// so the next start ends it as failed. Its agent is free again either way.
func TestOpenRunsAfterAStopAndAKill(t *testing.T) {
	s := newRestartSetup(t, "")
	p := startController(t, s.bin, s.cfgPath)
	s.install(t, p)

	open := func(p *controllerProcess) string { return s.start(t, p, restartAgent(t, p), s.passing) }
	stopped := open(p)
	p.stop(t)

	p2 := startController(t, s.bin, s.cfgPath)
	killed := open(p2)
	// The record with the start time is written just after the start.
	time.Sleep(500 * time.Millisecond)
	if err := p2.cmd.Process.Kill(); err != nil {
		t.Fatal(err)
	}
	<-p2.waitErr

	p3 := startController(t, s.bin, s.cfgPath)
	for _, want := range []struct {
		id     string
		state  api.RunState
		reason string
	}{
		{stopped, api.RunStateAborted, "controller shutdown"},
		{killed, api.RunStateFailed, "the controller stopped before the run ended"},
	} {
		id := want.id
		var run api.Run
		p3.getJSON(t, "/v1/runs/"+id, e2eReadToken, &run)
		if run.State != want.state || run.Reason == nil || *run.Reason != want.reason {
			t.Errorf("run %s = %s, want %s with reason %q", id, p3.body(t, "/v1/runs/"+id), want.state, want.reason)
		}
		if run.StartedAt == nil {
			t.Errorf("run %s lost its start time", id)
		}
		p3.body(t, "/v1/runs/"+id+"/report")
		p3.postJSON(t, "/v1/runs/"+id+":stop", e2eRunToken, "{}", http.StatusConflict, nil)
	}
	open(p3) // the agent of the two runs takes a new run
	p3.stop(t)
}

func TestKeptRunsSetting(t *testing.T) {
	o, err := parseFlags([]string{"-kept-runs", "3"}, io.Discard)
	if err != nil {
		t.Fatal(err)
	}
	cfg, err := loadConfig(o)
	if err != nil || cfg.KeptRuns != 3 {
		t.Fatalf("KeptRuns = %d, %v, want 3", cfg.KeptRuns, err)
	}
	if o, err = parseFlags([]string{"-kept-runs", "0"}, io.Discard); err != nil {
		t.Fatal(err)
	}
	if _, err := loadConfig(o); err == nil {
		t.Error("loadConfig with -kept-runs 0 = nil, want an error")
	}
}

// TestKeptRunsBoundsTheStore checks kept_runs: the run that ended first is
// deleted, at once and after a restart. A data directory without a run store,
// as version 1.0.0 leaves it, and runs without metrics open too.
func TestKeptRunsBoundsTheStore(t *testing.T) {
	s := newRestartSetup(t, "kept_runs: 2\n")
	p := startController(t, s.bin, s.cfgPath)
	s.install(t, p)
	p.stop(t)
	if err := os.Remove(filepath.Join(s.dataDir, "runs.db")); err != nil {
		t.Fatal(err)
	}

	p = startController(t, s.bin, s.cfgPath)
	ag := restartAgent(t, p)
	var ids []string
	for range 3 {
		id := s.start(t, p, ag, s.passing)
		p.postJSON(t, "/v1/runs/"+id+":stop", e2eRunToken, `{"force":true}`, http.StatusAccepted, nil)
		waitRunState(t, p, id, api.RunStateAborted)
		ids = append(ids, id)
	}
	check := func(p *controllerProcess) {
		t.Helper()
		deadline := time.Now().Add(10 * time.Second)
		for strings.Contains(p.body(t, "/v1/runs"), ids[0]) && time.Now().Before(deadline) {
			time.Sleep(20 * time.Millisecond)
		}
		list := p.body(t, "/v1/runs")
		if strings.Contains(list, ids[0]) || !strings.Contains(list, ids[1]) || !strings.Contains(list, ids[2]) {
			t.Errorf("GET /v1/runs = %s, want %v without the first", list, ids)
		}
		p.call(t, http.MethodGet, "/v1/runs/"+ids[0], e2eReadToken, "", nil, http.StatusNotFound, nil)
	}
	check(p)
	p.stop(t)
	p = startController(t, s.bin, s.cfgPath)
	check(p)

	// A realism report that is attached after a restart is kept too, and a
	// second one replaces the first.
	realism, err := os.ReadFile("../../internal/report/testdata/realism-report.json")
	if err != nil {
		t.Fatal(err)
	}
	for range 2 {
		p.call(t, http.MethodPut, "/v1/runs/"+ids[2]+"/realism", e2eRunToken, "application/json", bytes.NewReader(realism), http.StatusOK, nil)
	}
	path := "/v1/runs/" + ids[2] + "/report"
	want := p.body(t, path)
	p.stop(t)
	p = startController(t, s.bin, s.cfgPath)
	if got := p.body(t, path); got != want || !strings.Contains(got, "realism.conformance_ratio") {
		t.Errorf("GET %s = %s, want %s", path, got, want)
	}
	p.stop(t)

	// A damaged run store stops the start with a message that names it.
	if err := os.WriteFile(filepath.Join(s.dataDir, "runs.db"), bytes.Repeat([]byte("damaged "), 1024), 0o600); err != nil {
		t.Fatal(err)
	}
	_ = os.Remove(filepath.Join(s.dataDir, "runs.db-wal"))
	out, err := exec.Command(s.bin, "-config", s.cfgPath).CombinedOutput()
	if err == nil || !strings.Contains(string(out), "open run store") {
		t.Errorf("start on a damaged run store: %v\n%s", err, out)
	}
}

// TestAnExpiredAgentRenewsAfterARestart is bug #1015 with the built binary:
// the agent enrolled two days ago and was off since. It is in the inventory,
// the agent port still refuses its certificate, /renew accepts it, and the
// new certificate brings it online with agent_auto_enroll off.
func TestAnExpiredAgentRenewsAfterARestart(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("SIGTERM is not deliverable on Windows")
	}
	if testing.Short() {
		t.Skip("builds the binary")
	}
	bin := filepath.Join(t.TempDir(), "fps-controller")
	if out, err := exec.Command("go", "build", "-o", bin, ".").CombinedOutput(); err != nil {
		t.Fatalf("go build: %v\n%s", err, out)
	}
	dataDir := filepath.Join(t.TempDir(), "data")

	// The state of two days ago: the agent holds a certificate of one day.
	past, err := pki.Open(pki.Config{
		Dir: filepath.Join(dataDir, "pki"),
		Now: func() time.Time { return time.Now().Add(-48 * time.Hour) },
	})
	if err != nil {
		t.Fatal(err)
	}
	token, _, err := past.NewToken("local", 0)
	if err != nil {
		t.Fatal(err)
	}
	keyPEM, csr, err := pki.NewCSR("local")
	if err != nil {
		t.Fatal(err)
	}
	issued, err := past.Enroll(token, csr)
	if err != nil {
		t.Fatal(err)
	}
	old, err := pki.KeyPair(issued.CertPEM, keyPEM)
	if err != nil {
		t.Fatal(err)
	}
	caPEM := past.CACertPEM()

	cfgPath := writeConfig(t, fmt.Sprintf(`listen: 127.0.0.1:0
grpc_listen: 127.0.0.1:0
enroll_listen: 127.0.0.1:0
shutdown_timeout: 10s
data_dir: %s
tokens:
  - { name: admin, scope: admin, token: %s }
`, dataDir, e2eAdminToken))
	p := startController(t, bin, cfgPath)
	enrollAddr := waitForRecord(t, p.logs, "enrollment service listening")
	agentState := func() api.AgentState {
		var list []api.Agent
		p.getJSON(t, "/v1/agents", e2eAdminToken, &list)
		for _, a := range list {
			if a.Id == "local" {
				return a.State
			}
		}
		return ""
	}
	if got := agentState(); got != api.AgentStateOffline {
		t.Fatalf("after the restart the agent is %q, want offline; logs:\n%s", got, p.logs.String())
	}

	ctx, cancel := context.WithTimeout(context.Background(), time.Minute)
	defer cancel()
	caps := fakeagent.DefaultCapabilities()
	caps.EngineApi = api.EngineAPIVersion
	start := func(cert *tls.Certificate) (*fakeagent.Agent, error) {
		return fakeagent.Start(ctx, fakeagent.Options{ID: "local", Capabilities: caps, AutoHeartbeat: true, Dial: tlsDial(p.grpcAddr, caPEM, cert)})
	}
	if _, err := start(old); err == nil {
		t.Fatal("the agent port accepted an expired certificate")
	}

	newKey, newCSR, err := pki.NewCSR("local")
	if err != nil {
		t.Fatal(err)
	}
	body, err := json.Marshal(pki.RenewRequest{CSRPEM: string(pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE REQUEST", Bytes: newCSR}))})
	if err != nil {
		t.Fatal(err)
	}
	tlsCfg, err := pki.ClientTLSConfig(caPEM, old, "localhost")
	if err != nil {
		t.Fatal(err)
	}
	hc := &http.Client{Timeout: 10 * time.Second, Transport: &http.Transport{TLSClientConfig: tlsCfg}}
	defer hc.CloseIdleConnections()
	resp, err := hc.Post("https://"+enrollAddr+"/renew", "application/json", bytes.NewReader(body))
	if err != nil {
		t.Fatalf("POST /renew with an expired certificate: %v", err)
	}
	defer func() { _ = resp.Body.Close() }()
	var renewed pki.IssuedResponse
	if err := json.NewDecoder(resp.Body).Decode(&renewed); err != nil || resp.StatusCode != http.StatusOK {
		t.Fatalf("/renew = %d, %v", resp.StatusCode, err)
	}
	cert, err := pki.KeyPair([]byte(renewed.CertificatePEM), newKey)
	if err != nil {
		t.Fatal(err)
	}
	ag, err := start(cert)
	if err != nil {
		t.Fatalf("registration with the renewed certificate: %v\nlogs:\n%s", err, p.logs.String())
	}
	defer ag.Close()
	waitAgentState(t, agentState, api.AgentStateOnline)
	p.stop(t)
}

// TestATokenSurvivesARestartBeforeItsUse is bug #1031: the operator mints a
// token, the controller restarts before the agent joins, and the agent then
// enrolls and registers with that one controller process. A revoked identity
// stays out across the next restart.
func TestATokenSurvivesARestartBeforeItsUse(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("SIGTERM and unix sockets are not available on Windows")
	}
	if testing.Short() {
		t.Skip("builds the binary")
	}
	bin := filepath.Join(t.TempDir(), "fps-controller")
	if out, err := exec.Command("go", "build", "-o", bin, ".").CombinedOutput(); err != nil {
		t.Fatalf("go build: %v\n%s", err, out)
	}
	// A short path keeps the socket below the limit of sockaddr_un.
	sockDir, err := os.MkdirTemp("", "fps")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = os.RemoveAll(sockDir) })
	socket := filepath.Join(sockDir, "a.sock")
	dataDir := filepath.Join(t.TempDir(), "data")
	cfgPath := writeConfig(t, fmt.Sprintf(`listen: 127.0.0.1:0
grpc_listen: 127.0.0.1:0
enroll_listen: 127.0.0.1:0
admin_socket: %s
shutdown_timeout: 10s
data_dir: %s
tokens:
  - { name: admin, scope: admin, token: %s }
`, socket, dataDir, e2eAdminToken))
	p := startController(t, bin, cfgPath)
	waitForRecord(t, p.logs, "admin socket listening")
	token := adminCommand(t, bin, "token", "-agent-id", "local", "-config", cfgPath)
	p.stop(t)

	p = startController(t, bin, cfgPath)
	enrollAddr := waitForRecord(t, p.logs, "enrollment service listening")
	waitForRecord(t, p.logs, "admin socket listening")
	caPEM, err := os.ReadFile(filepath.Join(dataDir, "pki", pki.CACertFile)) //nolint:gosec // G304: the test's own temporary directory
	if err != nil {
		t.Fatal(err)
	}
	cert, code := enrollHTTPS(t, enrollAddr, caPEM, token, "local")
	if cert == nil {
		t.Fatalf("enrollment after the restart answered %d; logs:\n%s", code, p.logs.String())
	}
	ctx, cancel := context.WithTimeout(context.Background(), time.Minute)
	defer cancel()
	caps := fakeagent.DefaultCapabilities()
	caps.EngineApi = api.EngineAPIVersion
	start := func() (*fakeagent.Agent, error) {
		return fakeagent.Start(ctx, fakeagent.Options{ID: "local", Capabilities: caps, AutoHeartbeat: true, Dial: tlsDial(p.grpcAddr, caPEM, cert)})
	}
	ag, err := start()
	if err != nil {
		t.Fatalf("registration after enrollment: %v\nlogs:\n%s", err, p.logs.String())
	}
	defer ag.Close()

	adminCommand(t, bin, "revoke", "-agent-id", "local", "-admin-socket", socket)
	p.stop(t)
	p = startController(t, bin, cfgPath)
	if _, err := start(); err == nil {
		t.Fatal("a revoked agent registered after a restart")
	}
	p.stop(t)
}
