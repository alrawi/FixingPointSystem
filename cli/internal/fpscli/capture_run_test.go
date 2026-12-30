// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const captureTest = `{"network":{"ports":[{"name":"client0"},{"name":"server0"}],"host_pools":[{"name":"c","port":"client0","role":"client"},{"name":"s","port":"server0","role":"server"}]}}`

// captureStub is a controller with one test and one run. The run runs at its
// second read and is over once the capture started, or at its third read.
type captureStub struct {
	*stub
	test    string
	verdict string
	files   string
	start   func(http.ResponseWriter)
	file    func(http.ResponseWriter)
}

func newCaptureStub(t *testing.T) *captureStub {
	s := &captureStub{test: captureTest, verdict: "true", files: `[{"agent":"a","note":"It ran until the test ended."}]`}
	s.start = func(w http.ResponseWriter) { writeJSON(w, 202, `{"id":"cap-1","port":"client0","state":"running"}`) }
	s.file = func(w http.ResponseWriter) { _, _ = w.Write([]byte("pcapng")) }
	reads, over := 0, false
	s.stub = newStub(t, func(w http.ResponseWriter, r *http.Request) {
		switch r.Method + " " + r.URL.Path {
		case "GET /v1/configs/c1":
			writeJSON(w, 200, s.test)
		case "POST /v1/runs":
			writeJSON(w, 202, `{"id":"r1","config_id":"c1","state":"pending"}`)
		case "GET /v1/runs/r1":
			switch reads++; {
			case over || reads > 2:
				writeJSON(w, 200, runBody("completed", s.verdict))
			case reads == 2:
				writeJSON(w, 200, `{"id":"r1","config_id":"c1","state":"running"}`)
			default:
				writeJSON(w, 200, `{"id":"r1","config_id":"c1","state":"preparing"}`)
			}
		case "POST /v1/runs/r1/captures":
			over = true
			s.start(w)
		case "GET /v1/runs/r1/captures/cap-1":
			s.file(w)
		case "GET /v1/runs/r1/captures":
			writeJSON(w, 200, `[{"id":"cap-0","files":[{"note":"another"}]},{"id":"cap-1","files":`+s.files+`}]`)
		default:
			problem(w, 404, r.Method+" "+r.URL.Path)
		}
	})
	return s
}

func (s *captureStub) sent(method, path string) (body string, n int) {
	s.mu.Lock()
	defer s.mu.Unlock()
	for _, r := range s.reqs {
		if r.method == method && r.path == path {
			body, n = r.body, n+1
		}
	}
	return body, n
}

func TestRunStartCapture(t *testing.T) {
	s := newCaptureStub(t)
	file := filepath.Join(t.TempDir(), "run.pcapng")
	if err := os.WriteFile(file, []byte("an older capture"), 0o600); err != nil {
		t.Fatal(err)
	}
	res := cli(t, s.URL, "", "run", "start", "c1", "--capture", file, "--capture-session-bytes", "4194304")
	if res.code != ExitOK || !strings.Contains(res.stdout, "started run r1") {
		t.Fatalf("exit %d, stdout %q, stderr %q", res.code, res.stdout, res.stderr)
	}
	if body, n := s.sent("POST", "/v1/runs/r1/captures"); n != 1 || body != `{"max_session_bytes":4194304,"port":"client0"}` {
		t.Errorf("%d captures started, the last with %s", n, body)
	}
	if data, err := os.ReadFile(file); err != nil || string(data) != "pcapng" { //nolint:gosec // G304: a file of the test
		t.Errorf("the file holds %q, %v", data, err)
	}
	if !strings.Contains(res.stderr, "wrote "+file+" (6 bytes)\nIt ran until the test ended.\n") || strings.Contains(res.stderr, "another") {
		t.Errorf("stderr %q", res.stderr)
	}
	if left, _ := filepath.Glob(filepath.Join(filepath.Dir(file), ".capture-*")); len(left) != 0 {
		t.Errorf("left behind: %v", left)
	}
}

// Each file of a capture on several agents has its sentence, also when the
// agent is too old to report what is missing.
func TestRunStartCaptureOnTwoAgents(t *testing.T) {
	s := newCaptureStub(t)
	s.files = `[{"agent":"a"},{"agent":"b","error":"no such port"}]`
	res := cli(t, s.URL, "", "run", "start", "c1", "--capture", filepath.Join(t.TempDir(), "f"))
	if res.code != ExitOK || !strings.Contains(res.stderr, "a: "+noCaptureNote+"\nb: not recorded: no such port\n") {
		t.Errorf("exit %d, stderr %q", res.code, res.stderr)
	}
}

// Nothing starts when the flags cannot work.
func TestRunStartCaptureRefusals(t *testing.T) {
	dir := t.TempDir()
	file := filepath.Join(dir, "f")
	twoClients := strings.Replace(captureTest, `"role":"server"`, `"role":"client"`, 1)
	for name, tc := range map[string]struct {
		test string
		args []string
		want string
	}{
		"no file":         {"", []string{"--capture-port", "80"}, "need --capture FILE"},
		"a directory":     {"", []string{"--capture", dir}, "is not a regular file"},
		"no directory":    {"", []string{"--capture", filepath.Join(dir, "no", "f")}, "cannot be written"},
		"too many bytes":  {"", []string{"--capture", file, "--capture-session-bytes", "33554433"}, "between 1 and 33554432"},
		"unknown port":    {"", []string{"--capture", file, "--capture-port", "eth9"}, "not a port of the test (client0, server0)"},
		"two client sets": {twoClients, []string{"--capture", file}, "2 ports with clients, name the one to record with --capture-port: client0, server0"},
	} {
		t.Run(name, func(t *testing.T) {
			s := newCaptureStub(t)
			if tc.test != "" {
				s.test = tc.test
			}
			res := cli(t, s.URL, "", append([]string{"run", "start", "c1"}, tc.args...)...)
			if res.code != ExitUsage || !strings.Contains(res.stderr, tc.want) {
				t.Errorf("exit %d, stderr %q", res.code, res.stderr)
			}
			if _, n := s.sent("POST", "/v1/runs"); n != 0 {
				t.Error("the run started")
			}
		})
	}
	for _, port := range []string{"server0", "80", "80,443", "8000-8999, 53"} {
		s := newCaptureStub(t)
		if res := cli(t, s.URL, "", "run", "start", "c1", "--capture", file, "--capture-port", port); res.code != ExitOK {
			t.Errorf("port %s: exit %d, stderr %q", port, res.code, res.stderr)
		}
		if body, _ := s.sent("POST", "/v1/runs/r1/captures"); body != `{"port":"`+port+`"}` {
			t.Errorf("port %s: sent %s", port, body)
		}
	}
}

// A capture that fails never hides how the run ended, and never passes as a
// success either.
func TestRunStartCaptureFailures(t *testing.T) {
	refuse := func(w http.ResponseWriter) { problem(w, 409, "no agent can capture") }
	cut := func(w http.ResponseWriter) {
		w.Header().Set("Content-Length", "100")
		_, _ = w.Write([]byte("half"))
	}
	for name, tc := range map[string]struct {
		verdict     string
		start, file func(http.ResponseWriter)
		code        int
		want        string
	}{
		"not started":                {"true", refuse, nil, ExitAPI, "the run goes on without it"},
		"not started, run failed":    {"false", refuse, nil, ExitFailed, "missed its criteria"},
		"download refused":           {"true", nil, refuse, ExitAPI, "was not written"},
		"download cut":               {"true", nil, cut, ExitNetwork, "was not written"},
		"download cut, run failed":   {"false", nil, cut, ExitFailed, "was not written"},
		"captured, the run did fail": {"false", nil, nil, ExitFailed, "wrote "},
	} {
		t.Run(name, func(t *testing.T) {
			s := newCaptureStub(t)
			s.verdict = tc.verdict
			if tc.start != nil {
				s.start = tc.start
			}
			if tc.file != nil {
				s.file = tc.file
			}
			file := filepath.Join(t.TempDir(), "f")
			res := cli(t, s.URL, "", "run", "start", "c1", "--capture", file)
			if res.code != tc.code || !strings.Contains(res.stderr, tc.want) {
				t.Errorf("exit %d, stderr %q", res.code, res.stderr)
			}
			left, _ := os.ReadDir(filepath.Dir(file))
			if wrote := strings.Contains(res.stderr, "wrote "); wrote != (len(left) == 1) {
				t.Errorf("wrote %v, and the directory holds %v", wrote, left)
			}
		})
	}
}
