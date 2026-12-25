// SPDX-License-Identifier: GPL-3.0-only

package e2e

import (
	"encoding/json"
	"fmt"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

// TestModulePreflight runs fps preflight against the real controller and two
// real agents, with the clients on one and the servers on the other. The
// agents share this computer and reach each other over loopback. It carries the
// prefix of the job module-loop, the one that builds the agent of the checkout:
// the agent of release v1.0.0 cannot run a split test.
func TestModulePreflight(t *testing.T) {
	agent := agentBinary(t)
	if skipReason != "" {
		t.Skip(skipReason)
	}
	f := &fixture{dir: t.TempDir()}
	f.tokenFile = filepath.Join(f.dir, "run.token")
	f.history = filepath.Join(f.dir, "history.json")
	if err := os.WriteFile(f.tokenFile, []byte(runToken+"\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	cfg := filepath.Join(f.dir, "controller.yaml")
	// Two agents on a loaded runner may report clocks more than 10 ms apart.
	conf := fmt.Sprintf(`listen: 127.0.0.1:0
grpc_listen: 127.0.0.1:0
insecure_plain_grpc: true
max_clock_offset: 500ms
data_dir: %s
tokens:
  - { name: admin, scope: admin, token: %s }
  - { name: ci, scope: run, token_file: %s }
`, filepath.Join(f.dir, "data"), adminToken, f.tokenFile)
	if err := os.WriteFile(cfg, []byte(conf), 0o600); err != nil {
		t.Fatal(err)
	}
	f.ctl = start(t, bins.controller, "-config", cfg)
	f.url = "http://" + waitFor(t, "controller listening record", func() string { return logAddr(f.ctl.stderr, "controller listening") })
	grpc := waitFor(t, "agent service listening record", func() string { return logAddr(f.ctl.stderr, "agent service listening") })

	source := filepath.Join(examplesDir, "modules", "http1")
	f.rest(t, http.MethodPost, "/v1/modules", "application/gzip", moduleArchive(t, source), http.StatusCreated)
	modules := filepath.Join(f.dir, "modules")
	if err := os.CopyFS(filepath.Join(modules, "http1"), os.DirFS(source)); err != nil {
		t.Fatal(err)
	}
	// A first party scenario that takes minutes at its defaults.
	ntp := filepath.Join("..", "..", "modules", "ntp")
	f.rest(t, http.MethodPost, "/v1/modules", "application/gzip", moduleArchive(t, ntp), http.StatusCreated)
	if err := os.CopyFS(filepath.Join(modules, "ntp"), os.DirFS(ntp)); err != nil {
		t.Fatal(err)
	}
	var agents []*process
	for _, id := range []string{"a1", "b1"} {
		f.rest(t, http.MethodPost, "/v1/agents", "application/json", []byte(`{"id":"`+id+`"}`), http.StatusCreated)
		agents = append(agents, start(t, agent, "connect", "--controller", "http://"+grpc, "--agent-id", id, "--modules", modules, "--backend", "kernel"))
	}
	t.Cleanup(func() {
		if t.Failed() {
			t.Logf("controller:\n%s\na1:\n%s\nb1:\n%s", f.ctl.stderr.String(), agents[0].stderr.String(), agents[1].stderr.String())
		}
	})
	// Loopback traffic ignores the interface of a port, but the test must
	// name one that the agent reports.
	iface := waitFor(t, "two online agents with their interfaces", func() string {
		var list []struct {
			State string `json:"state"`
			Ports []struct {
				Name string `json:"name"`
			} `json:"ports"`
		}
		f.getJSON(t, "/v1/agents", &list)
		ready, name := 0, ""
		for _, a := range list {
			if a.State == "online" && len(a.Ports) > 0 {
				ready++
				name = a.Ports[0].Name
			}
		}
		if ready == 2 {
			return name
		}
		return ""
	})

	listener, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	addr, ok := listener.Addr().(*net.TCPAddr)
	if !ok {
		t.Fatalf("listener address %v", listener.Addr())
	}
	port := addr.Port
	_ = listener.Close()
	write := func(name, client, server string) string {
		file := filepath.Join(f.dir, name+".yaml")
		test := fmt.Sprintf(`apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: %s }
topology: app_sim
network:
  ports:
    - { name: client0, location: %s/%s }
    - { name: server0, location: %s/%s }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: 127.93.0.0/24, count: 4 }
    - { name: servers, port: server0, role: server, ipv4: 127.94.0.0/24, count: 1 }
profile:
  basis: sessions
  mix:
    - { scenario: http1/web_get, weight: 1, params: { server_port: %d } }
load:
  objective: { type: sessions_per_second, value: 50 }
  phases:
    - { name: steady, duration_s: 3, shape: hold }
criteria:
  - { metric: sessions.failed_ratio, op: "==", value: 0 }
`, name, client, iface, server, iface, port)
		if err := os.WriteFile(file, []byte(test), 0o600); err != nil {
			t.Fatal(err)
		}
		return file
	}

	// Split: all arrives, and the printed command of the full run works.
	split := write("split", "a1", "b1")
	o := f.fps(t, "", "preflight", split, "--json").expect(t, "preflight of a split test", 0)
	var ans struct {
		Findings []struct {
			Finding  string `json:"finding"`
			Started  int    `json:"sessions_started"`
			Arrived  int    `json:"sessions_arrived"`
			Finished int    `json:"sessions_finished"`
		} `json:"findings"`
		Next        string `json:"next_command"`
		OneComputer string `json:"one_computer"`
	}
	if err := json.Unmarshal([]byte(o.stdout), &ans); err != nil {
		t.Fatalf("%v\n%s", err, o.stdout)
	}
	if len(ans.Findings) != 1 || ans.Findings[0].Finding != "ok" || ans.Findings[0].Started < 5 ||
		ans.Findings[0].Arrived != ans.Findings[0].Started || ans.Findings[0].Finished != ans.Findings[0].Started || ans.OneComputer != "" {
		t.Errorf("split: %s", o.stdout)
	}
	full := f.fps(t, "", strings.Fields(strings.TrimPrefix(ans.Next, "fps "))...).expect(t, "the printed command", 0)
	report := f.fps(t, "", "report", strings.Fields(full.stdout)[2]).expect(t, "report", 0)
	contains(t, report, "a1  clients", "b1  servers", "sessions arrived")

	// Sessions that are still open when preflight stops the run are not a
	// blocked path.
	long := write("long", "a1", "b1")
	test, err := os.ReadFile(long) //nolint:gosec // G304: the test wrote it
	if err != nil {
		t.Fatal(err)
	}
	changed := strings.Replace(string(test), "http1/web_get", "ntp/poll_cycle", 1)
	if err := os.WriteFile(long, []byte(changed), 0o600); err != nil { //nolint:gosec // G703: a file of the temporary directory of the test
		t.Fatal(err)
	}
	o = f.fps(t, "", "preflight", long).expect(t, "preflight of a long scenario", 0)
	contains(t, o, "Traffic passes in both directions.", "had not ended", "Nothing was blocked, but the end of the sessions of ntp/poll_cycle was not seen.")

	// One computer.
	o = f.fps(t, "", "preflight", write("one", "a1", "a1")).expect(t, "preflight on one agent", 0)
	contains(t, o, "sessions arrived and came back", "(agent a1): the traffic stays on one computer.", "All is well.")

	// Another program holds the port of the servers.
	taken, err := net.Listen("tcp4", fmt.Sprintf("127.94.0.1:%d", port))
	if err != nil {
		t.Fatal(err)
	}
	o = f.fps(t, "", "preflight", split).expect(t, "preflight with a port in use", 2)
	// The API gives no cause for an agent that fails after the start, so the
	// finding names the computer and the command.
	contains(t, o, "stopped working during the preflight run", "(agent b1): ss -lntup", "The setup is not ready.")
	_ = taken.Close()

	// An agent that does not exist.
	o = f.fps(t, "", "preflight", write("missing", "a1", "c1")).expect(t, "preflight with a missing agent", 2)
	contains(t, o, "The controller refuses the test", "c1")
}

// getJSON reads an answer of the REST API with the admin token.
func (f *fixture) getJSON(t *testing.T, path string, into any) {
	t.Helper()
	req, err := http.NewRequestWithContext(t.Context(), http.MethodGet, f.url+path, nil)
	if err != nil {
		t.Fatal(err)
	}
	req.Header.Set("Authorization", "Bearer "+adminToken)
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = resp.Body.Close() }()
	if err := json.NewDecoder(resp.Body).Decode(into); err != nil {
		t.Fatalf("GET %s: %v", path, err)
	}
}
