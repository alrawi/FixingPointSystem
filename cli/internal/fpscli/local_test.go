// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

package fpscli

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"
)

func TestCheckPlatform(t *testing.T) {
	for _, tc := range []struct {
		goos, goarch, release string
		ok                    bool
	}{
		{"linux", "amd64", "6.3.0", true},
		{"linux", "amd64", "6.8.0-45-generic\n", true},
		{"linux", "amd64", "7.0-rc1", true},
		{"linux", "amd64", "6.6.87.2-microsoft-standard-WSL2", true},
		{"linux", "amd64", "6.2.16", false},
		{"linux", "amd64", "5.15.0-1-generic", false},
		{"linux", "arm64", "6.8.0", false},
		{"darwin", "amd64", "23.0.0", false},
	} {
		err := checkPlatform(tc.goos, tc.goarch, tc.release)
		if (err == nil) != tc.ok {
			t.Errorf("checkPlatform(%s, %s, %q) = %v, want ok %v", tc.goos, tc.goarch, tc.release, err, tc.ok)
		}
	}
}

func TestUpRefusesRoot(t *testing.T) {
	var out, errb bytes.Buffer
	code := Execute(t.Context(), []string{"up"}, Env{
		Stdout: &out, Stderr: &errb, Geteuid: func() int { return 0 },
		Getenv: func(string) string { return "" },
	})
	if code != ExitFailed || !strings.Contains(errb.String(), "fps setup") {
		t.Errorf("exit %d, stderr %s", code, errb.String())
	}
}

func TestPackModuleLeavesBuildOutputOut(t *testing.T) {
	dir := t.TempDir()
	for _, f := range []string{"manifest.yaml", "native/src/lib.rs", "native/target/big", "tests/__pycache__/x.pyc"} {
		p := filepath.Join(dir, f)
		if err := os.MkdirAll(filepath.Dir(p), 0o700); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(p, []byte(f), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	data, err := packModule(dir)
	if err != nil {
		t.Fatal(err)
	}
	zr, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		t.Fatal(err)
	}
	var names []string
	for tr := tar.NewReader(zr); ; {
		h, err := tr.Next()
		if err == io.EOF {
			break
		}
		if err != nil {
			t.Fatal(err)
		}
		names = append(names, h.Name)
	}
	want := []string{"manifest.yaml", "native/", "native/src/", "native/src/lib.rs", "tests/"}
	if !slices.Equal(names, want) {
		t.Errorf("archive holds %v, want %v", names, want)
	}
}

func TestSumsStayInsideTheBundle(t *testing.T) {
	dir := t.TempDir()
	if err := os.WriteFile(filepath.Join(dir, sumsName), []byte("00  ../../etc/passwd\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := verifySums(dir); err == nil || !strings.Contains(err.Error(), "outside") {
		t.Errorf("verifySums = %v", err)
	}
}

func TestLongStateDirectoryGetsAShortSocket(t *testing.T) {
	d := localDirs{root: "/home/" + strings.Repeat("x", 120) + "/.local/state/fixingpoint"}
	p, err := adminSocket(d, os.Geteuid())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = os.Remove(filepath.Dir(p)) })
	if len(p) > 100 || checkPrivateDir(filepath.Dir(p)) != nil {
		t.Errorf("socket %q", p)
	}
}

func TestLastErrorLine(t *testing.T) {
	for log, want := range map[string]string{
		`{"level":"INFO","msg":"ok"}` + "\n":                                                        "",
		`{"level":"ERROR","msg":"controller failed","error":"bind: in use"}` + "\n":                 "controller failed: bind: in use",
		`{"level":"ERROR","fields":{"message":"session lost","error":"refused"}}` + "\nfps-agent\n": "session lost: refused",
		"fps-agent: error: kernel too old\n" + `{"level":"INFO","fields":{"message":"bye"}}` + "\n": "fps-agent: error: kernel too old",
	} {
		p := filepath.Join(t.TempDir(), "log")
		if err := os.WriteFile(p, []byte(log), 0o600); err != nil {
			t.Fatal(err)
		}
		if got := lastErrorLine(p); got != want {
			t.Errorf("lastErrorLine(%q) = %q, want %q", log, got, want)
		}
	}
}

// localHome is a home directory that holds a local install on the port of url,
// with no program running.
func localHome(t *testing.T, raw string) map[string]string {
	t.Helper()
	u, err := url.Parse(raw)
	if err != nil {
		t.Fatal(err)
	}
	port, err := strconv.Atoi(u.Port())
	if err != nil {
		t.Fatal(err)
	}
	home := t.TempDir()
	d := localDirs{root: filepath.Join(home, ".local", "state", "fixingpoint")}
	if err := os.MkdirAll(d.root, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := writeState(d, &localState{Port: port}); err != nil {
		t.Fatal(err)
	}
	if err := writePrivate(d.token(), []byte("local-token-0123456789012345678901\n")); err != nil {
		t.Fatal(err)
	}
	return map[string]string{"HOME": home}
}

// The token of the local install goes only to the controller that fps up
// started. Another program on its port never gets it.
func TestLocalTokenIsNotSentToOthers(t *testing.T) {
	other := newStub(t, func(w http.ResponseWriter, _ *http.Request) {
		problem(w, http.StatusUnauthorized, "no")
	})
	env := localHome(t, other.URL)

	res := cliEnv(t, env, "", "run", "list")
	if res.code != ExitNetwork || !strings.Contains(res.stderr, "./fps up") || len(other.reqs) != 0 {
		t.Errorf("without settings: exit %d, %d requests, stderr %s", res.code, len(other.reqs), res.stderr)
	}
	env["FPS_URL"] = other.URL
	cliEnv(t, env, "", "run", "list")
	if got := other.last().auth; got != "" {
		t.Errorf("with FPS_URL on the local port the client sent %q", got)
	}
	// A different controller never gets the token of the local install.
	far := newStub(t, func(w http.ResponseWriter, _ *http.Request) { writeJSON(w, 200, `{"items":[]}`) })
	env["FPS_URL"] = far.URL
	cliEnv(t, env, "", "run", "list")
	if got := far.last().auth; got != "" {
		t.Errorf("another controller got %q", got)
	}
}

func TestDefaultURLWithoutLocalInstall(t *testing.T) {
	a := &app{env: Env{Getenv: func(string) string { return "" }}}
	if err := a.resolveURL(); err != nil || a.g.URL != "https://localhost:8443" {
		t.Errorf("url %q, %v", a.g.URL, err)
	}
}

func TestSchemeMismatchNamesTheAddress(t *testing.T) {
	ok := http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { writeJSON(w, 200, `{"items":[]}`) })
	plain := httptest.NewServer(ok)
	defer plain.Close()
	secure := httptest.NewTLSServer(ok)
	defer secure.Close()
	for given, use := range map[string]string{
		strings.Replace(plain.URL, "http:", "https:", 1):  plain.URL,
		strings.Replace(secure.URL, "https:", "http:", 1): secure.URL,
	} {
		res := cli(t, given, "", "run", "list")
		if res.code != ExitNetwork || !strings.Contains(res.stderr, "use ") || !strings.Contains(res.stderr, use) {
			t.Errorf("%s: exit %d, stderr %s", given, res.code, res.stderr)
		}
	}
}

func TestServerThatIsNoController(t *testing.T) {
	for _, h := range []http.HandlerFunc{
		func(w http.ResponseWriter, _ *http.Request) {
			w.WriteHeader(http.StatusNotImplemented)
			_, _ = io.WriteString(w, "<!DOCTYPE HTML><p>Unsupported method</p>")
		},
		func(w http.ResponseWriter, _ *http.Request) { http.NotFound(w, nil) },
		func(w http.ResponseWriter, _ *http.Request) { _, _ = io.WriteString(w, "<html>a router</html>") },
	} {
		srv := newStub(t, h)
		res := cli(t, srv.URL, "", "run", "list")
		if res.code == ExitOK || !strings.Contains(res.stderr, "does not answer like a FixingPointSystem controller") ||
			strings.Contains(res.stderr, "DOCTYPE") || strings.Contains(res.stderr, "does not implement") {
			t.Errorf("exit %d, stderr %s", res.code, res.stderr)
		}
	}
}
