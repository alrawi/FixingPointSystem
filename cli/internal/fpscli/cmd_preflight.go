// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"net/netip"
	"net/url"
	"os"
	"regexp"
	"slices"
	"strings"
	"time"
)

// The preflight copy of a test. The agents start sessions at random instants
// (a Poisson process), so the rate is high enough that an entry of the mix
// gets at least five sessions in all but about 2 of 100,000 runs: one session
// a second for five seconds would leave fewer than five in 4 of 10.
const (
	preflightRate    = 4 // sessions a second of each entry
	preflightSeconds = 5
)

// failureReasons are the values of the label reason of sessions.failed. The
// metric view sums over them, so the copy of the test carries a criterion that
// always holds for each reason and scenario, and its observed value is the
// count. abortedReason is what the end of a run cuts.
var failureReasons = []string{
	"connect_timeout", "connect_refused", "expect_timeout", "pattern_mismatch", "unexpected_reset", "peer_closed",
	"tls_failure", abortedReason, "internal", "datagram_rejected", "template_error", "extension_error",
	"resource_limit",
}

const abortedReason = "aborted"

// preflightWait bounds the wait for the end of the preflight run. A test
// replaces it.
var (
	preflightWait = 90 * time.Second
	preflightPoll = 500 * time.Millisecond
	// preflightSettle is how long the run may stay in the state running
	// before preflight stops it: the load and ten seconds. A session that is
	// open then ends in the ramp down or is cut.
	preflightSettle = (preflightSeconds + 10) * time.Second
)

// Results of a preflight, which are also its exit codes. A command line that
// cannot be read exits with 2 as well, as everywhere in fps.
const (
	preflightOK      = 0
	preflightBlocked = 1
	preflightSetup   = 2
)

var preflightResults = map[int]string{preflightOK: "ok", preflightBlocked: "blocked", preflightSetup: "setup"}

// preflightFinding is one finding: about one entry of the mix, or about the
// setup as a whole.
type preflightFinding struct {
	Entry     string  `json:"entry,omitempty"`
	Finding   string  `json:"finding"`
	ExitCode  int     `json:"exit_code"`
	Text      string  `json:"text"`
	Reason    string  `json:"failure_reason,omitempty"`
	First     string  `json:"first_failure,omitempty"`
	Agent     string  `json:"agent,omitempty"`
	Check     string  `json:"check,omitempty"`
	Started   *uint64 `json:"sessions_started,omitempty"`
	Succeeded *uint64 `json:"sessions_succeeded,omitempty"`
	Arrived   *uint64 `json:"sessions_arrived,omitempty"`
	Finished  *uint64 `json:"sessions_finished,omitempty"`
}

// preflightAnswer is what --json prints.
type preflightAnswer struct {
	Result      string             `json:"result"`
	ExitCode    int                `json:"exit_code"`
	ConfigID    string             `json:"config_id,omitempty"`
	RunID       string             `json:"run_id,omitempty"`
	OneComputer string             `json:"one_computer,omitempty"`
	Findings    []preflightFinding `json:"findings"`
	Summary     string             `json:"summary"`
	Next        string             `json:"next_command"`
}

// entryCounts is what an ended run says about one scenario of the mix.
type entryCounts struct {
	sessionCounts
	// failed counts the client side failures, and reasons splits them.
	failed  uint64
	reasons map[string]uint64
	// received and serverReceived are bytes.rx of each side, and
	// noServerBytes says that the controller gives none for the servers.
	received, serverReceived uint64
	noServerBytes            bool
}

// stillRunning reports sessions that did not end before the run stopped,
// although traffic passed: every session arrived, none failed for another
// reason than the stop, and both sides received data.
func (n entryCounts) stillRunning(served bool) bool {
	if n.Succeeded >= n.Started || n.failed > n.reasons[abortedReason] || n.received == 0 {
		return false
	}
	return !served || (n.Arrived >= n.Started && (n.serverReceived > 0 || n.noServerBytes))
}

// topReason is the most frequent failure reason, or "".
func (n entryCounts) topReason() string {
	top := ""
	for _, r := range failureReasons {
		if n.reasons[r] > n.reasons[top] {
			top = r
		}
	}
	return top
}

// preflight is one invocation of fps preflight.
type preflight struct {
	app    *app
	c      *Client
	arg    string // the file or the id of the command line
	agents []string
	test   testDoc
	ans    preflightAnswer
}

// testDoc holds what preflight reads of a test configuration.
type testDoc struct {
	Topology string `json:"topology"`
	Network  struct {
		Ports []struct {
			Name     string `json:"name"`
			Location string `json:"location"`
		} `json:"ports"`
		Pools []struct {
			Name    string `json:"name"`
			Port    string `json:"port"`
			Role    string `json:"role"`
			IPv4    string `json:"ipv4"`
			IPv6    string `json:"ipv6"`
			Gateway string `json:"gateway"`
		} `json:"host_pools"`
	} `json:"network"`
	Profile struct {
		Mix []struct {
			Scenario   string `json:"scenario"`
			ClientPool string `json:"client_pool"`
		} `json:"mix"`
	} `json:"profile"`
}

const preflightHelp = `Usage: fps preflight TEST.yaml|CONFIG_ID [--agent ID]...

Tells in a few seconds whether a test can run and whether its traffic gets
through, before the full run. It runs a copy of the test with the same ports,
pools, modules, and parameters: every entry of the mix starts 4 sessions a
second for 5 seconds, with no ramp and no criteria of its own. Sessions that
are still open 10 seconds after that are stopped, and a scenario that takes so
long is reported as still running. It waits at most 90 seconds for the end of
the run.

Exit codes:
  0    everything arrives and comes back
  1    blocked: nothing arrives, or only part of the traffic gets through,
       which can be what a rule of the device under test is for
  2    the setup is missing something, or the command line cannot be read
  3-6  as for every fps command

With --json, preflight prints a document for every finding. Exit 2 with no
document means that the command line cannot be read.

Flags:
`

func (a *app) preflightCmd(ctx context.Context, args []string) error {
	fs := a.newFlagSet("fps preflight")
	var agents listFlag
	fs.Var(&agents, "agent", "agent `ID` to run on, repeatable; by default the agents that the ports of the test name")
	fs.Usage = func() {
		_, _ = fmt.Fprint(fs.Output(), preflightHelp)
		fs.PrintDefaults()
	}
	pos, err := parse(fs, args)
	if err != nil {
		return err
	}
	if err := wantArgs("preflight", pos, "TEST.yaml|CONFIG_ID"); err != nil {
		return err
	}
	for _, id := range agents {
		if err := checkID("agent", id); err != nil {
			return err
		}
	}
	// A file, or else the id of an uploaded configuration.
	var data []byte
	var ctype, source string
	if _, statErr := os.Stat(pos[0]); statErr == nil || pos[0] == "-" || !idPattern.MatchString(pos[0]) {
		if data, ctype, source, err = a.readDocument(pos[0], ""); err != nil {
			return err
		}
	}
	c, err := a.newClient()
	if err != nil {
		return err
	}
	p := &preflight{app: a, c: c, arg: pos[0], agents: agents}
	p.ans.Findings = []preflightFinding{}
	if err := p.run(ctx, data, ctype, source); err != nil {
		var apiErr *APIError
		if !errors.As(err, &apiErr) || !refusal(apiErr.Status) {
			return err
		}
		p.refused(apiErr)
	}
	return p.finish()
}

// refusal reports the statuses with which the controller refuses a test or a
// run, as opposed to a failed request.
func refusal(status int) bool {
	switch status {
	case http.StatusBadRequest, http.StatusConflict, http.StatusRequestEntityTooLarge,
		http.StatusUnsupportedMediaType, http.StatusUnprocessableEntity:
		return true
	}
	return false
}

// run uploads the copy, runs it, and fills the findings.
func (p *preflight) run(ctx context.Context, data []byte, ctype, source string) error {
	a := p.app
	if data != nil {
		ref, _, err := a.upload(ctx, p.c, data, ctype, source)
		if err != nil {
			return err
		}
		p.ans.ConfigID = ref.ID
	} else {
		p.ans.ConfigID = p.arg
	}
	stored, err := p.c.fetchJSON(ctx, request{method: http.MethodGet, path: "/configs/" + p.ans.ConfigID}, &p.test)
	if err != nil {
		return err
	}
	if p.test.Topology == "server_sim" {
		p.setup("unsupported", "A server_sim test has real clients, so preflight has no session to start. Run the test itself.")
		return nil
	}
	copied, err := preflightCopy(stored)
	if err != nil {
		p.setup("refused", "Preflight cannot copy the test: "+err.Error()+"\nCorrect the test, then run preflight again.")
		return nil
	}
	ref, _, err := a.upload(ctx, p.c, copied, "application/json", "preflight")
	if err != nil {
		return err
	}
	if len(p.agents) == 0 {
		p.agents = p.test.pinnedAgents()
	}
	body := map[string]any{"config_id": ref.ID, "labels": map[string]string{"preflight": "true"}}
	if len(p.agents) > 0 {
		body["agents"] = p.agents
	}
	run, _, chosen, err := a.startOnAgents(ctx, p.c, body)
	if err != nil {
		return err
	}
	if chosen != "" {
		p.agents = []string{chosen}
	}
	p.ans.RunID = run.ID
	if !a.g.JSON {
		a.printf("Preflight run %s: %d sessions a second of each entry for %d seconds.\n", run.ID, preflightRate, preflightSeconds)
	}
	run, ended, err := p.wait(ctx, run)
	if err != nil {
		return err
	}
	if !ended {
		p.setup("no_end", fmt.Sprintf("The preflight run did not end within %s, state %s. It is stopped now.\nLook at the logs of the agents, then run preflight again.", preflightWait, run.State))
		return nil
	}
	return p.judge(ctx, run)
}

// preflightCopy makes the preflight copy of a stored test. Ports, pools,
// modules, and parameters stay as they are.
func preflightCopy(stored []byte) ([]byte, error) {
	var doc map[string]any
	dec := json.NewDecoder(bytes.NewReader(stored))
	dec.UseNumber()
	if err := dec.Decode(&doc); err != nil {
		return nil, fmt.Errorf("decode the stored configuration: %w", err)
	}
	meta, _ := doc["metadata"].(map[string]any)
	profile, _ := doc["profile"].(map[string]any)
	mix, _ := profile["mix"].([]any)
	if meta == nil || len(mix) == 0 {
		return nil, errors.New("the stored configuration has no name or no mix")
	}
	name, _ := meta["name"].(string)
	name = "preflight-" + name
	meta["name"] = name[:min(len(name), 63)]
	// The criteria of the test go, and those that count the failures come.
	var criteria []any
	var seen []string
	// Equal weights on a session basis give every entry the same rate.
	profile["basis"] = "sessions"
	for _, m := range mix {
		if entry, ok := m.(map[string]any); ok {
			entry["weight"] = 1
			ref, _ := entry["scenario"].(string)
			if !slices.Contains(seen, ref) {
				seen = append(seen, ref)
				criteria = append(criteria, failureCriteria(ref)...)
			}
		}
	}
	doc["load"] = map[string]any{
		"objective": map[string]any{"type": "sessions_per_second", "value": preflightRate * len(mix)},
		"phases":    []any{map[string]any{"name": "preflight", "duration_s": preflightSeconds, "shape": "hold"}},
	}
	doc["criteria"] = criteria
	if timeline, ok := doc["timeline"].(map[string]any); ok {
		delete(timeline, "warmup_s")
	}
	return json.Marshal(doc)
}

// failureCriteria are the criteria that count the failures of one scenario by
// reason. None can fail.
func failureCriteria(ref string) []any {
	var out []any
	for _, reason := range failureReasons {
		where := map[string]string{"scenario": ref, "side": "client", "reason": reason}
		if app, name, ok := strings.Cut(ref, "/"); ok {
			where["application"], where["scenario"] = app, name
		}
		out = append(out, map[string]any{"metric": "sessions.failed", "op": ">=", "value": 0, "where": where})
	}
	return out
}

// pinnedAgents returns the agents that the ports name, or nil when a port
// names no single agent: the controller then picks the reserved agents.
func (t *testDoc) pinnedAgents() []string {
	var ids []string
	for _, port := range t.Network.Ports {
		id, _, ok := strings.Cut(port.Location, "/")
		if !ok || id == "*" || !idPattern.MatchString(id) {
			return nil
		}
		ids = append(ids, id)
	}
	slices.Sort(ids)
	return slices.Compact(ids)
}

// wait follows the run to its end, within preflightWait. After
// preflightSettle in the state running it stops the run, which ends the
// sessions of a long scenario. It aborts a run that does not end, and one that
// an interrupt ends.
func (p *preflight) wait(ctx context.Context, run Run) (Run, bool, error) {
	// A failure to stop changes nothing: the run may just have ended.
	stopRun := func(body string) {
		sctx, cancel := context.WithTimeout(context.WithoutCancel(ctx), 5*time.Second)
		defer cancel()
		_, _ = p.c.fetch(sctx, request{method: http.MethodPost, path: "/runs/" + run.ID + ":stop", body: []byte(body), ctype: "application/json"})
	}
	stop := func() { stopRun(`{"force":true}`) }
	var running time.Time
	settled := false
	deadline := time.NewTimer(preflightWait)
	defer deadline.Stop()
	tick := time.NewTicker(preflightPoll)
	defer tick.Stop()
	for !finalState(run.State) {
		select {
		case <-ctx.Done():
			stop()
			return run, false, ctx.Err()
		case <-deadline.C:
			stop()
			return run, false, nil
		case <-tick.C:
		}
		next, _, err := p.app.getRun(ctx, p.c, run.ID)
		if err != nil {
			return run, false, err
		}
		run = next
		if run.State != "running" || settled {
			continue
		}
		if running.IsZero() {
			running = time.Now()
		}
		if time.Since(running) >= preflightSettle {
			settled = true
			stopRun(`{}`)
		}
	}
	return run, true, nil
}

// agentFailure finds each agent that answered a command with a failure in the
// reason of a run.
var agentFailure = regexp.MustCompile(`(?:agent ([A-Za-z0-9_.-]+): )+command failed with [A-Z0-9_]+: `)

// judge fills the findings from an ended run.
func (p *preflight) judge(ctx context.Context, run Run) error {
	switch {
	case run.State == "aborted":
		p.setup("stopped", "The preflight run was stopped: "+run.Reason+"\nRun preflight again.")
		return nil
	case run.State == "failed" && agentFailure.MatchString(run.Reason):
		// A run on two agents that fails at its start is degraded too, so the
		// answer of the agent goes first.
		p.failed(run.Reason)
		return nil
	case run.Degraded:
		p.degraded(run.Reason)
		return nil
	case run.State == "failed":
		p.failed(run.Reason)
		return nil
	}
	var rep struct {
		Run struct {
			Agents  []reportAgent     `json:"agents"`
			Modules map[string]string `json:"module_versions"`
			Verdict struct {
				Criteria []struct {
					Observed *float64          `json:"observed"`
					Where    map[string]string `json:"where"`
				} `json:"criteria"`
			} `json:"verdict"`
		} `json:"run"`
		Scenarios []struct {
			Application string `json:"application"`
			Scenario    string `json:"scenario"`
			Attempted   uint64 `json:"sessions_attempted"`
			Succeeded   uint64 `json:"sessions_succeeded"`
			Failed      uint64 `json:"sessions_failed"`
			Received    uint64 `json:"bytes_rx"`
		} `json:"scenarios"`
	}
	if _, err := p.c.fetchJSON(ctx, request{method: http.MethodGet, path: "/runs/" + run.ID + "/report", query: url.Values{"format": {"json"}}}, &rep); err != nil {
		return err
	}
	// The report counts the client side. The servers are counted by the
	// metric view, when an agent of the run serves (app_sim).
	_, served := run.Summary["server_sessions_arrived"]
	server := map[string]MetricSample{}
	if served {
		var set struct {
			Samples []MetricSample `json:"samples"`
		}
		q := url.Values{"view": {"scenario"}, "side": {"server"}}
		if _, err := p.c.fetchJSON(ctx, request{method: http.MethodGet, path: "/runs/" + run.ID + "/metrics", query: q}, &set); err != nil {
			return err
		}
		for _, s := range set.Samples {
			server[s.Key] = s // in time order, so the last one stays
		}
	}
	local := p.onOneComputer(rep.Run.Agents)
	var seen []string
	for _, entry := range p.test.Profile.Mix {
		// The counts are per scenario, so two entries with one scenario
		// share a finding.
		if slices.Contains(seen, entry.Scenario) {
			continue
		}
		seen = append(seen, entry.Scenario)
		is := func(application, scenario string) bool {
			return entry.Scenario == application+"/"+scenario || entry.Scenario == scenario
		}
		n := entryCounts{reasons: map[string]uint64{}}
		application := ""
		for _, s := range rep.Scenarios {
			if is(s.Application, s.Scenario) {
				application = s.Application
				n.Started += s.Attempted
				n.Succeeded += s.Succeeded
				n.failed += s.Failed
				n.received += s.Received
			}
		}
		for key, s := range server {
			if app, name, ok := strings.Cut(key, "/"); ok && is(app, name) {
				n.Arrived += uint64(s.Values["sessions.attempted"])
				n.Finished += uint64(s.Values["sessions.succeeded"])
				bytes, known := s.Values["bytes.rx"]
				n.serverReceived += uint64(bytes)
				n.noServerBytes = n.noServerBytes || !known
			}
		}
		for _, c := range rep.Run.Verdict.Criteria {
			if c.Observed != nil && is(firstNonEmpty(c.Where["application"], application), c.Where["scenario"]) {
				n.reasons[c.Where["reason"]] += uint64(*c.Observed)
			}
		}
		p.entry(ctx, entry.Scenario, entry.ClientPool, n, served, local, application, rep.Run.Modules, rep.Run.Agents)
	}
	if local != "" {
		p.ans.OneComputer = fmt.Sprintf("Clients and servers are on one computer (agent %s): the traffic stays on one computer.", local)
	}
	return nil
}

// reportAgent is one entry of run.agents.
type reportAgent struct {
	Version string `json:"agent_version"`
	Agent   string `json:"agent"`
	Role    string `json:"role"`
	Backend string `json:"backend"`
	// Failures says what the first failed sessions saw (REST 0.22.0).
	Failures []failureSample `json:"failure_samples"`
}

// onOneComputer returns the agent of a run that no device is in the path of,
// or "": one agent runs both sides, and either on the kernel backend, where
// its own addresses never leave the computer, or with every port on one
// interface. One agent with AF_XDP on two interfaces can have a device between
// them.
func (p *preflight) onOneComputer(agents []reportAgent) string {
	if len(agents) != 1 || agents[0].Role != "both" {
		return ""
	}
	var interfaces []string
	for _, port := range p.test.Network.Ports {
		_, name, ok := strings.Cut(port.Location, "/")
		if !ok {
			name = port.Location
		}
		interfaces = append(interfaces, name)
	}
	slices.Sort(interfaces)
	if agents[0].Backend != "kernel" && len(slices.Compact(interfaces)) > 1 {
		return ""
	}
	return agents[0].Agent
}

// tcpOnly reports whether every protocol of the module runs on TCP. A module
// that cannot be read, or that has UDP too, says nothing about a scenario.
func (p *preflight) tcpOnly(ctx context.Context, application string, versions map[string]string) bool {
	version := versions[application]
	if !idPattern.MatchString(application) || version == "" {
		return false
	}
	var manifest struct {
		Provides []struct {
			Transport string `json:"transport"`
		} `json:"provides"`
	}
	path := "/modules/" + application + "/" + url.PathEscape(version)
	if _, err := p.c.fetchJSON(ctx, request{method: http.MethodGet, path: path}, &manifest); err != nil {
		return false
	}
	for _, protocol := range manifest.Provides {
		if protocol.Transport != "tcp" {
			return false
		}
	}
	return len(manifest.Provides) > 0
}

// entry adds the finding of one scenario of the mix. local names the agent of
// a run on one computer.
func (p *preflight) entry(ctx context.Context, name, clientPool string, n entryCounts, served bool, local, application string, versions map[string]string, agents []reportAgent) {
	f := preflightFinding{Entry: name, ExitCode: preflightBlocked, Started: &n.Started, Succeeded: &n.Succeeded}
	if served {
		f.Arrived, f.Finished = &n.Arrived, &n.Finished
	}
	kind := arrivalAll
	if served {
		kind = n.arrival()
	}
	switch {
	case n.Started == 0:
		f.Finding, f.ExitCode = "not_started", preflightSetup
		f.Text = "No session started, so nothing was tested. Run preflight again, and look at the log of the agent if this stays."
	case n.Succeeded >= n.Started && kind != arrivalNothing:
		f.Finding, f.ExitCode = "ok", preflightOK
		f.Text = fmt.Sprintf("All %d sessions arrived and came back.", n.Started)
	case kind != arrivalNothing && n.stillRunning(served):
		f.Finding, f.ExitCode = "still_running", preflightOK
		f.Text = fmt.Sprintf("Traffic passes in both directions. %d of %d sessions had not ended when preflight stopped: "+
			"this scenario takes longer than preflight waits, so their end was not checked.", n.Started-n.Succeeded, n.Started)
		if n.noServerBytes {
			f.Text += "\nThe controller gives no byte count of the servers, so only the bytes of the clients were checked."
		}
	case local != "":
		f.Finding, f.ExitCode, f.Agent = "local_failure", preflightSetup, local
		failed := n.Started - min(n.Succeeded, n.Started)
		if failed == 0 {
			failed = n.Started
		}
		f.Reason = n.topReason()
		f.Text = fmt.Sprintf("%d of %d sessions failed on this computer, without a device in the path. Most frequent reason: %s."+
			"\nLook at the module and its port, and at the log of agent %s.", failed, n.Started, firstNonEmpty(f.Reason, "none reported"), local)
	case kind == arrivalNothing:
		f.Finding = kind
		f.Text = "Blocked. " + n.sentence() + " If a rule of the device under test blocks this traffic, this is the wanted result.\n" +
			"A connection also counts only when the first answer gets back, so check the way back too."
		p.wayBack(&f, clientPool, agents)
	case kind == arrivalNoData:
		f.Finding = kind
		f.Text = "Blocked. " + n.sentence() + "\n"
		// A complete TCP handshake proves the way back.
		if p.tcpOnly(ctx, application, versions) {
			f.Text += "The device under test drops or changes the data after the handshake, on the way there or back."
			break
		}
		f.Text += "The device under test drops or changes the data, on the way there or back.\n" +
			"For UDP, the servers' computer can also have no route back to the clients."
		p.wayBack(&f, clientPool, agents)
	case kind == arrivalNoAnswers:
		f.Finding = kind
		f.Text = "Blocked. Requests arrive and answers do not come back. " + n.sentence() + "\n" +
			"The device under test drops the answers, or the servers' computer has no route back to the clients."
		p.wayBack(&f, clientPool, agents)
	case kind == arrivalPartly:
		f.Finding = kind
		f.Text = "Blocked in part. " + n.sentence() + " Look at the rules and the limits of the device under test."
	case !served && n.Succeeded == 0:
		f.Finding = "no_answers"
		f.Text = fmt.Sprintf("Blocked. None of %d sessions got its answer from the servers. The device under test drops the traffic, or a server or a route is missing.", n.Started)
	default:
		f.Finding = "some_fail"
		f.Text = fmt.Sprintf("Blocked in part. %d of %d sessions did not succeed. Look at the rules of the device under test, and at the scenario.", n.Started-n.Succeeded, n.Started)
	}
	if f.Reason == "" && f.ExitCode == preflightBlocked {
		f.Reason = n.topReason()
	}
	if f.Reason != "" {
		f.First = firstFailure(agents, name, f.Reason)
	}
	if f.First != "" {
		f.Text += "\nThe first failure on the clients: " + f.First
	}
	p.ans.Findings = append(p.ans.Findings, f)
}

// firstFailure says where the first client session of a scenario failed for
// reason and what it saw, or nothing for agents and controllers that do not
// tell (REST 0.22.0).
func firstFailure(agents []reportAgent, scenario, reason string) string {
	var best failureSample
	for _, a := range agents {
		for _, f := range a.Failures {
			if f.Scenario == scenario && f.Side == "client" && f.Reason == reason && f.Count > best.Count {
				best = f
			}
		}
	}
	if best.Count == 0 {
		return ""
	}
	text := "flow " + best.Flow + ", " + best.Action
	if best.Detail != "" {
		text += ": " + best.Detail
	}
	return text
}

// wayBack adds the command that checks the route from the servers to the
// clients of the pool, and the computer to run it on.
func (p *preflight) wayBack(f *preflightFinding, clientPool string, agents []reportAgent) {
	address := "<a client address>"
	for _, pool := range p.test.Network.Pools {
		if pool.Role != "client" || (clientPool != "" && pool.Name != clientPool) {
			continue
		}
		if a := firstAddress(firstNonEmpty(pool.IPv4, pool.IPv6), pool.Gateway); a != "" {
			address = a
		}
		break
	}
	var servers []string
	for _, a := range agents {
		if a.Role == "servers" {
			servers = append(servers, a.Agent)
		}
	}
	if len(servers) == 0 {
		for _, a := range agents {
			if a.Role != "clients" {
				servers = append(servers, a.Agent)
			}
		}
	}
	f.Agent = firstNonEmpty(strings.Join(servers, ", "), p.test.serverAgents())
	f.Check = "ip route get " + address
	where := "on the servers' computer"
	if f.Agent != "" {
		where += " (agent " + f.Agent + ")"
	}
	f.Text += "\nCheck " + where + ": " + f.Check
}

// firstAddress is the first host address of a prefix that is not the gateway.
func firstAddress(prefix, gateway string) string {
	p, err := netip.ParsePrefix(prefix)
	if err != nil {
		return ""
	}
	a := p.Masked().Addr()
	if p.Bits() < a.BitLen()-1 {
		a = a.Next()
	}
	if a.String() == gateway {
		a = a.Next()
	}
	return a.String()
}

func (p *preflight) setup(finding, text string) {
	p.ans.Findings = append(p.ans.Findings, preflightFinding{Finding: finding, ExitCode: preflightSetup, Text: text})
}

// failed words a run that failed: the answer of each agent as it is, with the
// name of the computer on which its commands run.
func (p *preflight) failed(reason string) {
	at := agentFailure.FindAllStringSubmatchIndex(reason, -1)
	for i, m := range at {
		end := len(reason)
		if i+1 < len(at) {
			end = at[i+1][0]
		}
		id := reason[m[2]:m[3]]
		message := strings.TrimSpace(reason[m[1]:end])
		p.ans.Findings = append(p.ans.Findings, preflightFinding{
			Finding: "agent_setup", ExitCode: preflightSetup, Agent: id,
			Text: "On the computer of agent " + id + ":\n" + message,
		})
	}
	if len(at) == 0 {
		p.setup("run_failed", "The preflight run failed: "+reason+"\nLook at the log of each agent.")
	}
}

// degraded words a run of which an agent failed after its start. The API does
// not give the cause, so the finding names the usual one.
func (p *preflight) degraded(reason string) {
	text := "An agent stopped working during the preflight run, so the counts say nothing."
	if reason != "" {
		text += " The run says: " + reason + "."
	}
	servers := p.test.serverAgents()
	on := "on the servers' computer"
	if servers != "" {
		on += " (agent " + servers + ")"
	}
	p.ans.Findings = append(p.ans.Findings, preflightFinding{
		Finding: "agent_failed", ExitCode: preflightSetup, Agent: servers, Check: "ss -lntup",
		Text: text + "\nA common cause is a port of the servers that another program holds. Check " + on + ": ss -lntup" +
			"\nThe log of the agent names the cause.",
	})
}

// serverAgents returns the agents that the ports of the server pools name.
func (t *testDoc) serverAgents() string {
	var ids []string
	for _, pool := range t.Network.Pools {
		for _, port := range t.Network.Ports {
			id, _, ok := strings.Cut(port.Location, "/")
			if ok && id != "*" && pool.Role == "server" && port.Name == pool.Port {
				ids = append(ids, id)
			}
		}
	}
	slices.Sort(ids)
	return strings.Join(slices.Compact(ids), ", ")
}

// startPrefix is what the controller puts before the cause of a refused run,
// which says nothing to the person who runs preflight.
var startPrefix = regexp.MustCompile(`^(start run( of config)? [A-Za-z0-9_-]+: )?(invalid run request: )?(compile test "[^"]*": )?(invalid agent inventory: )?`)

// refused words a test or a run that the controller refuses.
func (p *preflight) refused(e *APIError) {
	cause := startPrefix.ReplaceAllString(firstNonEmpty(e.Detail, e.Title, statusText(e.Status)), "")
	for _, f := range e.Findings {
		cause += fmt.Sprintf("\n%s: %s", f.Path, f.Message)
	}
	finding, next := "refused", "Correct the test, then run preflight again."
	switch {
	case strings.Contains(cause, "clock offset"):
		finding, next = "clocks_apart", "" // the cause says what to do
	case strings.Contains(cause, "no agents for the run"):
		finding, next = "no_agent", "Name the agent of each port in the test (location: AGENT/INTERFACE), or pass --agent ID."
	case strings.Contains(cause, "agent offline"), strings.Contains(cause, "unknown agent"), strings.Contains(cause, "not in the inventory"):
		finding, next = "agent_missing", "Start the agent on that computer, or correct its name in the ports of the test."
	case strings.Contains(cause, "interface"):
		finding, next = "interface_missing", "Correct the interface in the ports of the test; ip link on that computer lists them."
	case strings.Contains(cause, "unknown scenario"), strings.Contains(cause, "unknown module"):
		finding, next = "module_missing", "Install the module, then run preflight again."
	case strings.Contains(cause, "agent busy"), strings.Contains(cause, "reserved by another"):
		finding, next = "agent_busy", "Wait for the other run to end (fps run list), then run preflight again."
	}
	if next != "" {
		cause += "\n" + next
	}
	p.setup(finding, "The controller refuses the test: "+cause)
}

// finish prints the findings and the last line, and returns the exit code.
func (p *preflight) finish() error {
	code := preflightOK
	for _, f := range p.ans.Findings {
		code = max(code, f.ExitCode)
	}
	p.ans.ExitCode, p.ans.Result = code, preflightResults[code]
	again := "fps preflight " + quoteArg(p.arg)
	switch code {
	case preflightOK:
		p.ans.Next = "fps run start " + p.ans.ConfigID
		for _, id := range p.agents {
			p.ans.Next += " --agent " + id
		}
		p.ans.Next += " --watch"
		p.ans.Summary = "All is well. Start the full run"
		var unseen []string
		for _, f := range p.ans.Findings {
			if f.Finding == "still_running" {
				unseen = append(unseen, f.Entry)
			}
		}
		if len(unseen) > 0 {
			p.ans.Summary = "Nothing was blocked, but the end of the sessions of " + strings.Join(unseen, ", ") + " was not seen. Start the full run"
		}
	case preflightBlocked:
		p.ans.Next = again
		p.ans.Summary = "Blocked. If that is not wanted, change the device or the route, then check again"
	default:
		p.ans.Next = again
		p.ans.Summary = "The setup is not ready. Do what the lines above say, then check again"
	}
	a := p.app
	if a.g.JSON {
		if err := printValue(a.env.Stdout, p.ans); err != nil {
			return err
		}
	} else {
		for _, f := range p.ans.Findings {
			if f.Entry != "" {
				a.printf("\n%s: %s\n", f.Entry, f.Text)
			} else {
				a.printf("\n%s\n", f.Text)
			}
		}
		if p.ans.OneComputer != "" {
			a.printf("\n%s\n", p.ans.OneComputer)
		}
		a.printf("\n%s: %s\n", p.ans.Summary, p.ans.Next)
	}
	if code == preflightOK {
		return nil
	}
	return exitStatus(code)
}

// quoteArg quotes a file name for a shell when it needs it.
func quoteArg(s string) string {
	if regexp.MustCompile(`^[A-Za-z0-9_./-]+$`).MatchString(s) {
		return s
	}
	return "'" + strings.ReplaceAll(s, "'", `'\''`) + "'"
}
