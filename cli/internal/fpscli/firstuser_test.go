// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G204, G301, G302, G304, G306: the test trees are made to be read and run.
package fpscli

// What a first user met in up, demo, status, setup, uninstall, and the help
// (#998).

import (
	"bytes"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// permanentAt writes the record and the token of a permanent install that
// answers on the port of url.
func permanentAt(t *testing.T, root, raw string) {
	t.Helper()
	_, port, _ := strings.Cut(strings.TrimPrefix(raw, "http://"), ":")
	for p, content := range map[string]string{
		recordPath: `{"schema":1,"version":"1.1.0","complete":true,"port":` + port + `}`,
		tokenPath:  "system-token-012345678901234567890\n",
	} {
		writeTree(t, filepath.Join(root, p), content)
	}
}

func writeTree(t *testing.T, path, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

// A computer with no network card has an agent that reports no interface. The
// sample test runs over loopback, so it names the loopback interface.
func TestDemoOnAComputerWithoutANetworkCard(t *testing.T) {
	srv := newStub(t, func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/v1/agents":
			writeJSON(w, 200, `[{"id":"local","state":"online","ports":[]}]`)
		case "/v1/configs":
			writeJSON(w, 201, `{"id":"cfg_1","name":"demo"}`)
		default:
			problem(w, http.StatusInternalServerError, "the test ends here")
		}
	})
	if portBusy(8080) {
		t.Skip("port 8080 is in use")
	}
	f := newFakeHost(t)
	permanentAt(t, f.root, srv.URL)
	t.Chdir(t.TempDir())
	var out bytes.Buffer
	Execute(t.Context(), []string{"demo"}, Env{
		Stdout: &out, Stderr: &out, Geteuid: func() int { return 0 },
		Getenv: func(string) string { return "" }, root: f.root, host: f.ops(),
	})
	uploaded := ""
	for _, r := range srv.reqs {
		if r.path == "/v1/configs" {
			uploaded = r.body
		}
	}
	if !strings.Contains(uploaded, "location: local/lo }") {
		t.Errorf("uploaded %q, output:\n%s", uploaded, out.String())
	}
}

// upOutput is what fps up prints at its end, for a download in dir.
func upOutput(f *fakeHost, dir string, port int) string {
	var out bytes.Buffer
	a := &app{env: Env{
		Stdout: &out, Stderr: &out, Executable: filepath.Join(dir, "fps"),
		Getenv: func(string) string { return "" }, root: f.root, host: f.ops(),
	}}
	a.printUp(&localState{Port: port}, false)
	return out.String()
}

func TestUpNamesTheWayBack(t *testing.T) {
	dir := filepath.Join(t.TempDir(), "my download")
	writeTree(t, filepath.Join(dir, "fps"), "")
	wantAll(t, upOutput(newFakeHost(t), dir, defaultPort), `New terminal: cd "`+dir+`"`)
}

func TestUpSaysThatThePortStays(t *testing.T) {
	f := newFakeHost(t)
	wantAll(t, upOutput(f, t.TempDir(), 9443),
		"9443, which later ./fps up uses again. Back to 8443: ./fps down, then ./fps up --port 8443")
	if out := upOutput(f, t.TempDir(), defaultPort); strings.Contains(out, "uses again") {
		t.Errorf("at the default port:\n%s", out)
	}
}

func TestUpBesideAPermanentInstall(t *testing.T) {
	f := newFakeHost(t)
	permanentAt(t, f.root, "http://127.0.0.1:8443")
	f.active[controllerUnit] = true
	out := upOutput(f, t.TempDir(), 9443)
	wantAll(t, out, "a permanent install runs on this computer too", "second copy", "./fps down, then sudo /usr/local/bin/fps demo")
	// The permanent install holds 8443, so there is no way back to it.
	if strings.Contains(out, "--port 8443") {
		t.Errorf("a way back to a taken port:\n%s", out)
	}
	delete(f.active, controllerUnit)
	wantAll(t, upOutput(f, t.TempDir(), 9443), "has a permanent install")
}

// With the port of a plain up busy, demo and status do not propose it.
func TestNotRunningWithABusyPort(t *testing.T) {
	l, err := net.Listen("tcp4", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = l.Close() }()
	env := localHome(t, "http://"+l.Addr().String())
	_, port, _ := net.SplitHostPort(l.Addr().String())
	for _, cmd := range []string{"demo", "status"} {
		res := cliEnv(t, env, "", cmd)
		want := "port " + port + " is in use; start it with: ./fps up --port "
		if res.code != ExitFailed || !strings.Contains(res.stderr, want) {
			t.Errorf("%s: exit %d, stderr %s", cmd, res.code, res.stderr)
		}
	}
}

func TestStatusSaysThatTheDownloadChanged(t *testing.T) {
	env := localHome(t, "http://127.0.0.1:1")
	d := localDirs{root: filepath.Join(env["HOME"], ".local", "state", "fixingpoint")}
	dir := t.TempDir()
	sh, err := os.ReadFile("/bin/sh")
	if err != nil {
		t.Fatal(err)
	}
	program := filepath.Join(dir, controllerName)
	if err := os.WriteFile(program, sh, 0o755); err != nil {
		t.Fatal(err)
	}
	cmd := exec.Command(program, "-c", "sleep 30; :", d.root+"/x")
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = cmd.Process.Kill(); _ = cmd.Wait() })
	_, start, _ := procStat(cmd.Process.Pid)
	if err := writeState(d, &localState{Port: 1, Controller: localProc{PID: cmd.Process.Pid, Start: start}}); err != nil {
		t.Fatal(err)
	}
	const want = "still the old ones. To change over: ./fps down, then ./fps up"
	replace := func(content []byte) string {
		t.Helper()
		if err := os.Remove(program); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(program, content, 0o755); err != nil {
			t.Fatal(err)
		}
		return cliEnv(t, env, "", "status").stdout
	}
	// The same download unpacked again is not a change.
	if out := replace(sh); strings.Contains(out, want) {
		t.Errorf("the same program:\n%s", out)
	}
	if out := replace(append(sh, 'x')); !strings.Contains(out, want) || !strings.Contains(out, dir) {
		t.Errorf("a new program:\n%s", out)
	}
}

func TestUninstallGroupsTheRemovedFiles(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	version := optDir + "/1.1.0"
	wantAll(t, f.must(b, "1.1.0", "uninstall", "--dry-run"), "would remove "+version+"/fps\n", "would remove "+modulesDir+"/http1/scen/a.yaml\n")
	// A file that cannot be removed is still named.
	stuck := filepath.Join(f.root, version, agentName)
	if err := os.Remove(stuck); err != nil {
		t.Fatal(err)
	}
	writeTree(t, stuck+"/x", "")
	_, out := f.exec(b, "1.1.0", "uninstall")
	wantAll(t, out, "  remove 6 files below "+version+"\n", "  remove 2 files below "+modulesDir+"\n",
		"  remove "+tokenPath+"\n", "could not remove "+version+"/"+agentName)
	if strings.Contains(out, "remove "+version+"/fps\n") || strings.Contains(out, "a.yaml") {
		t.Errorf("one line for each file:\n%s", out)
	}
}

func TestOperatorsAreNamedAfterUninstall(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.users["bob"] = fakeUser{1001, 1001, "/home/bob", "/bin/bash"}
	const again = "Whoever had access then and is not named above must be added again"
	if out := f.must(b, "1.1.0", "setup", "--operator", "alice", "--operator", "bob"); strings.Contains(out, again) {
		t.Errorf("a first setup:\n%s", out)
	}
	wantAll(t, f.must(b, "1.1.0", "uninstall"),
		"alice, bob can no longer use it. To set up again with them: sudo ./fps setup --operator alice --operator bob")
	wantAll(t, f.must(b, "1.1.0", "setup", "--operator", "alice"), again, "sudo /usr/local/bin/fps setup --operator NAME")
}

func TestPurgeNamesTheDataOfTheCaller(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	trial, history := "/home/alice/.local/state/fixingpoint", "/home/alice/.local/state/fps"
	writeTree(t, filepath.Join(f.root, trial, "token"), "t")
	writeTree(t, filepath.Join(f.root, history, "configs.json"), "{}")
	var out bytes.Buffer
	code := Execute(t.Context(), []string{"uninstall", "--purge"}, Env{
		Stdout: &out, Stderr: &out, Geteuid: func() int { return 0 },
		Getenv: func(k string) string {
			if k == "SUDO_UID" {
				return "1000"
			}
			return ""
		},
		root: f.root, host: f.ops(),
	})
	if code != ExitOK {
		t.Fatalf("exit %d\n%s", code, out.String())
	}
	wantAll(t, out.String(), "Not deleted, because it belongs to alice", trial, history, "rm -r "+trial+" "+history)
	if !exists(filepath.Join(f.root, trial, "token")) || !exists(filepath.Join(f.root, history, "configs.json")) {
		t.Error("data of a person was deleted")
	}
}

func TestHelpTellsTheTruthAboutTheToken(t *testing.T) {
	if strings.Contains(usageText, "or in any output") || !strings.Contains(usageText, "only 'fps token' prints it") {
		t.Error(usageText)
	}
}
