// SPDX-License-Identifier: GPL-3.0-only

//nolint:gosec // G304: the paths of the install, and the file that the user names.
package fpscli

// fps agent add and remove run on the computer with the controller. add opens
// the two ports of the agents and writes the join file for a second computer,
// and remove ends the certificate of its agent.

import (
	"context"
	"crypto/tls"
	"crypto/x509"
	"errors"
	"fmt"
	"io/fs"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"
	"unicode"
)

// configBefore keeps the configuration as it was, so that there is a way back
// also when fps is killed between the change and its check.
const configBefore = configPath + ".fps-before"

func (a *app) agentCmd(ctx context.Context, args []string) error {
	sub, rest, err := subcommand("agent", args, "add", "remove")
	if err != nil {
		return err
	}
	if sub == "add" {
		return a.agentAdd(ctx, rest)
	}
	return a.agentRemove(ctx, rest)
}

// nameArg takes the name of the agent of a second computer.
func nameArg(cmd string, pos []string) (string, error) {
	if err := wantArgs(cmd, pos, "NAME"); err != nil {
		return "", err
	}
	if !agentIDPattern.MatchString(pos[0]) {
		return "", usagef("the name %q does not work: use up to 64 letters, digits, - and _, and start with a letter or a digit", pos[0])
	}
	return pos[0], nil
}

// controllerHere returns the permanent install that runs the controller.
func (a *app) controllerHere() (*record, error) {
	if err := a.unfinished(); err != nil {
		return nil, err
	}
	rec := a.permanent()
	if rec == nil {
		return nil, errors.New("this computer has no permanent install with a controller. Run this command on computer A. To install there, run in the unpacked download: sudo ./fps setup")
	}
	return rec, nil
}

type adder struct {
	s     *installer
	rec   *record
	name  string
	addrs []string
}

func (a *app) agentAdd(ctx context.Context, args []string) error {
	fl := a.newFlagSet("fps agent add")
	dry := fl.Bool("dry-run", false, "print every step and change nothing")
	out := fl.String("out", "", "`FILE` to write, ending in .fpsjoin (default NAME.fpsjoin in this folder)")
	ttl := fl.Duration("ttl", time.Hour, "how long the file works")
	var addrs []string
	fl.Func("address", "IPv4 `ADDRESS` of this computer that the other one can reach; may be given twice or more", func(v string) error {
		if err := joinAddress(v); err != nil {
			return err
		}
		if v = net.ParseIP(v).String(); !slices.Contains(addrs, v) {
			addrs = append(addrs, v)
		}
		return nil
	})
	pos, err := parse(fl, args)
	if err != nil {
		return err
	}
	name, err := nameArg("agent add", pos)
	if err != nil {
		return err
	}
	if name == localAgentID {
		return usagef("the name %q belongs to the agent of this computer. Choose another name, such as agent-b", name)
	}
	if len(addrs) > maxAddresses {
		return usagef("give at most %d addresses", maxAddresses)
	}
	if len(addrs) == 0 {
		return usagef("fps agent add needs --address: the IPv4 address of this computer that the other one can reach. To see the addresses, run: ip -4 address")
	}
	if *ttl < time.Minute || *ttl > maxJoinTTL {
		return usagef("--ttl must be between 1m and 168h")
	}
	if !*dry && a.env.Geteuid() != 0 {
		return fmt.Errorf("fps agent add needs root: run sudo %s %s", linkPath, strings.Join(a.args, " "))
	}
	defer keepOnAfterBrokenPipe()()
	rec, err := a.controllerHere()
	if err != nil {
		return err
	}
	h := a.host()
	s := &installer{a: a, h: h, dry: *dry}
	d := &adder{s: s, rec: rec, name: name, addrs: addrs}
	if err := d.checkAddresses(); err != nil {
		return err
	}
	uid, gid := 0, -1
	if v, err := strconv.Atoi(a.env.Getenv("SUDO_UID")); err == nil && v > 0 {
		uid = v
		if g, err := strconv.Atoi(a.env.Getenv("SUDO_GID")); err == nil && g >= 0 {
			gid = g
		}
	}
	file, err := a.joinPath(ctx, firstNonEmpty(*out, name+joinSuffix), []int{0, uid, a.env.Geteuid()})
	if err != nil {
		return err
	}
	if !s.dry {
		lock, err := s.lock()
		if err != nil {
			return err
		}
		defer func() { _ = lock.Close() }()
	}
	ca, err := readSmall(a.at(caPath))
	if err != nil {
		return fmt.Errorf("read the certificate authority %s: %w", a.at(caPath), err)
	}
	ca, fingerprint, err := parseCA(ca)
	if err != nil {
		return fmt.Errorf("%s: %w", a.at(caPath), err)
	}
	opened, err := d.open(ctx, ca)
	if err != nil {
		return err
	}

	join := &joinFile{
		Format: joinFormat, AgentID: name, Addresses: addrs,
		GRPCPort: opened.grpcPort, EnrollPort: opened.enrollPort,
		CAPEM: string(ca), CASHA256: fingerprint, Version: rec.Version,
	}
	// From here on the ports are open, so a failure says so.
	stayOpen := func(err error) error {
		a.eprintf("fps: the ports %d and %d of this computer stay open. Run this command again to make the file.\nTo close them instead, write these two lines in %s:\n  grpc_listen: %s\n  enroll_listen: %s\nThen run: sudo systemctl restart %s\n",
			opened.grpcPort, opened.enrollPort, a.at(configPath), quote(loopback(opened.grpcPort)), quote(loopback(opened.enrollPort)), controllerUnit)
		return err
	}
	err = s.do(ctx, "make a token for "+name+" that works once", func() error {
		// Before the token is made, so that the file never promises more.
		join.Expires = a.env.Now().Add(*ttl).UTC().Truncate(time.Second)
		token, err := d.asController(ctx, "token", "-ttl", ttl.String())
		join.Token = strings.TrimSpace(string(token))
		return err
	})
	if err != nil {
		return stayOpen(err)
	}
	err = s.do(ctx, "write "+file, func() error {
		data, err := join.encode()
		if err != nil {
			return err
		}
		return a.writeFile(file, data, 0o600, uid, gid)
	})
	if err != nil {
		return stayOpen(err)
	}
	if s.dry {
		a.printf("\nThis was a dry run: nothing was changed.\n")
		return nil
	}
	base := filepath.Base(file)
	until := join.Expires.Local().Format("15:04")
	if *ttl >= 24*time.Hour {
		until = join.Expires.Local().Format("2006-01-02 15:04")
	}
	a.printf("\nThe file for computer B is ready: %s\n", file)
	a.printf("\n1. Copy it to computer B. For example:\n     scp %s USER@COMPUTER_B:\n", shellWord(file))
	a.printf("2. On computer B, unpack the same download (version %s). In its folder, run:\n     sudo ./fps setup --join ~/%s\n", rec.Version, shellWord(base))
	a.printf("\nCode: %s\nsetup on computer B shows a code and asks whether it is this one.\n", joinCode(fingerprint))
	a.printf("\nIt works once, until %s.\n", until)
	a.printf("The file is a key: give it to nobody else. Delete your copy here when computer B has joined.\n")
	a.printf("If computer A has a firewall, open TCP %d and %d.\n", opened.grpcPort, opened.enrollPort)
	return nil
}

// checkAddresses refuses an address that this computer does not have: the
// certificate would carry it, and computer B would wait for nobody.
func (d *adder) checkAddresses() error {
	have, err := d.s.h.localAddrs()
	if err != nil {
		return fmt.Errorf("list the addresses of this computer: %w", err)
	}
	var mine []string
	for _, ip := range have {
		if ip.To4() != nil && !ip.IsLoopback() {
			mine = append(mine, ip.String())
		}
	}
	for _, addr := range d.addrs {
		if !slices.Contains(mine, addr) {
			return fmt.Errorf("this computer does not have the address %s. It has: %s", addr, firstNonEmpty(strings.Join(mine, ", "), "none that another computer can reach"))
		}
	}
	return nil
}

// joinPath resolves where the join file goes. It is written as root, so only
// root and the caller may be able to change the folder and those above it.
func (a *app) joinPath(ctx context.Context, out string, uids []int) (string, error) {
	if !strings.HasSuffix(out, joinSuffix) {
		return "", usagef("--out must end in %s, so that it never replaces another kind of file", joinSuffix)
	}
	abs, err := filepath.Abs(out)
	if err != nil {
		return "", err
	}
	dir, err := filepath.EvalSymlinks(filepath.Dir(abs))
	if err != nil {
		return "", fmt.Errorf("the folder for %s: %w", out, err)
	}
	if err := a.checkFolder(ctx, dir, uids); err != nil {
		return "", fmt.Errorf("the join file is a key, so it goes only to a folder that only you and root can change: %w\nRun the command in your home folder, or give another place with --out", err)
	}
	file := filepath.Join(dir, filepath.Base(abs))
	if st, err := os.Lstat(file); err == nil && !st.Mode().IsRegular() {
		return "", fmt.Errorf("%s exists and is not a file. Give another name with --out", file)
	} else if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return "", err
	}
	return file, nil
}

// checkFolder fails unless only root and the users of uids can change dir and
// what leads to it.
func (a *app) checkFolder(ctx context.Context, dir string, uids []int) error {
	for p, parent := dir, false; ; p, parent = filepath.Dir(p), true {
		if err := a.checkOwned(ctx, p, uids, parent); err != nil {
			return err
		}
		if p == filepath.Dir(p) {
			return nil
		}
	}
}

// open changes the configuration of the controller, if it has to, and checks
// that computer B can then reach it. A controller that does not come up with
// the change gets its old file back. The copy of that file is there only while
// a change is not checked yet.
func (d *adder) open(ctx context.Context, ca []byte) (*openedConfig, error) {
	s, a := d.s, d.s.a
	path := a.at(configPath)
	before, err := readSmall(path)
	if err != nil {
		return nil, fmt.Errorf("read the configuration of the controller: %w", err)
	}
	st, err := os.Lstat(path)
	if err != nil {
		return nil, err
	}
	opened, err := openConfig(before, d.addrs)
	if errors.Is(err, errPlainGRPC) {
		return nil, fmt.Errorf("nothing was changed. %s has insecure_plain_grpc on, so every computer that reaches the port could act as any agent.\nRemove that line, run: sudo systemctl restart %s\nand run this command again", path, controllerUnit)
	}
	if err != nil {
		return nil, fmt.Errorf("nothing was changed, because fps does not change %s: %w.\nOpen that file and write these three lines yourself, in place of the old ones:\n%s\nThen run: sudo systemctl restart %s\nand run this command again", path, err, byHand(d.rec.Port, d.addrs), controllerUnit)
	}
	change := string(before) != string(opened.data)
	uid, gid, _ := owner(st)
	write := func(p string, data []byte) error { return a.writeFile(p, data, st.Mode().Perm(), uid, gid) }
	restart := func(ctx context.Context) error {
		if err := s.startUnit(ctx, controllerUnit); err != nil {
			return err
		}
		return s.h.waitController(ctx, d.rec)
	}
	// undo puts the old file back, restarts, and removes the copy.
	undo := func(old []byte) error {
		a.eprintf("fps: putting the old configuration back\n")
		err := write(path, old)
		if err == nil {
			err = restart(context.WithoutCancel(ctx)) // also after Ctrl-C
		}
		if err != nil {
			return fmt.Errorf("could not put everything back: %w\nRun: sudo cp %s %s\nThen: sudo systemctl restart %s", printableError(err), a.at(configBefore), path, controllerUnit)
		}
		if err := a.removeIfThere(configBefore); err != nil {
			a.eprintf("fps: %v\n", err)
		}
		return fmt.Errorf("computer B was not added. Nothing was changed: the old configuration is back and the controller runs. See why with: journalctl -u %s", controllerUnit)
	}
	dial := func() error {
		for _, addr := range d.addrs {
			at := net.JoinHostPort(addr, strconv.Itoa(opened.enrollPort))
			if err := s.h.dialTLS(ctx, at, ca); err != nil {
				return fmt.Errorf("the controller does not answer at %s: %w", at, err)
			}
		}
		return nil
	}

	online, run, err := s.h.controllerState(ctx, d.rec)
	// A copy that is still there is of a change that was never checked: fps was
	// killed, or the computer lost power.
	if !s.dry && exists(a.at(configBefore)) && (err != nil || !change && dial() != nil) {
		if run != "" {
			return nil, runActive(run)
		}
		old, errRead := readSmall(a.at(configBefore))
		if errRead != nil {
			return nil, errRead
		}
		if !sameButOpened(old, before) {
			saved := a.at(configBefore)
			return nil, fmt.Errorf("an earlier agent add did not finish, and %s was changed since then, so nothing was changed now.\nThe file from before that add is %s.\nCompare the two:    sudo diff %s %s\nPut the old one back: sudo cp %s %s\nThen restart:       sudo systemctl restart %s", path, saved, saved, path, saved, path, controllerUnit)
		}
		a.eprintf("fps: an earlier agent add did not finish, and the controller does not work with its change\n")
		return nil, undo(old)
	}
	switch {
	case err != nil && s.dry:
		a.eprintf("fps: the dry run cannot ask the controller which agents are online: %v\n", printableError(err))
	case err != nil:
		return nil, printableError(err)
	case slices.Contains(online, d.name):
		return nil, fmt.Errorf("an agent with the name %s is online now. Choose another name, or remove that one first with: sudo %s agent remove %s", d.name, linkPath, d.name)
	case change && run != "":
		return nil, runActive(run)
	}

	if !change {
		err := s.do(ctx, "check that the controller answers on "+strings.Join(d.addrs, " and ")+" (no restart is needed)", func() error {
			if err := dial(); err != nil {
				return fmt.Errorf("%w. Restart it with: sudo systemctl restart %s", err, controllerUnit)
			}
			return nil
		})
		if err != nil || s.dry {
			return opened, err
		}
		return opened, a.removeIfThere(configBefore)
	}

	err = s.do(ctx, "keep a copy of the configuration in "+configBefore+" until the change is checked", func() error {
		return write(a.at(configBefore), before)
	})
	if err != nil {
		return nil, err
	}
	changed := false
	err = s.do(ctx, "open the ports of the agents in "+configPath, func() error {
		changed = true // a failed write may have replaced the file
		return write(path, opened.data)
	})
	if err == nil {
		err = s.do(ctx, "restart "+controllerUnit+" and wait until it answers", func() error {
			if err := restart(ctx); err != nil {
				return printableError(err)
			}
			// An agent that was not online before is no sign of this change.
			if slices.Contains(online, localAgentID) {
				return printableError(s.h.waitAgent(ctx, d.rec))
			}
			return nil
		})
	}
	if err == nil {
		err = s.do(ctx, "check that the controller answers on "+strings.Join(d.addrs, " and "), dial)
	}
	switch {
	case err == nil && s.dry:
		return opened, nil
	case err == nil:
		return opened, a.removeIfThere(configBefore)
	case !changed:
		return nil, err
	}
	a.eprintf("fps: %v\n", err)
	return nil, undo(before)
}

// runActive refuses to restart the controller under a run.
func runActive(run string) error {
	run = printable(run) // it comes from the controller
	return fmt.Errorf("the run %s is active, and the controller has to restart. Wait for its end, or stop it with: %s run stop %s", run, linkPath, run)
}

// asController runs an admin command of the controller as its user: the socket
// is below its data, where it could put a link to the socket of another
// service. The output of "token" is a secret.
func (d *adder) asController(ctx context.Context, cmd string, args ...string) ([]byte, error) {
	s, a := d.s, d.s.a
	uid, gid, err := s.ids(ctx, ctlUser)
	if err != nil {
		return nil, err
	}
	args = append([]string{cmd, "-admin-socket", a.at(ctlData + "/pki/admin.sock"), "-agent-id", d.name}, args...)
	out, err := s.h.runAs(ctx, uid, gid, a.at(currentDir+"/"+controllerName), args...)
	return out, printableError(err)
}

// printable drops the control characters of a text of another program: it goes
// to the terminal of root, which would obey them.
func printable(s string) string {
	return strings.Map(func(r rune) rune {
		switch {
		case r == '\n' || r == '\t':
			return ' '
		case !unicode.IsPrint(r):
			return -1
		}
		return r
	}, s)
}

type cleanedError struct{ err error }

func (e *cleanedError) Error() string { return printable(e.err.Error()) }
func (e *cleanedError) Unwrap() error { return e.err }

func printableError(err error) error {
	if err == nil {
		return nil
	}
	return &cleanedError{err}
}

var revokedCount = regexp.MustCompile(`^revoked (\d+) certificate`)

func (a *app) agentRemove(ctx context.Context, args []string) error {
	fl := a.newFlagSet("fps agent remove")
	pos, err := parse(fl, args)
	if err != nil {
		return err
	}
	name, err := nameArg("agent remove", pos)
	if err != nil {
		return err
	}
	if name == localAgentID {
		return usagef("%q is the agent of this computer, which this command does not remove. To remove the whole install: sudo %s uninstall", name, linkPath)
	}
	if a.env.Geteuid() != 0 {
		return fmt.Errorf("fps agent remove needs root: run sudo %s %s", linkPath, strings.Join(a.args, " "))
	}
	defer keepOnAfterBrokenPipe()()
	rec, err := a.controllerHere()
	if err != nil {
		return err
	}
	s := &installer{a: a, h: a.host()}
	lock, err := s.lock()
	if err != nil {
		return err
	}
	defer func() { _ = lock.Close() }()
	d := &adder{s: s, rec: rec, name: name}
	var answer []byte
	err = s.do(ctx, "end the certificate of "+name, func() error {
		answer, err = d.asController(ctx, "revoke")
		return err
	})
	if err != nil {
		return fmt.Errorf("%w\nIf the controller does not run, start it with: sudo systemctl start %s", err, controllerUnit)
	}
	if m := revokedCount.FindStringSubmatch(string(answer)); m != nil && m[1] == "0" {
		a.printf("\nComputer A had no certificate for %s. A join file for that name that was not used yet no longer works.\nCheck the name with: %s status\n", name, linkPath)
		return nil
	}
	a.printf("\nThe certificate of %s is ended, so its agent can no longer connect.\n", name)
	a.printf("Computer A still lists %s, as offline. The ports for agents stay open.\n", name)
	a.printf("To remove the program on computer B, run there: sudo %s uninstall\n", linkPath)
	return nil
}

// localAddresses returns the addresses of the interfaces of this computer.
func localAddresses() ([]net.IP, error) {
	all, err := net.InterfaceAddrs()
	if err != nil {
		return nil, err
	}
	var out []net.IP
	for _, a := range all {
		if n, ok := a.(*net.IPNet); ok {
			out = append(out, n.IP)
		}
	}
	return out, nil
}

// dialTCP opens a connection and closes it again.
func dialTCP(ctx context.Context, addr string) error {
	ctx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	var d net.Dialer
	conn, err := d.DialContext(ctx, "tcp", addr)
	if err != nil {
		return err
	}
	return conn.Close()
}

// dialController does the TLS handshake that an agent does, with the authority
// of the controller as the only root.
func dialController(ctx context.Context, addr string, ca []byte) error {
	pool := x509.NewCertPool()
	if !pool.AppendCertsFromPEM(ca) {
		return errors.New("no certificate authority")
	}
	ctx, cancel := context.WithTimeout(ctx, 10*time.Second)
	defer cancel()
	d := tls.Dialer{Config: &tls.Config{MinVersion: tls.VersionTLS13, RootCAs: pool}}
	conn, err := d.DialContext(ctx, "tcp", addr)
	if err != nil {
		return err
	}
	return conn.Close()
}

// controllerState returns the agents that are online and a run that has not
// ended, if there is one.
func (a *app) controllerState(ctx context.Context, r *record) (online []string, run string, err error) {
	c, err := a.systemClient(r)
	if err != nil {
		return nil, "", err
	}
	list, err := agents(ctx, c)
	if err != nil {
		return nil, "", err
	}
	for _, ag := range list {
		if ag.State != "offline" {
			online = append(online, ag.ID)
		}
	}
	for _, state := range []string{"pending", "preparing", "running", "stopping"} {
		var page struct {
			Items []Run `json:"items"`
		}
		q := url.Values{"state": {state}, "page_size": {"1"}}
		if _, err := c.fetchJSON(ctx, request{method: http.MethodGet, path: "/runs", query: q}, &page); err != nil {
			return nil, "", err
		}
		if len(page.Items) > 0 {
			return online, page.Items[0].ID, nil
		}
	}
	return online, "", nil
}
