// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"net"
	"net/http"
	"strings"
	"testing"
)

// Without an install and without FPS_URL, a refused connection says what to
// do (#943).
func TestNoControllerSaysWhatToDo(t *testing.T) {
	if c, err := net.Dial("tcp", "localhost:8443"); err == nil {
		_ = c.Close()
		t.Skip("something listens on port 8443 of this computer")
	}
	r := cliEnv(t, map[string]string{"HOME": t.TempDir()}, "", "run", "list")
	if r.code != ExitNetwork {
		t.Fatalf("exit %d, stderr %q", r.code, r.stderr)
	}
	for _, want := range []string{"No controller answers at https://localhost:8443", "./fps up", "--url", "FPS_URL"} {
		if !strings.Contains(r.stderr, want) {
			t.Errorf("stderr lacks %q: %s", want, r.stderr)
		}
	}
}

// agentsStub refuses a start without agents, as the controller does while no
// agent is reserved, and lists the given agents.
func agentsStub(t *testing.T, agents string) *stub {
	t.Helper()
	var s *stub
	s = newStub(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.URL.Path == "/v1/agents":
			writeJSON(w, 200, agents)
		case r.URL.Path == "/v1/runs" && strings.Contains(s.last().body, `"agents"`):
			writeJSON(w, 202, `{"id":"run_1","config_id":"cfg_1","state":"pending"}`)
		case r.URL.Path == "/v1/runs":
			problem(w, 409, "start run run_1: no agents for the run")
		default:
			problem(w, 404, "no")
		}
	})
	return s
}

func TestRunStartTakesTheOnlyOnlineAgent(t *testing.T) {
	srv := agentsStub(t, `[{"id":"local","state":"online"},{"id":"old","state":"offline"}]`)
	r := cli(t, srv.URL, "", "run", "start", "cfg_1")
	if r.code != ExitOK || r.stdout != "run_1\n" {
		t.Fatalf("exit %d, stdout %q, stderr %q", r.code, r.stdout, r.stderr)
	}
	if !strings.Contains(r.stderr, "no --agent given, using the only online agent: local") {
		t.Errorf("stderr: %s", r.stderr)
	}
	if got := srv.last().body; !strings.Contains(got, `"agents":["local"]`) {
		t.Errorf("second start body %s", got)
	}
}

func TestRunStartDoesNotChooseBetweenAgents(t *testing.T) {
	for _, tc := range []struct{ name, agents, want string }{
		{"two online", `[{"id":"a","state":"online"},{"id":"b","state":"online"}]`, "Add --agent ID. Connected agents: a, b"},
		{"one busy", `[{"id":"a","state":"online"},{"id":"b","state":"busy"}]`, "Add --agent ID. Connected agents: a, b"},
		{"only one, busy", `[{"id":"a","state":"busy"}]`, "Add --agent ID. Connected agents: a"},
		{"none", `[{"id":"a","state":"offline"}]`, "No agent is online. Start an agent, then try again."},
	} {
		t.Run(tc.name, func(t *testing.T) {
			srv := agentsStub(t, tc.agents)
			r := cli(t, srv.URL, "", "run", "start", "cfg_1")
			if r.code != ExitAPI || !strings.Contains(r.stderr, "no agents for the run") || !strings.Contains(r.stderr, tc.want) {
				t.Errorf("exit %d, stderr %q, want %q", r.code, r.stderr, tc.want)
			}
		})
	}
}

// `run show` names the version of the agent program and labels the other one
// as that of the engine API.
func TestRunShowTellsTheVersionsApart(t *testing.T) {
	srv := newStub(t, func(w http.ResponseWriter, _ *http.Request) {
		writeJSON(w, 200, `{"id":"r1","config_id":"c","state":"completed","engine_version":"0.2.0","agents":[{"agent":"local","agent_version":"1.1.0","backend":"kernel","ports":[]}]}`)
	})
	r := cli(t, srv.URL, "", "run", "show", "r1")
	out := strings.Join(strings.Fields(r.stdout), " ")
	for _, want := range []string{"Agent version: local 1.1.0", "Engine API version: 0.2.0"} {
		if !strings.Contains(out, want) {
			t.Errorf("stdout lacks %q: %s", want, r.stdout)
		}
	}
}
