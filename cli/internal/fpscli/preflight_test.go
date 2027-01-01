// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"testing"
	"time"
)

// pfStub is a controller that answers the calls of one preflight.
type pfStub struct {
	topology string
	// mix holds the scenarios of the test, by default http1/web_get.
	mix []string
	// counts holds, by scenario, the sessions started, succeeded, arrived,
	// and finished.
	counts map[string]sessionCounts
	agents string // run.agents as JSON
	// The end of the run, by default completed.
	state, reason string
	degraded      bool
	// refuse answers POST /v1/runs, and refuseUpload POST /v1/configs.
	refuse, refuseUpload int
	detail               string
	// reasons are the failures by reason, and received and serverReceived the
	// bytes of each side, which otherwise follow the succeeded sessions.
	reasons                  map[string]uint64
	received, serverReceived uint64
	// udp makes the module of the scenarios one with UDP.
	udp bool
}

func (s *pfStub) test() string {
	var mix []string
	for _, m := range s.scenarios() {
		mix = append(mix, fmt.Sprintf(`{"scenario":%q,"weight":7,"params":{"server_port":8081,"big":9007199254740993}}`, m))
	}
	return `{"apiVersion":"fixingpoint.dev/v1alpha1","kind":"Test","metadata":{"name":"fw"},"topology":"` + firstNonEmpty(s.topology, "app_sim") + `",
"network":{"ports":[{"name":"c0","location":"a1/eth1"},{"name":"s0","location":"b1/eth2"}],
"host_pools":[{"name":"clients","port":"c0","role":"client","ipv4":"198.18.1.0/24","count":4},{"name":"servers","port":"s0","role":"server","ipv4":"198.19.1.0/24","count":1}]},
"profile":{"basis":"bytes","mix":[` + strings.Join(mix, ",") + `]},
"load":{"objective":{"type":"throughput_bps","value":1e9},"phases":[{"name":"up","duration_s":60,"shape":"linear"}]},
"timeline":{"seed":7,"warmup_s":10},"criteria":[{"metric":"sessions.failed_ratio","op":"==","value":0}]}`
}

func (s *pfStub) scenarios() []string {
	if len(s.mix) == 0 {
		return []string{"http1/web_get"}
	}
	return s.mix
}

func (s *pfStub) handle(w http.ResponseWriter, r *http.Request) {
	served := s.topology != "client_sim"
	state := firstNonEmpty(s.state, "completed")
	agents := firstNonEmpty(s.agents, `[{"agent":"a1","role":"clients"},{"agent":"b1","role":"servers"}]`)
	var total sessionCounts
	var rows, samples []string
	for name, n := range s.counts {
		app, sc, _ := strings.Cut(name, "/")
		total.Arrived += n.Arrived
		total.Finished += n.Finished
		rows = append(rows, fmt.Sprintf(`{"application":%q,"scenario":%q,"sessions_attempted":%d,"sessions_succeeded":%d,"sessions_failed":%d,"bytes_rx":%d}`,
			app, sc, n.Started, n.Succeeded, n.Started-n.Succeeded, max(s.received, n.Succeeded)))
		// An earlier sample of the same key, which the last one replaces.
		samples = append(samples,
			fmt.Sprintf(`{"key":%q,"values":{"sessions.attempted":0}}`, name),
			fmt.Sprintf(`{"key":%q,"values":{"sessions.attempted":%d,"sessions.succeeded":%d,"bytes.rx":%d}}`, name, n.Arrived, n.Finished, max(s.serverReceived, n.Finished)))
	}
	summary := "{}"
	if served {
		summary = fmt.Sprintf(`{"server_sessions_arrived":%d,"server_sessions_finished":%d}`, total.Arrived, total.Finished)
	}
	var criteria []string
	for name := range s.counts {
		app, sc, _ := strings.Cut(name, "/")
		for reason, n := range s.reasons {
			criteria = append(criteria, fmt.Sprintf(`{"observed":%d,"where":{"application":%q,"scenario":%q,"side":"client","reason":%q}}`, n, app, sc, reason))
		}
	}
	run := fmt.Sprintf(`{"id":"run_1","config_id":"cfg_copy","state":%q,"reason":%q,"degraded":%t,"summary":%s,"agents":%s,"module_versions":{"http1":"0.1.0"},"verdict":{"criteria":[%s]}}`,
		state, s.reason, s.degraded, summary, agents, strings.Join(criteria, ","))
	switch {
	case r.URL.Path == "/v1/modules/http1/0.1.0":
		transport := "tcp"
		if s.udp {
			transport = "udp"
		}
		writeJSON(w, 200, `{"provides":[{"transport":"`+transport+`"}]}`)
	case r.Method == http.MethodPost && r.URL.Path == "/v1/configs":
		if s.refuseUpload != 0 {
			problem(w, s.refuseUpload, s.detail, Finding{Severity: "error", Path: "load", Message: "is required"})
			return
		}
		writeJSON(w, 201, `{"id":"cfg_up","name":"fw"}`)
	case r.URL.Path == "/v1/configs/cfg_up" || r.URL.Path == "/v1/configs/cfg_1":
		writeJSON(w, 200, s.test())
	case r.Method == http.MethodPost && r.URL.Path == "/v1/runs":
		if s.refuse != 0 {
			problem(w, s.refuse, s.detail)
			return
		}
		writeJSON(w, 202, `{"id":"run_1","config_id":"cfg_copy","state":"pending"}`)
	case r.URL.Path == "/v1/runs/run_1":
		writeJSON(w, 200, run)
	case r.URL.Path == "/v1/runs/run_1:stop":
		writeJSON(w, 202, run)
	case r.URL.Path == "/v1/runs/run_1/report":
		writeJSON(w, 200, `{"run":`+run+`,"realism":[],"scenarios":[`+strings.Join(rows, ",")+`]}`)
	case r.URL.Path == "/v1/runs/run_1/metrics" && r.URL.Query().Get("side") == "server":
		writeJSON(w, 200, `{"view":"scenario","samples":[`+strings.Join(samples, ",")+`]}`)
	default:
		problem(w, 404, "no such path")
	}
}

func fastPreflight(t *testing.T) {
	t.Helper()
	wait, poll, settle := preflightWait, preflightPoll, preflightSettle
	preflightPoll = time.Millisecond
	t.Cleanup(func() { preflightWait, preflightPoll, preflightSettle = wait, poll, settle })
}

func one(started, succeeded, arrived, finished uint64) map[string]sessionCounts {
	return map[string]sessionCounts{"http1/web_get": {Started: started, Succeeded: succeeded, Arrived: arrived, Finished: finished}}
}

const (
	lastOK      = "All is well. Start the full run: fps run start cfg_1 --agent a1 --agent b1 --watch\n"
	lastBlocked = "Blocked. If that is not wanted, change the device or the route, then check again: fps preflight cfg_1\n"
	lastSetup   = "The setup is not ready. Do what the lines above say, then check again: fps preflight cfg_1\n"
	check       = "Check on the servers' computer (agent b1): ip route get 198.18.1.1"
)

func TestPreflightFindings(t *testing.T) {
	fastPreflight(t)
	hostCheck := "no route to host pool servers (198.19.1.0/24) on another agent, which port c0 on eth1 has to reach\nrun: sudo ip route add 198.19.1.0/24 via <address of the device under test> dev eth1"
	for _, tc := range []struct {
		name    string
		stub    pfStub
		code    int
		finding string
		want    []string
	}{
		{"all right", pfStub{counts: one(20, 20, 20, 20)}, 0, "ok",
			[]string{"http1/web_get: All 20 sessions arrived and came back.", lastOK}},
		{"nothing arrives", pfStub{counts: one(20, 0, 0, 0)}, 1, "nothing_arrives",
			[]string{"Blocked. None of 20 sessions arrived at the servers: the traffic is dropped on the way, or there is no route. If a rule of the device under test blocks this traffic, this is the wanted result.", check, lastBlocked}},
		{"data dropped, TCP", pfStub{counts: one(20, 0, 20, 0)}, 1, "data_dropped",
			[]string{"Blocked. 20 of 20 sessions arrived at the servers and none finished there: the handshake passed and the data was dropped.\nThe device under test drops or changes the data after the handshake, on the way there or back.\n\n", lastBlocked}},
		{"data dropped, UDP", pfStub{udp: true, counts: one(20, 0, 20, 0)}, 1, "data_dropped",
			[]string{"20 of 20 sessions arrived", "For UDP, the servers' computer can also have no route back to the clients.\n" + check, lastBlocked}},
		{"still running", pfStub{counts: one(20, 3, 20, 3), reasons: map[string]uint64{"aborted": 17}, received: 900, serverReceived: 900}, 0, "still_running",
			[]string{"Traffic passes in both directions. 17 of 20 sessions had not ended when preflight stopped",
				"Nothing was blocked, but the end of the sessions of http1/web_get was not seen. Start the full run: fps run start cfg_1"}},
		{"cut without a byte at the clients", pfStub{counts: one(20, 0, 20, 0), reasons: map[string]uint64{"aborted": 20}, serverReceived: 900}, 1, "data_dropped",
			[]string{"Blocked.", lastBlocked}},
		{"cut without a byte at the servers", pfStub{counts: one(20, 0, 20, 0), reasons: map[string]uint64{"aborted": 20}, received: 900}, 1, "data_dropped",
			[]string{"Blocked.", lastBlocked}},
		{"timed out and cut", pfStub{counts: one(20, 3, 20, 3), reasons: map[string]uint64{"aborted": 16, "expect_timeout": 1}, received: 900, serverReceived: 900}, 1, "some_fail",
			[]string{"Blocked in part.", lastBlocked}},
		{"one computer", pfStub{agents: `[{"agent":"a1","role":"both","backend":"kernel"}]`, counts: one(20, 15, 20, 15), reasons: map[string]uint64{"expect_timeout": 4, "aborted": 1}}, 2, "local_failure",
			[]string{"5 of 20 sessions failed on this computer, without a device in the path. Most frequent reason: expect_timeout.", "(agent a1): the traffic stays on one computer.", lastSetup}},
		{"one computer, nothing", pfStub{agents: `[{"agent":"a1","role":"both","backend":"kernel"}]`, counts: one(20, 0, 0, 0)}, 2, "local_failure",
			[]string{"20 of 20 sessions failed on this computer", "Most frequent reason: none reported.", lastSetup}},
		{"one agent with a device between its interfaces", pfStub{agents: `[{"agent":"a1","role":"both","backend":"af_xdp"}]`, counts: one(20, 0, 0, 0)}, 1, "nothing_arrives",
			[]string{"Blocked.", lastBlocked}},
		{"no answers", pfStub{counts: one(20, 0, 20, 20)}, 1, "no_answers",
			[]string{"Blocked. Requests arrive and answers do not come back. 20 sessions finished on the servers and failed on the clients", "drops the answers, or the servers' computer has no route back", check, lastBlocked}},
		{"part arrives", pfStub{counts: one(20, 15, 15, 15)}, 1, "partly_arrives",
			[]string{"Blocked in part. 5 of 20 sessions did not arrive at the servers.", lastBlocked}},
		{"some fail", pfStub{counts: one(20, 18, 20, 18)}, 1, "some_fail",
			[]string{"Blocked in part. 2 of 20 sessions did not succeed.", lastBlocked}},
		{"the page of a firewall", pfStub{counts: one(20, 0, 20, 20), reasons: map[string]uint64{"pattern_mismatch": 20}, agents: `[
			{"agent":"a1","role":"clients","failure_samples":[
				{"scenario":"http1/web_get","flow":"page","side":"client","action":"action 2: expect","reason":"expect_timeout","detail":"other","count":30},
				{"scenario":"http1/web_get","flow":"page","side":"client","action":"action 4: assert","reason":"pattern_mismatch","detail":"the value is 403","count":20}]},
			{"agent":"b1","role":"servers"}]`}, 1, "no_answers",
			[]string{"\nThe first failure on the clients: flow page, action 4: assert: the value is 403\n", lastBlocked}},
		{"not started", pfStub{counts: one(0, 0, 0, 0)}, 2, "not_started",
			[]string{"No session started, so nothing was tested.", lastSetup}},
		{"real servers answer", pfStub{topology: "client_sim", counts: one(20, 20, 0, 0)}, 0, "ok", []string{lastOK}},
		{"real servers silent", pfStub{topology: "client_sim", counts: one(20, 0, 0, 0)}, 1, "no_answers",
			[]string{"None of 20 sessions got its answer", lastBlocked}},
		{"real clients", pfStub{topology: "server_sim"}, 2, "unsupported",
			[]string{"A server_sim test has real clients", lastSetup}},
		{"host check", pfStub{state: "failed", reason: "prepare: agent a1: agent a1: command failed with ERROR_CODE_FAILED_PRECONDITION: " + hostCheck}, 2, "agent_setup",
			[]string{"On the computer of agent a1:\n" + hostCheck + "\n", lastSetup}},
		{"host check on two agents", pfStub{state: "failed", degraded: true, reason: "start: start run run_1: agent a1: agent a1: command failed with ERROR_CODE_FAILED_PRECONDITION: " + hostCheck}, 2, "agent_setup",
			[]string{"On the computer of agent a1:\n" + hostCheck + "\n", lastSetup}},
		{"port in use", pfStub{state: "failed", reason: "start: agent b1: agent b1: command failed with ERROR_CODE_INTERNAL: runtime: listen on 198.19.1.1:80: Address already in use (os error 98)"}, 2, "agent_setup",
			[]string{"On the computer of agent b1:\nruntime: listen on 198.19.1.1:80: Address already in use", lastSetup}},
		{"run failed otherwise", pfStub{state: "failed", reason: "every agent failed"}, 2, "run_failed",
			[]string{"The preflight run failed: every agent failed", lastSetup}},
		{"agent failed", pfStub{degraded: true, state: "failed", reason: "every agent failed"}, 2, "agent_failed",
			[]string{"An agent stopped working during the preflight run", "(agent b1): ss -lntup", lastSetup}},
		{"stopped", pfStub{state: "aborted", reason: "stopped by request"}, 2, "stopped",
			[]string{"was stopped: stopped by request", lastSetup}},
		{"clocks", pfStub{refuse: 409, detail: "start run run_1: agent clock offset above the limit (limit 10ms): b1 50ms; synchronize the clocks"}, 2, "clocks_apart",
			[]string{"The controller refuses the test: agent clock offset above the limit (limit 10ms): b1 50ms", lastSetup}},
		{"agent offline", pfStub{refuse: 409, detail: "start run run_1: agent offline: b1"}, 2, "agent_missing",
			[]string{"agent offline: b1", "Start the agent", lastSetup}},
		{"agent busy", pfStub{refuse: 409, detail: "start run run_1: agent busy"}, 2, "agent_busy", []string{"fps run list", lastSetup}},
		{"no agent", pfStub{refuse: 409, detail: "start run run_1: no agents for the run"}, 2, "no_agent", []string{"pass --agent ID", lastSetup}},
		{"interface", pfStub{refuse: 422, detail: "start run run_1: invalid run request: compile test \"preflight-fw\": invalid agent inventory: agent a1 has no interface eth1 for port c0"}, 2, "interface_missing",
			[]string{"The controller refuses the test: agent a1 has no interface eth1", lastSetup}},
		{"module", pfStub{refuse: 422, detail: "start run run_1: profile.mix[0].scenario: unknown scenario http1/web_get"}, 2, "module_missing",
			[]string{"Install the module", lastSetup}},
		{"refused test", pfStub{refuse: 422, detail: "start run run_1: invalid test configuration: profile.mix: bad"}, 2, "refused",
			[]string{"invalid test configuration", lastSetup}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			srv := newStub(t, tc.stub.handle)
			res := cli(t, srv.URL, "", "preflight", "cfg_1")
			if res.code != tc.code {
				t.Fatalf("exit %d, want %d\n%s%s", res.code, tc.code, res.stdout, res.stderr)
			}
			for _, w := range tc.want {
				if !strings.Contains(res.stdout, w) {
					t.Errorf("no %q in\n%s", w, res.stdout)
				}
			}
			if strings.HasPrefix(tc.name, "one computer") && strings.Contains(res.stdout, "Blocked") {
				t.Errorf("nothing blocks a run on one computer:\n%s", res.stdout)
			}
			if tc.code == 1 && strings.Contains(strings.ToLower(res.stdout), "error") {
				t.Errorf("a blocked path is not an error:\n%s", res.stdout)
			}
			res = cli(t, srv.URL, "", "preflight", "cfg_1", "--json")
			var ans preflightAnswer
			if err := json.Unmarshal([]byte(res.stdout), &ans); err != nil {
				t.Fatalf("--json: %v\n%s", err, res.stdout)
			}
			if res.code != tc.code || ans.ExitCode != tc.code || len(ans.Findings) != 1 || ans.Findings[0].Finding != tc.finding {
				t.Errorf("--json: exit %d, %+v", res.code, ans)
			}
		})
	}
}

func TestPreflightCopyAndCalls(t *testing.T) {
	fastPreflight(t)
	s := &pfStub{
		mix: []string{"http1/web_get", "dns/lookup_a"},
		counts: map[string]sessionCounts{
			"http1/web_get": {Started: 20, Succeeded: 20, Arrived: 20, Finished: 20},
			"dns/lookup_a":  {Started: 19},
		},
	}
	srv := newStub(t, s.handle)
	file := filepath.Join(t.TempDir(), "my test.yaml")
	if err := os.WriteFile(file, []byte("kind: Test\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	res := cli(t, srv.URL, "", "preflight", file)
	// One entry blocked and one right: the whole is blocked, and each has its
	// own line.
	if res.code != 1 || !strings.Contains(res.stdout, "http1/web_get: All 20") || !strings.Contains(res.stdout, "dns/lookup_a: Blocked.") ||
		!strings.Contains(res.stdout, "check again: fps preflight '"+file+"'") {
		t.Fatalf("exit %d\n%s%s", res.code, res.stdout, res.stderr)
	}
	var posted []string
	var start string
	for _, r := range srv.reqs {
		switch {
		case r.method == http.MethodPost && r.path == "/v1/configs":
			posted = append(posted, r.body)
		case r.method == http.MethodPost && r.path == "/v1/runs":
			start = r.body
		}
	}
	if len(posted) != 2 || posted[0] != "kind: Test\n" {
		t.Fatalf("uploads %q", posted)
	}
	for _, w := range []string{
		`"name":"preflight-fw"`, `"basis":"sessions"`, `"weight":1`, `"big":9007199254740993`, `"server_port":8081`,
		`"objective":{"type":"sessions_per_second","value":8}`, `"phases":[{"duration_s":5,"name":"preflight","shape":"hold"}]`,
		`"timeline":{"seed":7}`, `"location":"a1/eth1"`, `"ipv4":"198.19.1.0/24"`,
	} {
		if !strings.Contains(posted[1], w) {
			t.Errorf("the copy has no %s:\n%s", w, posted[1])
		}
	}
	if strings.Contains(posted[1], "failed_ratio") || strings.Contains(posted[1], `"weight":7`) {
		t.Errorf("the copy keeps criteria or weights:\n%s", posted[1])
	}
	if want := `{"metric":"sessions.failed","op":"\u003e=","value":0,"where":{"application":"dns","reason":"aborted","scenario":"lookup_a","side":"client"}}`; !strings.Contains(posted[1], want) {
		t.Errorf("the copy has no %s", want)
	}
	if !strings.Contains(start, `"agents":["a1","b1"]`) {
		t.Errorf("start %s", start)
	}
}

func TestPreflightUploadRefusal(t *testing.T) {
	fastPreflight(t)
	bad := &pfStub{refuseUpload: 422, detail: "invalid test configuration"}
	res := cli(t, newStub(t, bad.handle).URL, "kind: Test\n", "preflight", "-")
	if res.code != 2 || !strings.Contains(res.stdout, "The controller refuses the test: invalid test configuration\nload: is required") {
		t.Errorf("exit %d\n%s%s", res.code, res.stdout, res.stderr)
	}
}

func TestPreflightOtherExitCodes(t *testing.T) {
	fastPreflight(t)
	for status, want := range map[int]int{401: ExitAuth, 403: ExitAuth, 404: ExitNotFound, 500: ExitAPI} {
		srv := newStub(t, func(w http.ResponseWriter, _ *http.Request) { problem(w, status, "no") })
		if res := cli(t, srv.URL, "", "preflight", "cfg_1", "--json"); res.code != want || res.stdout != "" {
			t.Errorf("%d: exit %d, %q", status, res.code, res.stdout)
		}
	}
	if res := cli(t, "http://127.0.0.1:1", "", "preflight", "cfg_1"); res.code != ExitNetwork {
		t.Errorf("unreachable: exit %d", res.code)
	}
	// A command line that cannot be read prints no document.
	for _, args := range [][]string{{"preflight"}, {"preflight", "no such.yaml"}, {"preflight", "cfg_1", "--agent", "a b"}} {
		res := cli(t, "http://127.0.0.1:1", "", append(args, "--json")...)
		if res.code != ExitUsage || res.stdout != "" || !strings.Contains(res.stderr, "fps help") {
			t.Errorf("%v: exit %d, %q %q", args, res.code, res.stdout, res.stderr)
		}
	}
	if res := cli(t, "http://127.0.0.1:1", "", "preflight", "-h"); res.code != 0 || !strings.Contains(res.stderr, "at most 90 seconds") {
		t.Errorf("help: exit %d, %s", res.code, res.stderr)
	}
}

func TestPreflightStopsARunThatDoesNotEnd(t *testing.T) {
	fastPreflight(t)
	preflightWait = 20 * time.Millisecond
	srv := newStub(t, (&pfStub{state: "running"}).handle)
	res := cli(t, srv.URL, "", "preflight", "cfg_1")
	if res.code != 2 || !strings.Contains(res.stdout, "did not end within 20ms, state running") {
		t.Fatalf("exit %d\n%s%s", res.code, res.stdout, res.stderr)
	}
	stopped := false
	for _, r := range srv.reqs {
		stopped = stopped || r.path == "/v1/runs/run_1:stop"
	}
	if !stopped {
		t.Error("the run was not stopped")
	}
}

func TestPreflightStopsLongSessions(t *testing.T) {
	fastPreflight(t)
	preflightSettle = 10 * time.Millisecond
	s := &pfStub{state: "running", counts: one(20, 0, 20, 0), reasons: map[string]uint64{"aborted": 20}, received: 9, serverReceived: 9}
	var mu sync.Mutex
	stopped := ""
	srv := newStub(t, func(w http.ResponseWriter, r *http.Request) {
		mu.Lock()
		defer mu.Unlock()
		if r.URL.Path == "/v1/runs/run_1:stop" {
			body, _ := io.ReadAll(r.Body)
			stopped, s.state = "stop "+string(body), "completed"
		}
		s.handle(w, r)
	})
	res := cli(t, srv.URL, "", "preflight", "cfg_1")
	if res.code != 0 || !strings.Contains(res.stdout, "20 of 20 sessions had not ended") || stopped == "" {
		t.Fatalf("exit %d, %q\n%s%s", res.code, stopped, res.stdout, res.stderr)
	}
	for _, r := range srv.reqs {
		if r.path == "/v1/runs/run_1:stop" && r.body != "{}" {
			t.Errorf("the run was aborted, not stopped: %q", r.body)
		}
	}
}

func TestReportSaysWhatArrived(t *testing.T) {
	run := `{"run":{"id":"r1","config_id":"c","state":"completed","agents":[{"agent":"a1","role":"clients"},{"agent":"b1","role":"servers"}],
"summary":{"sessions_attempted":20,"sessions_succeeded":0,"server_sessions_arrived":20,"server_sessions_finished":20}},"realism":[]}`
	srv := newStub(t, func(w http.ResponseWriter, _ *http.Request) { writeJSON(w, 200, run) })
	res := cli(t, srv.URL, "", "report", "r1")
	for _, w := range []string{"a1  clients", "b1  servers", "20 of 20 sessions arrived, 20 finished", "20 sessions finished on the servers and failed on the clients: the answers did not come back."} {
		if !strings.Contains(res.stdout, w) {
			t.Errorf("no %q in\n%s", w, res.stdout)
		}
	}
}
