// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G301, G302, G304, G306: the test trees are made to be read.
package fpscli

// fps setup and uninstall against a directory that stands for "/", with fakes
// of the programs of the system. Nothing here needs root or changes the host.

import (
	"bytes"
	"cmp"
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io/fs"
	"maps"
	"net"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"syscall"
	"testing"
	"time"
)

type fakeUser struct {
	uid, gid    int
	home, shell string
}

type fakeHost struct {
	t       *testing.T
	root    string
	users   map[string]fakeUser
	groups  map[string][]string // members
	gids    map[string]int
	modules map[string]bool // archives that the controller has
	calls   []string
	// failAgent and failController make that wait fail for a version.
	failAgent, failController string
	busyPort                  int
	enabled, active           map[string]bool
	conflict                  bool // the controller has the module version already
	free                      uint64
	// What fps agent add sees: the agents online, a run that has not ended,
	// and whether the controller fails with the ports open or does not answer.
	online             []string
	activeRun          string
	failOpen, failDial bool
	revoked            string
	// down is a controller that does not run, and runAsErr fails a command
	// that runs as another user.
	// hostOps replaces ops() when a test changes one of them.
	hostOps  *hostOps
	down     bool
	runAsErr error
	// lockedOut is an agent whose certificate the controller refuses: it is
	// online again only after a start with an enrollment token.
	lockedOut bool
	// apiDown makes the look at the agent fail until the controller is
	// waited for.
	apiDown bool
}

func newFakeHost(t *testing.T) *fakeHost {
	t.Helper()
	root := t.TempDir()
	for _, d := range []string{"run/systemd/system", "var/lib", "etc/systemd/system", "usr/local/bin", "opt"} {
		if err := os.MkdirAll(filepath.Join(root, d), 0o755); err != nil {
			t.Fatal(err)
		}
	}
	me := os.Getuid()
	return &fakeHost{
		t: t, root: root,
		users:   map[string]fakeUser{"root": {0, 0, "/root", "/bin/bash"}, "alice": {1000, 1000, "/home/alice", "/bin/bash"}},
		groups:  map[string][]string{"root": nil, "alice": nil, "tester": nil},
		gids:    map[string]int{"root": 0, "alice": 1000, "tester": os.Getgid()},
		modules: map[string]bool{},
		enabled: map[string]bool{}, active: map[string]bool{},
		calls: []string{fmt.Sprint("uid ", me)},
	}
}

func (f *fakeHost) passwdLine(name string) string {
	u := f.users[name]
	return fmt.Sprintf("%s:x:%d:%d::%s:%s\n", name, u.uid, u.gid, u.home, u.shell)
}

// current is the version that the link "current" of the fake root names.
func (f *fakeHost) current() string {
	v, _ := os.Readlink(filepath.Join(f.root, currentDir))
	return v
}

func (f *fakeHost) run(_ context.Context, name string, args ...string) ([]byte, error) {
	f.calls = append(f.calls, filepath.Base(name)+" "+strings.Join(args, " "))
	switch filepath.Base(name) {
	case "getent":
		if args[0] == "passwd" {
			if len(args) == 1 {
				var all strings.Builder
				for n := range f.users {
					all.WriteString(f.passwdLine(n))
				}
				return []byte(all.String()), nil
			}
			for n, u := range f.users {
				if n == args[1] || strconv.Itoa(u.uid) == args[1] {
					return []byte(f.passwdLine(n)), nil
				}
			}
			if args[1] == strconv.Itoa(os.Getuid()) {
				return []byte(fmt.Sprintf("tester:x:%d:%d::/h:/bin/sh\n", os.Getuid(), os.Getgid())), nil
			}
			return nil, errNoEntry
		}
		for n, m := range f.groups {
			if n == args[1] || strconv.Itoa(f.gids[n]) == args[1] {
				return []byte(fmt.Sprintf("%s:x:%d:%s\n", n, f.gids[n], strings.Join(m, ","))), nil
			}
		}
		return nil, errNoEntry
	case "useradd":
		n := args[len(args)-1]
		id := 900 + len(f.users)
		f.users[n], f.groups[n], f.gids[n] = fakeUser{id, id, "/x", "/usr/sbin/nologin"}, nil, id
	case "userdel":
		delete(f.users, args[0])
		delete(f.groups, args[0])
	case "groupdel":
		delete(f.groups, args[0])
	case "usermod":
		f.groups[args[2]] = append(f.groups[args[2]], args[3])
	case "gpasswd":
		f.groups[args[2]] = slices.DeleteFunc(f.groups[args[2]], func(m string) bool { return m == args[1] })
	case "systemctl":
		return nil, f.systemctl(args)
	case controllerName:
		if args[0] == "revoke" {
			return []byte(f.revoked), nil
		}
		return []byte("fps-enroll-SECRET\n"), nil
	}
	return nil, nil
}

func (f *fakeHost) systemctl(args []string) error {
	verb, rest := args[0], slices.DeleteFunc(slices.Clone(args[1:]), func(a string) bool { return strings.HasPrefix(a, "-") })
	for _, unit := range rest {
		there := exists(filepath.Join(f.root, unitDir, unit))
		switch verb {
		case "enable", "start", "restart":
			if !there {
				return fmt.Errorf("unit %s does not exist", unit)
			}
			if verb == "enable" {
				f.enabled[unit] = true
			} else {
				f.active[unit] = true
			}
		case "disable":
			delete(f.enabled, unit)
			if slices.Contains(args, "--now") {
				delete(f.active, unit)
			}
		case "stop":
			delete(f.active, unit)
		case "is-enabled":
			if !f.enabled[unit] {
				return errors.New("disabled")
			}
		case "is-active":
			if !f.active[unit] {
				return errors.New("inactive")
			}
		}
	}
	return nil
}

func (f *fakeHost) ops() *hostOps {
	return &hostOps{
		run: f.run,
		runAs: func(ctx context.Context, uid, gid int, name string, args ...string) ([]byte, error) {
			if u := f.users[ctlUser]; uid != u.uid || gid != u.gid {
				return nil, fmt.Errorf("%s ran as %d:%d and not as the user fps", name, uid, gid)
			}
			if f.runAsErr != nil {
				return nil, f.runAsErr
			}
			return f.run(ctx, name, args...)
		},
		chown: func(*os.File, int, int) error { return nil },
		busy: func(p int) string {
			if p == f.busyPort {
				return "the program \"other\""
			}
			return ""
		},
		localAddrs: func() ([]net.IP, error) {
			return []net.IP{net.ParseIP("127.0.0.1"), net.ParseIP("10.10.0.1"), net.ParseIP("10.20.0.1"), net.ParseIP("fe80::1")}, nil
		},
		controllerState: func(context.Context, *record) ([]string, string, error) {
			if f.down {
				return nil, "", errors.New("the controller of the permanent install does not run")
			}
			return f.online, f.activeRun, nil
		},
		dialTLS: func(context.Context, string, []byte) error {
			if f.failDial {
				return errors.New("connection refused")
			}
			return nil
		},
		waitController: func(context.Context, *record) error {
			if cfg, _ := os.ReadFile(filepath.Join(f.root, configPath)); f.failOpen && strings.Contains(string(cfg), "0.0.0.0") {
				return errors.New("the controller is not ready")
			}
			f.apiDown = false
			// A new version may change the data.
			pki := filepath.Join(f.root, ctlData, "pki")
			if err := os.MkdirAll(pki, 0o755); err != nil {
				return err
			}
			// A test may have planted something else there.
			ca := filepath.Join(pki, "ca.crt")
			if st, err := os.Lstat(ca); err != nil || st.Mode().IsRegular() {
				if err := os.WriteFile(ca, []byte("-----BEGIN CERTIFICATE-----\n"), 0o644); err != nil {
					return err
				}
			}
			if err := os.WriteFile(filepath.Join(f.root, ctlData, "configs.db"), []byte("written by "+f.current()), 0o644); err != nil {
				return err
			}
			if f.current() == f.failController {
				return errors.New("the controller is not ready")
			}
			return nil
		},
		waitAgent: func(context.Context, *record) error {
			if f.apiDown {
				return errors.New("the API does not answer")
			}
			if f.current() == f.failAgent {
				return errors.New("the agent is not online")
			}
			if f.lockedOut {
				if !exists(filepath.Join(f.root, enrollTokenPath)) || !slices.Contains(f.calls, "systemctl restart "+agentUnit) {
					return errors.New("the agent is not online")
				}
				f.lockedOut = false
			}
			return nil
		},
		upload: func(_ context.Context, _ *record, archive []byte) (bool, error) {
			key := fmt.Sprintf("%x", sha256.Sum256(archive))
			added := !f.modules[key] && !f.conflict
			f.modules[key] = true
			return added, nil
		},
		controllerHolds: func(*record) bool { return true },
		// The tests run hundreds of setups; the order of the syncs has its
		// own test.
		sync:   func(*os.File) error { return nil },
		rename: os.Rename,
		free: func(string) (uint64, error) {
			if f.free > 0 {
				return f.free, nil
			}
			return 1 << 40, nil
		},
	}
}

// fakeBundle makes an unpacked download.
func fakeBundle(t *testing.T, version string) string {
	t.Helper()
	dir := filepath.Join(t.TempDir(), "bundle")
	files := map[string]string{
		"fps": "client " + version, controllerName: "controller " + version, agentName: "agent " + version,
		"modules/http1/manifest.yaml": "name: http1\nversion: " + version + "\n",
		"modules/http1/scen/a.yaml":   "a " + version,
	}
	var sums strings.Builder
	// Sorted, so that the same version twice gives the same SHA256SUMS.
	for _, name := range slices.Sorted(maps.Keys(files)) {
		content := files[name]
		p := filepath.Join(dir, name)
		if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(p, []byte(content), 0o755); err != nil {
			t.Fatal(err)
		}
		sum := sha256.Sum256([]byte(content))
		fmt.Fprintf(&sums, "%s  %s\n", hex.EncodeToString(sum[:]), name)
	}
	if err := os.WriteFile(filepath.Join(dir, sumsName), []byte(sums.String()), 0o644); err != nil {
		t.Fatal(err)
	}
	return dir
}

func (f *fakeHost) exec(bundle, version string, args ...string) (int, string) {
	var out bytes.Buffer
	code := Execute(f.t.Context(), args, Env{
		Stdout: &out, Stderr: &out, Version: version,
		Executable: filepath.Join(bundle, "fps"),
		Geteuid:    func() int { return 0 },
		Getenv: func(k string) string {
			if k == "SUDO_UID" {
				return strconv.Itoa(os.Getuid())
			}
			return ""
		},
		root: f.root, host: cmp.Or(f.hostOps, f.ops()),
	})
	return code, out.String()
}

func (f *fakeHost) must(bundle, version string, args ...string) string {
	f.t.Helper()
	code, out := f.exec(bundle, version, args...)
	if code != ExitOK {
		f.t.Fatalf("fps %v: exit %d\n%s", args, code, out)
	}
	return out
}

// tree lists what the fake root holds, without the lock of /run.
func (f *fakeHost) tree() []string {
	f.t.Helper()
	var out []string
	err := filepath.WalkDir(f.root, func(p string, e fs.DirEntry, err error) error {
		if err != nil || p == filepath.Join(f.root, lockPath) {
			return err
		}
		line := strings.TrimPrefix(p, f.root)
		switch {
		case e.Type()&fs.ModeSymlink != 0:
			t, _ := os.Readlink(p)
			line += " -> " + t
		case e.Type().IsRegular():
			data, _ := os.ReadFile(p)
			st, _ := os.Stat(p)
			line += fmt.Sprintf(" %o %x", st.Mode().Perm(), sha256.Sum256(data))
		}
		out = append(out, line)
		return nil
	})
	if err != nil {
		f.t.Fatal(err)
	}
	return out
}

func (f *fakeHost) read(p string) string {
	data, err := os.ReadFile(filepath.Join(f.root, p))
	if err != nil {
		f.t.Fatal(err)
	}
	return string(data)
}

func (f *fakeHost) mode(p string) os.FileMode {
	st, err := os.Stat(filepath.Join(f.root, p))
	if err != nil {
		f.t.Fatal(err)
	}
	return st.Mode().Perm()
}

func wantSame(t *testing.T, what string, before, after []string) {
	t.Helper()
	if !slices.Equal(before, after) {
		t.Errorf("%s:\nbefore:\n%s\nafter:\n%s", what, strings.Join(before, "\n"), strings.Join(after, "\n"))
	}
}

func wantAll(t *testing.T, out string, parts ...string) {
	t.Helper()
	for _, p := range parts {
		if !strings.Contains(out, p) {
			t.Errorf("the output lacks %q:\n%s", p, out)
		}
	}
}

func TestSetupDryRun(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	before := f.tree()
	out := f.must(b, "1.1.0", "setup", "--dry-run", "--operator", "alice")
	wantSame(t, "a dry run changed something", before, f.tree())
	wantAll(t, out, "would create the system user and group fps", "would write the units", "would add the user alice", "nothing was changed")
	for _, c := range f.calls {
		if strings.HasPrefix(c, "user") || strings.HasPrefix(c, "systemctl") {
			t.Errorf("a dry run ran %s", c)
		}
	}
}

func TestSetupAndUninstall(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	clean := f.tree()
	out := f.must(b, "1.1.0", "setup")
	wantAll(t, out, "installed and running", "root only")
	token := strings.TrimSpace(f.read(tokenPath))
	if len(token) != 64 || strings.Contains(out, token) || strings.Contains(out, "SECRET") {
		t.Errorf("token %d characters, or a secret in the output:\n%s", len(token), out)
	}
	for p, want := range map[string]os.FileMode{
		tokenPath: 0o640, configPath: 0o644, recordPath: 0o644,
		modulesDir: 0o755, modulesDir + "/http1/manifest.yaml": 0o644,
		optDir + "/1.1.0/fps": 0o755, ctlData: 0o750, agentData: 0o700,
	} {
		if got := f.mode(p); got != want {
			t.Errorf("%s has mode %o, want %o", p, got, want)
		}
	}
	if len(f.groups[ctlUser]) != 0 {
		t.Errorf("the group fps has members without --operator: %v", f.groups[ctlUser])
	}
	if exists(filepath.Join(f.root, enrollTokenPath)) || exists(filepath.Join(f.root, backupDir)) {
		t.Error("the enrollment token or a copy of the data is left")
	}
	for _, u := range []string{controllerUnit, agentUnit} {
		text := f.read(unitDir + "/" + u)
		if strings.Contains(text, token) || !strings.Contains(text, "Restart=on-failure") ||
			!strings.Contains(text, "After=network-online.target") || strings.Contains(text, "/run/fps") {
			t.Errorf("%s:\n%s", u, text)
		}
	}

	before := f.tree()
	wantAll(t, f.must(b, "1.1.0", "setup"), "already installed; nothing else was changed")
	wantSame(t, "a second setup changed something", before, f.tree())

	wantAll(t, f.must(b, "1.1.0", "setup", "--operator", "alice"), "root and alice")
	if !slices.Equal(f.groups[ctlUser], []string{"alice"}) {
		t.Errorf("members %v", f.groups[ctlUser])
	}
	if got := f.must(b, "1.1.0", "token"); !strings.Contains(got, token) {
		t.Errorf("fps token does not find the permanent install:\n%s", got)
	}

	// A file that setup did not write stays.
	own := filepath.Join(f.root, modulesDir, "mine")
	if err := os.MkdirAll(own, 0o755); err != nil {
		t.Fatal(err)
	}
	out = f.must(b, "1.1.0", "uninstall")
	wantAll(t, out, "The data is kept", "keep "+modulesDir+", which holds files that setup did not write: mine\n")
	for _, p := range []string{recordPath, tokenPath, configPath, caPath, linkPath, currentDir, optDir + "/1.1.0", unitDir + "/" + agentUnit, etcDir} {
		if _, err := os.Lstat(filepath.Join(f.root, p)); err == nil {
			t.Errorf("uninstall left %s", p)
		}
	}
	if !exists(filepath.Join(f.root, ctlData, "configs.db")) || f.users[ctlUser].uid == 0 || len(f.groups[ctlUser]) != 0 || !exists(own) {
		t.Errorf("data, user, or own module gone, or an operator left: %v", f.groups[ctlUser])
	}

	// Set up again over the kept data, then remove everything.
	f.must(b, "1.1.0", "setup")
	if err := os.RemoveAll(own); err != nil {
		t.Fatal(err)
	}
	f.must(b, "1.1.0", "uninstall", "--purge")
	wantSame(t, "uninstall --purge left something", clean, f.tree())
	if _, ok := f.users[ctlUser]; ok {
		t.Error("--purge left the user fps")
	}
	if _, ok := f.users[agentUser]; ok {
		t.Error("--purge left the user fps-agent")
	}
}

// Bug #1015: the agent local is locked out, because its certificate expired
// longer ago than the controller renews it. A second setup of the same
// version repairs it, and so does an upgrade.
func TestSetupEnrollsALockedOutAgentAgain(t *testing.T) {
	for _, next := range []string{"1.1.0", "1.2.0"} {
		t.Run(next, func(t *testing.T) {
			f := newFakeHost(t)
			f.must(fakeBundle(t, "1.1.0"), "1.1.0", "setup")
			b := fakeBundle(t, next)
			f.lockedOut = true
			f.calls = nil
			out := f.must(b, next, "setup")
			if f.lockedOut {
				t.Fatalf("the agent is still locked out:\n%s", out)
			}
			wantAll(t, out, "enroll the agent local")
			for _, call := range []string{"systemctl reset-failed " + agentUnit, "systemctl restart " + agentUnit} {
				if !slices.Contains(f.calls, call) {
					t.Errorf("setup did not run %q: %v", call, f.calls)
				}
			}
			if exists(filepath.Join(f.root, enrollTokenPath)) {
				t.Error("the enrollment token is left")
			}
		})
	}
}

// The controller is stopped and the agent is fine: the second setup starts the
// controller and leaves the agent alone.
func TestSetupLeavesAHealthyAgentAlone(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	f.apiDown, f.calls = true, nil
	out := f.must(b, "1.1.0", "setup")
	if strings.Contains(out, "enroll the agent") || slices.Contains(f.calls, "systemctl restart "+agentUnit) {
		t.Errorf("a healthy agent was touched:\n%s\n%v", out, f.calls)
	}
}

func TestSetupKeepsAChangedConfig(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	cfg := f.read(configPath) + "log_level: debug\n"
	if err := os.WriteFile(filepath.Join(f.root, configPath), []byte(cfg), 0o644); err != nil {
		t.Fatal(err)
	}
	f.must(fakeBundle(t, "1.2.0"), "1.2.0", "setup")
	if f.read(configPath) != cfg {
		t.Error("the upgrade lost the change of the configuration")
	}
	wantAll(t, f.must(b, "1.1.0", "uninstall"), "keep "+configPath)
	f.must(b, "1.1.0", "uninstall", "--purge")
	if exists(filepath.Join(f.root, etcDir)) {
		t.Error("--purge left /etc/fps")
	}
}

func TestSetupUpgrade(t *testing.T) {
	f, old, next := newFakeHost(t), fakeBundle(t, "1.1.0"), fakeBundle(t, "1.2.0")
	f.must(old, "1.1.0", "setup")
	token := f.read(tokenPath)
	f.must(next, "1.2.0", "setup")
	if f.current() != "1.2.0" || f.read(tokenPath) != token || exists(filepath.Join(f.root, optDir, "1.1.0")) ||
		!strings.Contains(f.read(modulesDir+"/http1/manifest.yaml"), "1.2.0") {
		t.Errorf("after the upgrade:\n%s", strings.Join(f.tree(), "\n"))
	}
	code, out := f.exec(old, "1.1.0", "setup")
	if code == ExitOK || !strings.Contains(out, "older") {
		t.Errorf("a downgrade: exit %d\n%s", code, out)
	}
	f.must(next, "1.2.0", "uninstall")
	// The older version must not take over the data of the newer one.
	code, out = f.exec(old, "1.1.0", "setup")
	if code == ExitOK || !strings.Contains(out, "older") {
		t.Errorf("a downgrade over kept data: exit %d\n%s", code, out)
	}
}

func TestSetupFailedUpgradeGoesBack(t *testing.T) {
	for _, part := range []string{"controller", "agent"} {
		t.Run(part, func(t *testing.T) {
			f := newFakeHost(t)
			f.must(fakeBundle(t, "1.1.0"), "1.1.0", "setup")
			before := f.tree()
			if part == "agent" {
				f.failAgent = "1.2.0"
			} else {
				f.failController = "1.2.0"
			}
			code, out := f.exec(fakeBundle(t, "1.2.0"), "1.2.0", "setup")
			if code != ExitFailed {
				t.Fatalf("exit %d\n%s", code, out)
			}
			wantAll(t, out, "version 1.1.0 is installed and runs again")
			// The data is that of the old version again.
			// Only what the restore replaced is kept beside it.
			after := slices.DeleteFunc(f.tree(), func(line string) bool {
				return strings.HasPrefix(line, setupData+"/replaced-")
			})
			wantSame(t, "a failed upgrade", before, after)
		})
	}
}

func TestSetupFailureLeavesNothing(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	before := f.tree()
	f.failAgent = "1.1.0"
	code, out := f.exec(b, "1.1.0", "setup", "--operator", "alice")
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "as it was before", "agent is not online")
	wantSame(t, "a failed setup", before, f.tree())
	if len(f.users) != 2 {
		t.Errorf("users left: %v", f.users)
	}
}

func TestSetupInterrupted(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	before := f.tree()
	ctx, cancel := context.WithCancel(t.Context())
	ops := f.ops()
	ops.waitController = func(context.Context, *record) error { cancel(); return context.Canceled }
	var out bytes.Buffer
	code := Execute(ctx, []string{"setup"}, Env{
		Stdout: &out, Stderr: &out, Version: "1.1.0", Executable: filepath.Join(b, "fps"),
		Geteuid: func() int { return 0 }, Getenv: func(string) string { return strconv.Itoa(os.Getuid()) },
		root: f.root, host: ops,
	})
	if code == ExitOK {
		t.Fatalf("exit %d\n%s", code, out.String())
	}
	wantSame(t, "an interrupted setup", before, f.tree())
}

func TestSetupRefusals(t *testing.T) {
	write := func(t *testing.T, p, content string) {
		t.Helper()
		if err := os.MkdirAll(filepath.Dir(p), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(p, []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	chmod := func(t *testing.T, p string, m os.FileMode) {
		t.Helper()
		if err := os.Chmod(p, m); err != nil {
			t.Fatal(err)
		}
	}
	for _, tc := range []struct {
		name  string
		spoil func(t *testing.T, f *fakeHost, b string)
		want  []string
	}{
		{"no SHA256SUMS", func(t *testing.T, _ *fakeHost, b string) {
			if err := os.Remove(filepath.Join(b, sumsName)); err != nil {
				t.Fatal(err)
			}
		}, []string{"has no " + sumsName}},
		{"a changed file", func(t *testing.T, _ *fakeHost, b string) {
			write(t, filepath.Join(b, "modules/http1/manifest.yaml"), "changed")
		}, []string{"damaged"}},
		{"a file that is not listed", func(t *testing.T, _ *fakeHost, b string) {
			write(t, filepath.Join(b, "modules/http1/extra"), "x")
		}, []string{"not listed"}},
		{"a directory that all can write", func(t *testing.T, _ *fakeHost, b string) {
			chmod(t, b, 0o777)
		}, []string{"every user", "chmod o-w"}},
		{"a file that all can write", func(t *testing.T, _ *fakeHost, b string) {
			chmod(t, filepath.Join(b, agentName), 0o757)
		}, []string{"every user"}},
		{"a parent that all can write", func(t *testing.T, _ *fakeHost, b string) {
			chmod(t, filepath.Dir(b), 0o777)
		}, []string{"every user", "home directory"}},
		{"a link in the bundle", func(t *testing.T, _ *fakeHost, b string) {
			p := filepath.Join(b, agentName)
			if err := os.Rename(p, p+".real"); err != nil {
				t.Fatal(err)
			}
			if err := os.Symlink(p+".real", p); err != nil {
				t.Fatal(err)
			}
		}, []string{"link"}},
		{"a unit of somebody else", func(t *testing.T, f *fakeHost, _ string) {
			write(t, filepath.Join(f.root, "usr/lib/systemd/system", agentUnit), "[Service]\n")
		}, []string{"was not written by fps setup"}},
		{"data of somebody else", func(t *testing.T, f *fakeHost, _ string) {
			write(t, filepath.Join(f.root, ctlData, "x"), "x")
		}, []string{"did not make"}},
		{"a person called fps", func(_ *testing.T, f *fakeHost, _ string) {
			f.users[ctlUser], f.groups[ctlUser], f.gids[ctlUser] = fakeUser{1001, 1001, "/home/fps", "/bin/bash"}, nil, 1001
		}, []string{"not a system account"}},
		{"a group fps with members", func(_ *testing.T, f *fakeHost, _ string) {
			f.groups[ctlUser], f.gids[ctlUser] = []string{"alice"}, 950
		}, []string{"could then read the token"}},
		{"a busy port", func(_ *testing.T, f *fakeHost, _ string) { f.busyPort = 8444 }, []string{"port 8444 is in use", "--port"}},
		{"no systemd", func(t *testing.T, f *fakeHost, _ string) {
			if err := os.Remove(filepath.Join(f.root, "run/systemd/system")); err != nil {
				t.Fatal(err)
			}
		}, []string{"does not run systemd", "./fps up"}},
	} {
		t.Run(tc.name, func(t *testing.T) {
			f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
			tc.spoil(t, f, b)
			before := f.tree()
			code, out := f.exec(b, "1.1.0", "setup")
			if code != ExitFailed {
				t.Fatalf("exit %d\n%s", code, out)
			}
			wantAll(t, out, tc.want...)
			wantSame(t, "a refused setup", before, f.tree())
		})
	}
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	for _, name := range []string{"root", "nobody-here", "-x"} {
		if code, out := f.exec(b, "1.1.0", "setup", "--operator", name); code == ExitOK {
			t.Errorf("--operator %s: %s", name, out)
		}
	}
}

func TestSetupWarnsAboutAnOpenBinDirectory(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	if err := os.Chmod(filepath.Join(f.root, "usr/local/bin"), 0o777); err != nil {
		t.Fatal(err)
	}
	wantAll(t, f.must(b, "1.1.0", "setup"), "warning: every user", "chmod o-w /usr/local/bin")
}

func TestUninstallFollowsNoLink(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	outside := t.TempDir()
	for _, name := range []string{"manifest.yaml", "keep", "a.yaml"} {
		if err := os.WriteFile(filepath.Join(outside, name), []byte("mine"), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	// A module directory and the data become links to another place.
	for _, p := range []string{modulesDir + "/http1", agentData} {
		if err := os.RemoveAll(filepath.Join(f.root, p)); err != nil {
			t.Fatal(err)
		}
		if err := os.Symlink(outside, filepath.Join(f.root, p)); err != nil {
			t.Fatal(err)
		}
	}
	code, out := f.exec(b, "1.1.0", "uninstall", "--purge")
	if code != ExitFailed {
		t.Errorf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "left over", "not a directory", "a link or a file")
	if e, err := os.ReadDir(outside); err != nil || len(e) != 3 {
		t.Errorf("files outside the install are gone: %v %v", e, err)
	}
	if !exists(filepath.Join(f.root, recordPath)) {
		t.Error("the record is gone although something is left")
	}
}

func TestOwnPath(t *testing.T) {
	for p, want := range map[string]bool{
		optDir + "/1.0.0/fps": true, linkPath: true, tokenPath: true, unitDir + "/" + agentUnit: true,
		"/etc/passwd": false, etcDir + "/../passwd": false, "/opt/other": false, "/usr/local/bin/other": false,
		unitDir + "/sshd.service": false, "/": false,
	} {
		if ownPath(p) != want {
			t.Errorf("ownPath(%q) = %v", p, !want)
		}
	}
}

// The tests below plant what a taken over account fps or fps-agent could plant
// before an administrator runs setup.

// secretDir is a directory outside the install with a file of root, say.
func secretDir(t *testing.T) string {
	t.Helper()
	dir := t.TempDir()
	for _, name := range []string{"shadow", "ca.crt"} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte("-----BEGIN CERTIFICATE-----\nsecret"), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	return dir
}

func TestCopyDataFollowsNoLink(t *testing.T) {
	f := newFakeHost(t)
	a := &app{env: Env{host: f.ops()}}
	outside := secretDir(t)
	src, dst := t.TempDir(), t.TempDir()
	must := func(err error) {
		t.Helper()
		if err != nil {
			t.Fatal(err)
		}
	}
	must(os.Mkdir(filepath.Join(src, "pki"), 0o750))
	must(os.WriteFile(filepath.Join(src, "pki", "key"), []byte("k"), 0o600))
	must(os.Mkdir(filepath.Join(src, "captures"), 0o750))
	must(os.Symlink(outside, filepath.Join(src, "modules")))
	must(os.Symlink(filepath.Join(outside, "shadow"), filepath.Join(src, "configs.db")))
	must(syscall.Mkfifo(filepath.Join(src, "pipe"), 0o600))
	must(a.copyData(src, dst, "captures"))
	entries, err := os.ReadDir(dst)
	must(err)
	if len(entries) != 1 || entries[0].Name() != "pki" {
		t.Errorf("copied %v, want only the real directory", entries)
	}

	// A link where the copy wants a directory, then one where it wants a file.
	for _, plant := range []string{"pki", "pki/key"} {
		must(os.RemoveAll(filepath.Join(dst, "pki")))
		if plant == "pki/key" {
			must(os.Mkdir(filepath.Join(dst, "pki"), 0o750))
		}
		target := outside
		if plant == "pki/key" {
			target = filepath.Join(outside, "new")
		}
		must(os.Symlink(target, filepath.Join(dst, plant)))
		if err := a.copyData(src, dst, "captures"); err == nil {
			t.Errorf("a link at %s was followed", plant)
		}
		if e, err := os.ReadDir(outside); err != nil || len(e) != 2 {
			t.Errorf("a link at %s: root wrote outside: %v %v", plant, e, err)
		}
	}

	// A second name of a file that may belong to somebody else.
	must(os.Link(filepath.Join(outside, "shadow"), filepath.Join(src, "pki", "stolen")))
	if err := a.copyData(src, t.TempDir()); err == nil || !strings.Contains(err.Error(), "hard link") {
		t.Errorf("a hard link was copied: %v", err)
	}
}

func TestUpgradeFollowsNoLinkOfTheData(t *testing.T) {
	f := newFakeHost(t)
	f.must(fakeBundle(t, "1.1.0"), "1.1.0", "setup")
	outside := secretDir(t)
	if err := os.Symlink(outside, filepath.Join(f.root, ctlData, "modules")); err != nil {
		t.Fatal(err)
	}
	f.failAgent = "1.2.0"
	code, out := f.exec(fakeBundle(t, "1.2.0"), "1.2.0", "setup")
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "runs again")
	if exists(filepath.Join(f.root, ctlData, "modules")) {
		t.Error("the way back made something where the link was")
	}
	if e, err := os.ReadDir(outside); err != nil || len(e) != 2 {
		t.Errorf("outside changed: %v %v", e, err)
	}
}

func TestSetupDoesNotReadThroughTheData(t *testing.T) {
	for _, what := range []string{"a pipe", "a link", "a directory that is a link"} {
		t.Run(what, func(t *testing.T) {
			f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
			f.must(b, "1.1.0", "setup")
			f.must(b, "1.1.0", "uninstall")
			pki, outside := filepath.Join(f.root, ctlData, "pki"), secretDir(t)
			ca := filepath.Join(pki, "ca.crt")
			if err := os.Remove(ca); err != nil {
				t.Fatal(err)
			}
			var err error
			switch what {
			case "a pipe":
				err = syscall.Mkfifo(ca, 0o600)
			case "a link":
				err = os.Symlink(filepath.Join(outside, "ca.crt"), ca)
			default:
				if err = os.Remove(pki); err == nil {
					err = os.Symlink(outside, pki)
				}
			}
			if err != nil {
				t.Fatal(err)
			}
			done := make(chan string)
			go func() {
				_, out := f.exec(b, "1.1.0", "setup")
				done <- out
			}()
			select {
			case out := <-done:
				wantAll(t, out, "setup failed")
			case <-time.After(20 * time.Second):
				t.Fatal("setup waits")
			}
			if exists(filepath.Join(f.root, caPath)) {
				t.Error("the file was copied to " + caPath)
			}
		})
	}
}

func TestEnrollTokenReplacesALink(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	f.must(b, "1.1.0", "uninstall")
	outside := filepath.Join(secretDir(t), "shadow")
	if err := os.Symlink(outside, filepath.Join(f.root, enrollTokenPath)); err != nil {
		t.Fatal(err)
	}
	f.must(b, "1.1.0", "setup")
	if data, err := os.ReadFile(outside); err != nil || !strings.HasSuffix(string(data), "secret") {
		t.Errorf("the target of the link changed: %q %v", data, err)
	}
}

// failRestore makes the restore of the data fail after the directory was
// cleared.
func failRestore(f *fakeHost) *hostOps {
	ops := f.ops()
	ops.chown = func(file *os.File, _, _ int) error {
		if strings.HasPrefix(file.Name(), filepath.Join(f.root, ctlData)+"/") {
			return errors.New("disk full")
		}
		return nil
	}
	return ops
}

// execWith runs fps with the given fakes. killed reports that a step panicked
// with errKilled, which stands for kill -9: nothing is taken back.
func (f *fakeHost) execWith(ops *hostOps, bundle, version string, args ...string) (code int, out string, killed bool) {
	var buf bytes.Buffer
	defer func() {
		if r := recover(); r != nil {
			if err, ok := r.(error); !ok || !errors.Is(err, errKilled) {
				panic(r)
			}
			code, out, killed = -1, buf.String(), true
		}
	}()
	code = Execute(f.t.Context(), args, Env{
		Stdout: &buf, Stderr: &buf, Version: version,
		Executable: filepath.Join(bundle, "fps"),
		Geteuid:    func() int { return 0 },
		Getenv: func(k string) string {
			if k == "SUDO_UID" {
				return strconv.Itoa(os.Getuid())
			}
			return ""
		},
		root: f.root, host: ops,
	})
	return code, buf.String(), false
}

var errKilled = errors.New("killed")

const userData = "the runs of the user\n"

// withUserData installs 1.1.0 and puts data of the user there.
func withUserData(t *testing.T) (f *fakeHost, one, two string) {
	t.Helper()
	f, one, two = newFakeHost(t), fakeBundle(t, "1.1.0"), fakeBundle(t, "1.2.0")
	f.must(one, "1.1.0", "setup")
	if err := os.WriteFile(filepath.Join(f.root, ctlData, "runs.db"), []byte(userData), 0o600); err != nil {
		t.Fatal(err)
	}
	return f, one, two
}

func (f *fakeHost) wantData() {
	f.t.Helper()
	if got := f.read(ctlData + "/runs.db"); got != userData {
		f.t.Errorf("the data of the user is %q", got)
	}
}

// B1 (A): an upgrade is killed after the new version wrote to the data, then
// uninstall, then setup of the old version.
func TestKilledUpgradeUninstallThenOldSetup(t *testing.T) {
	f, one, two := withUserData(t)
	ops := f.ops()
	ops.step = func(what string) {
		if strings.HasPrefix(what, "start "+controllerUnit) {
			f.damageData()
			panic(errKilled)
		}
	}
	if _, out, killed := f.execWith(ops, two, "1.2.0", "setup"); !killed {
		t.Fatalf("not killed:\n%s", out)
	}
	wantAll(t, f.must(two, "1.2.0", "uninstall"), backupDir, "keep it")
	f.must(one, "1.1.0", "setup")
	f.wantData()
}

// B1 (B): the way back fails after it cleared the data. The next setup
// restores the copy and does not delete it before the data is there.
func TestFailedRestoreThenSetup(t *testing.T) {
	f, one, two := withUserData(t)
	f.failAgent = "1.2.0"
	code, out, _ := f.execWith(failRestore(f), two, "1.2.0", "setup")
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "safe in", "setup again")
	if strings.Contains(out, "uninstall") {
		t.Errorf("the message names uninstall:\n%s", out)
	}
	wantAll(t, out, "left over")
	if !exists(filepath.Join(f.root, pointData, "runs.db")) {
		t.Fatal("the copy is gone")
	}
	// Once more, and it fails again: the copy stays.
	f.execWith(failRestore(f), one, "1.1.0", "setup")
	if !exists(filepath.Join(f.root, pointData, "runs.db")) {
		t.Fatal("a second try lost the copy")
	}
	f.failAgent = ""
	f.must(one, "1.1.0", "setup")
	f.wantData()
}

// damageData stands for a newer controller that changed the data.
func (f *fakeHost) damageData() {
	if err := os.WriteFile(filepath.Join(f.root, ctlData, "runs.db"), []byte("migrated\n"), 0o600); err != nil {
		f.t.Fatal(err)
	}
}

// wantNothingDangles fails when a service that starts at boot, or runs, points
// at something that is gone.
func (f *fakeHost) wantNothingDangles(when string) {
	f.t.Helper()
	for _, m := range []map[string]bool{f.enabled, f.active} {
		for unit := range m {
			program := map[string]string{controllerUnit: controllerName, agentUnit: agentName}[unit]
			if !exists(filepath.Join(f.root, unitDir, unit)) {
				f.t.Errorf("%s: %s is enabled or runs without its file", when, unit)
			}
			if _, err := os.Stat(filepath.Join(f.root, optDir, f.current(), program)); err != nil {
				f.t.Errorf("%s: %s points at %q, which lacks %s", when, unit, f.current(), program)
			}
		}
	}
}

// steps runs setup and returns how many steps it has, and their names.
func steps(t *testing.T, prepare func(t *testing.T) (*fakeHost, string, string)) []string {
	t.Helper()
	f, bundle, version := prepare(t)
	var names []string
	ops := f.ops()
	ops.step = func(what string) { names = append(names, what) }
	if code, out, _ := f.execWith(ops, bundle, version, "setup", "--operator", "alice"); code != ExitOK {
		t.Fatalf("exit %d\n%s", code, out)
	}
	return names
}

// TestKilledAfterEveryStep kills a setup after each of its steps and then
// checks three ways forward: setup again, setup of the version before, and
// uninstall. The data of the user is never lost, and no service points at
// something that is gone.
func TestKilledAfterEveryStep(t *testing.T) {
	// The bundle of 1.1.0 that the host was set up from, or would be.
	var old string
	upgrade := func(t *testing.T) (*fakeHost, string, string) {
		f, one, two := withUserData(t)
		old = one
		return f, two, "1.2.0"
	}
	fresh := func(t *testing.T) (*fakeHost, string, string) {
		old = fakeBundle(t, "1.1.0")
		return newFakeHost(t), fakeBundle(t, "1.2.0"), "1.2.0"
	}
	// Set up again over data that uninstall kept.
	again := func(t *testing.T) (*fakeHost, string, string) {
		f, one, two := withUserData(t)
		old = one
		f.must(one, "1.1.0", "uninstall")
		return f, two, "1.2.0"
	}
	for _, sc := range []struct {
		name    string
		prepare func(t *testing.T) (*fakeHost, string, string)
		data    bool
		back    bool // whether 1.1.0 was installed before
	}{{"upgrade", upgrade, true, true}, {"first", fresh, false, false}, {"over kept data", again, true, false}} {
		names := steps(t, sc.prepare)
		if len(names) < 10 {
			t.Fatalf("%s: only the steps %v", sc.name, names)
		}
		for k, name := range names {
			for _, way := range []string{"again", "old", "uninstall"} {
				t.Run(fmt.Sprintf("%s/%02d %s/%s", sc.name, k, name, way), func(t *testing.T) {
					f, bundle, version := sc.prepare(t)
					ops, n := f.ops(), 0
					ops.step = func(what string) {
						if n == k {
							if sc.data && strings.HasPrefix(what, "start "+controllerUnit) {
								f.damageData() // the new version wrote
							}
							panic(errKilled)
						}
						n++
					}
					if _, out, killed := f.execWith(ops, bundle, version, "setup", "--operator", "alice"); !killed {
						t.Fatalf("not killed:\n%s", out)
					}
					f.wantNothingDangles("after the kill")
					rec, err := (&app{env: Env{root: f.root}}).readRecord()
					if err != nil {
						t.Fatal(err)
					}
					done := rec != nil && rec.Complete && rec.Version == "1.2.0"
					switch way {
					case "again":
						f.must(bundle, version, "setup")
						f.wantInstalled("1.2.0")
					case "old":
						code, out := f.exec(old, "1.1.0", "setup")
						// Never over a version that was fully there, or whose
						// data is there.
						if done {
							if code == ExitOK {
								t.Fatalf("an older version over a newer one:\n%s", out)
							}
							break
						}
						if code != ExitOK {
							t.Fatalf("exit %d\n%s", code, out)
						}
						f.wantInstalled("1.1.0")
					case "uninstall":
						f.must(old, "1.1.0", "uninstall")
						if len(f.enabled)+len(f.active) != 0 {
							t.Errorf("enabled %v, running %v", f.enabled, f.active)
						}
					}
					f.wantNothingDangles("at the end")
					if !sc.data {
						return
					}
					// The data of the user is where it was, or in the copy.
					inPlace, errPlace := os.ReadFile(filepath.Join(f.root, ctlData, "runs.db"))
					copied, errCopy := os.ReadFile(filepath.Join(f.root, pointData, "runs.db"))
					intact := errPlace == nil && string(inPlace) == userData
					saved := errCopy == nil && string(copied) == userData
					// The new version may change the data for good once it is
					// installed; before that, never.
					migrated := errPlace == nil && string(inPlace) != userData && !saved
					if !intact && !saved && (!done || !migrated) {
						t.Errorf("the data of the user is lost: %q %v, copy %q %v", inPlace, errPlace, copied, errCopy)
					}
					if way == "old" && !done && !intact {
						t.Errorf("the old version does not have the data: %q", inPlace)
					}
				})
			}
		}
	}
}

func (f *fakeHost) wantInstalled(version string) {
	f.t.Helper()
	rec, err := (&app{env: Env{root: f.root}}).readRecord()
	if err != nil || rec == nil || !rec.Complete || rec.Version != version || f.current() != version {
		f.t.Fatalf("want %s installed, have %+v, current %q, %v", version, rec, f.current(), err)
	}
	for _, u := range []string{controllerUnit, agentUnit} {
		if !f.enabled[u] || !f.active[u] {
			f.t.Errorf("%s: enabled %v, running %v", u, f.enabled[u], f.active[u])
		}
	}
	for _, p := range []string{previousPath, backupDir} {
		if exists(filepath.Join(f.root, p)) {
			f.t.Errorf("%s is left", p)
		}
	}
}

// Without a record that can be read, uninstall still stops the services and
// removes the install, and never deletes data below a running service.
func TestUninstallWithoutARecord(t *testing.T) {
	for name, spoil := range map[string]func(path string) error{
		"damaged": func(p string) error { return os.WriteFile(p, []byte(`{"schema":`), 0o644) },
		"gone":    os.Remove,
	} {
		for _, purge := range []bool{false, true} {
			t.Run(fmt.Sprintf("%s purge=%v", name, purge), func(t *testing.T) {
				f, one, _ := withUserData(t)
				if err := spoil(filepath.Join(f.root, recordPath)); err != nil {
					t.Fatal(err)
				}
				// Both ways say what to do, and change nothing.
				before := f.tree()
				code, out := f.exec(one, "1.1.0", "setup")
				if code == ExitOK || !strings.Contains(out, "uninstall") {
					t.Fatalf("exit %d\n%s", code, out)
				}
				wantSame(t, "a setup without a record", before, f.tree())
				args := []string{"uninstall"}
				if purge {
					args = append(args, "--purge")
				}
				out = f.must(one, "1.1.0", args...)
				wantAll(t, out, "fixed names")
				if len(f.enabled)+len(f.active) != 0 {
					t.Errorf("enabled %v, running %v", f.enabled, f.active)
				}
				for _, p := range []string{unitDir + "/" + controllerUnit, unitDir + "/" + agentUnit, linkPath, tokenPath, optDir + "/1.1.0", recordPath} {
					if _, err := os.Lstat(filepath.Join(f.root, p)); err == nil {
						t.Errorf("%s is left", p)
					}
				}
				if purge {
					if exists(filepath.Join(f.root, ctlData)) {
						t.Error("--purge left the data")
					}
					return
				}
				f.wantData()
				f.must(one, "1.1.0", "setup")
				f.wantData()
				f.wantInstalled("1.1.0")
			})
		}
	}
}

// The units of the VM image have the same names and are left alone.
func TestUninstallLeavesUnitsOfOthers(t *testing.T) {
	f := newFakeHost(t)
	p := filepath.Join(f.root, unitDir, controllerUnit)
	if err := os.WriteFile(p, []byte("[Unit]\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	f.active[controllerUnit] = true
	out := f.must(fakeBundle(t, "1.1.0"), "1.1.0", "uninstall", "--purge")
	wantAll(t, out, "no permanent install")
	if !f.active[controllerUnit] || !exists(p) {
		t.Error("uninstall touched a unit that is not ours")
	}
}

// A program that took a port while the controller was down is named, and the
// version before comes back.
func TestUpgradeWithABusyPort(t *testing.T) {
	f, _, two := withUserData(t)
	f.busyPort = defaultPort + 1
	code, out := f.exec(two, "1.2.0", "setup")
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, fmt.Sprintf("port %d is in use by", defaultPort+1), "version 1.1.0 is installed and runs again")
	f.wantData()
}

// secure_path of sudo lacks /usr/local/bin on some systems, so no message
// says "sudo fps".
func TestMessagesNameTheFullPathAfterSudo(t *testing.T) {
	files, err := filepath.Glob("*.go")
	if err != nil {
		t.Fatal(err)
	}
	for _, name := range files {
		data, err := os.ReadFile(name)
		if err != nil {
			t.Fatal(err)
		}
		if !strings.HasSuffix(name, "_test.go") && strings.Contains(string(data), "sudo fps ") {
			t.Errorf("%s says sudo fps; write sudo %s", name, linkPath)
		}
	}
	f := newFakeHost(t)
	out := f.must(fakeBundle(t, "1.1.0"), "1.1.0", "setup")
	wantAll(t, out, "sudo /usr/local/bin/fps token", "sudo /usr/local/bin/fps demo", "sudo /usr/local/bin/fps uninstall")
}

// A uninstall stops a service by its name also when its unit file is gone.
func TestUninstallWithoutAUnitFile(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	if err := os.Remove(filepath.Join(f.root, unitDir, agentUnit)); err != nil {
		t.Fatal(err)
	}
	f.must(b, "1.1.0", "uninstall")
	if len(f.enabled)+len(f.active) != 0 {
		t.Errorf("enabled %v, running %v", f.enabled, f.active)
	}
}

// A kept controller.yaml decides the port, is in the record, and is refused
// when it cannot work.
func TestSetupReadsAKeptConfig(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup", "--port", "9100")
	cfg := filepath.Join(f.root, configPath)
	changed := f.read(configPath) + "# mine\n"
	if err := os.WriteFile(cfg, []byte(changed), 0o644); err != nil {
		t.Fatal(err)
	}
	f.must(b, "1.1.0", "uninstall")

	code, out := f.exec(b, "1.1.0", "setup", "--port", "9200")
	if code == ExitOK {
		t.Fatalf("another port:\n%s", out)
	}
	wantAll(t, out, "listens on port 9100")
	if err := os.WriteFile(cfg, []byte(strings.Replace(changed, "127.0.0.1:9101", "127.0.0.1:7000", 1)), 0o644); err != nil {
		t.Fatal(err)
	}
	code, out = f.exec(b, "1.1.0", "setup")
	if code == ExitOK {
		t.Fatalf("ports that do not fit:\n%s", out)
	}
	wantAll(t, out, "three ports in a row")
	if err := os.WriteFile(cfg, []byte(changed), 0o644); err != nil {
		t.Fatal(err)
	}
	f.must(b, "1.1.0", "setup")
	rec, err := (&app{env: Env{root: f.root}}).readRecord()
	if err != nil || rec.Port != 9100 || !slices.Contains(rec.Files, configPath) {
		t.Fatalf("record %+v, %v", rec, err)
	}
	if f.read(configPath) != changed {
		t.Error("the configuration changed")
	}
}

// What a killed write leaves goes away; files of others stay.
func TestSetupRemovesLeftovers(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	write := func(p, content string) {
		t.Helper()
		if err := os.MkdirAll(filepath.Dir(filepath.Join(f.root, p)), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(f.root, p), []byte(content), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	f.must(b, "1.1.0", "setup")
	ours := []string{etcDir + "/.new-123", unitDir + "/.new-456", linkPath + ".new"}
	write(ours[0], "x")
	write(ours[1], unitMark+" half")
	if err := os.Symlink(currentDir+"/fps", filepath.Join(f.root, ours[2])); err != nil {
		t.Fatal(err)
	}
	other := unitDir + "/.new-789"
	write(other, "[Unit]\n")
	out := f.must(b, "1.1.0", "uninstall")
	wantAll(t, out, "which an unfinished setup left")
	for _, p := range ours {
		if _, err := os.Lstat(filepath.Join(f.root, p)); err == nil {
			t.Errorf("%s is left", p)
		}
	}
	if !exists(filepath.Join(f.root, other)) {
		t.Error("a file of others is gone")
	}
}

func TestSetupNamesAModuleThatItDoesNotReplace(t *testing.T) {
	f := newFakeHost(t)
	f.must(fakeBundle(t, "1.1.0"), "1.1.0", "setup")
	f.conflict = true
	out := f.must(fakeBundle(t, "1.2.0"), "1.2.0", "setup")
	wantAll(t, out, "keep the module http1 as it is")
}

// A user fps without a group fps gets a sentence, and the token the group of
// that name.
func TestSetupUserWithoutItsGroup(t *testing.T) {
	f := newFakeHost(t)
	f.users[ctlUser] = fakeUser{uid: 900, gid: 100, home: "/nonexistent", shell: "/usr/sbin/nologin"}
	code, out := f.exec(fakeBundle(t, "1.1.0"), "1.1.0", "setup")
	if code == ExitOK {
		t.Fatalf("exit 0:\n%s", out)
	}
	wantAll(t, out, "sudo groupadd --system fps")
}

func TestAgentUnitReadsItsBackend(t *testing.T) {
	wantAll(t, agentUnitText(defaultPort), "Environment=FPS_AGENT_BACKEND=kernel\n",
		"EnvironmentFile=-/etc/fps/agent.env\n", "--backend ${FPS_AGENT_BACKEND} ")
}

// TestKilledDuringRecovery kills the setup that brings back the version before,
// after each of its steps, and then checks the same three ways forward.
func TestKilledDuringRecovery(t *testing.T) {
	// An upgrade that was killed after the new version wrote to the data.
	killed := func(t *testing.T) (f *fakeHost, one, two string) {
		f, one, two = withUserData(t)
		ops := f.ops()
		ops.step = func(what string) {
			if strings.HasPrefix(what, "start "+controllerUnit) {
				f.damageData()
				panic(errKilled)
			}
		}
		if _, out, ok := f.execWith(ops, two, "1.2.0", "setup"); !ok {
			t.Fatalf("not killed:\n%s", out)
		}
		return f, one, two
	}
	f, _, two := killed(t)
	var names []string
	ops := f.ops()
	ops.step = func(what string) { names = append(names, what) }
	if code, out, _ := f.execWith(ops, two, "1.2.0", "setup"); code != ExitOK {
		t.Fatalf("exit %d\n%s", code, out)
	}
	if !slices.Contains(names, "the data is moved aside") {
		t.Fatalf("the steps %v lack the recovery", names)
	}
	for k, name := range names {
		for _, way := range []string{"again", "old", "uninstall"} {
			t.Run(fmt.Sprintf("%02d %s/%s", k, name, way), func(t *testing.T) {
				f, one, two := killed(t)
				ops, n := f.ops(), 0
				ops.step = func(string) {
					if n == k {
						panic(errKilled)
					}
					n++
				}
				if _, out, ok := f.execWith(ops, two, "1.2.0", "setup"); !ok {
					t.Fatalf("not killed:\n%s", out)
				}
				f.wantNothingDangles("after the second kill")
				rec, err := (&app{env: Env{root: f.root}}).readRecord()
				if err != nil {
					t.Fatal(err)
				}
				done := rec.Complete && rec.Version == "1.2.0"
				switch {
				case way == "again":
					f.must(two, "1.2.0", "setup")
					f.wantInstalled("1.2.0")
				case way == "uninstall":
					f.must(one, "1.1.0", "uninstall")
				case !done:
					f.must(one, "1.1.0", "setup")
					f.wantInstalled("1.1.0")
					f.wantData()
				}
				f.wantNothingDangles("at the end")
				inPlace, _ := os.ReadFile(filepath.Join(f.root, ctlData, "runs.db"))
				copied, _ := os.ReadFile(filepath.Join(f.root, pointData, "runs.db"))
				if !done && string(inPlace) != userData && string(copied) != userData {
					t.Errorf("the data of the user is lost: %q, copy %q", inPlace, copied)
				}
			})
		}
	}
}

// durable follows what of the files is on the disk, from the syncs and the
// renames of a setup.
type durable struct {
	t      *testing.T
	synced map[string]bool
	events []string
}

func (d *durable) watch(ops *hostOps, before func(oldpath, newpath string)) {
	ops.sync = func(f *os.File) error {
		d.synced[f.Name()] = true
		d.events = append(d.events, "sync "+f.Name())
		return nil
	}
	ops.rename = func(oldpath, newpath string) error {
		before(oldpath, newpath)
		if err := os.Rename(oldpath, newpath); err != nil {
			return err
		}
		d.events = append(d.events, "rename "+newpath)
		for p := range d.synced {
			if rest, ok := strings.CutPrefix(p, oldpath); ok && (rest == "" || rest[0] == '/') {
				d.synced[newpath+rest] = true
			}
		}
		return nil
	}
}

// wantSynced fails for each file and directory of a tree that is not on the
// disk.
func (d *durable) wantSynced(when, dir string, skip ...string) {
	d.t.Helper()
	err := filepath.WalkDir(dir, func(p string, e fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if slices.Contains(skip, e.Name()) {
			return fs.SkipDir
		}
		if (e.IsDir() || e.Type().IsRegular()) && !d.synced[p] {
			d.t.Errorf("%s: %s is not synced", when, p)
		}
		return nil
	})
	if err != nil {
		d.t.Fatal(err)
	}
}

// wantParentsSynced fails when a rename is not followed by the sync of the
// directory that got the name.
func (d *durable) wantParentsSynced() {
	d.t.Helper()
	for i, e := range d.events {
		path, ok := strings.CutPrefix(e, "rename ")
		if ok && (i+1 == len(d.events) || d.events[i+1] != "sync "+filepath.Dir(path)) {
			d.t.Errorf("no sync of the directory after the rename to %s", path)
		}
	}
}

// The copy of the data is on the disk before it gets its name, the restored
// data before the copy goes, and every rename before what follows it.
func TestCopiesAreSynced(t *testing.T) {
	for _, part := range []string{"good", "failed"} {
		t.Run(part, func(t *testing.T) {
			f, _, two := withUserData(t)
			if err := os.MkdirAll(filepath.Join(f.root, ctlData, "reports/a"), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(filepath.Join(f.root, ctlData, "reports/a/r.json"), []byte("{}"), 0o644); err != nil {
				t.Fatal(err)
			}
			if part == "failed" {
				f.failController = "1.2.0"
			}
			d := &durable{t: t, synced: map[string]bool{}}
			ops, seen := f.ops(), map[string]int{}
			point, data := filepath.Join(f.root, backupDir), filepath.Join(f.root, ctlData)
			d.watch(ops, func(oldpath, newpath string) {
				switch {
				case newpath == point:
					seen["point"]++
					d.wantSynced("the copy gets its name", oldpath)
				case oldpath == point && part == "failed" && exists(point):
					seen["drop"]++
					d.wantSynced("the copy goes after a restore", data, "captures")
				}
			})
			f.execWith(ops, two, "1.2.0", "setup")
			if seen["point"] != 1 || part == "failed" && seen["drop"] != 1 {
				t.Errorf("seen %v", seen)
			}
			d.wantParentsSynced()
		})
	}
}

// A copy that lacks its data stops the way back before the data is touched.
func TestBrokenCopyLeavesTheData(t *testing.T) {
	f, one, two := withUserData(t)
	ops := f.ops()
	ops.step = func(what string) {
		if strings.HasPrefix(what, "start "+controllerUnit) {
			panic(errKilled)
		}
	}
	f.execWith(ops, two, "1.2.0", "setup")
	if err := os.RemoveAll(filepath.Join(f.root, pointData)); err != nil {
		t.Fatal(err)
	}
	f.damageData()
	before := f.read(ctlData + "/runs.db")
	code, out := f.exec(one, "1.1.0", "setup")
	if code == ExitOK {
		t.Fatalf("exit 0:\n%s", out)
	}
	if got := f.read(ctlData + "/runs.db"); got != before {
		t.Errorf("the live data changed to %q\n%s", got, out)
	}
}

// An upgrade that was killed after its end leaves the record of the version
// before and the copy of its data. A later upgrade, stopped before its own
// copy, must not restore them.
func TestLeftoverCopyOfAFinishedUpgrade(t *testing.T) {
	const newData = "the runs since the first upgrade\n"
	three := func(t *testing.T) string { return fakeBundle(t, "1.3.0") }
	f, _, two := withUserData(t)
	var first []string
	ops := f.ops()
	ops.step = func(what string) { first = append(first, what) }
	f.execWith(ops, two, "1.2.0", "setup")
	var second []string
	ops.step = func(what string) { second = append(second, what) }
	f.execWith(ops, three(t), "1.3.0", "setup")
	before := slices.IndexFunc(second, func(s string) bool { return strings.HasPrefix(s, "copy the data") })
	if before < 3 {
		t.Fatalf("the steps %v", second)
	}
	kill := func(at int) func(string) {
		n := 0
		return func(string) {
			if n == at {
				panic(errKilled)
			}
			n++
		}
	}
	for k1 := range first {
		for k2 := range second[:before] {
			t.Run(fmt.Sprintf("%02d then %02d %s", k1, k2, second[k2]), func(t *testing.T) {
				f, _, two := withUserData(t)
				ops := f.ops()
				ops.step = kill(k1)
				if _, out, killed := f.execWith(ops, two, "1.2.0", "setup"); !killed {
					t.Fatalf("not killed:\n%s", out)
				}
				rec, err := (&app{env: Env{root: f.root}}).readRecord()
				if err != nil {
					t.Fatal(err)
				}
				if !rec.Complete || rec.Version != "1.2.0" {
					f.must(two, "1.2.0", "setup")
				}
				if err := os.WriteFile(filepath.Join(f.root, ctlData, "runs.db"), []byte(newData), 0o600); err != nil {
					t.Fatal(err)
				}
				ops.step = kill(k2)
				if _, out, killed := f.execWith(ops, three(t), "1.3.0", "setup"); !killed {
					t.Fatalf("not killed:\n%s", out)
				}
				f.must(two, "1.2.0", "setup")
				f.wantInstalled("1.2.0")
				if got := f.read(ctlData + "/runs.db"); got != newData {
					t.Errorf("the data is %q", got)
				}
			})
		}
	}
}

// killAtStart kills a setup when the new controller has run.
func killAtStart(t *testing.T, f *fakeHost, bundle, version string) {
	t.Helper()
	ops := f.ops()
	ops.step = func(what string) {
		if strings.HasPrefix(what, "start "+controllerUnit) {
			panic(errKilled)
		}
	}
	if _, out, killed := f.execWith(ops, bundle, version, "setup"); !killed {
		t.Fatalf("not killed:\n%s", out)
	}
}

// The copy is restored only over the record that it was made from.
func TestCopyOfAnotherVersionIsNotRestored(t *testing.T) {
	f, one, two := withUserData(t)
	killAtStart(t, f, two, "1.2.0")
	other := strings.Replace(f.read(previousPath), `"1.1.0"`, `"1.1.5"`, 1)
	if err := os.WriteFile(filepath.Join(f.root, previousPath), []byte(other), 0o644); err != nil {
		t.Fatal(err)
	}
	for _, b := range [][2]string{{one, "1.1.0"}, {two, "1.2.0"}} {
		before := f.tree()
		code, out := f.exec(b[0], b[1], "setup")
		if code == ExitOK {
			t.Fatalf("exit 0:\n%s", out)
		}
		wantAll(t, out, filepath.Join(f.root, backupDir), "version 1.1.0", "nothing was changed")
		wantSame(t, "a refused restore", before, f.tree())
	}
}

// The data of a version never goes to an older one, also from the copy.
func TestCopyOfANewerVersionIsNotForAnOlderOne(t *testing.T) {
	f, one, two := withUserData(t)
	f.must(two, "1.2.0", "setup")
	f.must(two, "1.2.0", "uninstall")
	killAtStart(t, f, two, "1.2.0")
	f.must(two, "1.2.0", "uninstall")
	before := f.tree()
	code, out := f.exec(one, "1.1.0", "setup")
	if code == ExitOK {
		t.Fatalf("exit 0:\n%s", out)
	}
	wantAll(t, out, "version 1.2.0")
	wantSame(t, "a refused older version", before, f.tree())
	f.must(two, "1.2.0", "setup")
	f.wantData()
}

// A restore moves the data that it replaces aside, names the place, and only
// --purge deletes it.
func TestRestoreMovesTheDataAside(t *testing.T) {
	f, one, two := withUserData(t)
	killAtStart(t, f, two, "1.2.0")
	f.damageData()
	out := f.must(one, "1.1.0", "setup")
	f.wantData()
	found, err := filepath.Glob(filepath.Join(f.root, setupData, "replaced-*"))
	if err != nil || len(found) != 1 {
		t.Fatalf("moved aside: %v %v\n%s", found, err, out)
	}
	wantAll(t, out, found[0])
	if got, err := os.ReadFile(filepath.Join(found[0], "runs.db")); err != nil || string(got) != "migrated\n" {
		t.Errorf("the data that was replaced is %q, %v", got, err)
	}
	out = f.must(one, "1.1.0", "uninstall")
	wantAll(t, out, found[0])
	if !exists(found[0]) {
		t.Fatal("uninstall without --purge deleted it")
	}
	out = f.must(one, "1.1.0", "uninstall", "--purge")
	wantAll(t, out, found[0])
	if exists(found[0]) {
		t.Error("--purge left it")
	}
}

func TestUpgradeChecksTheFreeSpace(t *testing.T) {
	f, _, two := withUserData(t)
	f.free = 1000
	before := f.tree()
	code, out := f.exec(two, "1.2.0", "setup")
	if code == ExitOK {
		t.Fatalf("exit 0:\n%s", out)
	}
	wantAll(t, out, "bytes are needed", "only 1000 are free")
	wantSame(t, "a refused upgrade", before, f.tree())
}

// Without a record, only the version directories that setup made are removed,
// and the others are named.
func TestUninstallWithoutARecordKeepsOtherDirectories(t *testing.T) {
	f, b := newFakeHost(t), fakeBundle(t, "1.1.0")
	f.must(b, "1.1.0", "setup")
	others := []string{optDir + "/2.0.0", optDir + "/mine"}
	for _, d := range others {
		if err := os.Mkdir(filepath.Join(f.root, d), 0o755); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Remove(filepath.Join(f.root, recordPath)); err != nil {
		t.Fatal(err)
	}
	out := f.must(b, "1.1.0", "uninstall")
	for _, d := range others {
		if !exists(filepath.Join(f.root, d)) {
			t.Errorf("%s is gone", d)
		}
		wantAll(t, out, "keep "+d)
	}
	if exists(filepath.Join(f.root, optDir, "1.1.0")) {
		t.Error("the version of setup is left")
	}
}

func TestUninstallWithADamagedNoteOfAccounts(t *testing.T) {
	for _, purge := range []bool{false, true} {
		t.Run(fmt.Sprint("purge=", purge), func(t *testing.T) {
			f, one, _ := withUserData(t)
			if err := os.WriteFile(filepath.Join(f.root, accountsPath), []byte("{"), 0o644); err != nil {
				t.Fatal(err)
			}
			args := []string{"uninstall"}
			if purge {
				args = append(args, "--purge")
			}
			out := f.must(one, "1.1.0", args...)
			wantAll(t, out, "no user and no group is removed")
			if _, ok := f.users[ctlUser]; !ok {
				t.Error("the user fps is gone")
			}
			if purge {
				if exists(filepath.Join(f.root, ctlData)) {
					t.Error("--purge left the data")
				}
				return
			}
			f.wantData()
			f.must(one, "1.1.0", "setup")
			f.wantData()
		})
	}
}

// A copy that fails leaves no half copy.
func TestFailedCopyLeavesNoPart(t *testing.T) {
	f, _, two := withUserData(t)
	ca := filepath.Join(f.root, caPath)
	if err := errors.Join(os.Remove(ca), os.Mkdir(ca, 0o755)); err != nil {
		t.Fatal(err)
	}
	code, out := f.exec(two, "1.2.0", "setup")
	if code == ExitOK {
		t.Fatalf("exit 0:\n%s", out)
	}
	if exists(filepath.Join(f.root, backupDir+".part")) {
		t.Errorf("a half copy is left:\n%s", out)
	}
}

// The command that the hint about the token prints works with the installed
// fps, which has no download beside it.
func TestInstalledFpsAddsAnOperator(t *testing.T) {
	wantAll(t, (&app{}).noTokenHint(), "sudo /usr/local/bin/fps setup --operator")
	f := newFakeHost(t)
	f.must(fakeBundle(t, "1.1.0"), "1.1.0", "setup")
	installed := filepath.Join(f.root, optDir, "1.1.0")
	f.must(installed, "1.1.0", "setup", "--operator", "alice")
	if !slices.Contains(f.groups[ctlUser], "alice") {
		t.Errorf("the group fps holds %v", f.groups[ctlUser])
	}
	code, out := f.exec(installed, "1.1.0", "setup")
	if code == ExitOK {
		t.Fatalf("exit 0:\n%s", out)
	}
	wantAll(t, out, "sudo ./fps setup")
}

// files maps each file below dir, without the captures, to its content.
func files(t *testing.T, dir string) map[string]string {
	t.Helper()
	out := map[string]string{}
	err := filepath.WalkDir(dir, func(p string, e fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		if e.Name() == "captures" {
			return fs.SkipDir
		}
		if !e.IsDir() {
			data, err := os.ReadFile(p)
			rel, _ := filepath.Rel(dir, p)
			out[rel] = string(data)
			return err
		}
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return out
}

// A restore that is killed twice in a row, at any step, keeps one copy of the
// data that was live before it, whole, and no half copies of its own.
func TestKilledRestoreKeepsOneWholeCopy(t *testing.T) {
	state := func(t *testing.T) (*fakeHost, string, string, map[string]string) {
		f, one, two := withUserData(t)
		killAtStart(t, f, two, "1.2.0")
		f.damageData()
		for _, p := range []string{"runs.db-wal", "reports/r.json", "captures/c.pcap"} {
			p = filepath.Join(f.root, ctlData, p)
			if err := errors.Join(os.MkdirAll(filepath.Dir(p), 0o755), os.WriteFile(p, []byte("live "+filepath.Base(p)), 0o644)); err != nil {
				t.Fatal(err)
			}
		}
		return f, one, two, files(t, filepath.Join(f.root, ctlData))
	}
	// recover runs the setup of the old version and kills it at the call k of
	// its way back, when k is not negative. It returns the number of calls.
	recoverAt := func(t *testing.T, f *fakeHost, one string, k int, otherDevice bool) int {
		t.Helper()
		// The calls that count are those of the restore itself.
		ops, n, restoring, back := f.ops(), 0, false, false
		call := func() {
			if !restoring || back {
				return
			}
			if n == k {
				panic(errKilled)
			}
			n++
		}
		chown, rename := ops.chown, ops.rename
		ops.chown = func(file *os.File, uid, gid int) error {
			call()
			return chown(file, uid, gid)
		}
		ops.rename = func(oldpath, newpath string) error {
			if otherDevice && strings.HasPrefix(oldpath, filepath.Join(f.root, ctlData)+"/") &&
				strings.HasPrefix(newpath, filepath.Join(f.root, setupData)+"/") {
				return &os.LinkError{Op: "rename", Old: oldpath, New: newpath, Err: syscall.EXDEV}
			}
			call()
			return rename(oldpath, newpath)
		}
		ops.step = func(what string) {
			restoring = restoring || what == "the settings and units are back"
			call()
			back = back || what == "the record is back"
		}
		f.execWith(ops, one, "1.1.0", "setup")
		return n
	}
	for name, otherDevice := range map[string]bool{"same device": false, "other device": true} {
		f, one, _, _ := state(t)
		total := recoverAt(t, f, one, -1, otherDevice)
		if total < 8 {
			t.Fatalf("only %d calls", total)
		}
		for k1 := range total {
			for k2 := range total {
				f, one, _, live := state(t)
				recoverAt(t, f, one, k1, otherDevice)
				recoverAt(t, f, one, k2, otherDevice)
				recoverAt(t, f, one, -1, otherDevice)
				f.wantInstalled("1.1.0")
				found, err := filepath.Glob(filepath.Join(f.root, setupData, "replaced-*"))
				if err != nil {
					t.Fatal(err)
				}
				var got map[string]string
				if len(found) == 1 {
					got = files(t, found[0])
				}
				now := files(t, filepath.Join(f.root, ctlData))
				if !maps.Equal(got, live) || now["runs.db"] != userData || now["runs.db-wal"] != "" || now[restoreMarker] != "" {
					t.Fatalf("%s, killed at %d then %d: moved aside %v holding %v, want %v; live %v", name, k1, k2, found, got, live, now)
				}
			}
		}
	}
}

func TestSetupNamesTheDataThatRestoresKept(t *testing.T) {
	f, one, two := withUserData(t)
	killAtStart(t, f, two, "1.2.0")
	out := f.must(one, "1.1.0", "setup")
	found, err := filepath.Glob(filepath.Join(f.root, setupData, "replaced-*"))
	if err != nil || len(found) != 1 {
		t.Fatal(found, err)
	}
	line := found[0] + " (1 MB)"
	lines := strings.Split(strings.TrimSpace(out), "\n")
	if !strings.Contains(lines[len(lines)-1], line) {
		t.Errorf("the last line does not name %s:\n%s", line, out)
	}
	out = f.must(two, "1.2.0", "setup")
	lines = strings.Split(strings.TrimSpace(out), "\n")
	if !strings.Contains(lines[len(lines)-1], line) {
		t.Errorf("the last line of an upgrade does not name %s:\n%s", line, out)
	}
	f.free = 1000
	code, out := f.exec(fakeBundle(t, "1.3.0"), "1.3.0", "setup")
	if code == ExitOK {
		t.Fatal(out)
	}
	wantAll(t, out, "bytes are needed", line)
}

// A copy that does not belong to the install has a way out, which every
// message names, and which keeps the data.
func TestTheWayOutOfACopyThatDoesNotFit(t *testing.T) {
	const way = "sudo /usr/local/bin/fps uninstall"
	spoil := func(t *testing.T, f *fakeHost) {
		t.Helper()
		other := strings.Replace(f.read(previousPath), `"1.1.0"`, `"1.1.5"`, 1)
		if err := os.WriteFile(filepath.Join(f.root, previousPath), []byte(other), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	for _, from := range []string{"a new setup", "a rollback"} {
		t.Run(from, func(t *testing.T) {
			f, one, two := withUserData(t)
			var out string
			if from == "a new setup" {
				killAtStart(t, f, two, "1.2.0")
				spoil(t, f)
				_, out = f.exec(one, "1.1.0", "setup")
			} else {
				f.failController = "1.2.0"
				ops := f.ops()
				ops.step = func(what string) {
					if strings.HasPrefix(what, "write the units") {
						spoil(t, f)
					}
				}
				_, out, _ = f.execWith(ops, two, "1.2.0", "setup")
			}
			wantAll(t, out, way+" (without --purge, the data stays), then sudo ./fps setup")
			if strings.Contains(out, "which restores it") {
				t.Errorf("the message asks for setup again, which stops here again:\n%s", out)
			}
			f.failController = ""
			f.damageData()
			f.must(one, "1.1.0", "uninstall")
			f.must(one, "1.1.0", "setup")
			f.wantInstalled("1.1.0")
			f.wantData()
		})
	}
}

func TestTokenHintPrintsTheWholeCommand(t *testing.T) {
	a := &app{args: []string{"run", "list", "--state", "a b"}}
	wantAll(t, a.noTokenHint(), `sudo /usr/local/bin/fps run list --state "a b"`)
}
