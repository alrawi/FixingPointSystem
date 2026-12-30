// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G302, G304, G306: the bundle is made for another user to read and run.
package e2e

// The tests of fps up, demo, and down build a bundle directory as a user
// unpacks it, with fps and the controller of the checkout, an agent, and module
// trees of the checkout. The agent is a Rust program that this module does not
// build: FPS_E2E_AGENT names a built one, for example that of a release.
// Without it the tests that need it skip, and with FPS_REQUIRE_AGENT=1 they
// fail. A test that runs as root runs the programs as the user nobody, because
// fps up refuses root.

import (
	"crypto/sha256"
	"encoding/hex"
	"fmt"
	"io/fs"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"strconv"
	"strings"
	"syscall"
	"testing"
	"time"
)

const nobody = 65534

func agentBinary(t *testing.T) string {
	t.Helper()
	p := os.Getenv("FPS_E2E_AGENT")
	why := "FPS_E2E_AGENT does not name an fps-agent binary"
	if p != "" {
		_, err := os.Stat(p)
		if err == nil {
			return p
		}
		why = "FPS_E2E_AGENT: " + err.Error()
	}
	if os.Getenv("FPS_REQUIRE_AGENT") == "1" {
		t.Fatal(why + ", and FPS_REQUIRE_AGENT=1")
	}
	t.Skip(why + ", so the tests of the local install with an agent skip")
	return ""
}

// install is a bundle directory with a home of its own.
type install struct {
	dir, bundle, home, work string
	port                    int
}

// newInstall builds the bundle with the given agent program.
func newInstall(t *testing.T, agent string) *install {
	t.Helper()
	if skipReason != "" {
		t.Skip(skipReason)
	}
	// Not t.TempDir, whose parents another user cannot enter.
	dir, err := os.MkdirTemp("", "fps-local-")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = os.RemoveAll(dir) })
	in := &install{
		dir: dir, bundle: filepath.Join(dir, "bundle"), home: filepath.Join(dir, "home"),
		work: filepath.Join(dir, "work"), port: freePorts(t),
	}
	for _, d := range []string{in.bundle, in.home, in.work, filepath.Join(in.bundle, "modules")} {
		if err := os.MkdirAll(d, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	for name, src := range map[string]string{"fps": bins.fps, "fps-controller": bins.controller, "fps-agent": agent} {
		data, err := os.ReadFile(src)
		if err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(in.bundle, name), data, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	for _, m := range []string{"content", "dns", "http1"} {
		out := filepath.Join(in.bundle, "modules", m)
		if err := os.CopyFS(out, os.DirFS(filepath.Join("../../modules", m))); err != nil {
			t.Fatal(err)
		}
		if err := os.RemoveAll(filepath.Join(out, "native", "target")); err != nil {
			t.Fatal(err)
		}
	}
	writeSums(t, in.bundle)
	if err := os.Chmod(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	if os.Geteuid() == 0 {
		for _, d := range []string{in.home, in.work} {
			if err := os.Chown(d, nobody, nobody); err != nil {
				t.Fatal(err)
			}
		}
	}
	// Whatever a failed test leaves behind.
	t.Cleanup(func() {
		if t.Failed() {
			for _, name := range []string{"controller.log", "agent.log"} {
				data, _ := os.ReadFile(filepath.Join(in.state(), name))
				t.Logf("%s:\n%s", name, data)
			}
		}
		in.fps(t, "down")
	})
	return in
}

func writeSums(t *testing.T, dir string) {
	t.Helper()
	var sums strings.Builder
	err := fs.WalkDir(os.DirFS(dir), ".", func(p string, e fs.DirEntry, err error) error {
		if err != nil || e.IsDir() || p == "SHA256SUMS" {
			return err
		}
		data, err := os.ReadFile(filepath.Join(dir, p))
		sum := sha256.Sum256(data)
		fmt.Fprintf(&sums, "%s  %s\n", hex.EncodeToString(sum[:]), p)
		return err
	})
	if err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "SHA256SUMS"), []byte(sums.String()), 0o644); err != nil {
		t.Fatal(err)
	}
}

// freePorts returns the first of three free ports, outside the defaults.
func freePorts(t *testing.T) int {
	t.Helper()
	for p := 21000 + os.Getpid()%5000; p < 40000; p += 3 {
		var ls []net.Listener
		for i := range 3 {
			l, err := net.Listen("tcp4", "127.0.0.1:"+strconv.Itoa(p+i))
			if err != nil {
				break
			}
			ls = append(ls, l)
		}
		for _, l := range ls {
			_ = l.Close()
		}
		if len(ls) == 3 {
			return p
		}
	}
	t.Fatal("no three free ports")
	return 0
}

func (in *install) state() string {
	return filepath.Join(in.home, ".local", "state", "fixingpoint")
}

// command runs a shell line in the work directory, as the user, with nothing in
// the environment but HOME and PATH.
func (in *install) command(env []string, line string) *exec.Cmd {
	cmd := exec.Command("/bin/sh", "-c", line)
	cmd.Dir = in.work
	cmd.Env = append([]string{"HOME=" + in.home, "PATH=/usr/bin:/bin"}, env...)
	cmd.SysProcAttr = &syscall.SysProcAttr{Setsid: true}
	if os.Geteuid() == 0 {
		cmd.SysProcAttr.Credential = &syscall.Credential{Uid: nobody, Gid: nobody}
	}
	return cmd
}

func (in *install) run(t *testing.T, env []string, args ...string) out {
	t.Helper()
	cmd := in.command(env, `exec "$0" "$@"`)
	cmd.Args = append(cmd.Args, filepath.Join(in.bundle, "fps"))
	cmd.Args = append(cmd.Args, args...)
	var stdout, stderr lockedBuffer
	cmd.Stdout, cmd.Stderr = &stdout, &stderr
	cmd.WaitDelay = 10 * time.Second
	err := cmd.Run()
	if cmd.ProcessState == nil {
		t.Fatalf("fps %v: %v", args, err)
	}
	shown := stdout.String()
	if len(args) > 0 && args[0] == "token" {
		shown = "(not logged)\n"
	}
	t.Logf("fps %s: exit %d\n%s%s", strings.Join(args, " "), cmd.ProcessState.ExitCode(), shown, stderr.String())
	return out{code: cmd.ProcessState.ExitCode(), stdout: stdout.String(), stderr: stderr.String()}
}

func (in *install) fps(t *testing.T, args ...string) out {
	t.Helper()
	return in.run(t, nil, args...)
}

func (in *install) up(t *testing.T) out {
	t.Helper()
	return in.fps(t, "up", "--port", strconv.Itoa(in.port))
}

// pids returns the running processes whose command line names the state
// directory, by their program name.
func (in *install) pids(t *testing.T) map[string]int {
	t.Helper()
	found := map[string]int{}
	procs, err := os.ReadDir("/proc")
	if err != nil {
		t.Fatal(err)
	}
	for _, p := range procs {
		pid, err := strconv.Atoi(p.Name())
		if err != nil {
			continue
		}
		cmdline, err := os.ReadFile("/proc/" + p.Name() + "/cmdline")
		if err != nil || !strings.Contains(string(cmdline), in.state()+"/") {
			continue
		}
		argv0, _, _ := strings.Cut(string(cmdline), "\x00")
		found[filepath.Base(argv0)] = pid
	}
	return found
}

// noSecret fails when the token is on a command line or in a file of the
// install other than its own.
func (in *install) noSecret(t *testing.T, token string) {
	t.Helper()
	procs, _ := filepath.Glob("/proc/[0-9]*/cmdline")
	for _, p := range procs {
		if data, err := os.ReadFile(p); err == nil && strings.Contains(string(data), token) {
			t.Errorf("the token is on the command line of %s", p)
		}
	}
	err := filepath.WalkDir(in.dir, func(p string, e fs.DirEntry, err error) error {
		if err != nil || !e.Type().IsRegular() || p == filepath.Join(in.state(), "token") {
			return nil //nolint:nilerr // a socket or a file that went away
		}
		if data, err := os.ReadFile(p); err == nil && strings.Contains(string(data), token) {
			t.Errorf("the token is in %s", p)
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
}

func kill(t *testing.T, in *install, name string) {
	t.Helper()
	pid := in.pids(t)[name]
	if pid == 0 {
		t.Fatalf("no %s to kill", name)
	}
	if err := syscall.Kill(pid, syscall.SIGKILL); err != nil {
		t.Fatal(err)
	}
	waitFor(t, name+" gone", func() string {
		if in.pids(t)[name] == 0 {
			return "gone"
		}
		return ""
	})
}

func contains(t *testing.T, o out, parts ...string) {
	t.Helper()
	for _, p := range parts {
		if !strings.Contains(o.stdout+o.stderr, p) {
			t.Errorf("the output lacks %q:\n%s%s", p, o.stdout, o.stderr)
		}
	}
}

func TestLocalInstall(t *testing.T) {
	in := newInstall(t, agentBinary(t))

	// up, from a shell whose whole session is hung up afterwards.
	shell := in.command(nil, fmt.Sprintf("%s up --port %d && sleep 60", filepath.Join(in.bundle, "fps"), in.port))
	var up lockedBuffer
	shell.Stdout, shell.Stderr = &up, &up
	if err := shell.Start(); err != nil {
		t.Fatal(err)
	}
	waitFor(t, "end of fps up", func() string {
		if strings.Contains(up.String(), "Stop:") {
			return "up"
		}
		return ""
	})
	t.Logf("fps up:\n%s", up.String())
	if err := syscall.Kill(-shell.Process.Pid, syscall.SIGHUP); err != nil {
		t.Fatal(err)
	}
	_ = shell.Wait()
	time.Sleep(500 * time.Millisecond)
	pids := in.pids(t)
	if pids["fps-controller"] == 0 || pids["fps-agent"] == 0 {
		t.Fatalf("after the hang up of the shell only %v run", pids)
	}
	url := fmt.Sprintf("http://127.0.0.1:%d/", in.port)
	contains(t, out{stdout: up.String()}, url, "./fps token", "./fps demo", "./fps down")

	data, err := os.ReadFile(filepath.Join(in.state(), "token"))
	if err != nil {
		t.Fatal(err)
	}
	token := strings.TrimSpace(string(data))
	for name, mode := range map[string]os.FileMode{"": 0o700, "token": 0o600, "controller.yaml": 0o600, "state.json": 0o600, "controller.log": 0o600, "agent.log": 0o600} {
		st, err := os.Stat(filepath.Join(in.state(), name))
		if err != nil {
			t.Fatal(err)
		}
		if st.Mode().Perm() != mode {
			t.Errorf("mode of %q = %o, want %o", name, st.Mode().Perm(), mode)
		}
	}
	if strings.Contains(up.String(), token) {
		t.Error("fps up printed the token")
	}
	in.noSecret(t, token)
	for i := range 3 {
		wantLoopbackOnly(t, in.port+i)
	}

	o := in.up(t).expect(t, "second up", 0)
	contains(t, o, "already running")
	if again := in.pids(t); again["fps-controller"] != pids["fps-controller"] || again["fps-agent"] != pids["fps-agent"] {
		t.Errorf("the second up replaced %v by %v", pids, again)
	}
	in.fps(t, "run", "list").expect(t, "run list without settings", 0)
	o = in.fps(t, "token").expect(t, "token", 0)
	if o.stdout != token+"\n" {
		t.Error("fps token does not print the token")
	}
	contains(t, in.fps(t, "status").expect(t, "status", 0), url, "online      local", "controller.log", "agent.log")

	o = in.fps(t, "demo").expect(t, "demo", 0)
	contains(t, o, "Verdict:  passed", filepath.Join(in.work, "report.html"))
	report, err := os.ReadFile(filepath.Join(in.work, "report.html"))
	if err != nil || !strings.Contains(string(report), "<html") {
		t.Fatalf("report.html: %v", err)
	}

	// A token of another controller in the environment wins and is explained.
	o = in.run(t, []string{"FPS_TOKEN=0123456789abcdef0123"}, "run", "list").expect(t, "wrong token", 3)
	contains(t, o, "overrides the token of the local install")

	// An agent that died.
	config := strings.TrimSpace(in.fps(t, "config", "upload", filepath.Join(in.state(), "demo.yaml")).expect(t, "upload", 0).stdout)
	contains(t, in.fps(t, "run", "start", config, "--watch").expect(t, "start without --agent", 0), "using the only online agent: local")
	// The traffic of a run in a file.
	o = in.fps(t, "run", "start", config, "--capture", "run.pcapng").expect(t, "start with a capture", 0)
	contains(t, o, "wrote run.pcapng")
	// CI runs this with the agent of 1.0.0, which reports no losses.
	if !strings.Contains(o.stderr, "The file holds every session that began while the capture ran.") && !strings.Contains(o.stderr, "This agent does not say whether sessions are missing") {
		t.Errorf("nothing says whether the capture is whole: %q", o.stderr)
	}
	if data, err := os.ReadFile(filepath.Join(in.work, "run.pcapng")); err != nil || len(data) < 1<<20 || !strings.HasPrefix(string(data), "\x0a\x0d\x0d\x0a") {
		t.Errorf("the capture has %d bytes and is no pcapng file of the sample test, %v", len(data), err)
	}
	kill(t, in, "fps-agent")
	o = in.fps(t, "run", "start", config, "--agent", "local").expect(t, "start with a dead agent", 5)
	contains(t, o, "agent offline", "./fps up", filepath.Join(in.state(), "agent.log"))
	contains(t, in.fps(t, "status").expect(t, "status without an agent", 1), "agent       not running")
	in.up(t).expect(t, "up repairs the agent", 0)
	in.fps(t, "status").expect(t, "status after the repair", 0)

	// A controller that died. The token is not sent to whatever holds its port.
	kill(t, in, "fps-controller")
	contains(t, in.fps(t, "run", "list").expect(t, "run list without a controller", 6), "./fps up")
	in.up(t).expect(t, "up repairs the controller", 0)
	in.fps(t, "status").expect(t, "status after the second repair", 0)

	contains(t, in.fps(t, "down").expect(t, "down", 0), "stopped the agent", "stopped the controller")
	if left := in.pids(t); len(left) != 0 {
		t.Errorf("down left %v", left)
	}
	if _, err := os.Stat(filepath.Join(in.state(), "data", "pki", "ca.crt")); err != nil {
		t.Errorf("down did not keep the data: %v", err)
	}
	contains(t, in.fps(t, "down").expect(t, "second down", 0), "Nothing is running")
	contains(t, in.fps(t, "run", "list").expect(t, "run list after down", 6), "./fps up")
	in.noSecret(t, token)
}

// wantLoopbackOnly fails when the port also answers on another address.
func wantLoopbackOnly(t *testing.T, port int) {
	t.Helper()
	addrs, err := net.InterfaceAddrs()
	if err != nil {
		t.Fatal(err)
	}
	for _, a := range addrs {
		ip, ok := a.(*net.IPNet)
		if !ok || ip.IP.IsLoopback() || ip.IP.To4() == nil {
			continue
		}
		c, err := net.DialTimeout("tcp", net.JoinHostPort(ip.IP.String(), strconv.Itoa(port)), time.Second)
		if err == nil {
			_ = c.Close()
			t.Errorf("port %d answers on %s", port, ip.IP)
		}
	}
}

func TestUpRefusals(t *testing.T) {
	// These stop before a program starts, so any file serves as the agent.
	in := newInstall(t, "/bin/true")
	if os.Geteuid() == 0 {
		cmd := exec.Command(filepath.Join(in.bundle, "fps"), "up")
		cmd.Env = []string{"HOME=" + in.home}
		data, _ := cmd.CombinedOutput()
		if cmd.ProcessState.ExitCode() != 1 || !strings.Contains(string(data), "fps setup") {
			t.Errorf("up as root: exit %d: %s", cmd.ProcessState.ExitCode(), data)
		}
	}

	l, err := net.Listen("tcp4", "127.0.0.1:"+strconv.Itoa(in.port+1))
	if err != nil {
		t.Fatal(err)
	}
	o := in.up(t).expect(t, "up with a busy port", 1)
	contains(t, o, fmt.Sprintf("port %d is in use by", in.port+1), "--port")
	if err := l.Close(); err != nil {
		t.Fatal(err)
	}

	manifest := filepath.Join(in.bundle, "modules", "dns", "manifest.yaml")
	if err := os.WriteFile(manifest, []byte("changed\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	contains(t, in.up(t).expect(t, "up with a damaged file", 1), manifest, "damaged", "unpack")

	agent := filepath.Join(in.bundle, "fps-agent")
	if err := os.Chmod(agent, 0o644); err != nil {
		t.Fatal(err)
	}
	contains(t, in.up(t).expect(t, "up with an agent that may not run", 1), "chmod +x "+agent)
	if err := os.Remove(agent); err != nil {
		t.Fatal(err)
	}
	contains(t, in.up(t).expect(t, "up without an agent", 1), agent, "missing")
	contains(t, in.fps(t, "demo").expect(t, "demo before up", 1), "./fps up")
	contains(t, in.fps(t, "status").expect(t, "status before up", 1), "./fps up")
}

func TestUpWithABrokenAgent(t *testing.T) {
	// An agent that exits at once, as on a system that it does not support.
	script := filepath.Join(t.TempDir(), "agent")
	if err := os.WriteFile(script, []byte("#!/bin/sh\necho 'fps-agent: error: this agent is broken' >&2\nexit 1\n"), 0o755); err != nil {
		t.Fatal(err)
	}
	in := newInstall(t, script)
	o := in.up(t).expect(t, "up with a broken agent", 1)
	contains(t, o, "stopped right after its start", filepath.Join(in.state(), "agent.log"), "this agent is broken")
	if left := in.pids(t); len(left) != 0 {
		t.Errorf("a failed up left %v", left)
	}
}
