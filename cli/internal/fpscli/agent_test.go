// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G304, G306: the test trees are made to be read.
package fpscli

import (
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/x509"
	"encoding/pem"
	"errors"
	"math/big"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"
)

func testCA(t *testing.T) []byte {
	t.Helper()
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	tmpl := &x509.Certificate{SerialNumber: big.NewInt(1), IsCA: true, BasicConstraintsValid: true, NotAfter: time.Now().Add(time.Hour)}
	der, err := x509.CreateCertificate(rand.Reader, tmpl, tmpl, &key.PublicKey, key)
	if err != nil {
		t.Fatal(err)
	}
	return pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der})
}

// computerA is an installed computer, and a folder for the join file.
func computerA(t *testing.T) (*fakeHost, string, string) {
	t.Helper()
	f, b := newFakeHost(t), fakeBundle(t, "1.2.0")
	f.must(b, "1.2.0", "setup")
	if err := os.WriteFile(filepath.Join(f.root, caPath), testCA(t), 0o644); err != nil {
		t.Fatal(err)
	}
	f.online = []string{localAgentID}
	f.calls = nil
	return f, b, filepath.Join(t.TempDir(), "agent-b.fpsjoin")
}

func (f *fakeHost) restarts() int {
	n := 0
	for _, c := range f.calls {
		if c == "systemctl restart "+controllerUnit {
			n++
		}
	}
	return n
}

func TestAgentAdd(t *testing.T) {
	f, b, file := computerA(t)
	old := f.read(configPath)
	out := f.must(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
	wantAll(t, out, "scp "+file+" USER@COMPUTER_B:", "sudo ./fps setup --join ~/agent-b.fpsjoin", "same download (version 1.2.0)",
		"works once, until", "is a key", "TCP 8444 and 8445")

	data, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	if st, _ := os.Stat(file); st.Mode().Perm() != 0o600 {
		t.Errorf("mode %o", st.Mode().Perm())
	}
	j, err := decodeJoin(data)
	if err != nil {
		t.Fatal(err)
	}
	if j.AgentID != "agent-b" || !slices.Equal(j.Addresses, []string{"10.10.0.1"}) || j.GRPCPort != 8444 || j.EnrollPort != 8445 ||
		j.Token != "fps-enroll-SECRET" || j.Version != "1.2.0" || !j.Expires.After(time.Now().Add(59*time.Minute)) {
		t.Errorf("%+v", *j)
	}
	if strings.Contains(out, j.Token) || strings.Contains(strings.Join(f.calls, "\n"), j.Token) {
		t.Errorf("the token is in the output or in a command line:\n%s\n%v", out, f.calls)
	}
	wantAll(t, strings.Join(f.calls, "\n"), "-agent-id agent-b -ttl 1h0m0s")

	cfg := f.read(configPath)
	wantAll(t, cfg, `listen: "127.0.0.1:8443"`, `grpc_listen: "0.0.0.0:8444"`, `enroll_listen: "0.0.0.0:8445"`,
		`tls_names: [localhost, 127.0.0.1, "::1", 10.10.0.1]`)
	if old == cfg || exists(filepath.Join(f.root, configBefore)) || f.restarts() != 1 {
		t.Errorf("the copy stayed, or restarts %d", f.restarts())
	}

	// Again, for a lost file: a new file and no restart.
	f.calls = nil
	wantAll(t, f.must(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file), "no restart is needed")
	if f.read(configPath) != cfg || f.restarts() != 0 {
		t.Error("a second add changed or restarted something")
	}
	// A second address is added to the list.
	f.must(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.20.0.1", "--out", file)
	wantAll(t, f.read(configPath), `tls_names: [localhost, 127.0.0.1, "::1", 10.10.0.1, 10.20.0.1]`)

	// An upgrade keeps the ports open.
	cfg = f.read(configPath)
	f.must(fakeBundle(t, "1.3.0"), "1.3.0", "setup")
	if f.read(configPath) != cfg {
		t.Error("the upgrade closed the ports")
	}
	f.must(b, "1.3.0", "uninstall", "--purge")
	if exists(filepath.Join(f.root, etcDir)) {
		t.Error("--purge left /etc/fps")
	}
}

func TestAgentAddDryRun(t *testing.T) {
	f, b, file := computerA(t)
	before := f.tree()
	out := f.must(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file, "--dry-run")
	wantSame(t, "a dry run changed something", before, f.tree())
	wantAll(t, out, "would keep a copy", "would open the ports", "would restart", "would make a token", "would write "+file, "nothing was changed")
	if exists(file) || f.restarts() != 0 || strings.Contains(strings.Join(f.calls, "\n"), controllerName) {
		t.Errorf("a dry run did something: %v", f.calls)
	}
}

func TestAgentAddRollsBack(t *testing.T) {
	for name, fail := range map[string]func(*fakeHost){
		"the controller does not start": func(f *fakeHost) { f.failOpen = true },
		"the address does not answer":   func(f *fakeHost) { f.failDial = true },
	} {
		t.Run(name, func(t *testing.T) {
			f, b, file := computerA(t)
			before := f.tree()
			fail(f)
			code, out := f.exec(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
			if code != ExitFailed {
				t.Fatalf("exit %d\n%s", code, out)
			}
			wantAll(t, out, "Nothing was changed")
			wantSame(t, "a failed add", before, f.tree())
			if exists(file) || f.restarts() != 2 {
				t.Errorf("file written, or %d restarts", f.restarts())
			}
		})
	}
}

func TestAgentAddRefuses(t *testing.T) {
	f, b, file := computerA(t)
	open := filepath.Join(t.TempDir(), "open")
	if err := os.Mkdir(open, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(open, 0o777); err != nil {
		t.Fatal(err)
	}
	before := f.tree()
	add := func(args ...string) []string {
		return append([]string{"agent", "add", "--out", file}, args...)
	}
	for _, c := range []struct {
		args []string
		want string
		set  func()
	}{
		{add("local", "--address", "10.10.0.1"), "belongs to the agent of this computer", nil},
		{add("a b", "--address", "10.10.0.1"), "does not work", nil},
		{append(add("--address", "10.10.0.1"), "--", "-x"), "does not work", nil},
		{add("agent-b"), "needs --address", nil},
		{add("agent-b", "--address", "fe80::1"), "IPv6", nil},
		{add("agent-b", "--address", "127.0.0.1"), "cannot reach", nil},
		{add("agent-b", "--address", "computer-a"), "not a name", nil},
		{add("agent-b", "--address", "10.9.9.9"), "does not have the address 10.9.9.9. It has: 10.10.0.1, 10.20.0.1", nil},
		{add("agent-b", "--address", "10.10.0.1", "--ttl", "200h"), "--ttl", nil},
		{[]string{"agent", "add", "agent-b", "--address", "10.10.0.1", "--out", "/etc/passwd"}, "must end in", nil},
		{[]string{"agent", "add", "agent-b", "--address", "10.10.0.1", "--out", open + "/a.fpsjoin"}, "only you and root", nil},
		{add("agent-b", "--address", "10.10.0.1"), "agent remove agent-b", func() { f.online = []string{"agent-b"} }},
		{add("agent-b", "--address", "10.10.0.1"), "run r7 is active", func() { f.online, f.activeRun = nil, "r7" }},
	} {
		if c.set != nil {
			c.set()
		}
		code, out := f.exec(b, "1.2.0", c.args...)
		if code == ExitOK || !strings.Contains(out, c.want) {
			t.Errorf("%v: exit %d, want %q\n%s", c.args, code, c.want, out)
		}
	}
	wantSame(t, "a refusal changed something", before, f.tree())
}

func TestAgentAddOwnList(t *testing.T) {
	f, b, file := computerA(t)
	// A list of the owner that fps cannot read for sure stays as it is.
	cfg := f.read(configPath) + "tls_names:\n  - a.example\n"
	if err := os.WriteFile(filepath.Join(f.root, configPath), []byte(cfg), 0o644); err != nil {
		t.Fatal(err)
	}
	code, out := f.exec(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
	if code == ExitOK || f.read(configPath) != cfg {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "nothing was changed", `grpc_listen: "0.0.0.0:8444"`, `tls_names: [localhost, 127.0.0.1, "::1", 10.10.0.1]`)
}

func TestAgentRemove(t *testing.T) {
	f, b, _ := computerA(t)
	f.revoked = "revoked 1 certificate(s) of agent agent-b and ended its session\n"
	wantAll(t, f.must(b, "1.2.0", "agent", "remove", "agent-b"), "certificate of agent-b is ended", "as offline", "ports for agents stay open")
	wantAll(t, strings.Join(f.calls, "\n"), controllerName+" revoke -admin-socket", "-agent-id agent-b")
	f.revoked = "revoked 0 certificate(s) of agent x and ended its session\n"
	wantAll(t, f.must(b, "1.2.0", "agent", "remove", "x"), "no certificate for x")
	if code, out := f.exec(b, "1.2.0", "agent", "remove", "local"); code != ExitUsage {
		t.Errorf("remove local: exit %d\n%s", code, out)
	}
}

// A kill or a loss of power between the new file and its check leaves the copy.
func TestAgentAddAfterAKill(t *testing.T) {
	for name, address := range map[string]string{"the same address": "10.10.0.1", "another address": "10.20.0.1"} {
		t.Run(name, func(t *testing.T) {
			f, b, file := computerA(t)
			before := f.tree()
			old := f.read(configPath)
			opened, err := openConfig([]byte(old), []string{"10.10.0.1"})
			if err != nil {
				t.Fatal(err)
			}
			for p, data := range map[string]string{configBefore: old, configPath: string(opened.data)} {
				if err := os.WriteFile(filepath.Join(f.root, p), []byte(data), 0o644); err != nil {
					t.Fatal(err)
				}
			}
			// The controller cannot take the ports, so it is down.
			f.down, f.failOpen, f.failDial = true, true, true
			code, out := f.exec(b, "1.2.0", "agent", "add", "agent-b", "--address", address, "--out", file)
			if code != ExitFailed {
				t.Fatalf("exit %d\n%s", code, out)
			}
			wantAll(t, out, "did not finish", "old configuration is back")
			wantSame(t, "after the undo", before, f.tree())
			if f.restarts() != 1 {
				t.Errorf("%d restarts", f.restarts())
			}
		})
	}
	// The change works: only the copy goes.
	f, b, file := computerA(t)
	f.must(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
	if err := os.WriteFile(filepath.Join(f.root, configBefore), []byte("old"), 0o644); err != nil {
		t.Fatal(err)
	}
	f.must(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
	if exists(filepath.Join(f.root, configBefore)) {
		t.Error("the copy stayed")
	}
}

func TestAgentOutputHasNoControlCharacters(t *testing.T) {
	f, b, file := computerA(t)
	f.activeRun = "r7\x1b[2J\u009b\r"
	_, out := f.exec(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
	wantAll(t, out, "the run r7[2J is active")
	f.activeRun, f.runAsErr = "", errors.New("fps-controller: exit status 1: \x1b]0;x\aboom\nmore")
	for _, args := range [][]string{{"agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file}, {"agent", "remove", "agent-b"}} {
		_, out = f.exec(b, "1.2.0", args...)
		wantAll(t, out, "]0;xboom more")
		if strings.ContainsAny(out, "\x1b\a\r\u009b") {
			t.Errorf("control characters in %q", out)
		}
	}
}

func TestAgentAddSaysThatThePortsStayOpen(t *testing.T) {
	for name, fail := range map[string]func(f *fakeHost, file string){
		"no token": func(f *fakeHost, _ string) { f.runAsErr = errors.New("boom") },
		"no file": func(f *fakeHost, file string) {
			ops := f.ops()
			ops.rename = func(oldpath, newpath string) error {
				if newpath == file {
					return errors.New("disk full")
				}
				return os.Rename(oldpath, newpath)
			}
			f.hostOps = ops
		},
	} {
		t.Run(name, func(t *testing.T) {
			f, b, file := computerA(t)
			fail(f, file)
			code, out := f.exec(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
			if code != ExitFailed {
				t.Fatalf("exit %d\n%s", code, out)
			}
			wantAll(t, out, "ports 8444 and 8445 of this computer stay open", `grpc_listen: "127.0.0.1:8444"`,
				`enroll_listen: "127.0.0.1:8445"`, "sudo systemctl restart "+controllerUnit)
		})
	}
}

// leftByAKill puts computer A where a kill between the new file and its check
// leaves it, with cfg as the file that is there now.
func leftByAKill(t *testing.T, f *fakeHost, old, cfg string) {
	t.Helper()
	for p, data := range map[string]string{configBefore: old, configPath: cfg} {
		if err := os.WriteFile(filepath.Join(f.root, p), []byte(data), 0o644); err != nil {
			t.Fatal(err)
		}
	}
}

func TestAgentAddKeepsAHandEditAfterAKill(t *testing.T) {
	f, b, file := computerA(t)
	old := f.read(configPath)
	opened, err := openConfig([]byte(old), []string{"10.10.0.1"})
	if err != nil {
		t.Fatal(err)
	}
	leftByAKill(t, f, old, string(opened.data)+"log_level: debug\n")
	before := f.tree()
	f.down, f.failDial = true, true
	code, out := f.exec(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	cfg, saved := filepath.Join(f.root, configPath), filepath.Join(f.root, configBefore)
	wantAll(t, out, "did not finish", "changed since then", "sudo diff "+saved+" "+cfg,
		"sudo cp "+saved+" "+cfg, "sudo systemctl restart "+controllerUnit)
	wantSame(t, "a hand edit", before, f.tree())
	if f.restarts() != 0 {
		t.Errorf("%d restarts", f.restarts())
	}
}

func TestAgentAddAfterAKillWaitsForARun(t *testing.T) {
	f, b, file := computerA(t)
	old := f.read(configPath)
	opened, err := openConfig([]byte(old), []string{"10.10.0.1"})
	if err != nil {
		t.Fatal(err)
	}
	leftByAKill(t, f, old, string(opened.data))
	before := f.tree()
	f.failDial, f.activeRun = true, "r7"
	code, out := f.exec(b, "1.2.0", "agent", "add", "agent-b", "--address", "10.10.0.1", "--out", file)
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "run r7 is active")
	wantSame(t, "during a run", before, f.tree())
	if f.restarts() != 0 {
		t.Errorf("%d restarts", f.restarts())
	}
}
