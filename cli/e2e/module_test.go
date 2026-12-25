// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G204, G304: the test runs what it builds, on files of a temporary directory.
package e2e

// The loop of a module author against a real controller and a real agent: the
// new module is installed and runs with no file edited. TestLocalInstallModule
// works with any agent, also one that has no `module check`, so it uploads with
// --force. TestModuleLoop is the whole loop and needs an agent with
// `fps-agent module test` (AGT-36); with FPS_REQUIRE_MODULE_TEST=1 it fails
// without one instead of skipping.

import (
	"encoding/json"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"strings"
	"testing"
	"time"
)

const moduleName = "acme_ping"

// uploaded returns the tree digest of each version of the module that the
// controller of the install has.
func (in *install) uploaded(t *testing.T) map[string]string {
	t.Helper()
	data, err := os.ReadFile(filepath.Join(in.state(), "data", "modules", "index.json"))
	if err != nil {
		t.Fatal(err)
	}
	var index struct {
		Modules []struct{ Name, Version, Digest string } `json:"modules"`
	}
	if err := json.Unmarshal(data, &index); err != nil {
		t.Fatal(err)
	}
	out := map[string]string{}
	for _, m := range index.Modules {
		if m.Name == moduleName {
			out[m.Version] = m.Digest
		}
	}
	return out
}

// runNext runs the command of the last line of an install, as printed, and
// expects a passed run with sessions.
func (in *install) runNext(t *testing.T, installed out) {
	t.Helper()
	lines := strings.Split(strings.TrimRight(installed.stdout, "\n"), "\n")
	line, ok := strings.CutPrefix(lines[len(lines)-1], "Next: ")
	if !ok {
		t.Fatalf("install does not end with the next step:\n%s", installed.stdout)
	}
	cmd := in.command(nil, line)
	var output lockedBuffer
	cmd.Stdout, cmd.Stderr = &output, &output
	cmd.WaitDelay = 10 * time.Second
	err := cmd.Run()
	t.Logf("$ %s\n%s", line, output.String())
	if err != nil {
		data, _ := os.ReadFile(filepath.Join(in.state(), "agent.log"))
		t.Fatalf("the printed command failed: %v\nagent.log:\n%s", err, data)
	}
	id := regexp.MustCompile(`started run (\S+)`).FindStringSubmatch(output.String())
	if id == nil {
		t.Fatal("no run id in the output")
	}
	o := in.fps(t, "run", "show", id[1], "--json").expect(t, "run show", 0)
	var run struct {
		State   string             `json:"state"`
		Summary map[string]float64 `json:"summary"`
	}
	if err := json.Unmarshal([]byte(o.stdout), &run); err != nil {
		t.Fatal(err)
	}
	if run.State != "completed" || run.Summary["sessions_succeeded"] < 1 || run.Summary["sessions_failed"] != 0 {
		t.Errorf("run %s: %+v", id[1], run)
	}
}

func (in *install) read(t *testing.T, rel string) string {
	t.Helper()
	data, err := os.ReadFile(filepath.Join(in.work, rel))
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

// edit replaces a part of a file of the work directory and keeps its owner.
func (in *install) edit(t *testing.T, rel, old, to string) {
	t.Helper()
	text := in.read(t, rel)
	if !strings.Contains(text, old) {
		t.Fatalf("%s lacks %q", rel, old)
	}
	if err := os.WriteFile(filepath.Join(in.work, rel), []byte(strings.Replace(text, old, to, 1)), 0o644); err != nil { //nolint:gosec // G306: the file of the module
		t.Fatal(err)
	}
}

func TestLocalInstallModule(t *testing.T) {
	in := newInstall(t, agentBinary(t))
	in.up(t).expect(t, "up", 0)

	o := in.fps(t, "module", "new", moduleName).expect(t, "new", 0)
	contains(t, o, "module test ./"+moduleName)
	o = in.fps(t, "module", "pack", "./"+moduleName).expect(t, "pack", 0)
	digest := regexp.MustCompile(`sha256:[0-9a-f]{64}`).FindString(o.stdout)

	o = in.fps(t, "module", "install", "./"+moduleName, "--force").expect(t, "install", 0)
	if got := in.uploaded(t)["0.1.0"]; got != digest || digest == "" {
		t.Errorf("the controller computed %q, pack printed %q", got, digest)
	}
	in.runNext(t, o)

	// The loop of an edit: the same version is refused, --bump does the rest.
	scenario := filepath.Join(moduleName, "scenarios", "request_response.yaml")
	in.edit(t, scenario, "response_size: 1024", "response_size: 2048")
	o = in.fps(t, "module", "install", "./"+moduleName, "--force").expect(t, "install of other files", 1)
	contains(t, o, "`version`", "0.1.1", "--bump")
	o = in.fps(t, "module", "install", "./"+moduleName, "--force", "--bump").expect(t, "install --bump", 0)
	contains(t, o, "0.1.0 to 0.1.1")
	if len(in.uploaded(t)) != 2 {
		t.Errorf("the controller has %v", in.uploaded(t))
	}
	// The run passes only when the agent reads the tree of the new version.
	in.runNext(t, o)
}

// hasModuleTest reports whether the agent has `module test`, and so also
// `module check`. The release v1.0.0 has neither.
func hasModuleTest(agent string) bool {
	said, _ := exec.Command(agent, "module", "test").CombinedOutput()
	return strings.Contains(string(said), "module test needs the directory")
}

// withModuleTest skips without an agent that has `module test`.
func withModuleTest(t *testing.T) string {
	t.Helper()
	agent := agentBinary(t)
	if hasModuleTest(agent) {
		return agent
	}
	why := "the agent of FPS_E2E_AGENT has no `fps-agent module test` (AGT-36, #954), and the release v1.0.0 has none"
	if os.Getenv("FPS_REQUIRE_MODULE_TEST") == "1" {
		t.Fatal(why + ", and FPS_REQUIRE_MODULE_TEST=1")
	}
	t.Skip(why)
	return ""
}

func TestModuleLoop(t *testing.T) {
	in := newInstall(t, withModuleTest(t))
	in.up(t).expect(t, "up", 0)

	// No file is edited between these commands.
	dir := "./" + moduleName
	in.fps(t, "module", "new", moduleName).expect(t, "new", 0)
	o := in.fps(t, "module", "check", dir).expect(t, "check", 0)
	contains(t, o, "module test "+dir)
	o = in.fps(t, "module", "test", dir).expect(t, "test", 0)
	contains(t, o, "module install "+dir)
	o = in.fps(t, "module", "install", dir).expect(t, "install", 0)
	in.runNext(t, o)

	// A module with an error of the check is not uploaded.
	scenario := filepath.Join(moduleName, "scenarios", "request_response.yaml")
	in.edit(t, scenario, `expect: { bytes: "{{ vars.response_size }}",`, `expect: { pattern: "{{ vars.response_size }}",`)
	in.fps(t, "module", "check", dir).expect(t, "check of an error", 1)
	o = in.fps(t, "module", "install", dir, "--bump").expect(t, "install of an error", 1)
	contains(t, o, "nothing was uploaded", "--force")
	if got := in.uploaded(t); len(got) != 1 {
		t.Errorf("the controller has %v", got)
	}
	if !strings.Contains(in.read(t, filepath.Join(moduleName, "manifest.yaml")), "\nversion: 0.1.0\n") {
		t.Error("a refused install raised the version")
	}
	in.fps(t, "module", "install", dir, "--bump", "--force").expect(t, "install --force", 0)
	if got := in.uploaded(t); len(got) != 2 {
		t.Errorf("after --force the controller has %v", got)
	}
}
