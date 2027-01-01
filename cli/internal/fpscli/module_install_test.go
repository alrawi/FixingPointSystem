// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G304, G306: files of a temporary directory.
package fpscli

import (
	"encoding/json"
	"io"
	"io/fs"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"testing"
)

// moduleStub answers as the module registry of a controller does.
type moduleStub struct {
	*stub
	mu      sync.Mutex
	modules map[string]string // "name version" to tree digest
	index   string            // the index file of the registry, when it has one
	agents  string            // the answer of GET /v1/agents, "" for an error
	run     string            // the answer for the run of the module's test
}

func newModuleStub(t *testing.T) *moduleStub {
	t.Helper()
	m := &moduleStub{
		modules: map[string]string{},
		agents:  `[{"id":"far","state":"online","ports":[{"name":"eth0"}]},{"id":"local","state":"online","ports":[{"name":"eth0"},{"name":"lo"}]}]`,
	}
	m.stub = newStub(t, func(w http.ResponseWriter, r *http.Request) {
		switch {
		case r.Method == http.MethodGet && r.URL.Path == "/v1/agents":
			m.mu.Lock()
			defer m.mu.Unlock()
			if m.agents == "" {
				problem(w, http.StatusInternalServerError, "no list")
				return
			}
			writeJSON(w, 200, m.agents)
		case r.Method == http.MethodPost && r.URL.Path == "/v1/configs" && m.run != "":
			writeJSON(w, 201, `{"id":"cfg_1","name":"acme"}`)
		case r.URL.Path == "/v1/runs" || r.URL.Path == "/v1/runs/run_1":
			writeJSON(w, 200, m.run)
		case r.Method == http.MethodPost && r.URL.Path == "/v1/modules":
			m.mu.Lock()
			defer m.mu.Unlock()
			// The stub has recorded the body already, so it reads that.
			body := []byte(m.last().body)
			files := archiveFiles(t, body)
			field := func(key string) string {
				g := regexp.MustCompile(`(?m)^` + key + `: *"?([^ #"\n]+)`).FindStringSubmatch(files["manifest.yaml"])
				if g == nil {
					return ""
				}
				return g[1]
			}
			key := field("name") + " " + field("version")
			if _, ok := m.modules[key]; ok {
				problem(w, http.StatusConflict, "module version already installed")
				return
			}
			m.modules[key] = wantDigest(files)
			m.writeIndex(t)
			writeJSON(w, 201, `{}`)
		default:
			problem(w, http.StatusNotFound, "no such path")
		}
	})
	return m
}

func (m *moduleStub) writeIndex(t *testing.T) {
	if m.index == "" {
		return
	}
	type entry struct {
		Name    string `json:"name"`
		Version string `json:"version"`
		Digest  string `json:"digest"`
	}
	var list []entry
	for k, d := range m.modules {
		n, v, _ := strings.Cut(k, " ")
		list = append(list, entry{n, v, d})
	}
	data, err := json.Marshal(map[string]any{"version": 1, "modules": list})
	if err != nil {
		t.Error(err)
	}
	put(t, m.index, string(data))
}

func (m *moduleStub) uploads() int {
	m.stub.mu.Lock()
	defer m.stub.mu.Unlock()
	n := 0
	for _, r := range m.reqs {
		if r.method == http.MethodPost {
			n++
		}
	}
	return n
}

func (m *moduleStub) port(t *testing.T) int {
	t.Helper()
	u, err := url.Parse(m.URL)
	if err != nil {
		t.Fatal(err)
	}
	p, err := strconv.Atoi(u.Port())
	if err != nil {
		t.Fatal(err)
	}
	return p
}

// installEnv is a fake download, a stub controller, and a new module.
type installEnv struct {
	*fakeInstall
	srv        *moduleStub
	mod, state string
}

// newInstallEnv makes the controller of the stub that of fps up, when local.
func newInstallEnv(t *testing.T, isLocal bool) *installEnv {
	t.Helper()
	e := &installEnv{fakeInstall: newFakeInstall(t), srv: newModuleStub(t), mod: newModule(t)}
	e.env["FPS_URL"], e.env["FPS_TOKEN"] = e.srv.URL, testToken
	e.state = filepath.Join(e.env["HOME"], ".local", "state", "fixingpoint")
	if isLocal {
		if err := os.MkdirAll(e.state, 0o700); err != nil {
			t.Fatal(err)
		}
		if err := writeState(localDirs{root: e.state}, &localState{Port: e.srv.port(t)}); err != nil {
			t.Fatal(err)
		}
		e.srv.index = filepath.Join(e.state, "data", "modules", "index.json")
	}
	return e
}

func digestOf(t *testing.T, dir string) string {
	t.Helper()
	files := map[string]string{}
	err := filepath.WalkDir(dir, func(p string, d fs.DirEntry, err error) error {
		if err != nil || d.IsDir() {
			return err
		}
		rel, err := filepath.Rel(dir, p)
		if err != nil {
			return err
		}
		files[filepath.ToSlash(rel)] = readFile(t, p)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return wantDigest(files)
}

// onlyEntry fails when the modules directory holds anything but the module, for
// example what is left of a replacement.
func onlyEntry(t *testing.T, dir, name string) {
	t.Helper()
	e, err := os.ReadDir(dir)
	if err != nil || len(e) != 1 || e[0].Name() != name {
		t.Errorf("%s holds %v (%v), want %s only", dir, e, err, name)
	}
}

func TestModuleInstallLocal(t *testing.T) {
	e := newInstallEnv(t, true)
	put(t, filepath.Join(e.mod, ".git", "HEAD"), "x")
	res := e.run(t, "module", "install", e.mod)
	if res.code != ExitOK {
		t.Fatalf("exit %d, stdout %s, stderr %s", res.code, res.stdout, res.stderr)
	}
	calls := strings.Join(e.args(t), " ")
	if !strings.HasPrefix(calls, "module check "+e.mod) {
		t.Errorf("the check did not run first: %q", calls)
	}
	placed := filepath.Join(e.state, "modules", "acme")
	if got, want := digestOf(t, placed), e.srv.modules["acme 0.1.0"]; got != want {
		t.Errorf("placed %s, uploaded %s", got, want)
	}
	onlyEntry(t, filepath.Dir(placed), "acme")
	if _, err := os.Stat(filepath.Join(placed, ".git")); !os.IsNotExist(err) {
		t.Error("a dot file was placed")
	}

	// The next step is a whole test file and the command that runs it.
	test := filepath.Join(filepath.Dir(e.mod), "acme-test.yaml")
	text := readFile(t, test)
	for _, want := range []string{"kind: Test", "scenario: acme/request_response", "location: local/lo", "sessions.failed_ratio"} {
		if !strings.Contains(text, want) {
			t.Errorf("the test file lacks %q:\n%s", want, text)
		}
	}
	lines := strings.Split(strings.TrimRight(res.stdout, "\n"), "\n")
	last := lines[len(lines)-1]
	for _, want := range []string{"Next: ", "run start", "config upload " + test, "--agent local --watch", "--url " + e.srv.URL} {
		// FPS_URL is set in the environment, so the command need not repeat it.
		if want == "--url "+e.srv.URL {
			if strings.Contains(last, want) {
				t.Errorf("the command repeats FPS_URL: %s", last)
			}
		} else if !strings.Contains(last, want) {
			t.Errorf("the last line lacks %q: %s", want, last)
		}
	}

	// The same files again: fine, nothing changes, and a test file that the
	// user edited stays.
	put(t, test, text+"# mine\n")
	res = e.run(t, "module", "install", e.mod)
	if res.code != ExitOK || !strings.Contains(res.stdout, "already") {
		t.Errorf("same files: exit %d, %s %s", res.code, res.stdout, res.stderr)
	}
	if !strings.Contains(readFile(t, test), "# mine") {
		t.Error("the test file was replaced")
	}

	// A lost tree comes back.
	if err := os.RemoveAll(placed); err != nil {
		t.Fatal(err)
	}
	if res = e.run(t, "module", "install", e.mod); res.code != ExitOK || digestOf(t, placed) != e.srv.modules["acme 0.1.0"] {
		t.Errorf("lost tree: exit %d, %s", res.code, res.stderr)
	}
}

func TestModuleInstallRunsTheTest(t *testing.T) {
	sent := func(e *installEnv, path string) []string {
		e.srv.stub.mu.Lock()
		defer e.srv.stub.mu.Unlock()
		var out []string
		for _, r := range e.srv.reqs {
			if r.method == http.MethodPost && r.path == path {
				out = append(out, r.body)
			}
		}
		return out
	}
	t.Run("passes", func(t *testing.T) {
		e := newInstallEnv(t, true)
		e.srv.run = `{"id":"run_1","config_id":"cfg_1","state":"completed","verdict":{"passed":true,"criteria":[]}}`
		res := e.run(t, "module", "install", e.mod, "--run")
		if res.code != ExitOK || !strings.Contains(res.stdout, "installed acme 0.1.0") || !strings.Contains(res.stdout, "started run run_1") {
			t.Fatalf("exit %d, %s %s", res.code, res.stdout, res.stderr)
		}
		if strings.Contains(res.stdout, "Next: ") && strings.Contains(res.stdout, "config upload") {
			t.Errorf("it prints the command that it ran:\n%s", res.stdout)
		}
		if c := sent(e, "/v1/configs"); len(c) != 1 || !strings.Contains(c[0], "acme/request_response") {
			t.Errorf("uploaded %q", c)
		}
		if r := sent(e, "/v1/runs"); len(r) != 1 || !strings.Contains(r[0], `"cfg_1"`) || !strings.Contains(r[0], `"local"`) {
			t.Errorf("started %q", r)
		}
	})
	t.Run("fails", func(t *testing.T) {
		e := newInstallEnv(t, true)
		e.srv.run = `{"id":"run_1","config_id":"cfg_1","state":"completed","verdict":{"passed":false,"criteria":[]}}`
		if res := e.run(t, "module", "install", e.mod, "--run"); res.code != ExitFailed {
			t.Errorf("exit %d, %s %s", res.code, res.stdout, res.stderr)
		}
	})
	t.Run("a test of something else", func(t *testing.T) {
		e := newInstallEnv(t, true)
		put(t, filepath.Join(filepath.Dir(e.mod), "acme-test.yaml"), "kind: Test\n")
		res := e.run(t, "module", "install", e.mod, "--run")
		if res.code != ExitFailed || !strings.Contains(res.stderr, "names no scenario of this module") || len(sent(e, "/v1/runs")) != 0 {
			t.Errorf("exit %d, %s", res.code, res.stderr)
		}
	})
	t.Run("no agent", func(t *testing.T) {
		e := newInstallEnv(t, true)
		e.srv.agents = `[]`
		res := e.run(t, "module", "install", e.mod, "--run")
		if res.code != ExitFailed || !strings.Contains(res.stderr, "is installed, and its test did not run: no agent is online") {
			t.Errorf("exit %d, %s", res.code, res.stderr)
		}
	})
	t.Run("a controller elsewhere", func(t *testing.T) {
		e := newInstallEnv(t, false)
		res := e.run(t, "module", "install", e.mod, "--run")
		if res.code != ExitUsage || e.srv.uploads() != 0 || !strings.Contains(res.stderr, "--run needs the module at an agent") {
			t.Errorf("exit %d, uploads %d, %s", res.code, e.srv.uploads(), res.stderr)
		}
	})
	t.Run("a permanent install", func(t *testing.T) {
		e := newInstallEnv(t, false)
		e.permanent(t)
		res := e.runAs(t, 1000, "module", "install", e.mod, "--run")
		if res.code != ExitOK || !strings.HasSuffix(strings.TrimRight(res.stdout, "\n"), " module install --run "+e.mod) || strings.Contains(res.stdout, "run the test") {
			t.Errorf("exit %d, %s %s", res.code, res.stdout, res.stderr)
		}
	})
}

// The agents of 1.3.0 and later take a module from their controller (REST
// 0.23.0), so nobody copies it or needs root.
func TestModuleInstallForAgentsThatTakeModules(t *testing.T) {
	const takes = `[{"id":"far","state":"online","takes_modules":true,"ports":[{"name":"eth0"}]}]`
	const mixed = `[{"id":"old","state":"online","ports":[{"name":"eth0"}]},{"id":"far","state":"online","takes_modules":true,"ports":[{"name":"eth0"}]}]`
	archive := "acme-0.1.0.tar.gz"
	elsewhere := func(t *testing.T, agents string) *installEnv {
		t.Helper()
		e := newInstallEnv(t, false)
		t.Chdir(t.TempDir())
		e.srv.agents = agents
		return e
	}
	t.Run("elsewhere", func(t *testing.T) {
		e := elsewhere(t, takes)
		e.srv.run = `{"id":"run_1","config_id":"cfg_1","state":"completed","verdict":{"passed":true,"criteria":[]}}`
		res := e.run(t, "module", "install", e.mod, "--run")
		if res.code != ExitOK || !strings.Contains(res.stdout, "the agents get it from the controller") || !strings.Contains(res.stdout, "started run run_1") {
			t.Errorf("exit %d, %s %s", res.code, res.stdout, res.stderr)
		}
		if _, err := os.Stat(archive); !os.IsNotExist(err) || strings.Contains(res.stdout, "ssh ") {
			t.Errorf("it asks for a copy: %s", res.stdout)
		}
	})
	t.Run("one old agent", func(t *testing.T) {
		e := elsewhere(t, mixed)
		res := e.run(t, "module", "install", e.mod)
		if res.code != ExitOK || !strings.Contains(res.stdout, "# agent old") || strings.Contains(res.stdout, "# agent far") {
			t.Errorf("exit %d, %s %s", res.code, res.stdout, res.stderr)
		}
		if strings.Contains(res.stdout, "after the copy") || !strings.Contains(res.stdout, "--agent far") {
			t.Errorf("the test runs on the agent that takes the module: %s", res.stdout)
		}
	})
	for name, change := range map[string]func(*installEnv){
		"functions": func(e *installEnv) {
			p := filepath.Join(e.mod, "manifest.yaml")
			put(t, p, readFile(t, p)+"\nfunctions:\n  - name: f\n")
		},
		"extension": func(e *installEnv) { put(t, filepath.Join(e.mod, "extension.wasm"), "x") },
	} {
		t.Run(name, func(t *testing.T) {
			e := elsewhere(t, takes)
			change(e)
			if res := e.run(t, "module", "install", e.mod, "--run"); res.code != ExitUsage || e.srv.uploads() != 0 {
				t.Errorf("--run: exit %d, %s", res.code, res.stderr)
			}
			res := e.run(t, "module", "install", e.mod)
			if res.code != ExitOK || !strings.Contains(res.stdout, "# agent far") || !strings.Contains(res.stdout, "functions of its own") {
				t.Errorf("exit %d, %s %s", res.code, res.stdout, res.stderr)
			}
		})
	}
	t.Run("a permanent install without root", func(t *testing.T) {
		e := newInstallEnv(t, false)
		root := e.permanent(t)
		e.srv.agents = `[{"id":"local","state":"online","takes_modules":true,"ports":[{"name":"lo"}]}]`
		res := e.runAs(t, 1000, "module", "install", e.mod)
		if res.code != ExitOK || strings.Contains(res.stdout, "sudo") || !strings.Contains(res.stdout, "run start") {
			t.Errorf("exit %d, %s %s", res.code, res.stdout, res.stderr)
		}
		if _, err := os.Stat(filepath.Join(root, modulesDir, "acme")); !os.IsNotExist(err) {
			t.Error("placed without root")
		}
	})
}

func TestOwnFunctions(t *testing.T) {
	for text, want := range map[string]bool{
		"name: m\n": false, "functions: []\n": false, "functions: [ ]  # none\n": false, "  functions:\n": false,
		"functions:\n  - name: f\n": true, "functions: # mine\n  - name: f\n": true, "functions: [{name: f}]\n": true, "functions: {f: 1}\n": true,
	} {
		if got := ownFunctions.MatchString(text); got != want {
			t.Errorf("%q: %v", text, got)
		}
	}
}

func TestModuleInstallOtherFiles(t *testing.T) {
	e := newInstallEnv(t, true)
	if res := e.run(t, "module", "install", e.mod); res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	placed := filepath.Join(e.state, "modules", "acme")
	manifest := filepath.Join(e.mod, "manifest.yaml")
	text := strings.Replace(readFile(t, manifest), "\nversion: 0.1.0\n", "\nversion: \"0.1.9\"  # the release\n", 1)
	put(t, manifest, text)
	if res := e.run(t, "module", "install", e.mod); res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	before := digestOf(t, placed)

	// An edit under the same version is refused, with the fix.
	put(t, filepath.Join(e.mod, "NOTES"), "edited")
	res := e.run(t, "module", "install", e.mod)
	if res.code != ExitFailed {
		t.Fatalf("exit %d, %s %s", res.code, res.stdout, res.stderr)
	}
	for _, want := range []string{"acme 0.1.9", "`version`", "manifest.yaml", "0.1.10", "--bump"} {
		if !strings.Contains(res.stderr, want) {
			t.Errorf("the message lacks %q: %s", want, res.stderr)
		}
	}
	if digestOf(t, placed) != before || readFile(t, manifest) != text {
		t.Error("a refused install changed something")
	}

	// --bump does it in one command and keeps everything else of the file.
	res = e.run(t, "module", "install", e.mod, "--bump")
	if res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	want := strings.Replace(text, `"0.1.9"  # the release`, `"0.1.10"  # the release`, 1)
	if got := readFile(t, manifest); got != want {
		t.Errorf("manifest after --bump:\n%s", got)
	}
	if !strings.Contains(res.stdout, "0.1.9 to 0.1.10") {
		t.Errorf("--bump does not say what it did: %s", res.stdout)
	}
	if got := digestOf(t, placed); got != e.srv.modules["acme 0.1.10"] {
		t.Errorf("placed %s, modules %v", got, e.srv.modules)
	}
	onlyEntry(t, filepath.Dir(placed), "acme")

	// With no edit, --bump raises nothing.
	res = e.run(t, "module", "install", e.mod, "--bump")
	if res.code != ExitOK || readFile(t, manifest) != want {
		t.Errorf("--bump with no edit: exit %d, %s", res.code, res.stdout)
	}
}

func TestModuleInstallChecksFirst(t *testing.T) {
	e := newInstallEnv(t, true)
	for _, code := range []int{1, 2} {
		e.exit(t, code)
		res := e.run(t, "module", "install", e.mod)
		if res.code != code || !strings.Contains(res.stderr, "nothing was uploaded") || !strings.Contains(res.stderr, "--force") {
			t.Errorf("exit %d, want %d, stderr %s", res.code, code, res.stderr)
		}
		if e.srv.uploads() != 0 {
			t.Fatal("a module with an error was uploaded")
		}
		if _, err := os.Stat(filepath.Join(e.state, "modules", "acme")); !os.IsNotExist(err) {
			t.Error("a module with an error was placed")
		}
	}
	e.exit(t, 1)
	res := e.run(t, "module", "install", e.mod, "--force")
	if res.code != ExitOK || e.srv.uploads() != 1 {
		t.Errorf("--force: exit %d, uploads %d, stderr %s", res.code, e.srv.uploads(), res.stderr)
	}
}

func TestModuleInstallElsewhere(t *testing.T) {
	e := newInstallEnv(t, false)
	work := t.TempDir()
	t.Chdir(work)
	delete(e.env, "FPS_URL")
	res := e.run(t, "module", "install", e.mod, "--url", e.srv.URL)
	if res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	if _, err := os.Stat(e.state); !os.IsNotExist(err) {
		t.Error("a tree was placed on this computer for a controller elsewhere")
	}
	data := []byte(readFile(t, filepath.Join(work, "acme-0.1.0.tar.gz")))
	if wantDigest(archiveFiles(t, data)) != e.srv.modules["acme 0.1.0"] {
		t.Error("the archive to copy is not the one that was uploaded")
	}
	for _, want := range []string{"far", "local", "acme-0.1.0.tar.gz", "/opt/fixingpoint/modules", "--url " + e.srv.URL} {
		if !strings.Contains(res.stdout, want) {
			t.Errorf("the copy step lacks %q:\n%s", want, res.stdout)
		}
	}
	// This computer remembers what it uploaded, so the same files are fine and
	// others are not.
	if res = e.run(t, "module", "install", e.mod, "--url", e.srv.URL); res.code != ExitOK {
		t.Errorf("same files: exit %d, %s", res.code, res.stderr)
	}
	put(t, filepath.Join(e.mod, "NOTES"), "edited")
	if res = e.run(t, "module", "install", e.mod, "--url", e.srv.URL); res.code != ExitFailed || !strings.Contains(res.stderr, "0.1.1") {
		t.Errorf("other files: exit %d, %s", res.code, res.stderr)
	}
	// A controller that has a version which this computer never sent says
	// nothing about its files.
	e.env["HOME"] = t.TempDir()
	res = e.run(t, "module", "install", e.mod, "--url", e.srv.URL)
	if res.code != ExitFailed || !strings.Contains(res.stderr, "not tell") {
		t.Errorf("unknown files: exit %d, %s", res.code, res.stderr)
	}
}

// permanent makes the stub the controller of a permanent install below root.
func (e *installEnv) permanent(t *testing.T) string {
	t.Helper()
	root := filepath.Join(e.dir, "root")
	for _, d := range []string{etcDir, modulesDir, "/run", ctlData} {
		if err := os.MkdirAll(filepath.Join(root, d), 0o755); err != nil {
			t.Fatal(err)
		}
	}
	put(t, filepath.Join(root, recordPath), `{"complete":true,"port":`+strconv.Itoa(e.srv.port(t))+`}`)
	e.srv.index = filepath.Join(root, ctlData, "modules", "index.json")
	return root
}

func (e *installEnv) runAs(t *testing.T, euid int, args ...string) result {
	t.Helper()
	h := &hostOps{
		chown:           func(*os.File, int, int) error { return nil },
		sync:            func(*os.File) error { return nil },
		rename:          os.Rename,
		controllerHolds: func(*record) bool { return true },
	}
	return runEnv(t, Env{
		Executable: e.exe, root: filepath.Join(e.dir, "root"), host: h,
		Geteuid: func() int { return euid },
	}, e.env, args...)
}

func TestModuleInstallPermanent(t *testing.T) {
	e := newInstallEnv(t, false)
	root := e.permanent(t)
	placed := filepath.Join(root, modulesDir, "acme")

	// Without root: upload, and print the one command that finishes.
	res := e.runAs(t, 1000, "module", "install", e.mod)
	if res.code != ExitOK || e.srv.uploads() != 1 {
		t.Fatalf("exit %d, uploads %d, %s", res.code, e.srv.uploads(), res.stderr)
	}
	if _, err := os.Stat(placed); !os.IsNotExist(err) {
		t.Error("placed without root")
	}
	lines := strings.Split(strings.TrimRight(res.stdout, "\n"), "\n")
	last := lines[len(lines)-1]
	if !strings.HasPrefix(last, "Next: sudo ") || !strings.HasSuffix(last, " module install "+e.mod) {
		t.Errorf("last line %q", last)
	}

	// While setup holds the lock, root changes nothing.
	lock, err := os.OpenFile(filepath.Join(root, lockPath), os.O_CREATE|os.O_RDWR, 0o600)
	if err != nil {
		t.Fatal(err)
	}
	if err := lockFile(lock); err != nil {
		t.Fatal(err)
	}
	res = e.runAs(t, 0, "module", "install", e.mod)
	if res.code != ExitFailed || !strings.Contains(res.stderr, "setup") {
		t.Errorf("locked: exit %d, %s", res.code, res.stderr)
	}
	if _, err := os.Stat(placed); !os.IsNotExist(err) {
		t.Error("placed while setup was at work")
	}
	if err := lock.Close(); err != nil {
		t.Fatal(err)
	}

	// Root reads the index of the controller and places the tree for all to read.
	e.env["HOME"] = t.TempDir()
	res = e.runAs(t, 0, "module", "install", e.mod)
	if res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	if digestOf(t, placed) != e.srv.modules["acme 0.1.0"] {
		t.Error("the placed tree differs from the upload")
	}
	for p, mode := range map[string]os.FileMode{placed: 0o755, filepath.Join(placed, "scenarios"): 0o755, filepath.Join(placed, "manifest.yaml"): 0o644} {
		st, err := os.Stat(p)
		if err != nil || st.Mode().Perm() != mode {
			t.Errorf("%s: %v %v, want %o", p, st.Mode(), err, mode)
		}
	}
	onlyEntry(t, filepath.Dir(placed), "acme")
}

func TestModuleTestFileForScenariosThatShareAPort(t *testing.T) {
	e := newInstallEnv(t, true)
	second := strings.Replace(readFile(t, filepath.Join(e.mod, "scenarios", "request_response.yaml")), "scenario: request_response", "scenario: second", 1)
	put(t, filepath.Join(e.mod, "scenarios", "second.yaml"), second)
	manifest := filepath.Join(e.mod, "manifest.yaml")
	put(t, manifest, strings.Replace(readFile(t, manifest), "  - scenarios/request_response.yaml\n",
		"  - scenarios/request_response.yaml\n  # the other one\n  - scenarios/second.yaml\n", 1))
	if res := e.run(t, "module", "install", e.mod); res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	text := readFile(t, filepath.Join(filepath.Dir(e.mod), "acme-test.yaml"))
	for _, want := range []string{
		"{ scenario: acme/request_response, weight: 1, params: { server_port: 9000 } }",
		"{ scenario: acme/second, weight: 1, params: { server_port: 9001 } }",
	} {
		if !strings.Contains(text, want) {
			t.Errorf("the test file lacks %q:\n%s", want, text)
		}
	}
}

func TestModuleInstallSaysWhatTheControllerRefused(t *testing.T) {
	e := newInstallEnv(t, true)
	srv := newStub(t, func(w http.ResponseWriter, r *http.Request) {
		_, _ = io.Copy(io.Discard, r.Body)
		problem(w, http.StatusUnprocessableEntity, "module acme is invalid", Finding{Path: "/license", Severity: "error", Message: "unknown license"})
	})
	res := e.run(t, "module", "install", e.mod, "--url", srv.URL)
	if res.code != ExitAPI || !strings.Contains(res.stderr, "unknown license") {
		t.Errorf("exit %d, %s", res.code, res.stderr)
	}
}

// Root reads the registry where the configuration of the controller puts it.
func TestModuleInstallPermanentDataDir(t *testing.T) {
	for name, tc := range map[string]struct{ config, data string }{
		"moved":  {"listen: x\ndata_dir: \"/srv/fps data\" # moved\n", "/srv/fps data"},
		"no key": {"# data_dir: /srv/old\nlisten: x\n", ctlData},
	} {
		t.Run(name, func(t *testing.T) {
			e := newInstallEnv(t, false)
			root := e.permanent(t)
			put(t, filepath.Join(root, configPath), tc.config)
			if err := os.MkdirAll(filepath.Join(root, tc.data), 0o755); err != nil {
				t.Fatal(err)
			}
			e.srv.index = filepath.Join(root, tc.data, "modules", "index.json")
			if res := e.runAs(t, 1000, "module", "install", e.mod); res.code != ExitOK {
				t.Fatalf("exit %d, %s", res.code, res.stderr)
			}
			e.env["HOME"] = t.TempDir() // root has no note of the upload
			if res := e.runAs(t, 0, "module", "install", e.mod); res.code != ExitOK {
				t.Fatalf("exit %d, %s", res.code, res.stderr)
			}
			if digestOf(t, filepath.Join(root, modulesDir, "acme")) != e.srv.modules["acme 0.1.0"] {
				t.Error("not placed")
			}
		})
	}
}

// When nothing tells which files a version holds, fps does not claim that they
// are other files, and says what root can do.
func TestModuleInstallWithoutTheIndex(t *testing.T) {
	e := newInstallEnv(t, false)
	root := e.permanent(t)
	e.srv.index = "" // the controller keeps it where fps does not look
	if res := e.runAs(t, 1000, "module", "install", e.mod); res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	placed := filepath.Join(root, modulesDir, "acme")

	e.env["HOME"] = t.TempDir()
	res := e.runAs(t, 0, "module", "install", e.mod)
	if res.code != ExitFailed {
		t.Fatalf("root: exit %d, %s", res.code, res.stderr)
	}
	for _, want := range []string{"cannot read which files", filepath.Join(root, ctlData, "modules", "index.json"), "data_dir", configPath, "module install --bump " + e.mod} {
		if !strings.Contains(res.stderr, want) {
			t.Errorf("root: the message lacks %q: %s", want, res.stderr)
		}
	}
	// A user of the group who did not send these files.
	other := e.runAs(t, 1000, "module", "install", e.mod)
	if other.code != ExitFailed || !strings.Contains(other.stderr, "only root can read which files") || !strings.Contains(other.stderr, "sudo ") {
		t.Errorf("another user: exit %d, %s", other.code, other.stderr)
	}
	for _, r := range []result{res, other} {
		if strings.Contains(r.stderr, "other files") {
			t.Errorf("claims other files: %s", r.stderr)
		}
	}
	if _, err := os.Stat(placed); !os.IsNotExist(err) {
		t.Error("placed without knowing that the files are those of the version")
	}

	// What the message tells root to do works.
	if res = e.runAs(t, 0, "module", "install", "--bump", e.mod); res.code != ExitOK || digestOf(t, placed) != e.srv.modules["acme 0.1.1"] {
		t.Errorf("--bump: exit %d, %s", res.code, res.stderr)
	}
}

// The first step of a permanent install writes the test file with an interface
// that the agent reports, which need not be lo.
func TestModuleInstallPermanentAgentWithoutLo(t *testing.T) {
	e := newInstallEnv(t, false)
	e.permanent(t)
	e.srv.agents = `[{"id":"local","state":"online","ports":[{"name":"eth0"}]}]`
	res := e.runAs(t, 1000, "module", "install", e.mod)
	if res.code != ExitOK || !strings.Contains(res.stdout, "--agent local --watch") {
		t.Fatalf("exit %d, %s %s", res.code, res.stdout, res.stderr)
	}
	test := filepath.Join(filepath.Dir(e.mod), "acme-test.yaml")
	if text := readFile(t, test); !strings.Contains(text, "location: local/eth0") || strings.Contains(text, "local/lo") {
		t.Errorf("test file:\n%s", text)
	}
}

// With no agent to name, no test file is guessed. The next command writes it.
func TestModuleInstallWritesNoTestWithoutAnAgent(t *testing.T) {
	for name, agents := range map[string]string{
		"no list":    "",
		"none":       `[]`,
		"offline":    `[{"id":"local","state":"offline","ports":[{"name":"eth0"}]}]`,
		"no network": `[{"id":"local","state":"online","ports":[]}]`,
	} {
		t.Run(name, func(t *testing.T) {
			e := newInstallEnv(t, false)
			e.permanent(t)
			e.srv.agents = agents
			test := filepath.Join(filepath.Dir(e.mod), "acme-test.yaml")
			res := e.runAs(t, 1000, "module", "install", e.mod)
			if res.code != ExitOK || !strings.Contains(res.stdout, "next command writes the test file") || !strings.Contains(res.stdout, "Next: sudo ") {
				t.Fatalf("first step: exit %d, %s %s", res.code, res.stdout, res.stderr)
			}
			if _, err := os.Stat(test); !os.IsNotExist(err) {
				t.Fatal("a test file was guessed")
			}
			// Still none for the second step: it says to run again.
			res = e.runAs(t, 0, "module", "install", e.mod)
			if res.code != ExitOK || !strings.Contains(res.stdout, "Next: ") || !strings.Contains(res.stdout, "module install "+e.mod) {
				t.Errorf("second step: exit %d, %s %s", res.code, res.stdout, res.stderr)
			}
			if _, err := os.Stat(test); !os.IsNotExist(err) {
				t.Error("a test file was guessed by the second step")
			}
			e.srv.agents = `[{"id":"local","state":"online","ports":[{"name":"eth0"}]}]`
			res = e.runAs(t, 0, "module", "install", e.mod)
			if res.code != ExitOK || !strings.Contains(readFile(t, test), "location: local/eth0") {
				t.Errorf("with an agent: exit %d, %s %s", res.code, res.stdout, res.stderr)
			}
		})
	}
}
