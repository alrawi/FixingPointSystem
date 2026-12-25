// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G306: the fake agent must be runnable.
package fpscli

import (
	"bytes"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
)

// fakeInstall is a directory with a fake fps-agent beside a path for fps. The
// agent writes its arguments to a log and exits with the code of a file.
type fakeInstall struct {
	dir, exe, log, codeFile string
	env                     map[string]string
}

func newFakeInstall(t *testing.T) *fakeInstall {
	t.Helper()
	dir := t.TempDir()
	f := &fakeInstall{
		dir: dir, exe: filepath.Join(dir, "fps"),
		log: filepath.Join(dir, "agent.args"), codeFile: filepath.Join(dir, "agent.code"),
		env: map[string]string{"HOME": t.TempDir()},
	}
	f.writeAgent(t, filepath.Join(dir, agentName))
	if err := os.MkdirAll(filepath.Join(dir, "modules"), 0o755); err != nil {
		t.Fatal(err)
	}
	return f
}

func (f *fakeInstall) writeAgent(t *testing.T, path string) {
	t.Helper()
	script := "#!/bin/sh\nfor a in \"$@\"; do printf '%s\\n' \"$a\"; done >>" + shellWord(f.log) +
		"\necho agent-says \"$3\"\necho agent-warns >&2\nexit $(cat " + shellWord(f.codeFile) + " 2>/dev/null || echo 0)\n"
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(script), 0o755); err != nil {
		t.Fatal(err)
	}
}

func (f *fakeInstall) exit(t *testing.T, code int) {
	t.Helper()
	if err := os.WriteFile(f.codeFile, []byte(strconv.Itoa(code)), 0o600); err != nil {
		t.Fatal(err)
	}
}

// args returns the arguments of the calls so far, one per line, and forgets them.
func (f *fakeInstall) args(t *testing.T) []string {
	t.Helper()
	data, err := os.ReadFile(f.log)
	if os.IsNotExist(err) {
		return nil
	}
	if err != nil {
		t.Fatal(err)
	}
	if err := os.Remove(f.log); err != nil {
		t.Fatal(err)
	}
	return strings.Split(strings.TrimSuffix(string(data), "\n"), "\n")
}

func (f *fakeInstall) run(t *testing.T, args ...string) result {
	t.Helper()
	return runEnv(t, Env{Executable: f.exe, root: filepath.Join(f.dir, "root")}, f.env, args...)
}

func runEnv(t *testing.T, e Env, env map[string]string, args ...string) result {
	t.Helper()
	var out, errb bytes.Buffer
	e.Stdout, e.Stderr, e.Getenv = &out, &errb, func(k string) string { return env[k] }
	code := Execute(t.Context(), args, e)
	return result{code: code, stdout: out.String(), stderr: errb.String()}
}

func TestModuleCheckAndTestPassThrough(t *testing.T) {
	for _, sub := range []string{"check", "test"} {
		for _, code := range []int{0, 1, 2} {
			f := newFakeInstall(t)
			f.exit(t, code)
			res := f.run(t, "module", sub, "./acme_ping", "--json", "--scenario", "x")
			if res.code != code {
				t.Errorf("%s: exit %d, want %d, stderr %s", sub, res.code, code, res.stderr)
			}
			want := []string{"module", sub, "./acme_ping", "--json", "--scenario", "x", "--modules", filepath.Join(f.dir, "modules")}
			if got := f.args(t); strings.Join(got, " ") != strings.Join(want, " ") {
				t.Errorf("%s: agent got %v, want %v", sub, got, want)
			}
			// With --json standard output is what the agent wrote and nothing else.
			if res.stdout != "agent-says ./acme_ping\n" || !strings.Contains(res.stderr, "agent-warns") {
				t.Errorf("%s: stdout %q, stderr %q", sub, res.stdout, res.stderr)
			}
			if !strings.Contains(res.stderr, "Next: ") {
				t.Errorf("%s exit %d: no next step: %q", sub, code, res.stderr)
			}
		}
	}
}

func TestModuleCheckNextStep(t *testing.T) {
	f := newFakeInstall(t)
	for sub, next := range map[string]string{"check": "module test ./m", "test": "module install ./m"} {
		res := f.run(t, "module", sub, "./m")
		if res.code != 0 || !strings.Contains(res.stdout, next) || !strings.Contains(res.stdout, "Next: ") {
			t.Errorf("%s: exit %d, %q", sub, res.code, res.stdout)
		}
	}
}

func TestModuleModulesDirectory(t *testing.T) {
	modulesArg := func(args []string) string {
		for i, a := range args {
			if a == "--modules" && i+1 < len(args) {
				return args[i+1]
			}
		}
		return ""
	}
	f := newFakeInstall(t)
	// The user's own --modules wins and is passed once.
	f.run(t, "module", "check", "d", "--modules", "/elsewhere")
	if got := strings.Join(f.args(t), " "); got != "module check d --modules /elsewhere" {
		t.Errorf("agent got %q", got)
	}
	// --rules takes no directory.
	f.run(t, "module", "check", "--rules")
	if got := strings.Join(f.args(t), " "); got != "module check --rules" {
		t.Errorf("agent got %q", got)
	}
	// The permanent install.
	root := filepath.Join(f.dir, "root")
	if err := os.MkdirAll(filepath.Join(root, etcDir), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, recordPath), []byte(`{"complete":true,"port":8443}`), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Join(root, modulesDir), 0o755); err != nil {
		t.Fatal(err)
	}
	f.run(t, "module", "check", "d")
	if got := modulesArg(f.args(t)); got != filepath.Join(root, modulesDir) {
		t.Errorf("permanent: --modules %q", got)
	}
	// The install of fps up, once it ran.
	state := filepath.Join(f.env["HOME"], ".local", "state", "fixingpoint")
	if err := os.MkdirAll(filepath.Join(state, "modules"), 0o700); err != nil {
		t.Fatal(err)
	}
	if err := writeState(localDirs{root: state}, &localState{Port: 8443}); err != nil {
		t.Fatal(err)
	}
	// Stopped, it comes after the permanent install, as for the other commands.
	f.run(t, "module", "check", "d")
	if got := modulesArg(f.args(t)); got != filepath.Join(root, modulesDir) {
		t.Errorf("stopped fps up beside a permanent install: --modules %q", got)
	}
	if err := os.RemoveAll(root); err != nil {
		t.Fatal(err)
	}
	f.run(t, "module", "check", "d")
	if got := modulesArg(f.args(t)); got != filepath.Join(state, "modules") {
		t.Errorf("fps up: --modules %q", got)
	}
}

func TestModuleFindsTheAgent(t *testing.T) {
	f := newFakeInstall(t)
	root := filepath.Join(f.dir, "root")
	// An fps with no agent beside it takes that of the permanent install.
	alone := filepath.Join(t.TempDir(), "fps")
	res := runEnv(t, Env{Executable: alone, root: root}, f.env, "module", "check", "d")
	if res.code != ExitFailed || !strings.Contains(res.stderr, filepath.Join(filepath.Dir(alone), agentName)) ||
		!strings.Contains(res.stderr, filepath.Join(root, currentDir, agentName)) {
		t.Errorf("exit %d, stderr %s", res.code, res.stderr)
	}
	f.writeAgent(t, filepath.Join(root, currentDir, agentName))
	res = runEnv(t, Env{Executable: alone, root: root}, f.env, "module", "check", "d")
	if res.code != ExitOK || f.args(t) == nil {
		t.Errorf("exit %d, stderr %s", res.code, res.stderr)
	}
}

// The agent names itself in its hints, and a user of fps calls fps.
func TestModuleHintsNameFps(t *testing.T) {
	f := newFakeInstall(t)
	script := "#!/bin/sh\necho '0 errors: checked 8 rules. Next: fps-agent module test ./m'\necho '  repeat: fps-agent module test ./m --seed 1'\n"
	if err := os.WriteFile(filepath.Join(f.dir, agentName), []byte(script), 0o755); err != nil {
		t.Fatal(err)
	}
	res := f.run(t, "module", "check", "./m")
	if strings.Contains(res.stdout, "fps-agent") || !strings.Contains(res.stdout, f.exe+" module test ./m --seed 1") {
		t.Errorf("check: %s", res.stdout)
	}
	// The agent and fps both name the next step; it is printed once.
	if strings.Count(res.stdout, "Next: ") != 1 || !strings.HasSuffix(res.stdout, "Next: "+f.exe+" module test ./m\n") {
		t.Errorf("check names the next step: %s", res.stdout)
	}
	// JSON is passed as it is.
	if res = f.run(t, "module", "check", "./m", "--json"); !strings.Contains(res.stdout, "fps-agent module test") {
		t.Errorf("--json: %s", res.stdout)
	}
	// In the middle of an install the check names no other next step.
	res = f.run(t, "module", "install", "./m")
	if strings.Contains(res.stdout, "Next: ") && strings.Contains(res.stdout, "module test ./m\n") {
		t.Errorf("install: %s", res.stdout)
	}
	if !strings.Contains(res.stdout, "checked 8 rules") {
		t.Errorf("install lost the report of the check: %s", res.stdout)
	}
}
