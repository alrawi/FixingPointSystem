// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G204, G302, G304, G306: the test runs the programs that it builds, on a throwaway machine.
package e2e

// The test of fps setup and uninstall on a real systemd host. It installs for
// the whole machine, so it runs only with FPS_ALLOW_SETUP_TEST=1, as root, on a
// machine that may be thrown away, such as a hosted runner. FPS_E2E_AGENT names
// the agent binary.

import (
	"bufio"
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"io/fs"
	"net"
	"os"
	"os/exec"
	"os/user"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"syscall"
	"testing"
	"time"
)

const (
	testOperator = "fpstestop"
	sysRecord    = "/etc/fps/install.json"
	sysToken     = "/etc/fps/admin.token"
)

var sysUnits = []string{"fps-controller.service", "fps-agent.service"}

// sh runs a program and returns its output and exit code.
func sh(t *testing.T, dir, name string, args ...string) (string, int) {
	t.Helper()
	cmd := exec.Command(name, args...)
	cmd.Dir = dir
	cmd.WaitDelay = 10 * time.Second
	data, err := cmd.CombinedOutput()
	if cmd.ProcessState == nil {
		t.Fatalf("%s %v: %v", name, args, err)
	}
	return string(data), cmd.ProcessState.ExitCode()
}

// okay runs a program that must succeed and logs what it said.
func okay(t *testing.T, dir, name string, args ...string) string {
	t.Helper()
	out, code := sh(t, dir, name, args...)
	t.Logf("$ %s %s\n%s", filepath.Base(name), strings.Join(args, " "), out)
	if code != 0 {
		journal, _ := sh(t, dir, "journalctl", "--no-pager", "-n", "80", "-u", sysUnits[0], "-u", sysUnits[1])
		t.Fatalf("%s %v: exit %d\njournal:\n%s", name, args, code, journal)
	}
	return out
}

// sysBundle is an unpacked download with the version in its fps.
func sysBundle(t *testing.T, agent, version string) string {
	t.Helper()
	in := newInstall(t, agent)
	fps := filepath.Join(in.bundle, "fps")
	cmd := exec.Command("go", "build", "-ldflags", "-X main.version="+version, "-o", fps, "./cmd/fps")
	cmd.Dir, cmd.Env = "..", append(os.Environ(), "GOWORK=off")
	if out, err := cmd.CombinedOutput(); err != nil {
		t.Fatalf("build fps %s: %v\n%s", version, err, out)
	}
	writeSums(t, in.bundle)
	return in.bundle
}

func ownerMode(t *testing.T, path string) string {
	t.Helper()
	st, err := os.Lstat(path)
	if err != nil {
		t.Fatal(err)
	}
	sys := st.Sys().(*syscall.Stat_t) //nolint:errcheck // Linux
	u, err := user.LookupId(strconv.Itoa(int(sys.Uid)))
	if err != nil {
		t.Fatal(err)
	}
	g, err := user.LookupGroupId(strconv.Itoa(int(sys.Gid)))
	if err != nil {
		t.Fatal(err)
	}
	return fmt.Sprintf("%s:%s %04o", u.Username, g.Name, st.Mode().Perm())
}

func wantOwners(t *testing.T, want map[string]string) {
	t.Helper()
	for path, w := range want {
		got := ownerMode(t, path)
		t.Logf("%s %s", got, path)
		if got != w {
			t.Errorf("%s is %s, want %s", path, got, w)
		}
	}
}

// sysSnapshot describes every file of the install and the main process of each
// service, to show that nothing changed.
func sysSnapshot(t *testing.T) []string {
	t.Helper()
	var out []string
	for _, root := range []string{"/etc/fps", "/opt/fixingpoint", "/usr/local/bin/fps", "/etc/systemd/system"} {
		err := filepath.WalkDir(root, func(p string, _ fs.DirEntry, err error) error {
			if err != nil {
				return err
			}
			st, err := os.Lstat(p)
			if err != nil {
				return err
			}
			line := fmt.Sprintf("%s %v %d", p, st.Mode(), st.ModTime().UnixNano())
			if st.Mode().IsRegular() {
				data, err := os.ReadFile(p)
				if err != nil {
					return err
				}
				line += fmt.Sprintf(" %x", sha256.Sum256(data))
			}
			out = append(out, line)
			return nil
		})
		if err != nil {
			t.Fatal(err)
		}
	}
	for _, u := range sysUnits {
		pid, _ := sh(t, "/", "systemctl", "show", "-p", "MainPID", u)
		out = append(out, u+" "+strings.TrimSpace(pid))
	}
	return out
}

func mainPID(t *testing.T, unit string) string {
	t.Helper()
	out, _ := sh(t, "/", "systemctl", "show", "-p", "MainPID", "--value", unit)
	return strings.TrimSpace(out)
}

// noToken fails when the token is on a command line, in the journal, or in a
// unit.
func noToken(t *testing.T, token string, outputs ...string) {
	t.Helper()
	procs, _ := filepath.Glob("/proc/[0-9]*/cmdline")
	for _, p := range procs {
		if data, err := os.ReadFile(p); err == nil && strings.Contains(string(data), token) {
			t.Errorf("the token is on the command line of %s", p)
		}
	}
	journal, _ := sh(t, "/", "journalctl", "--no-pager", "-b")
	units, _ := sh(t, "/", "systemctl", "cat", sysUnits[0], sysUnits[1])
	for i, text := range append([]string{journal, units}, outputs...) {
		if strings.Contains(text, token) {
			t.Errorf("the token is in text %d (0 journal, 1 units, then the output of setup)", i)
		}
	}
	t.Logf("no token in %d command lines, %d bytes of journal, or the units", len(procs), len(journal))
}

func demo(t *testing.T, fps string) {
	t.Helper()
	out := okay(t, t.TempDir(), fps, "demo")
	if !strings.Contains(out, "Verdict:  passed") {
		t.Fatalf("demo: %s", out)
	}
}

// moduleOfOperator is the loop of a module author on a permanent install: the
// operator writes and uploads a module, runs the printed sudo command as it is
// printed, and then the printed test. It removes the placed tree at its end,
// which uninstall would keep as a module that somebody added.
func moduleOfOperator(t *testing.T, work string, checks bool) (placed string) {
	t.Helper()
	// The operator may run the installed fps with sudo and nothing else.
	const sudoers = "/etc/sudoers.d/" + testOperator
	if err := os.WriteFile(sudoers, []byte(testOperator+" ALL=(root) NOPASSWD: /usr/local/bin/fps\n"), 0o440); err != nil {
		t.Fatal(err)
	}
	placed = "/opt/fixingpoint/modules/" + moduleName
	t.Cleanup(func() {
		_ = os.Remove(sudoers)
		_ = os.RemoveAll(placed)
	})
	as := func(user, line string) string {
		t.Helper()
		return okay(t, work, "runuser", "-u", user, "--", "env", "HOME="+work, "sh", "-c", line)
	}
	next := func(out string) string {
		t.Helper()
		lines := strings.Split(strings.TrimRight(out, "\n"), "\n")
		line, ok := strings.CutPrefix(lines[len(lines)-1], "Next: ")
		if !ok {
			t.Fatalf("no next step:\n%s", out)
		}
		return line
	}

	as(testOperator, "fps module new "+moduleName)
	install := "fps module install ./" + moduleName
	if !checks {
		install += " --force" // the agent has no module check
	}
	sudo := next(as(testOperator, install))
	if !strings.HasPrefix(sudo, "sudo /usr/local/bin/fps module install ") {
		t.Fatalf("the printed command is %q", sudo)
	}
	if _, err := os.Lstat(placed); err == nil {
		t.Fatal("placed without root")
	}
	run := next(as(testOperator, sudo))

	wantOwners(t, map[string]string{
		placed:                                 "root:root 0755",
		placed + "/scenarios":                  "root:root 0755",
		placed + "/manifest.yaml":              "root:root 0644",
		work + "/" + moduleName + "-test.yaml": testOperator + ":" + testOperator + " 0644",
	})
	okay(t, "/", "runuser", "-u", "fps-agent", "--", "cat", placed+"/manifest.yaml", placed+"/scenarios/request_response.yaml")

	said := as(testOperator, run)
	if !regexp.MustCompile(`State: +completed`).MatchString(said) || !regexp.MustCompile(`Verdict: +passed`).MatchString(said) ||
		regexp.MustCompile(`sessions_succeeded +0\n`).MatchString(said) {
		t.Errorf("the run of the module: %s", said)
	}
	return placed
}

// killSetup runs the setup of a bundle and kills it with SIGKILL when it names
// the step.
func killSetup(t *testing.T, bundle, step string) {
	t.Helper()
	cmd := exec.Command(filepath.Join(bundle, "fps"), "setup")
	cmd.Dir, cmd.WaitDelay = bundle, 10*time.Second
	out, err := cmd.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	cmd.Stderr = cmd.Stdout
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	var said strings.Builder
	killed := false
	lines := bufio.NewScanner(out)
	for lines.Scan() {
		said.WriteString(lines.Text() + "\n")
		if !killed && strings.Contains(lines.Text(), step) {
			if err := cmd.Process.Kill(); err != nil {
				t.Fatal(err)
			}
			killed = true
		}
	}
	err = cmd.Wait()
	t.Logf("fps setup, killed at %q: %v\n%s", step, err, said.String())
	if !killed {
		t.Fatalf("setup did not reach the step %q", step)
	}
}

// wantSecondComputer is what computer A does for a second computer (CLI-08,
// #1021): add, a second add without a restart, and remove.
func wantSecondComputer(t *testing.T, fps string) {
	t.Helper()
	address := ownAddress(t)
	// add writes only to a folder that only root and the caller can change,
	// which a folder below /tmp is not.
	dir, err := os.MkdirTemp("/var/lib", "fps-e2e-join-")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = os.RemoveAll(dir) })
	file := filepath.Join(dir, "agent-b.fpsjoin")
	add := func() string {
		t.Helper()
		return okay(t, dir, fps, "agent", "add", "agent-b", "--address", address)
	}
	said := add()
	st, err := os.Lstat(file)
	if err != nil {
		t.Fatal(err)
	}
	if st.Mode() != 0o600 {
		t.Errorf("the join file has the mode %v, want -rw-------", st.Mode())
	}
	var join struct {
		Format    string    `json:"format"`
		AgentID   string    `json:"agent_id"`
		Addresses []string  `json:"addresses"`
		CASHA256  string    `json:"ca_sha256"`
		Token     string    `json:"token"`
		Expires   time.Time `json:"expires"`
		Version   string    `json:"version"`
	}
	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, &join); err != nil {
		t.Fatal(err)
	}
	if join.Format == "" || join.AgentID != "agent-b" || !slices.Equal(join.Addresses, []string{address}) ||
		join.Version != "1.1.0" || join.Token == "" || time.Until(join.Expires) <= 0 || time.Until(join.Expires) > time.Hour {
		t.Errorf("the join file: format %q, agent %q, addresses %v, version %q, expires %v", join.Format, join.AgentID, join.Addresses, join.Version, join.Expires)
	}
	noToken(t, join.Token, said)
	// The code is the first 32 digits of the fingerprint.
	_, code, _ := strings.Cut(said, "\nCode: ")
	code, _, _ = strings.Cut(code, "\n")
	if len(join.CASHA256) < 32 || strings.ReplaceAll(code, "-", "") != join.CASHA256[:32] {
		t.Errorf("add shows the code %q for the fingerprint %q", code, join.CASHA256)
	}
	wantOpenPorts(t)

	pid := mainPID(t, sysUnits[0])
	add()
	if now := mainPID(t, sysUnits[0]); now != pid {
		t.Errorf("a second add restarted the controller: %s %s", pid, now)
	}
	okay(t, dir, fps, "agent", "remove", "agent-b")
}

func wantOpenPorts(t *testing.T) {
	t.Helper()
	config, err := os.ReadFile("/etc/fps/controller.yaml")
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{"0.0.0.0:8444", "0.0.0.0:8445"} {
		if !strings.Contains(string(config), want) {
			t.Errorf("controller.yaml does not open %s:\n%s", want, config)
		}
	}
}

// ownAddress is an IPv4 address by which another computer could reach this one.
func ownAddress(t *testing.T) string {
	t.Helper()
	all, err := net.InterfaceAddrs()
	if err != nil {
		t.Fatal(err)
	}
	for _, a := range all {
		if ip, ok := a.(*net.IPNet); ok && ip.IP.To4() != nil && ip.IP.IsGlobalUnicast() {
			return ip.IP.String()
		}
	}
	t.Fatal("this machine has no IPv4 address besides loopback")
	return ""
}

func TestPermanentInstall(t *testing.T) {
	if os.Getenv("FPS_ALLOW_SETUP_TEST") != "1" {
		t.Skip("installs for the whole machine; set FPS_ALLOW_SETUP_TEST=1 on a machine that may be thrown away")
	}
	if os.Geteuid() != 0 {
		t.Fatal("run this test as root")
	}
	if skipReason != "" {
		t.Fatal(skipReason)
	}
	for _, p := range []string{sysRecord, "/var/lib/fps", "/opt/fixingpoint"} {
		if _, err := os.Lstat(p); err == nil {
			t.Fatalf("%s exists: this machine has an install, which the test would remove", p)
		}
	}
	agent := agentBinary(t)
	one, two := sysBundle(t, agent, "1.1.0"), sysBundle(t, agent, "1.2.0")
	broken := filepath.Join(t.TempDir(), "agent")
	if err := os.WriteFile(broken, []byte("#!/bin/sh\necho 'fps-agent: error: broken on purpose' >&2\nexit 1\n"), 0o755); err != nil {
		t.Fatal(err)
	}
	three := sysBundle(t, broken, "1.3.0")
	setup := func(bundle string, args ...string) string {
		t.Helper()
		return okay(t, bundle, filepath.Join(bundle, "fps"), append([]string{"setup"}, args...)...)
	}
	const fps = "/usr/local/bin/fps"
	t.Cleanup(func() {
		if t.Failed() {
			journal, _ := sh(t, "/", "journalctl", "--no-pager", "-n", "200", "-u", sysUnits[0], "-u", sysUnits[1])
			t.Logf("journal:\n%s", journal)
		}
		sh(t, one, filepath.Join(one, "fps"), "uninstall", "--purge")
		sh(t, "/", "userdel", testOperator)
	})

	out := setup(one, "--dry-run")
	for _, p := range []string{sysRecord, "/var/lib/fps", "/opt/fixingpoint", "/etc/systemd/system/fps-agent.service"} {
		if _, err := os.Lstat(p); err == nil {
			t.Fatalf("the dry run made %s:\n%s", p, out)
		}
	}

	first := setup(one)
	wantOwners(t, map[string]string{
		sysToken:                   "root:fps 0640",
		"/etc/fps/controller.yaml": "root:root 0644",
		"/opt/fixingpoint/modules": "root:root 0755",
		"/opt/fixingpoint/modules/http1/manifest.yaml": "root:root 0644",
		"/opt/fixingpoint/1.1.0/fps-agent":             "root:root 0755",
		"/var/lib/fps":                                 "fps:fps 0750",
		"/var/lib/fps-agent":                           "fps-agent:fps-agent 0700",
	})
	group := okay(t, "/", "getent", "group", "fps")
	if !strings.HasSuffix(strings.TrimSpace(group), ":") {
		t.Errorf("the group fps has members without --operator: %s", group)
	}
	verify, _ := sh(t, "/", "systemd-analyze", "verify", "/etc/systemd/system/"+sysUnits[0], "/etc/systemd/system/"+sysUnits[1])
	t.Logf("systemd-analyze verify: %q", verify)
	if strings.Contains(verify, "fps") {
		t.Errorf("systemd-analyze verify: %s", verify)
	}
	for _, u := range sysUnits {
		okay(t, "/", "systemctl", "is-enabled", u)
	}
	// The controller has no capability, and the agent only that for low ports.
	for unit, want := range map[string]string{sysUnits[0]: "0000000000000000", sysUnits[1]: "0000000000000400"} {
		status, err := os.ReadFile("/proc/" + mainPID(t, unit) + "/status")
		if err != nil {
			t.Fatal(err)
		}
		for _, line := range strings.Split(string(status), "\n") {
			if strings.HasPrefix(line, "Uid:") || strings.HasPrefix(line, "CapEff:") {
				t.Logf("%s %s", unit, line)
			}
			if rest, ok := strings.CutPrefix(line, "CapEff:"); ok && strings.TrimSpace(rest) != want {
				t.Errorf("%s has the capabilities %s, want %s", unit, strings.TrimSpace(rest), want)
			}
		}
	}
	demo(t, fps)
	wantSecondComputer(t, fps)

	before := []string{mainPID(t, sysUnits[0]), mainPID(t, sysUnits[1])}
	okay(t, "/", "systemctl", "restart", sysUnits[0], sysUnits[1])
	waitFor(t, "the agent after the restart", func() string {
		out, code := sh(t, "/", fps, "status")
		if code == 0 && strings.Contains(out, "local") {
			return out
		}
		return ""
	})
	if after := []string{mainPID(t, sysUnits[0]), mainPID(t, sysUnits[1])}; after[0] == before[0] || after[1] == before[1] {
		t.Errorf("the processes did not change: %v %v", before, after)
	}
	demo(t, fps)

	raw, err := os.ReadFile(sysToken)
	if err != nil {
		t.Fatal(err)
	}
	token := strings.TrimSpace(string(raw))
	noToken(t, token, first)

	snap := sysSnapshot(t)
	again := setup(one)
	if !strings.Contains(again, "already installed") || !slices.Equal(snap, sysSnapshot(t)) {
		t.Errorf("a second setup changed something:\n%s\nbefore %v\nafter %v", again, snap, sysSnapshot(t))
	}

	// A user that --operator names finds the install, another one does not.
	okay(t, "/", "useradd", "--create-home", testOperator)
	// As the hint about the token says it, with the installed fps.
	okay(t, "/", fps, "setup", "--operator", testOperator)
	group = okay(t, "/", "getent", "group", "fps")
	if !strings.HasSuffix(strings.TrimSpace(group), ":"+testOperator) {
		t.Errorf("the group fps: %s", group)
	}
	work := "/home/" + testOperator
	mine := okay(t, work, "runuser", "-u", testOperator, "--", "env", "HOME="+work, fps, "demo")
	if !strings.Contains(mine, "Verdict:  passed") {
		t.Errorf("demo of the operator: %s", mine)
	}
	placed := moduleOfOperator(t, work, hasModuleTest(agent))
	other, code := sh(t, "/tmp", "runuser", "-u", "nobody", "--", fps, "run", "list")
	t.Logf("fps run list as nobody: exit %d\n%s", code, other)
	if code == 0 || !strings.Contains(other, "--operator") || strings.Contains(other, token) {
		t.Errorf("another user: exit %d %s", code, other)
	}

	runs := okay(t, "/", fps, "run", "list")
	firstRun := strings.Fields(strings.Split(runs, "\n")[1])[0]
	// An upgrade that is killed in the middle, then the version before from
	// its download: the data is that from before.
	killSetup(t, two, "start "+sysUnits[0]+" and wait")
	out, code = sh(t, "/", fps, "status")
	t.Logf("fps status after the kill: exit %d\n%s", code, out)
	if code == 0 || !strings.Contains(out, "did not finish") {
		t.Errorf("status after a killed upgrade: exit %d %s", code, out)
	}
	back1 := setup(one)
	if target, err := os.Readlink("/opt/fixingpoint/current"); err != nil || target != "1.1.0" {
		t.Errorf("current is %q, %v\n%s", target, err, back1)
	}
	if list := okay(t, "/", fps, "run", "list"); !strings.Contains(list, firstRun) {
		t.Errorf("the run %s is gone after the killed upgrade", firstRun)
	}
	demo(t, fps)

	// Killed again after the new controller ran, and then the same upgrade
	// again: what was written since the copy is undone.
	killSetup(t, two, "enroll the agent")
	const copied, written = "/var/lib/fps-setup/backup/data/configs.db", "/var/lib/fps/written-after-the-copy"
	if _, err := os.Stat(copied); err != nil {
		t.Fatalf("no copy of the data: %v", err)
	}
	if err := os.WriteFile(written, []byte("x"), 0o600); err != nil {
		t.Fatal(err)
	}
	upgraded := setup(two)
	if _, err := os.Lstat(written); err == nil {
		t.Errorf("%s is still there, so the data was not restored", written)
	}
	if _, err := os.Lstat("/var/lib/fps-setup/backup"); err == nil {
		t.Error("the copy is still there after the upgrade")
	}
	if list := okay(t, "/", fps, "run", "list"); !strings.Contains(list, firstRun) {
		t.Errorf("the run %s is gone after the second killed upgrade", firstRun)
	}
	if target, err := os.Readlink("/opt/fixingpoint/current"); err != nil || target != "1.2.0" {
		t.Errorf("current is %q, %v\n%s", target, err, upgraded)
	}
	if _, err := os.Lstat("/opt/fixingpoint/1.1.0"); err == nil {
		t.Error("the upgrade left the version before")
	}
	kept := func() {
		t.Helper()
		if list := okay(t, "/", fps, "run", "list"); !strings.Contains(list, firstRun) {
			t.Errorf("the run %s is gone", firstRun)
		}
		if now, err := os.ReadFile(sysToken); err != nil || string(now) != string(raw) {
			t.Errorf("the token changed: %v", err)
		}
	}
	kept()
	demo(t, fps)
	// An upgrade keeps the ports open for the second computer.
	wantOpenPorts(t)

	for _, u := range sysUnits {
		okay(t, "/", "systemctl", "is-enabled", u)
	}

	// An upgrade that does not come up goes back.
	back, code := sh(t, three, filepath.Join(three, "fps"), "setup")
	t.Logf("setup of a broken 1.3.0: exit %d\n%s", code, back)
	if code != 1 || !strings.Contains(back, "version 1.2.0 is installed and runs again") {
		t.Errorf("a broken upgrade: exit %d", code)
	}
	if target, err := os.Readlink("/opt/fixingpoint/current"); err != nil || target != "1.2.0" {
		t.Errorf("current is %q, %v", target, err)
	}
	for _, p := range []string{"/opt/fixingpoint/1.3.0", "/var/lib/fps-setup/backup"} {
		if _, err := os.Lstat(p); err == nil {
			t.Errorf("the broken upgrade left %s", p)
		}
	}
	kept()
	demo(t, fps)

	var record struct{ Files, Dirs []string }
	data, err := os.ReadFile(sysRecord)
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, &record); err != nil {
		t.Fatal(err)
	}
	gone := func(kept ...string) {
		t.Helper()
		for _, p := range append(record.Files, record.Dirs...) {
			if _, err := os.Lstat(p); err == nil && !slices.Contains(kept, p) {
				t.Errorf("uninstall left %s of the record", p)
			}
		}
		for _, u := range sysUnits {
			if out, code := sh(t, "/", "systemctl", "is-active", u); code == 0 {
				t.Errorf("%s is still %s", u, out)
			}
		}
		t.Logf("%d files and %d directories of the record are gone", len(record.Files), len(record.Dirs))
	}
	// The module of the operator is not of setup: uninstall keeps it and says
	// so. Then the test takes it away, with the directories that were kept for
	// it, which must hold nothing else.
	said := okay(t, one, filepath.Join(one, "fps"), "uninstall")
	modules := filepath.Dir(placed)
	if want := "keep " + modules + ", which holds files that setup did not write: " + moduleName; !strings.Contains(said, want) {
		t.Errorf("uninstall does not say %q:\n%s", want, said)
	}
	if _, err := os.Stat(placed + "/manifest.yaml"); err != nil {
		t.Errorf("uninstall removed the module of the operator: %v", err)
	}
	if err := os.RemoveAll(placed); err != nil {
		t.Fatal(err)
	}
	for _, dir := range []string{modules, filepath.Dir(modules)} {
		if err := os.Remove(dir); err != nil {
			t.Error(err)
		}
	}
	// The configuration that agent add changed stays, like one that was edited
	// by hand: without --purge it may hold what the second computer needs.
	gone("/etc/fps", "/etc/fps/controller.yaml")
	wantOpenPorts(t)
	if _, err := os.Stat("/var/lib/fps/configs.db"); err != nil {
		t.Errorf("uninstall removed the data: %v", err)
	}
	setup(two)
	if list := okay(t, "/", fps, "run", "list"); !strings.Contains(list, firstRun) {
		t.Errorf("the run %s is gone after a new setup", firstRun)
	}
	okay(t, "/", fps, "uninstall", "--purge")
	gone()
	for _, p := range []string{"/var/lib/fps", "/var/lib/fps-agent", "/var/lib/fps-setup", "/etc/fps", "/opt/fixingpoint"} {
		if _, err := os.Lstat(p); err == nil {
			t.Errorf("--purge left %s", p)
		}
	}
	for _, name := range []string{"fps", "fps-agent"} {
		if out, code := sh(t, "/", "getent", "passwd", name); code == 0 {
			t.Errorf("--purge left the user: %s", out)
		}
		if out, code := sh(t, "/", "getent", "group", name); code == 0 {
			t.Errorf("--purge left the group: %s", out)
		}
	}
	if newAgent := newAgentBinary(t); newAgent != "" {
		testLockedOutAgent(t, fps, newAgent)
	}
}
