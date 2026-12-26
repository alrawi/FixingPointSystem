// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G304, G306: the test trees are made to be read.
package fpscli

import (
	"bytes"
	"context"
	"errors"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
)

// The findings of the security review of the second computer.

func joinedB(t *testing.T) (*computerB, string) {
	t.Helper()
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	c.must(b, "1.2.0", "setup", "--join", c.file)
	return c, b
}

// 1: a second join that was killed is not finished with the old certificate.
func TestKilledSecondJoinIsNotFinishedByTheOldCertificate(t *testing.T) {
	for name, tc := range map[string]struct {
		change func(t *testing.T, j *joinFile)
		step   string
	}{
		"another name":          {func(_ *testing.T, j *joinFile) { j.AgentID = "agent-c" }, "write the unit"},
		"another A":             {func(t *testing.T, j *joinFile) { setCA(t, j, newCA(t)) }, "write the certificate authority"},
		"the unit of another A": {func(t *testing.T, j *joinFile) { setCA(t, j, newCA(t)) }, "write the unit"},
	} {
		t.Run(name, func(t *testing.T) {
			c, b := joinedB(t)
			c.write(func(j *joinFile) { tc.change(t, j) })
			ops := c.agentOps()
			ops.step = func(what string) {
				if strings.HasPrefix(what, tc.step) {
					panic(errKilled)
				}
			}
			if _, out, killed := c.execWith(ops, b, "1.2.0", "setup", "--join", c.file); !killed {
				t.Fatalf("not killed:\n%s", out)
			}
			code, out := c.exec(b, "1.2.0", "setup")
			if code == ExitOK || !strings.Contains(out, "setup --join FILE") {
				t.Errorf("finished with the old certificate: exit %d\n%s", code, out)
			}
		})
	}
}

// 1: an upgrade whose agent is active and never has a session goes back.
func TestUpgradeWithoutASessionGoesBack(t *testing.T) {
	c, _ := joinedB(t)
	before := c.snapshot()
	ops := c.agentOps()
	run := ops.run
	ops.run = func(ctx context.Context, name string, args ...string) ([]byte, error) {
		if name == "journalctl" && c.current() == "1.3.0" {
			return nil, nil
		}
		return run(ctx, name, args...)
	}
	code, out, _ := c.execWith(ops, fakeBundle(t, "1.3.0"), "1.3.0", "setup")
	if code == ExitOK {
		t.Fatalf("an upgrade without a session passed:\n%s", out)
	}
	wantSame(t, "a failed upgrade", before, c.snapshot())
}

// 3: a join file that others can read is refused.
func TestJoinFileThatOthersCanRead(t *testing.T) {
	for _, mode := range []os.FileMode{0o644, 0o640, 0o604} {
		c, b := newComputerB(t), fakeBundle(t, "1.2.0")
		c.write(nil)
		if err := os.Chmod(c.file, mode); err != nil {
			t.Fatal(err)
		}
		code, out := c.exec(b, "1.2.0", "setup", "--join", c.file)
		if code == ExitOK {
			t.Errorf("a file of mode %o was taken:\n%s", mode, out)
			continue
		}
		wantAll(t, out, "chmod 600 ", "new file")
	}
}

// 4: the second computer gets no controller, and the licences.
func TestAgentInstallHasNoController(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	addLicences(t, b)
	c.write(nil)
	c.must(b, "1.2.0", "setup", "--join", c.file)
	dir := filepath.Join(c.root, optDir, "1.2.0")
	if exists(filepath.Join(dir, controllerName)) {
		t.Error("the controller is on the second computer")
	}
	for _, f := range []string{"fps", agentName, "LICENSE", "notices/fps-notices-agent.txt"} {
		if !exists(filepath.Join(dir, f)) {
			t.Errorf("%s is missing", f)
		}
	}
}

// 5: another build of the same version.
func TestAnotherBuildSaysToJoinAgain(t *testing.T) {
	c, _ := joinedB(t)
	b := fakeBundle(t, "1.2.0")
	addLicences(t, b)
	_, out := c.exec(b, "1.2.0", "setup")
	wantAll(t, out, "join again with a new file")
}

func TestJoinVersionBeforeFields(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(func(j *joinFile) { j.Version, j.Token = "1.3.0", "a token of another form" })
	_, out := c.exec(b, "1.2.0", "setup", "--join", c.file)
	wantAll(t, out, "computer A runs 1.3.0")
}

func TestHostileFormatIsCut(t *testing.T) {
	j := testJoin(t)
	j.Format = "\x1b[2J" + strings.Repeat("x", 4000)
	err := j.validate()
	if err == nil || len(err.Error()) > 250 || strings.Contains(err.Error(), "\x1b") || strings.Contains(err.Error(), `\x1b`) {
		t.Errorf("%d characters: %.300q", len(err.Error()), err)
	}
}

func TestParseCAWantsAnAuthority(t *testing.T) {
	if _, _, err := parseCA(signed(t, newCA(t), "agent-b", newComputerB(t).ends)); err == nil {
		t.Error("the certificate of an agent was taken as an authority")
	}
}

func TestBlindUninstallNamesAgentRemove(t *testing.T) {
	c, b := joinedB(t)
	if err := errors.Join(os.Remove(filepath.Join(c.root, recordPath))); err != nil {
		t.Fatal(err)
	}
	wantAll(t, c.must(b, "1.2.0", "uninstall"), "sudo /usr/local/bin/fps agent remove agent-b")
}

func addLicences(t *testing.T, bundle string) {
	t.Helper()
	sums, err := os.ReadFile(filepath.Join(bundle, sumsName))
	if err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(filepath.Join(bundle, "notices"), 0o755); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"LICENSE", "notices/fps-notices-agent.txt"} {
		if err := os.WriteFile(filepath.Join(bundle, name), []byte(name), 0o644); err != nil {
			t.Fatal(err)
		}
		sums = append(sums, sumOf([]byte(name))+"  "+name+"\n"...)
	}
	if err := os.WriteFile(filepath.Join(bundle, sumsName), sums, 0o644); err != nil {
		t.Fatal(err)
	}
}

// 2: without a terminal and without --code, nobody compared anything.
func TestJoinWantsTheCodeCompared(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	c.write(nil)
	before := c.snapshot()
	code, out := c.fakeHost.exec(b, "1.2.0", "setup", "--join", c.file)
	if code == ExitOK || !strings.Contains(out, "--code") {
		t.Fatalf("exit %d\n%s", code, out)
	}
	wantSame(t, "a join without the code", before, c.snapshot())
}

// 2: a changed file has another code, and a person who is asked can say no.
func TestJoinCode(t *testing.T) {
	c, b := newComputerB(t), fakeBundle(t, "1.2.0")
	j := c.write(nil)
	code := joinCode(j.CASHA256)
	if len(code) != 39 || strings.Count(code, "-") != 7 || strings.ReplaceAll(code, "-", "") != j.CASHA256[:32] {
		t.Fatalf("code %q", code)
	}
	before := c.snapshot()
	ask := func(answer string, args ...string) (int, string) {
		var out bytes.Buffer
		status := Execute(t.Context(), append([]string{"setup", "--join", c.file}, args...), Env{
			Stdin: strings.NewReader(answer), Stdout: &out, Stderr: &out, Version: "1.2.0",
			Executable: filepath.Join(b, "fps"), Geteuid: func() int { return 0 },
			Getenv:        func(string) string { return strconv.Itoa(os.Getuid()) },
			stdinTerminal: func() bool { return true }, root: c.root, host: c.hostOps,
		})
		return status, out.String()
	}
	for _, answer := range []string{"", "\n", "n\n", "yep\n"} {
		status, out := ask(answer)
		if status == ExitOK {
			t.Fatalf("answer %q:\n%s", answer, out)
		}
		wantAll(t, out, "Code: "+code, "Does computer A show the same code? [y/N]", "Copy the file from computer A again", "someone changed")
		wantSame(t, "a code that was not confirmed", before, c.snapshot())
	}
	// The code of the real computer A, with a file of another one.
	status, out := ask("y\n", "--code", "0000-0000-0000-0000-0000-0000-0000-0000")
	if status == ExitOK || !strings.Contains(out, "someone changed") {
		t.Fatalf("a wrong code: exit %d\n%s", status, out)
	}
	wantSame(t, "a wrong code", before, c.snapshot())
	status, out = ask("", "--dry-run")
	if status != ExitOK || !strings.Contains(out, "Code: "+code) || strings.Contains(out, "[y/N]") {
		t.Fatalf("dry run: exit %d\n%s", status, out)
	}
	wantSame(t, "a dry run", before, c.snapshot())
	if status, out := ask("Y\n"); status != ExitOK {
		t.Fatalf("exit %d\n%s", status, out)
	}
	c.write(nil)
	typed := " " + strings.ToUpper(strings.ReplaceAll(code, "-", " "))
	if status, out := c.fakeHost.exec(b, "1.2.0", "setup", "--join", c.file, "--code", typed); status != ExitOK || strings.Contains(out, "[y/N]") {
		t.Fatalf("--code: exit %d\n%s", status, out)
	}
}
