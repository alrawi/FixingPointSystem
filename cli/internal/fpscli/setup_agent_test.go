// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G304, G306: the test trees are made to be read.
package fpscli

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/json"
	"encoding/pem"
	"errors"
	"fmt"
	"io/fs"
	"math/big"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"testing"
	"time"
)

// computerB is a second computer with the fakes of an agent that uses its
// token: it deletes the token file and writes a certificate.
type computerB struct {
	*fakeHost
	t *testing.T
	// refuse is a token that computer A refuses, down an address that does
	// not answer, and grpcDown a closed port of the agent.
	refuse, grpcDown, failed bool
	down                     string
	log                      string // the log of the agent
	ends                     time.Time
	file                     string
	// noSession is an agent that gets its certificate and never a session.
	noSession bool
	ca        []byte // of computer A
}

func newComputerB(t *testing.T) *computerB {
	t.Helper()
	c := &computerB{
		fakeHost: newFakeHost(t), t: t, ends: time.Now().Add(20 * time.Hour),
		file: filepath.Join(t.TempDir(), "agent-b.fpsjoin"),
	}
	c.hostOps = c.agentOps()
	return c
}

func (c *computerB) agentOps() *hostOps {
	ops := c.ops()
	ops.run = func(ctx context.Context, name string, args ...string) ([]byte, error) {
		switch {
		case name == "systemctl" && args[0] == "show":
			return []byte("0123456789abcdef\n"), nil
		case name == "journalctl":
			if c.refuse {
				return []byte("fps-agent: error: the controller refused the enrollment token (HTTP 401)"), nil
			}
			if c.log == "" && !c.noSession && c.active[agentUnit] {
				return []byte(`{"fields":{"message":"session open"}}`), nil
			}
			return []byte(c.log), nil
		case name == "systemctl" && args[0] == "is-failed":
			if c.failed {
				return nil, nil
			}
			return nil, errors.New("not failed")
		}
		out, err := c.run(ctx, name, args...)
		if err == nil && name == "systemctl" && (args[0] == "restart" || args[0] == "start") && args[1] == agentUnit {
			c.agentStarts()
		}
		return out, err
	}
	ops.dialTLS = func(_ context.Context, addr string, ca []byte) error {
		if c.down != "" && strings.HasPrefix(addr, c.down) {
			return errors.New("connection refused")
		}
		if _, _, err := parseCA(ca); err != nil {
			return err
		}
		return nil
	}
	ops.dialTCP = func(_ context.Context, addr string) error {
		if c.grpcDown || c.down != "" && strings.HasPrefix(addr, c.down) {
			return errors.New("connection refused")
		}
		return nil
	}
	return ops
}

func (c *computerB) agentStarts() {
	c.failed = false
	token := filepath.Join(c.root, enrollTokenPath)
	if !exists(token) {
		return
	}
	if c.refuse {
		c.failed = true
		delete(c.active, agentUnit)
		return
	}
	pki := filepath.Join(c.root, agentData, "pki")
	ca, err := os.ReadFile(filepath.Join(c.root, caPath))
	unit, errUnit := os.ReadFile(filepath.Join(c.root, unitDir, agentUnit))
	if err := errors.Join(err, errUnit); err != nil {
		c.t.Error(err)
		return
	}
	_, id, _ := strings.Cut(string(unit), "--agent-id ")
	id, _, _ = strings.Cut(id, " ")
	if err := errors.Join(os.MkdirAll(pki, 0o700),
		os.WriteFile(filepath.Join(pki, "agent.crt"), signed(c.t, ca, id, c.ends), 0o600),
		os.WriteFile(filepath.Join(pki, "agent.key"), []byte("key"), 0o600),
		os.Remove(token)); err != nil {
		c.t.Error(err)
	}
}

var (
	serial int64 = 1
	caKeys       = map[string]*ecdsa.PrivateKey{}
)

// newCA is the certificate authority of one computer A.
func newCA(t *testing.T) []byte {
	t.Helper()
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	serial++
	tmpl := &x509.Certificate{
		SerialNumber: big.NewInt(serial), Subject: pkix.Name{CommonName: fmt.Sprint("CA ", serial)},
		IsCA: true, BasicConstraintsValid: true, KeyUsage: x509.KeyUsageCertSign,
		NotBefore: time.Now().Add(-90 * 24 * time.Hour), NotAfter: time.Now().Add(time.Hour * 24 * 900),
	}
	der, err := x509.CreateCertificate(rand.Reader, tmpl, tmpl, &key.PublicKey, key)
	if err != nil {
		t.Fatal(err)
	}
	ca := pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der})
	caKeys[string(ca)] = key
	return ca
}

// signed is the certificate of the agent id, issued by the authority ca.
func signed(t *testing.T, ca []byte, id string, ends time.Time) []byte {
	t.Helper()
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	block, _ := pem.Decode(ca)
	issuer, err := x509.ParseCertificate(block.Bytes)
	if err != nil {
		t.Fatal(err)
	}
	serial++
	tmpl := &x509.Certificate{
		SerialNumber: big.NewInt(serial), Subject: pkix.Name{CommonName: id},
		NotBefore: ends.Add(-24 * time.Hour), NotAfter: ends,
		ExtKeyUsage: []x509.ExtKeyUsage{x509.ExtKeyUsageClientAuth},
	}
	der, err := x509.CreateCertificate(rand.Reader, tmpl, issuer, &key.PublicKey, caKeys[string(ca)])
	if err != nil {
		t.Fatal(err)
	}
	return pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der})
}

// setCA gives the join file the authority of another computer A.
func setCA(t *testing.T, j *joinFile, ca []byte) {
	t.Helper()
	clean, fingerprint, err := parseCA(ca)
	if err != nil {
		t.Fatal(err)
	}
	j.CAPEM, j.CASHA256 = string(clean), fingerprint
}

// The tests of the second computer pass the code of the file, as a script
// does, unless they say otherwise.
func (c *computerB) withCode(args []string) []string {
	if !slices.Contains(args, "--join") || slices.Contains(args, "--code") {
		return args
	}
	data, err := os.ReadFile(c.file)
	var j joinFile
	if err != nil || json.Unmarshal(data, &j) != nil || len(j.CASHA256) < 32 {
		return args
	}
	return append(slices.Clone(args), "--code", joinCode(j.CASHA256))
}

func (c *computerB) exec(bundle, version string, args ...string) (int, string) {
	return c.fakeHost.exec(bundle, version, c.withCode(args)...)
}

func (c *computerB) must(bundle, version string, args ...string) string {
	c.t.Helper()
	return c.fakeHost.must(bundle, version, c.withCode(args)...)
}

func (c *computerB) execWith(ops *hostOps, bundle, version string, args ...string) (int, string, bool) {
	return c.fakeHost.execWith(ops, bundle, version, c.withCode(args)...)
}

// write puts a join file there, as scp does.
func (c *computerB) write(change func(j *joinFile)) *joinFile {
	c.t.Helper()
	j := testJoin(c.t)
	if c.ca == nil {
		c.ca = newCA(c.t)
	}
	setCA(c.t, j, c.ca)
	j.Expires = time.Now().Add(time.Hour).UTC().Truncate(time.Second)
	if change != nil {
		change(j)
	}
	data, err := json.Marshal(j) // no validation: tests write bad files
	if err != nil {
		c.t.Fatal(err)
	}
	if err := os.WriteFile(c.file, data, 0o600); err != nil {
		c.t.Fatal(err)
	}
	return j
}

func (c *computerB) record() *record {
	c.t.Helper()
	r, err := (&app{env: Env{root: c.root}}).readRecord()
	if err != nil {
		c.t.Fatal(err)
	}
	return r
}

// snapshot is every file with its content, not only its name.
func (c *computerB) snapshot() []string {
	c.t.Helper()
	out := c.tree()
	err := filepath.WalkDir(c.root, func(p string, e fs.DirEntry, err error) error {
		if err != nil || e.IsDir() || strings.HasSuffix(p, lockPath) {
			return err
		}
		if e.Type()&fs.ModeSymlink != 0 {
			to, err := os.Readlink(p)
			out = append(out, p+"->"+to)
			return err
		}
		data, err := os.ReadFile(p)
		out = append(out, p+"="+sumOf(data))
		return err
	})
	if err != nil {
		c.t.Fatal(err)
	}
	slices.Sort(out)
	return out
}

func (c *computerB) wantAgent(version, address string) {
	c.t.Helper()
	r := c.record()
	if r == nil || !r.Complete || r.Version != version || r.Role != roleAgent || r.Port != 0 ||
		r.AgentID != "agent-b" || r.Controller != "https://"+address+":8444" || r.Enroll != address+":8445" {
		c.t.Fatalf("the record is %+v", r)
	}
	if c.current() != version || !c.enabled[agentUnit] || !c.active[agentUnit] {
		c.t.Errorf("current %q, enabled %v, running %v", c.current(), c.enabled, c.active)
	}
	if !exists(filepath.Join(c.root, agentCertPath)) || exists(filepath.Join(c.root, enrollTokenPath)) {
		c.t.Error("no certificate, or the token is left")
	}
	unit := c.read(unitDir + "/" + agentUnit)
	wantAll(c.t, unit, "--controller https://"+address+":8444 ", "--enroll-address "+address+":8445 ", "--agent-id agent-b ",
		"--tls-ca "+caPath, "After=network-online.target\n", "Wants=network-online.target\n", "User=fps-agent")
	if strings.Contains(unit, controllerUnit) {
		c.t.Errorf("the unit names the controller:\n%s", unit)
	}
}

func TestJoinSetup(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	clean := c.tree()
	j := c.write(func(j *joinFile) { j.Addresses = []string{"10.9.9.9", "10.10.0.1"} })
	c.down = "10.9.9.9"
	out := c.must(b, "1.2.0", "setup", "--join", c.file)
	c.wantAgent("1.2.0", "10.10.0.1")
	wantAll(t, out, joinCode(j.CASHA256), "at 10.10.0.1 as the agent agent-b", "on computer A, run: sudo /usr/local/bin/fps status")
	if strings.Index(out, joinCode(j.CASHA256)) > strings.Index(out, "write the record") {
		t.Errorf("the code comes after the first change:\n%s", out)
	}
	if strings.Contains(out, j.Token) || strings.Contains(c.read(unitDir+"/"+agentUnit), j.Token) ||
		strings.Contains(strings.Join(c.calls, "\n"), j.Token) {
		t.Error("the token is in the output, the unit, or an argument")
	}
	if exists(c.file) {
		t.Error("the join file is left")
	}
	if c.read(caPath) != j.CAPEM || c.mode(caPath) != 0o644 || c.mode(agentData) != 0o700 {
		t.Error("the certificate authority, or a mode")
	}
	if _, ok := c.users[ctlUser]; ok || exists(filepath.Join(c.root, ctlData)) || exists(filepath.Join(c.root, tokenPath)) ||
		exists(filepath.Join(c.root, configPath)) {
		t.Error("the second computer got a part of the controller")
	}
	if !exists(filepath.Join(c.root, modulesDir, "http1", "manifest.yaml")) {
		t.Error("no module")
	}
	if (&app{env: Env{root: c.root}}).permanent() != nil {
		t.Error("an agent install counts as an install with a controller")
	}

	// Again, without the file: nothing changes.
	before := c.snapshot()
	wantAll(t, c.must(b, "1.2.0", "setup"), "already installed here as the agent agent-b")
	wantSame(t, "a second setup", before, c.snapshot())
	// A stopped agent is started.
	delete(c.active, agentUnit)
	c.must(b, "1.2.0", "setup")
	c.wantAgent("1.2.0", "10.10.0.1")

	// An upgrade keeps the agent and its identity.
	key := c.read(agentCertPath)
	c.must(fakeBundle(t, "1.3.0"), "1.3.0", "setup")
	c.wantAgent("1.3.0", "10.10.0.1")
	if c.read(agentCertPath) != key || exists(filepath.Join(c.root, optDir, "1.2.0")) ||
		!strings.Contains(c.read(modulesDir+"/http1/manifest.yaml"), "1.3.0") {
		t.Errorf("after the upgrade:\n%s", strings.Join(c.tree(), "\n"))
	}

	// Join again: only the enrollment, at another address.
	c.write(func(j *joinFile) { j.Version, j.Addresses = "1.3.0", []string{"10.20.0.1"} })
	out = c.must(fakeBundle(t, "1.3.0"), "1.3.0", "setup", "--join", c.file)
	c.wantAgent("1.3.0", "10.20.0.1")
	if strings.Contains(out, "copy the programs") || c.read(agentCertPath) == key {
		t.Errorf("joining again:\n%s", out)
	}

	out = c.must(b, "1.3.0", "uninstall")
	wantAll(t, out, "removed, with its key and certificate", "sudo /usr/local/bin/fps agent remove agent-b")
	if strings.Contains(out, controllerUnit) {
		t.Errorf("uninstall speaks of the controller:\n%s", out)
	}
	wantSame(t, "uninstall left something", clean, c.tree())
	if len(c.users) != 2 || len(c.enabled)+len(c.active) != 0 {
		t.Errorf("users %v, enabled %v, running %v", c.users, c.enabled, c.active)
	}
}

func TestJoinSetupRefusals(t *testing.T) {
	for name, tc := range map[string]struct {
		change func(c *computerB, j *joinFile)
		spoil  func(c *computerB)
		args   []string
		want   string
	}{
		"version":     {change: func(_ *computerB, j *joinFile) { j.Version = "1.3.0" }, want: "this download is 1.2.0, and computer A runs 1.3.0"},
		"expired":     {change: func(_ *computerB, j *joinFile) { j.Expires = time.Now().Add(-time.Minute) }, want: "expired at"},
		"too long":    {change: func(_ *computerB, j *joinFile) { j.Expires = time.Now().Add(8 * 24 * time.Hour) }, want: "more than 7 days"},
		"format":      {change: func(_ *computerB, j *joinFile) { j.Format = "fps-join/2" }, want: "format"},
		"agent name":  {change: func(_ *computerB, j *joinFile) { j.AgentID = "a b" }, want: "damaged"},
		"addresses":   {change: func(_ *computerB, j *joinFile) { j.Addresses = slices.Repeat([]string{"10.10.0.1"}, 9) }, want: "too many addresses"},
		"unreachable": {change: func(c *computerB, _ *joinFile) { c.down = "10.10.0.1" }, want: "computer A cannot be reached"},
		"agent port":  {change: func(c *computerB, _ *joinFile) { c.grpcDown = true }, want: "computer A cannot be reached"},
		"unknown field": {spoil: func(c *computerB) {
			data, _ := os.ReadFile(c.file)
			_ = os.WriteFile(c.file, []byte(`{"extra":1,`+string(data[1:])), 0o600)
		}, want: "not a join file"},
		"a link": {spoil: func(c *computerB) {
			_ = os.Rename(c.file, c.file+".real")
			_ = os.Symlink(c.file+".real", c.file)
		}, want: "not a link"},
		"open folder": {spoil: func(c *computerB) { _ = os.Chmod(filepath.Dir(c.file), 0o777) }, want: "only you and root"},
		"open file":   {spoil: func(c *computerB) { _ = os.Chmod(c.file, 0o666) }, want: "only you and root"},
		"port":        {args: []string{"--port", "9000"}, want: "leave out --port"},
		"operator":    {args: []string{"--operator", "alice"}, want: "leave out --port and --operator"},
	} {
		for _, joined := range []bool{false, true} {
			t.Run(fmt.Sprintf("%s joined=%v", name, joined), func(t *testing.T) {
				c, b := newComputerB(t), fakeBundle(t, "1.2.0")
				if joined {
					c.write(nil)
					c.must(b, "1.2.0", "setup", "--join", c.file)
				}
				c.write(func(j *joinFile) {
					if tc.change != nil {
						tc.change(c, j)
					}
				})
				if tc.spoil != nil {
					tc.spoil(c)
				}
				before := c.snapshot()
				c.calls = nil
				code, out := c.exec(b, "1.2.0", append([]string{"setup", "--join", c.file}, tc.args...)...)
				if code == ExitOK || !strings.Contains(out, tc.want) {
					t.Fatalf("exit %d, want %q:\n%s", code, tc.want, out)
				}
				wantSame(t, "a refused join", before, c.snapshot())
				for _, call := range c.calls {
					if !strings.HasPrefix(call, "getent ") {
						t.Errorf("a refused join ran %s", call)
					}
				}
				if !exists(c.file) {
					t.Error("the join file is gone")
				}
			})
		}
	}
}

func TestJoinSetupOnComputerA(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.hostOps = nil
	c.must(b, "1.2.0", "setup")
	c.hostOps = c.agentOps()
	c.write(nil)
	before := c.snapshot()
	code, out := c.exec(b, "1.2.0", "setup", "--join", c.file)
	if code == ExitOK {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "computer A, not a second computer", "sudo /usr/local/bin/fps uninstall")
	wantSame(t, "join on computer A", before, c.snapshot())
}

func TestJoinSetupDryRun(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	before := c.snapshot()
	c.calls = nil
	out := c.must(b, "1.2.0", "setup", "--join", c.file, "--dry-run")
	wantSame(t, "a dry run", before, c.snapshot())
	wantAll(t, out, "would create the system user and group fps-agent", "would give the agent the token", "nothing was changed")
	for _, call := range c.calls {
		if !strings.HasPrefix(call, "getent ") {
			t.Errorf("a dry run ran %s", call)
		}
	}
	if !exists(c.file) {
		t.Error("the join file is gone")
	}
}

func TestSetupNotJoined(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	ops := c.agentOps()
	ops.step = func(what string) {
		if strings.HasPrefix(what, "write the record") {
			panic(errKilled)
		}
	}
	c.execWith(ops, b, "1.2.0", "setup", "--join", c.file)
	before := c.snapshot()
	code, out := c.exec(b, "1.2.0", "setup")
	if code == ExitOK || !strings.Contains(out, "has not joined computer A yet") {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantSame(t, "a setup without the file", before, c.snapshot())
}

func TestJoinSetupRefusedToken(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	clean := c.snapshot()
	c.write(nil)
	c.refuse = true
	code, out := c.exec(b, "1.2.0", "setup", "--join", c.file)
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "computer A refused the token", "sudo /usr/local/bin/fps agent remove agent-b", "as it was before")
	wantSame(t, "a refused token", clean, c.snapshot())

	// On a computer that joined already, the agent that was there runs again.
	c.refuse = false
	c.must(b, "1.2.0", "setup", "--join", c.file)
	c.write(func(j *joinFile) { j.Addresses = []string{"10.20.0.1"} })
	before := c.snapshot()
	c.refuse = true
	code, out = c.exec(b, "1.2.0", "setup", "--join", c.file)
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "installed as it was before")
	wantSame(t, "a refused join again", before, c.snapshot())
	c.wantAgent("1.2.0", "10.10.0.1")
}

func TestFailedAgentUpgradeGoesBack(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	c.must(b, "1.2.0", "setup", "--join", c.file)
	before := c.snapshot()
	// The new agent does not come up: it is never active.
	ops := c.agentOps()
	run := ops.run
	ops.run = func(ctx context.Context, name string, args ...string) ([]byte, error) {
		if name == "systemctl" && c.current() == "1.3.0" && (args[0] == "is-active" || args[0] == "is-failed") {
			if args[0] == "is-failed" {
				return nil, nil
			}
			return nil, errors.New("inactive")
		}
		return run(ctx, name, args...)
	}
	code, out, _ := c.execWith(ops, fakeBundle(t, "1.3.0"), "1.3.0", "setup")
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "installed as it was before")
	wantSame(t, "a failed upgrade", before, c.snapshot())
	c.wantAgent("1.2.0", "10.10.0.1")
}

func TestAgentUninstallKeepsTestFiles(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	clean := c.tree()
	c.write(nil)
	c.must(b, "1.2.0", "setup", "--join", c.file)
	capture := filepath.Join(c.root, agentData, "captures", "run.pcap")
	if err := errors.Join(os.MkdirAll(filepath.Dir(capture), 0o700), os.WriteFile(capture, []byte("x"), 0o600)); err != nil {
		t.Fatal(err)
	}
	out := c.must(b, "1.2.0", "uninstall")
	wantAll(t, out, "Files of tests are kept in "+agentData, "--purge")
	if !exists(capture) || exists(filepath.Join(c.root, agentData, "pki")) || exists(filepath.Join(c.root, recordPath)) {
		t.Errorf("after uninstall:\n%s", strings.Join(c.tree(), "\n"))
	}
	c.must(b, "1.2.0", "uninstall", "--purge")
	wantSame(t, "uninstall --purge left something", clean, c.tree())
}

// A second computer that had a controller before keeps the data of that one,
// also the copy of a setup that did not finish.
func TestAgentKeepsTheDataOfAController(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.hostOps = nil
	c.must(b, "1.2.0", "setup")
	c.must(b, "1.2.0", "uninstall")
	c.hostOps = c.agentOps()
	kept := filepath.Join(c.root, pointData, "runs.db")
	if err := errors.Join(os.MkdirAll(filepath.Dir(kept), 0o700), os.WriteFile(kept, []byte(userData), 0o600)); err != nil {
		t.Fatal(err)
	}
	note := c.read(accountsPath)
	c.write(nil)
	c.must(b, "1.2.0", "setup", "--join", c.file)
	next := fakeBundle(t, "1.3.0")
	c.must(next, "1.3.0", "setup")
	c.must(next, "1.3.0", "setup")
	c.must(next, "1.3.0", "uninstall")
	if !exists(kept) || c.read(accountsPath) != note || !exists(filepath.Join(c.root, ctlData, "configs.db")) || c.users[ctlUser].uid == 0 {
		t.Errorf("the data of the controller:\n%s", strings.Join(c.tree(), "\n"))
	}
}

func TestAgentStatus(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	c.must(b, "1.2.0", "setup", "--join", c.file)
	wantAll(t, c.must(b, "1.2.0", "status"), "agent        running", "10.10.0.1:8444, reachable", "certificate  ends ")
	var st agentStatus
	if err := json.Unmarshal([]byte(c.must(b, "1.2.0", "status", "--json")), &st); err != nil || !st.Agent || !st.Reachable || st.CertificateEnds == "" {
		t.Errorf("%+v %v", st, err)
	}
	c.down = "10.10.0.1"
	code, out := c.exec(b, "1.2.0", "status")
	if code != ExitFailed || !strings.Contains(out, "NOT reachable") {
		t.Errorf("exit %d\n%s", code, out)
	}
	c.down = ""
	for days, past := range map[int]bool{1: false, 29: false, 31: true} {
		end := time.Now().Add(-time.Duration(days) * 24 * time.Hour)
		if err := os.WriteFile(filepath.Join(c.root, agentCertPath), signed(t, c.ca, "agent-b", end), 0o600); err != nil {
			t.Fatal(err)
		}
		code, out := c.exec(b, "1.2.0", "status")
		wantAll(t, out, "certificate  ended "+strconv.Itoa(end.Year()))
		if told := strings.Contains(out, "sudo /usr/local/bin/fps agent add agent-b --address 10.10.0.1"); told != past || (code != ExitOK) != past {
			t.Errorf("%d days after the end: exit %d\n%s", days, code, out)
		}
	}
}

// TestAgentKilledAfterEveryStep kills each kind of agent setup after each of
// its steps, then goes on with the same command, or with uninstall.
func TestAgentKilledAfterEveryStep(t *testing.T) {
	type start struct {
		c       *computerB
		clean   []string
		bundle  string
		version string
		args    []string
	}
	joined := func(t *testing.T) (*computerB, []string) {
		c := newComputerB(t)
		clean := c.tree()
		c.write(nil)
		c.must(fakeBundle(t, "1.2.0"), "1.2.0", "setup", "--join", c.file)
		return c, clean
	}
	for name, prepare := range map[string]func(t *testing.T) start{
		"first": func(t *testing.T) start {
			c := newComputerB(t)
			clean := c.tree()
			c.write(nil)
			return start{c, clean, fakeBundle(t, "1.2.0"), "1.2.0", []string{"setup", "--join", c.file}}
		},
		"again": func(t *testing.T) start {
			c, clean := joined(t)
			c.write(nil)
			return start{c, clean, fakeBundle(t, "1.2.0"), "1.2.0", []string{"setup", "--join", c.file}}
		},
		"upgrade": func(t *testing.T) start {
			c, clean := joined(t)
			return start{c, clean, fakeBundle(t, "1.3.0"), "1.3.0", []string{"setup"}}
		},
	} {
		s := prepare(t)
		var names []string
		ops := s.c.agentOps()
		ops.step = func(what string) { names = append(names, what) }
		if code, out, _ := s.c.execWith(ops, s.bundle, s.version, s.args...); code != ExitOK {
			t.Fatalf("%s: exit %d\n%s", name, code, out)
		}
		if len(names) < 4 {
			t.Fatalf("%s: only the steps %v", name, names)
		}
		for k, step := range names {
			for _, way := range []string{"again", "uninstall"} {
				t.Run(fmt.Sprintf("%s/%02d %s/%s", name, k, step, way), func(t *testing.T) {
					s := prepare(t)
					ops, n := s.c.agentOps(), 0
					ops.step = func(string) {
						if n == k {
							panic(errKilled)
						}
						n++
					}
					if _, out, killed := s.c.execWith(ops, s.bundle, s.version, s.args...); !killed {
						t.Fatalf("not killed:\n%s", out)
					}
					s.c.wantNothingDangles("after the kill")
					if way == "again" {
						s.c.must(s.bundle, s.version, s.args...)
						s.c.wantAgent(s.version, "10.10.0.1")
					} else {
						s.c.must(s.bundle, s.version, "uninstall")
						if len(s.c.enabled)+len(s.c.active) != 0 {
							t.Errorf("enabled %v, running %v", s.c.enabled, s.c.active)
						}
						wantSame(t, "uninstall after a kill", s.clean, s.c.tree())
					}
					s.c.wantNothingDangles("at the end")
				})
			}
		}
	}
}

// A join that was killed after the agent had its token finishes without the
// file: the token works only once.
func TestKilledJoinFinishesWithoutTheFile(t *testing.T) {
	for _, after := range []string{"give the agent the token", "start " + agentUnit, "mark the install"} {
		t.Run(after, func(t *testing.T) {
			c, b := newComputerB(t), fakeBundle(t, "1.2.0")
			c.write(nil)
			ops := c.agentOps()
			ops.step = func(what string) {
				if strings.HasPrefix(what, after) {
					panic(errKilled)
				}
			}
			if _, out, killed := c.execWith(ops, b, "1.2.0", "setup", "--join", c.file); !killed {
				t.Fatalf("not killed:\n%s", out)
			}
			c.must(b, "1.2.0", "setup")
			c.wantAgent("1.2.0", "10.10.0.1")
		})
	}
}

func TestSpentTokenAfterAKill(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	ops := c.agentOps()
	ops.step = func(what string) {
		if strings.HasPrefix(what, "start the agent at every boot") {
			panic(errKilled)
		}
	}
	c.execWith(ops, b, "1.2.0", "setup", "--join", c.file)
	c.refuse = true
	code, out := c.exec(b, "1.2.0", "setup", "--join", c.file)
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, "it has joined already. Run: sudo /usr/local/bin/fps status")
	c.wantNothingDangles("after the refusal")
	c.refuse = false
	c.must(b, "1.2.0", "setup")
	c.wantAgent("1.2.0", "10.10.0.1")
}

// A controller that restarted between agent add and the join refuses the new
// agent: the second computer says what to do on the first, and finishes later.
func TestAgentUnknownToComputerA(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	c.log = `session lost: "error":"status PermissionDenied: agent agent-b is not enrolled"`
	hint := "On computer A, when no test runs, run: sudo systemctl restart " + controllerUnit
	code, out := c.exec(b, "1.2.0", "setup", "--join", c.file)
	if code != ExitFailed {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantAll(t, out, hint, "Finish it without the file: sudo ./fps setup")
	c.log = ""
	c.must(b, "1.2.0", "setup")
	c.wantAgent("1.2.0", "10.10.0.1")
	c.log = `agent agent-b is not enrolled`
	code, out = c.exec(b, "1.2.0", "status")
	if code != ExitFailed || !strings.Contains(out, "sudo systemctl restart "+controllerUnit) {
		t.Errorf("exit %d\n%s", code, out)
	}
}
