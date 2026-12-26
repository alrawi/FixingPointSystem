// SPDX-License-Identifier: GPL-3.0-only

//nolint:gosec // G304: the paths of the install, and the file that the user names.
package fpscli

// fps setup --join installs only the agent on a second computer, which
// connects to the controller that the join file names. This file holds the
// checks of the file, the install, the upgrade, status, and uninstall.

import (
	"bufio"
	"context"
	"crypto/x509"
	"encoding/pem"
	"errors"
	"fmt"
	"io"
	"maps"
	"net"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"time"
)

const (
	agentCertPath = agentData + "/pki/agent.crt"
	// The controller keeps the agents that have no certificate yet in memory
	// only, so one that restarted after fps agent add refuses the new agent
	// until it restarts once more, which reads the certificate.
	notKnown = "is not enrolled"
	// sessionOpen is the line of the log of the agent for a session. An error
	// that computer A sends is quoted in the log, so it cannot make this.
	sessionOpen = `"message":"session open"`
	// renewGrace is how long after its end the controller still renews a
	// certificate (pki.DefaultRenewGrace).
	renewGrace = 30 * 24 * time.Hour
)

// joinPlan is a join file that passed every check, and the address of computer
// A that answered.
type joinPlan struct {
	join        *joinFile
	address     string
	ca          []byte // encoded anew from the certificate of the file
	fingerprint string
	// path and info are those of the file that was read, to delete that one.
	path string
	info os.FileInfo
}

func (s *installer) agentOnly() bool { return s.rec.Role == roleAgent }

// forAgent is what a second computer gets of a download: no controller, and
// the licence and the notices that the download lists.
func (set *installSet) forAgent() *installSet {
	out := *set
	out.files = slices.DeleteFunc(slices.Clone(set.files), func(f string) bool { return f == controllerName })
	out.dirs = slices.Clone(set.dirs)
	for _, name := range slices.Sorted(maps.Keys(set.sums)) {
		dir, _, below := strings.Cut(name, "/")
		if name == "LICENSE" || below && dir == noticesName && path.Clean(name) == name && strings.Count(name, "/") == 1 {
			if below && !slices.Contains(out.dirs, noticesName) {
				out.dirs = append(out.dirs, noticesName)
			}
			out.files = append(out.files, name)
		}
	}
	return &out
}

// readJoinFile reads the file once. Only root and the caller may be able to
// change it, the folder, and those above.
func (a *app) readJoinFile(ctx context.Context, path string, uids []int) (data []byte, file string, info os.FileInfo, err error) {
	abs, err := filepath.Abs(path)
	if err != nil {
		return nil, "", nil, err
	}
	dir, err := filepath.EvalSymlinks(filepath.Dir(abs))
	if err != nil {
		return nil, "", nil, fmt.Errorf("the folder of %s: %w", path, err)
	}
	file = filepath.Join(dir, filepath.Base(abs))
	why := "the join file decides whom this computer trusts, so only you and root may be able to change it and its folder"
	if err := a.checkFolder(ctx, dir, uids); err != nil {
		return nil, "", nil, fmt.Errorf("%s: %w\nMove the file to your home folder", why, err)
	}
	f, err := openNoFollow(file)
	if errors.Is(err, os.ErrNotExist) {
		return nil, "", nil, fmt.Errorf("there is no file %s. Copy it from computer A, and give its full name", file)
	}
	if err != nil {
		return nil, "", nil, fmt.Errorf("open the join file, which must be a file and not a link: %w", err)
	}
	defer func() { _ = f.Close() }()
	if info, err = f.Stat(); err != nil || !info.Mode().IsRegular() {
		return nil, "", nil, fmt.Errorf("%s is not a file", file)
	}
	if err := a.checkOwned(ctx, file, uids, false); err != nil {
		return nil, "", nil, fmt.Errorf("%s: %w", why, err)
	}
	if info.Mode().Perm()&0o077 != 0 {
		return nil, "", nil, fmt.Errorf("other users of this computer can read %s, and it is a key. Run: chmod 600 %s\nIf it was readable for a while, it is safer to make a new file on computer A", file, shellWord(file))
	}
	data, err = io.ReadAll(io.LimitReader(f, 1<<20))
	return data, file, info, err
}

// checkJoin makes every check of a join file, in the order of the messages
// that help most, and finds the address of computer A that answers. It changes
// nothing.
func (s *installer) checkJoin(ctx context.Context, path, typed string, uids []int) (*joinPlan, error) {
	a := s.a
	data, file, info, err := a.readJoinFile(ctx, path, uids)
	if err != nil {
		return nil, err
	}
	if err := otherVersion(data, s.version); err != nil {
		return nil, err
	}
	j, err := decodeJoin(data)
	if err != nil {
		return nil, err
	}
	if err := j.checkVersion(s.version); err != nil {
		return nil, err
	}
	if err := j.checkExpiry(a.env.Now()); err != nil {
		return nil, err
	}
	p := &joinPlan{join: j, path: file, info: info}
	if p.ca, p.fingerprint, err = parseCA([]byte(j.CAPEM)); err != nil {
		return nil, err
	}
	code := joinCode(p.fingerprint)
	differs := func(why string) error {
		return fmt.Errorf("%s, so nothing was changed.\nCopy the file from computer A again. If the code differs again, someone changed the file on its way: do not use it, and on computer A run: sudo %s agent remove %s", why, linkPath, j.AgentID)
	}
	if typed != "" && !sameCode(typed, code) {
		return nil, differs("the code of this file is " + code + ", not the one of --code")
	}
	var failed []string
	for _, addr := range j.Addresses {
		enroll := net.JoinHostPort(addr, strconv.Itoa(j.EnrollPort))
		err := s.h.dialTLS(ctx, enroll, p.ca)
		if err == nil {
			err = s.h.dialTCP(ctx, net.JoinHostPort(addr, strconv.Itoa(j.GRPCPort)))
		}
		if err == nil {
			p.address = addr
			break
		}
		failed = append(failed, "  "+addr+": "+printableError(err).Error())
	}
	if p.address == "" {
		return nil, fmt.Errorf("computer A cannot be reached, so nothing was changed:\n%s\nCheck that computer A is on, that the network between the two works, and that its firewall lets TCP %d and %d in. Then run this command again",
			strings.Join(failed, "\n"), j.GRPCPort, j.EnrollPort)
	}
	// The file is all that this computer goes by, so say what it holds.
	a.printf("This computer joins computer A at %s as the agent %s.\nCode: %s\n", p.address, j.AgentID, code)
	if typed != "" || s.dry {
		return p, nil
	}
	if !a.env.stdinTerminal() {
		return nil, errors.New("nobody can answer here whether computer A shows this code, so nothing was changed.\nRun the command in a terminal, or add --code CODE, with the code that fps agent add showed on computer A")
	}
	yes, err := a.askYes(ctx, "Does computer A show the same code? [y/N] ")
	if err != nil {
		return nil, err
	}
	if !yes {
		return nil, differs("the code was not confirmed")
	}
	return p, nil
}

// askYes asks a question that only "y" or "yes" confirms.
func (a *app) askYes(ctx context.Context, question string) (bool, error) {
	a.printf("%s", question)
	answer := make(chan string, 1)
	go func() { // a read does not end with ctx
		line, _ := bufio.NewReader(a.env.Stdin).ReadString('\n')
		answer <- line
	}()
	select {
	case <-ctx.Done():
		return false, ctx.Err()
	case line := <-answer:
		line = strings.ToLower(strings.TrimSpace(line))
		return line == "y" || line == "yes", nil
	}
}

func (p *joinPlan) target() (controller, enroll string) {
	return "https://" + net.JoinHostPort(p.address, strconv.Itoa(p.join.GRPCPort)),
		net.JoinHostPort(p.address, strconv.Itoa(p.join.EnrollPort))
}

// identity returns the certificate of the agent, when the authority in
// ca.crt issued it for the name id. A join that did not finish can leave the
// certificate of the join before beside a newer authority or name.
func (a *app) identity(id string) (*x509.Certificate, error) {
	cert, err := a.certificate()
	if err != nil {
		return nil, err
	}
	data, err := readSmall(a.at(caPath))
	if err != nil {
		return nil, err
	}
	block, _ := pem.Decode(data)
	if block == nil {
		return nil, errors.New("not a certificate authority")
	}
	ca, err := x509.ParseCertificate(block.Bytes)
	if err != nil {
		return nil, err
	}
	if cert.Subject.CommonName != id {
		return nil, errors.New("the certificate is that of another name")
	}
	return cert, cert.CheckSignatureFrom(ca)
}

// joinedBefore reports whether this computer holds what the agent id needs to
// connect without a join file: its certificate, or a token that it has not
// used yet.
func (a *app) joinedBefore(id string) bool {
	if exists(a.at(caPath)) && exists(a.at(enrollTokenPath)) {
		return true
	}
	cert, err := a.identity(id)
	return err == nil && !a.env.Now().After(cert.NotAfter.Add(renewGrace))
}

// agentSetup installs the agent, upgrades it, or with a plan lets it join.
func (s *installer) agentSetup(ctx context.Context, plan *joinPlan, uids []int) error {
	a, old := s.a, s.old
	s.set = s.set.forAgent()
	if err := a.checkBundle(ctx, s.set, uids); err != nil {
		return err
	}
	// Of the same download, the programs are in place already.
	same := old != nil && old.Complete && old.Version == s.version && old.Sums == s.set.id
	if err := s.preflightAgent(ctx, plan); err != nil {
		return err
	}
	if same && plan == nil {
		return s.agentThere(ctx)
	}
	err := s.installAgent(ctx, plan, same)
	if err == nil {
		if s.dry {
			a.printf("\nThis was a dry run: nothing was changed.\n")
			return nil
		}
		if plan != nil {
			a.removeJoinFile(plan)
		}
		s.printAgentDone(plan != nil)
		return nil
	}
	a.eprintf("fps: %v\n", err)
	if s.joined {
		return errors.New("computer A took the token, but setup did not finish. Finish it without the file: sudo ./fps setup")
	}
	a.eprintf("fps: taking the changes back\n")
	back := context.WithoutCancel(ctx)
	left := s.rollback(back)
	switch {
	case len(left) > 0:
		return fmt.Errorf("setup failed, and this is left over:\n  %s\nRemove it with: sudo ./fps uninstall", strings.Join(left, "\n  "))
	case old != nil && old.Complete:
		if s.restart {
			if err := s.startUnit(back, agentUnit); err != nil {
				return fmt.Errorf("setup failed, and the agent that was here does not start again: %w. See why with: journalctl -u %s", err, agentUnit)
			}
		}
		return errors.New("setup failed; the agent is installed as it was before")
	case old != nil:
		return errors.New("setup failed; what the earlier, unfinished setup left is still there; run sudo ./fps setup again")
	default:
		return errors.New("setup failed; the computer is as it was before")
	}
}

// preflightAgent refuses, before the first change, what the agent install
// cannot do safely.
func (s *installer) preflightAgent(ctx context.Context, plan *joinPlan) error {
	a, old := s.a, s.old
	switch {
	case old == nil:
	case old.Complete && old.Version == s.version && old.Sums != s.set.id:
		return fmt.Errorf("another build of version %s is installed; run sudo %s uninstall, then join again with a new file from computer A", s.version, linkPath)
	case olderVersion(s.version, old.Version):
		return fmt.Errorf("version %s is installed and this is the older %s; setup does not go back", old.Version, s.version)
	}
	if plan == nil && (old == nil || !a.joinedBefore(old.AgentID)) {
		return errors.New("this computer has not joined computer A yet, or its last join did not finish. Make a file there with sudo " + linkPath + " agent add, copy it here, and run: sudo ./fps setup --join FILE")
	}
	if err := s.checkTargets(ctx, agentData); err != nil {
		return err
	}
	if old != nil {
		return nil
	}
	for _, unit := range []string{controllerUnit, agentUnit} {
		for _, dir := range []string{unitDir, "/usr/local/lib/systemd/system", "/usr/lib/systemd/system", "/lib/systemd/system"} {
			if exists(a.at(dir + "/" + unit)) {
				return fmt.Errorf("%s exists and was not written by fps setup, for example on the FixingPointSystem VM image or after an install by hand; setup leaves it alone", a.at(dir+"/"+unit))
			}
		}
	}
	for _, p := range []string{linkPath, optDir + "/" + s.version, currentDir} {
		if exists(a.at(p)) {
			return fmt.Errorf("%s exists and was not written by fps setup; move it away first", a.at(p))
		}
	}
	acc, err := a.readAccounts()
	if err != nil {
		return err
	}
	if acc == nil && !emptyOrAbsent(a.at(agentData)) {
		return fmt.Errorf("%s holds data that fps setup did not make; move it away first", a.at(agentData))
	}
	if err := s.checkAccount(ctx, agentUser, acc); err != nil {
		return err
	}
	if free, err := s.h.free(a.at("/var/lib")); err == nil && free < minFree {
		return fmt.Errorf("only %d MB are free below /var/lib and at least %d MB are needed", free>>20, minFree>>20)
	}
	return nil
}

// installAgent does the steps of the agent install. Without a plan it keeps
// the controller, the name, and the certificate that are there. same leaves
// the programs, which are those of this download.
func (s *installer) installAgent(ctx context.Context, plan *joinPlan, same bool) error {
	a := s.a
	if s.old != nil {
		s.rec = *s.old
		s.rec.Files, s.rec.Dirs = slices.Clone(s.old.Files), slices.Clone(s.old.Dirs)
		if !s.old.Complete {
			a.printf("An earlier setup did not finish. This one completes it.\n")
		}
	}
	s.rec.Schema, s.rec.Role, s.rec.Complete = 1, roleAgent, false
	if plan != nil {
		s.rec.AgentID = plan.join.AgentID
		s.rec.Controller, s.rec.Enroll = plan.target()
	}
	if !s.dry {
		for _, p := range a.leftovers() {
			a.printf("  remove %s, which an unfinished setup left\n", p)
			if err := os.RemoveAll(p); err != nil {
				return err
			}
		}
	}
	if err := s.writeRecord(ctx, false); err != nil {
		return err
	}
	_, _, uid, gid, err := s.makeAccounts(ctx, agentUser)
	if err != nil {
		return err
	}
	if err := s.makeDataDir(ctx, dataDir{agentData, 0o700, uid, gid}); err != nil {
		return err
	}
	versionDir := optDir + "/" + s.version
	if !same {
		if err := s.copyPrograms(ctx, versionDir); err != nil {
			return err
		}
		for _, name := range s.set.modules {
			err := s.do(ctx, "install the module "+name, func() error {
				return s.putModule(a.at(versionDir+"/"+modulesName+"/"+name), name, true)
			})
			if err != nil {
				return err
			}
		}
	}
	if plan != nil {
		err := s.do(ctx, "write the certificate authority of computer A to "+caPath, func() error {
			return s.put(caPath, plan.ca, 0o644, 0)
		})
		if err != nil {
			return err
		}
	}
	if !same {
		if err := s.writeLinks(ctx); err != nil {
			return err
		}
	}
	// Registered first, so that they run after the old unit is back.
	s.onFail("", func(ctx context.Context) error {
		_ = s.systemctl(ctx, "reset-failed", agentUnit) // fails when nothing had failed
		return nil
	})
	s.onFail("systemd, which needs: systemctl daemon-reload", func(ctx context.Context) error {
		return s.systemctl(ctx, "daemon-reload")
	})
	err = s.do(ctx, "write the unit "+agentUnit+" in "+unitDir, func() error {
		if err := os.MkdirAll(a.at(unitDir), 0o755); err != nil {
			return err
		}
		text := unitForAgent(agentTarget{controller: s.rec.Controller, enroll: s.rec.Enroll, id: s.rec.AgentID})
		if err := s.put(unitDir+"/"+agentUnit, []byte(text), 0o644, 0); err != nil {
			return err
		}
		return s.systemctl(ctx, "daemon-reload")
	})
	if err != nil {
		return err
	}
	if err := s.join(ctx, plan, uid, gid); err != nil {
		if plan != nil && s.old != nil && s.old.AgentID == plan.join.AgentID && exists(a.at(agentCertPath)) {
			next := "sudo " + linkPath + " status"
			if !s.old.Complete {
				next = "sudo ./fps setup, without the file"
			}
			err = fmt.Errorf("%w\nIf this computer used this file before, it has joined already. Run: %s", err, next)
		}
		return err
	}
	return s.finish(ctx, versionDir)
}

// join starts the agent, with a plan after it got the token, and waits until
// it has its certificate.
func (s *installer) join(ctx context.Context, plan *joinPlan, uid, gid int) error {
	a := s.a
	s.onFail("the agent, which still runs", s.stopUnits)
	if plan != nil {
		s.onFail("the file "+a.at(enrollTokenPath), func(context.Context) error {
			return a.removeIfThere(enrollTokenPath)
		})
		err := s.do(ctx, "give the agent the token of the file", func() error {
			s.restart = true
			// The new file is 0600 before it holds the token.
			return a.writeFile(a.at(enrollTokenPath), []byte(plan.join.Token+"\n"), 0o600, uid, gid)
		})
		if err != nil {
			return err
		}
	}
	err := s.do(ctx, "start "+agentUnit+" and wait until it has a session with computer A", func() error {
		s.restart = true
		since := a.env.Now()
		if err := s.startUnit(ctx, agentUnit); err != nil {
			return err
		}
		return s.waitJoined(ctx, plan != nil, since)
	})
	return err
}

// waitJoined waits until the agent has used its token, holds the certificate
// that fits this install, runs, and has a session with the controller. With
// joining, a used token ends the way back: it works only once.
func (s *installer) waitJoined(ctx context.Context, joining bool, since time.Time) error {
	a := s.a
	id := s.rec.AgentID
	deadline := time.Now().Add(s.h.settle)
	for {
		_, errCert := a.identity(id)
		have := !exists(a.at(enrollTokenPath)) && errCert == nil
		if have && joining {
			s.undo, s.joined = nil, true
		}
		// The log of this start of the unit only: the agent before had a
		// session of its own.
		var log string
		out, _ := s.h.run(ctx, "systemctl", "show", "--property=InvocationID", "--value", agentUnit)
		if run := strings.TrimSpace(string(out)); run != "" {
			log = a.agentLogSince(ctx, "_SYSTEMD_INVOCATION_ID="+run)
		}
		if have && strings.Contains(log, sessionOpen) {
			if _, err := s.h.run(ctx, "systemctl", "is-active", "--quiet", agentUnit); err == nil {
				return nil
			}
		}
		if have && strings.Contains(log, notKnown) {
			return fmt.Errorf("computer A does not know this agent, because its controller restarted after the file was made. On computer A, when no test runs, run: sudo systemctl restart %s", controllerUnit)
		}
		_, notFailed := s.h.run(ctx, "systemctl", "is-failed", "--quiet", agentUnit)
		if notFailed == nil || time.Now().After(deadline) {
			// Also the lines of a start before this one, which systemd made.
			all := a.agentLogSince(ctx, "--since", "@"+strconv.FormatInt(since.Unix(), 10))
			switch {
			case strings.Contains(all, "refused the enrollment token"):
				return fmt.Errorf("computer A refused the token: it was used already, or it is too old. If you did not use this file before, somebody else did: on computer A run sudo %s agent remove %s. In both cases make a new file there with: sudo %s agent add %s --address ADDRESS", linkPath, id, linkPath, id)
			case have && notFailed != nil:
				return fmt.Errorf("the agent has no session with computer A. Check that computer A is on and its controller runs; its log: journalctl -u %s", agentUnit)
			}
			return fmt.Errorf("the agent did not come up; its log: journalctl -u %s", agentUnit)
		}
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(200 * time.Millisecond):
		}
	}
}

// agentLogSince returns lines of the log of the agent, or "" for a user who
// may not read it.
func (a *app) agentLogSince(ctx context.Context, which ...string) string {
	args := append([]string{"-u", agentUnit, "-o", "cat", "--no-pager"}, which...)
	log, _ := a.host().run(ctx, "journalctl", args...)
	return string(log)
}

// agentThere is a second setup of the same download: it sees that the agent
// runs and starts at boot.
func (s *installer) agentThere(ctx context.Context) error {
	a := s.a
	for _, f := range s.old.Files {
		if strings.HasPrefix(f, modulesDir+"/") {
			continue // modules are replaced by later installs
		}
		if _, err := os.Lstat(a.at(f)); err != nil {
			return fmt.Errorf("version %s is installed, but %s is gone; to repair, run sudo %s uninstall and join again with a new file", s.version, f, linkPath)
		}
	}
	s.rec = *s.old
	for _, c := range []struct{ check, do, what string }{
		{"is-enabled", "enable", "start the agent at every boot"},
		{"is-active", "start", "start the agent"},
	} {
		if s.dry {
			break
		}
		if _, err := s.h.run(ctx, "systemctl", c.check, "--quiet", agentUnit); err != nil {
			if err := s.do(ctx, c.what, func() error { return s.systemctl(ctx, c.do, agentUnit) }); err != nil {
				return err
			}
		}
	}
	a.printf("FixingPointSystem %s is already installed here as the agent %s; nothing else was changed.\nSee how it is with: sudo %s status\n", s.version, s.rec.AgentID, linkPath)
	return nil
}

// removeJoinFile deletes the file that was read, which holds a used token. It
// leaves another file that has its name by now.
func (a *app) removeJoinFile(p *joinPlan) {
	st, err := os.Lstat(p.path)
	if errors.Is(err, os.ErrNotExist) {
		return
	}
	if err == nil && os.SameFile(st, p.info) {
		err = os.Remove(p.path)
		if err == nil {
			a.printf("  delete %s, which is used up\n", p.path)
			return
		}
	}
	a.eprintf("fps: the join file is used up, delete it yourself: %s\n", shellWord(p.path))
}

func (s *installer) printAgentDone(joined bool) {
	what := "upgraded"
	if joined {
		what = "installed"
	}
	s.a.printf(`
FixingPointSystem %s is %s. The agent %s runs, and it starts with the computer.

  Next:    on computer A, run: sudo %s status
  Here:    sudo %s status
  Logs:    journalctl -u %s
  Remove:  sudo %s uninstall
`, s.version, what, s.rec.AgentID, linkPath, linkPath, agentUnit, linkPath)
}

// agentStatus is what fps status reports on a second computer.
type agentStatus struct {
	Version    string `json:"installed_version"`
	AgentID    string `json:"agent_id"`
	Agent      bool   `json:"agent_running"`
	Controller string `json:"controller"`
	Reachable  bool   `json:"controller_reachable"`
	// Unknown is true when the controller does not know this agent.
	Unknown bool `json:"controller_does_not_know_the_agent,omitempty"`
	// CertificateEnds is empty for a user who cannot read it.
	CertificateEnds string `json:"certificate_ends,omitempty"`
}

// certificate reads the certificate of the agent. Its directory belongs to
// the user of the agent, so no link below it is followed.
func (a *app) certificate() (*x509.Certificate, error) {
	data, err := readBelow(a.at(agentData), "pki/agent.crt")
	if err != nil {
		return nil, err
	}
	block, _ := pem.Decode(data)
	if block == nil {
		return nil, errors.New("not a certificate")
	}
	return x509.ParseCertificate(block.Bytes)
}

func (a *app) agentStatusCmd(ctx context.Context, r *record) error {
	h := a.host()
	_, inactive := h.run(ctx, "systemctl", "is-active", "--quiet", agentUnit)
	at := strings.TrimPrefix(r.Controller, "https://")
	st := agentStatus{
		Version: r.Version, AgentID: r.AgentID, Agent: inactive == nil,
		Controller: at, Reachable: h.dialTCP(ctx, at) == nil,
	}
	// The newest line: an older refusal is over once a session is open.
	st.Unknown = strings.Contains(a.agentLogSince(ctx, "-n", "1"), notKnown)
	var end time.Time
	cert, errEnd := a.certificate()
	if errEnd == nil {
		end = cert.NotAfter
		st.CertificateEnds = end.UTC().Format(time.RFC3339)
	}
	now := a.env.Now()
	lost := errEnd == nil && now.After(end.Add(renewGrace))
	if a.g.JSON {
		if err := printValue(a.env.Stdout, st); err != nil {
			return err
		}
	} else {
		running := map[bool]string{true: "running", false: "not running"}
		reachable := map[bool]string{true: "reachable", false: "NOT reachable"}
		a.printf("agent of a second computer, version %s\n", st.Version)
		a.printf("name         %s\nagent        %s\ncomputer A   %s, %s\n", st.AgentID, running[st.Agent], at, reachable[st.Reachable])
		const form = "2006-01-02 15:04 MST"
		switch {
		case errors.Is(errEnd, os.ErrPermission):
			a.printf("certificate  run sudo %s status to see when it ends\n", linkPath)
		case errEnd != nil:
			a.printf("certificate  none that can be read\n")
		case now.After(end):
			a.printf("certificate  ended %s\n", end.Local().Format(form))
		default:
			a.printf("certificate  ends %s; the agent renews it by itself\n", end.Local().Format(form))
		}
		a.printf("logs         journalctl -u %s\n", agentUnit)
		if st.Unknown {
			a.printf("computer A does not know this agent. On computer A, when no test runs: sudo systemctl restart %s\n", controllerUnit)
		}
	}
	host, _, _ := net.SplitHostPort(at)
	again := fmt.Sprintf("on computer A run: sudo %s agent add %s --address %s\nCopy the file here. In the unpacked download, run: sudo ./fps setup --join FILE", linkPath, r.AgentID, host)
	switch {
	case lost:
		return &outcomeError{msg: "the certificate ended more than 30 days ago, so computer A no longer renews it. To join again, " + again}
	case errEnd != nil && !errors.Is(errEnd, os.ErrPermission):
		return &outcomeError{msg: "this computer has no certificate. To join again, " + again}
	case !st.Agent:
		return &outcomeError{msg: "the agent does not run. Start it with: sudo systemctl restart " + agentUnit + "\nIf it stops again and its log says that computer A refused it, " + again}
	case !st.Reachable:
		return &outcomeError{msg: "computer A cannot be reached. Check that it is on, and the network between the two. The agent connects again by itself"}
	case st.Unknown:
		return &outcomeError{}
	}
	return nil
}

// removeAgent removes an agent install. Its key and certificate go too: they
// are of no use without the install. Captures and other files that tests made
// stay without --purge, which the caller does for all data.
func (u *uninstaller) removeAgent(ctx context.Context, rec *record, acc *accounts, purge bool) error {
	a := u.a
	if err := u.stop(ctx, true, agentUnit); err != nil {
		return err
	}
	if !rec.Complete {
		u.do("forget the version before the unfinished setup", func() error { return a.removeIfThere(previousPath) })
	}
	u.removeInstall(ctx, rec, purge)
	if purge {
		return nil
	}
	if fi, err := os.Lstat(a.at(agentData)); err == nil && fi.IsDir() {
		if !u.removeAgentKey() {
			return nil
		}
	}
	// The data of an earlier controller keeps its note and its users.
	if acc == nil || exists(a.at(ctlData)) || exists(a.at(backupDir)) || len(a.asides()) > 0 {
		return nil
	}
	if slices.Contains(acc.Users, agentUser) {
		u.do("remove the user and group "+agentUser, func() error { return a.removeUser(ctx, agentUser) })
	}
	if len(u.left) == 0 {
		u.do("delete "+setupData, func() error { return os.RemoveAll(a.at(setupData)) })
	}
	return nil
}

// removeAgentKey removes the key and the certificate of the agent, and its
// data directory when nothing else is in it. It reports whether it is gone.
func (u *uninstaller) removeAgentKey() (gone bool) {
	a := u.a
	u.do("remove the key and the certificate of the agent in "+agentData, func() error {
		return errors.Join(os.RemoveAll(a.at(agentData+"/pki")), a.removeIfThere(enrollTokenPath))
	})
	// What is left, without the key, which a dry run did not remove.
	entries, err := os.ReadDir(a.at(agentData))
	if err != nil {
		u.left = append(u.left, err.Error())
		return false
	}
	for _, e := range entries {
		switch {
		case e.Name() == "pki" || e.Name() == filepath.Base(enrollTokenPath):
		case e.Name() == "captures" && e.IsDir() && emptyOrAbsent(a.at(agentData+"/captures")):
		default:
			u.kept = "Files of tests are kept in " + agentData + ". Delete them with: sudo ./fps uninstall --purge (from the unpacked download)\n"
			return false
		}
	}
	u.do("remove the directory "+agentData, func() error { return os.RemoveAll(a.at(agentData)) })
	return true
}

func (a *app) printRemoveOnA(id string) {
	a.printf("Computer A still trusts the certificate of this computer until it ends. To end it now, run on computer A: sudo %s agent remove %s\n", linkPath, id)
}

// agentOfUnit returns the name of the agent of a second computer, from its
// unit, when the record of the install is gone. It is "" on a computer with a
// controller.
func (a *app) agentOfUnit() string {
	if !a.ourUnit(agentUnit) || a.ourUnit(controllerUnit) {
		return ""
	}
	data, _ := readSmall(a.at(unitDir + "/" + agentUnit))
	_, id, _ := strings.Cut(string(data), "--agent-id ")
	id, _, _ = strings.Cut(id, " ")
	switch {
	case id == localAgentID:
		return ""
	case !agentIDPattern.MatchString(id):
		return "NAME"
	}
	return id
}
