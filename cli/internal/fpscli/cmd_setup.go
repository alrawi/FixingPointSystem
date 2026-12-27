// SPDX-License-Identifier: GPL-3.0-only

//nolint:gosec // G301, G302: programs, modules, and settings are for every user to read; the secrets get 0640 or 0600.
package fpscli

// fps setup makes the permanent install from an unpacked bundle. It runs as
// root, so it writes only the paths of system.go, lists each file in the record
// before it makes it, and keeps for each change the way back. It fetches
// nothing and changes no firewall, kernel setting, package, or unit of others.

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"net"
	"os"
	"path/filepath"
	"regexp"
	"runtime"
	"slices"
	"strconv"
	"strings"
)

var (
	versionPattern = regexp.MustCompile(`^[0-9A-Za-z][0-9A-Za-z._+-]{0,63}$`)
	userPattern    = regexp.MustCompile(`^[a-z_][A-Za-z0-9._-]{0,31}\$?$`)
	numberPattern  = regexp.MustCompile(`^v?(\d+)\.(\d+)\.(\d+)`)
)

// accounts is the file that says which data and accounts setup made. It stays
// when uninstall keeps the data.
type accounts struct {
	// Version is the newest version that was installed with this data.
	Version string `json:"version,omitempty"`
	// Users are the users that setup created, which --purge removes.
	Users []string `json:"users"`
}

type undoStep struct {
	what string // what stays when the step fails
	fn   func(ctx context.Context) error
}

// installer is one fps setup.
type installer struct {
	a   *app
	h   *hostOps
	dry bool
	set *installSet
	// old is the record that was there, and oldData its bytes.
	old     *record
	oldData []byte
	rec     record
	port    int
	version string
	undo    []undoStep
	also    []undoStep // see onFailAlso
	stuck   bool       // running setup again cannot bring the version back
	// reused is true when a new install takes the data of an earlier one.
	reused bool
	// Of an agent install: restart is true once its service was touched, and
	// joined once the controller took the token, which works only once.
	restart, joined bool
}

// do says what comes next and does it, unless this is a dry run.
func (s *installer) do(ctx context.Context, what string, fn func() error) error {
	if s.dry {
		s.a.printf("would %s\n", what)
		return nil
	}
	if err := ctx.Err(); err != nil {
		return err
	}
	s.a.printf("  %s\n", what)
	if err := fn(); err != nil {
		return fmt.Errorf("could not %s: %w", what, err)
	}
	s.step(what)
	return nil
}

func (s *installer) step(what string) {
	if s.h.step != nil {
		s.h.step(what)
	}
}

// onFailAlso keeps a way back that a failed upgrade runs too, beside the
// return to the version before.
func (s *installer) onFailAlso(what string, fn func(ctx context.Context) error) {
	s.also = append(s.also, undoStep{what, fn})
	s.onFail(what, fn)
}

// onFail keeps a way back. The steps run in the reverse of their order.
func (s *installer) onFail(what string, fn func(ctx context.Context) error) {
	if !s.dry {
		s.undo = append(s.undo, undoStep{what, fn})
	}
}

// rollback takes every step back and returns those that did not work.
func (s *installer) rollback(ctx context.Context) []string {
	var left []string
	// An upgrade of an agent changes no data, so its steps are taken back one
	// by one, like those of a first setup.
	if s.upgrading() && !s.agentOnly() {
		prev, data, err := s.a.readPrevious()
		if err == nil && prev == nil {
			return nil // nothing was changed yet
		}
		if err == nil {
			err = s.putBack(ctx, prev, data)
		}
		if err != nil {
			var foreign *foreignPointError
			s.stuck = errors.As(err, &foreign)
			return []string{"the version before (" + err.Error() + ")"}
		}
		for _, u := range s.also {
			if err := u.fn(ctx); err != nil {
				left = append(left, u.what+" ("+err.Error()+")")
			}
		}
		return left
	}
	for i := len(s.undo) - 1; i >= 0; i-- {
		u := s.undo[i]
		if u.what == "" && len(left) > 0 {
			continue // the record stays, so that uninstall can clean up
		}
		if err := u.fn(ctx); err != nil && !errors.Is(err, fs.ErrNotExist) {
			left = append(left, u.what+" ("+err.Error()+")")
		}
	}
	return left
}

// upgrading is true when the setup starts from a complete install.
func (s *installer) upgrading() bool { return s.old != nil && s.old.Complete }

func (s *installer) systemctl(ctx context.Context, args ...string) error {
	_, err := s.h.run(ctx, "systemctl", args...)
	return err
}

func (s *installer) stopUnits(ctx context.Context) error {
	for _, u := range []string{agentUnit, controllerUnit} {
		if _, err := os.Lstat(s.a.at(unitDir + "/" + u)); err == nil {
			if err := s.systemctl(ctx, "stop", u); err != nil {
				return err
			}
		}
	}
	return nil
}

func (s *installer) startUnit(ctx context.Context, unit string) error {
	_ = s.systemctl(ctx, "reset-failed", unit) // fails when nothing had failed
	return s.systemctl(ctx, "restart", unit)
}

func (s *installer) saveRecord() error {
	data, err := json.MarshalIndent(s.rec, "", "  ")
	if err != nil {
		return err
	}
	return s.a.writeFile(s.a.at(recordPath), append(data, '\n'), 0o644, 0, 0)
}

// mkdir makes one directory of the install and records it. An existing one
// must be a real directory.
func (s *installer) mkdir(path string, mode os.FileMode) error {
	p := s.a.at(path)
	if fi, err := os.Lstat(p); err == nil {
		if !fi.IsDir() {
			return fmt.Errorf("%s is not a directory", p)
		}
		return nil
	}
	s.rec.addDir(path)
	if err := s.saveRecord(); err != nil {
		return err
	}
	if err := os.Mkdir(p, mode); err != nil {
		return err
	}
	s.onFail("the directory "+p, func(context.Context) error { return os.Remove(p) })
	return os.Chmod(p, mode) // whatever the umask says
}

func (a *app) setupCmd(ctx context.Context, args []string) error {
	fl := a.newFlagSet("fps setup")
	dry := fl.Bool("dry-run", false, "print every step and change nothing")
	port := fl.Int("port", 0, "REST `port`, with the agent ports on the two after it (default 8443)")
	var join string
	fl.Func("join", "join `FILE` of computer A: install only the agent, which connects there", func(v string) error {
		if v == "" || join != "" {
			return errors.New("give --join one file")
		}
		join = v
		return nil
	})
	code := fl.String("code", "", "with --join, the `CODE` that fps agent add showed, so that setup does not ask")
	var operators []string
	fl.Func("operator", "`user` who may read the API token and so control the install", func(v string) error {
		operators = append(operators, v)
		return nil
	})
	pos, err := parse(fl, args)
	if err != nil {
		return err
	}
	if err := wantArgs("setup", pos); err != nil {
		return err
	}
	if *port != 0 && (*port < 1024 || *port > 65533) {
		return usagef("--port must be between 1024 and 65533")
	}
	if join != "" && (*port != 0 || len(operators) > 0) {
		return usagef("--join installs only the agent, which has no port and no API token, so leave out --port and --operator")
	}
	if join == "" && *code != "" {
		return usagef("--code goes with --join")
	}
	defer keepOnAfterBrokenPipe()()
	s := &installer{a: a, h: a.host(), dry: *dry, port: *port}
	if !s.dry && a.env.Geteuid() != 0 {
		return errors.New("fps setup installs for the whole computer and needs root: run sudo ./fps setup. Without root, use: ./fps up")
	}
	release, _ := os.ReadFile("/proc/sys/kernel/osrelease")
	if err := checkPlatform(runtime.GOOS, runtime.GOARCH, string(release)); err != nil {
		return err
	}
	if fi, err := os.Stat(a.at("/run/systemd/system")); err != nil || !fi.IsDir() {
		return errors.New("this computer does not run systemd, which fps setup needs to start the programs at boot; use ./fps up, which runs them without it")
	}
	s.version = versionName(a.env.Version)
	if !versionPattern.MatchString(s.version) {
		return fmt.Errorf("the version %q of this program cannot name a directory", s.version)
	}
	caller := a.env.Geteuid()
	if v, err := strconv.Atoi(a.env.Getenv("SUDO_UID")); err == nil && v > 0 {
		caller = v
	}
	exe, err := filepath.EvalSymlinks(a.env.Executable)
	if err != nil {
		return err
	}
	// The installed fps has no download beside it: it can only add operators.
	if filepath.Dir(filepath.Dir(exe)) == a.at(optDir) {
		if join != "" {
			return errors.New("this is the installed fps, which has no download to install from: run sudo ./fps setup --join FILE in the unpacked download")
		}
		return s.addFromInstalled(ctx, operators)
	}
	// Who can write to the directory, before anything in it is read.
	if err := a.checkDirs(ctx, filepath.Dir(exe), []int{0, caller}); err != nil {
		return err
	}
	if s.set, err = readBundle(exe); err != nil {
		return err
	}
	if err := a.checkBundle(ctx, s.set, []int{0, caller}); err != nil {
		return err
	}
	for _, u := range operators {
		if err := s.checkOperator(ctx, u); err != nil {
			return err
		}
	}
	// Before the first change, also before the lock: a file that does not fit,
	// or a computer A that does not answer, leaves this computer as it was.
	var plan *joinPlan
	if join != "" {
		if plan, err = s.checkJoin(ctx, join, *code, []int{0, caller}); err != nil {
			return err
		}
	}
	if !s.dry {
		lock, err := s.lock()
		if err != nil {
			return err
		}
		defer func() { _ = lock.Close() }()
	}
	if err := s.readOld(); err != nil {
		return a.unfinished() // says that the record is damaged, and the way out
	}
	if s.old == nil && (a.ourUnit(controllerUnit) || a.ourUnit(agentUnit)) {
		return fmt.Errorf("an install is here, but its record %s is gone; remove it, which keeps the data, with: sudo ./fps uninstall, then set up again", a.at(recordPath))
	}
	// Before the lines below, which tidy up after a setup with a controller.
	switch {
	case s.old != nil && s.old.Role == roleAgent:
		if s.port != 0 || len(operators) > 0 {
			return errors.New("this computer has only the agent, which has no port and no API token: leave out --port and --operator")
		}
		return s.agentSetup(ctx, plan, []int{0, caller})
	case plan != nil && s.old != nil:
		return fmt.Errorf("this computer has a controller, so it is computer A, not a second computer. To make it the second one, run: sudo %s uninstall (the data stays), then this command again", linkPath)
	case plan != nil:
		return s.agentSetup(ctx, plan, []int{0, caller})
	}
	// Beside a complete record, the record of a version before and the copy of
	// its data are what a setup that was killed after its end left. A later
	// setup must not take them for its own.
	if s.old != nil && s.old.Complete && !s.dry {
		if err := errors.Join(a.removeIfThere(previousPath), a.unmarkRestore()); err != nil {
			return err
		}
		if err := a.dropPoint(); err != nil {
			return err
		}
	}
	if err := s.recoverFirst(ctx); err != nil {
		return err
	}
	if s.old != nil && s.old.Complete && s.old.Version == s.version && s.old.Sums == s.set.id {
		return s.alreadyThere(ctx, operators)
	}
	if err := s.preflight(ctx); err != nil {
		return err
	}
	err = s.install(ctx, operators)
	if err == nil {
		if s.dry {
			a.printf("\nThis was a dry run: nothing was changed.\n")
			return nil
		}
		s.printDone(ctx)
		s.printKept()
		return nil
	}
	a.eprintf("fps: %v\n", err)
	a.eprintf("fps: taking the changes back\n")
	back := context.WithoutCancel(ctx)
	left := s.rollback(back)
	upgrade := s.upgrading()
	switch {
	case len(left) > 0 && s.stuck:
		return fmt.Errorf("setup failed, and this is left over:\n  %s", strings.Join(left, "\n  "))
	case len(left) > 0 && (upgrade || exists(a.at(backupDir))):
		return fmt.Errorf("setup failed, and this is left over:\n  %s\n%s", strings.Join(left, "\n  "), a.safeData())
	case len(left) > 0:
		return fmt.Errorf("setup failed, and this is left over:\n  %s\nRemove it with: sudo ./fps uninstall", strings.Join(left, "\n  "))
	case upgrade:
		if err := s.comeUp(back, s.old); err != nil {
			return fmt.Errorf("the upgrade failed; version %s is back in place but does not come up: %w", s.old.Version, err)
		}
		return fmt.Errorf("the upgrade to %s failed; version %s is installed and runs again, with its data", s.version, s.old.Version)
	case s.old != nil:
		return errors.New("setup failed; what the earlier, unfinished setup left is still there; run sudo ./fps setup again")
	default:
		return errors.New("setup failed; the computer is as it was before")
	}
}

// addFromInstalled is setup --operator run by the installed fps.
func (s *installer) addFromInstalled(ctx context.Context, operators []string) error {
	a := s.a
	if len(operators) == 0 || s.port != 0 {
		return fmt.Errorf("this is the installed fps, which has no download to install from: to install or upgrade, run sudo ./fps setup in the unpacked download; to add a user: sudo %s setup --operator NAME", linkPath)
	}
	for _, u := range operators {
		if err := s.checkOperator(ctx, u); err != nil {
			return err
		}
	}
	if !s.dry {
		lock, err := s.lock()
		if err != nil {
			return err
		}
		defer func() { _ = lock.Close() }()
	}
	if err := a.unfinished(); err != nil {
		return err
	}
	if err := s.readOld(); err != nil {
		return err
	}
	if s.old != nil && s.old.Role == roleAgent {
		return errors.New("this computer has only the agent, which has no API token, so there is no operator to add")
	}
	if s.old == nil {
		return errors.New("there is no permanent install here; run sudo ./fps setup in the unpacked download")
	}
	s.rec = *s.old
	if err := s.addOperators(ctx, operators); err != nil {
		return err
	}
	if !s.dry {
		s.printAccess(ctx)
	}
	return nil
}

// lock keeps a second setup or uninstall out.
func (s *installer) lock() (*os.File, error) {
	f, err := os.OpenFile(s.a.at(lockPath), os.O_CREATE|os.O_RDWR, 0o600) //nolint:gosec // G304: a fixed path
	if err != nil {
		return nil, err
	}
	if err := lockFile(f); err != nil {
		_ = f.Close()
		return nil, errors.New("another fps setup or fps uninstall is at work, try again when it ends")
	}
	return f, nil
}

func (s *installer) readOld() error {
	old, err := s.a.readRecord()
	if err != nil || old == nil {
		return err
	}
	s.old = old
	s.oldData, err = os.ReadFile(s.a.at(recordPath))
	return err
}

// alreadyThere is a second setup of the same bundle. It changes nothing, and
// only adds operators that are asked for, unless the agent is not online: then
// it enrolls the agent again.
func (s *installer) alreadyThere(ctx context.Context, operators []string) error {
	a := s.a
	if s.port != 0 && s.port != s.old.Port {
		return fmt.Errorf("the install uses port %d; to change it, run sudo /usr/local/bin/fps uninstall (the data stays) and set up again", s.old.Port)
	}
	for _, f := range s.old.Files {
		if strings.HasPrefix(f, modulesDir+"/") {
			continue // modules are replaced by later installs
		}
		if _, err := os.Lstat(a.at(f)); err != nil {
			return fmt.Errorf("version %s is installed, but %s is gone; to repair, run sudo /usr/local/bin/fps uninstall (the data stays) and then sudo ./fps setup", s.version, f)
		}
	}
	s.rec = *s.old
	if !s.dry {
		// A setup that was killed after its last check left this undone.
		if _, err := s.h.run(ctx, "systemctl", "is-enabled", "--quiet", controllerUnit, agentUnit); err != nil {
			err := s.do(ctx, "start both services at every boot, and now", func() error {
				if err := s.systemctl(ctx, "enable", controllerUnit, agentUnit); err != nil {
					return err
				}
				// An agent that does not come up is repaired below.
				if err := s.comeUp(ctx, s.old); err != nil {
					a.eprintf("fps: %v\n", err)
				}
				return nil
			})
			if err != nil {
				return err
			}
		}
		if err := s.repairAgent(ctx); err != nil {
			return err
		}
	}
	if err := s.addOperators(ctx, operators); err != nil {
		return err
	}
	a.printf("FixingPointSystem %s is already installed; nothing else was changed.\n", s.version)
	s.printAccess(ctx)
	s.printKept()
	return nil
}

func (s *installer) checkOperator(ctx context.Context, name string) error {
	if !userPattern.MatchString(name) || name == "root" || name == ctlUser || name == agentUser {
		return usagef("--operator %q must name the user of a person; root can always read the token", name)
	}
	if _, err := s.h.run(ctx, "getent", "passwd", name); err != nil {
		if errors.Is(err, errNoEntry) {
			return fmt.Errorf("there is no user %q on this computer", name)
		}
		return err
	}
	return nil
}

// olderVersion reports whether a is older than b, when both are numbers.
func olderVersion(a, b string) bool {
	x, y := numberPattern.FindStringSubmatch(a), numberPattern.FindStringSubmatch(b)
	if x == nil || y == nil {
		return false
	}
	for i := 1; i < 4; i++ {
		m, _ := strconv.Atoi(x[i])
		n, _ := strconv.Atoi(y[i])
		if m != n {
			return m < n
		}
	}
	return false
}

func exists(path string) bool {
	_, err := os.Lstat(path)
	return err == nil
}

func emptyOrAbsent(dir string) bool {
	if !exists(dir) {
		return true
	}
	e, err := os.ReadDir(dir)
	return err == nil && len(e) == 0
}

func (a *app) readAccounts() (*accounts, error) {
	data, err := os.ReadFile(a.at(accountsPath))
	if errors.Is(err, fs.ErrNotExist) {
		return nil, nil
	}
	if err != nil {
		return nil, err
	}
	var acc accounts
	if err := json.Unmarshal(data, &acc); err != nil {
		return nil, fmt.Errorf("the file %s is damaged: %w", a.at(accountsPath), err)
	}
	return &acc, nil
}

// preflight refuses, before the first change, what setup cannot do safely.
func (s *installer) preflight(ctx context.Context) error {
	a := s.a
	asked := s.port
	switch old := s.old; {
	case old == nil:
		if s.port == 0 {
			s.port = defaultPort
		}
	case old.Complete && old.Version == s.version:
		return fmt.Errorf("another build of version %s is installed; run sudo /usr/local/bin/fps uninstall (the data stays) and then sudo ./fps setup", s.version)
	case olderVersion(s.version, old.Version):
		return fmt.Errorf("version %s is installed and this is the older %s; setup does not go back, because the data of the newer version may not be readable", old.Version, s.version)
	default:
		if s.port != 0 && s.port != old.Port {
			return fmt.Errorf("the install uses port %d, and an upgrade keeps it", old.Port)
		}
		s.port = old.Port
	}
	// The copy of an unfinished setup is restored, and its data never goes to
	// an older version.
	if v := a.dataVersion(nil); exists(a.at(backupDir)) && olderVersion(s.version, v) {
		return fmt.Errorf("the data here, whose copy is in %s, is of version %s and this is the older %s; install %s or newer", a.at(backupDir), v, s.version, v)
	}
	// After the version checks, and with the port as the user gave it.
	chosen := s.port
	s.port = asked
	if err := s.checkKeptConfig(); err != nil {
		return err
	}
	if s.port == asked {
		s.port = chosen
	}
	if err := s.checkTargets(ctx, ctlData, agentData); err != nil {
		return err
	}
	// The copy of the data, before anything changes.
	if !exists(a.at(backupDir)) && !emptyOrAbsent(a.at(ctlData)) {
		need, err := a.copyNeeds()
		if err != nil {
			return err
		}
		if free, err := s.h.free(a.at("/var/lib")); err == nil && free < need {
			more := ""
			if kept := a.keptAsides(); kept != "" {
				more = ", or data that a restore replaced: " + kept
			}
			return fmt.Errorf("the copy of the data before the upgrade needs room below /var/lib: %d bytes are needed and only %d are free; delete files, for example old captures in %s%s, and try again", need, free, ctlData+"/captures", more)
		}
	}
	if s.old != nil {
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
	// With a copy of the data, the version of the copy counts (above), not the
	// note.
	if acc != nil && !exists(a.at(backupDir)) && olderVersion(s.version, acc.Version) {
		return fmt.Errorf("the data here is of version %s and this is the older %s; install %s or newer, or delete the data with: sudo ./fps uninstall --purge", acc.Version, s.version, acc.Version)
	}
	if acc == nil {
		for _, d := range []string{ctlData, agentData} {
			if !emptyOrAbsent(a.at(d)) {
				return fmt.Errorf("%s holds data that fps setup did not make; move it away first", a.at(d))
			}
		}
		for _, p := range []string{configPath, tokenPath} {
			if exists(a.at(p)) {
				return fmt.Errorf("%s exists and was not written by fps setup; move it away first", a.at(p))
			}
		}
	}
	for _, name := range []string{ctlUser, agentUser} {
		if err := s.checkAccount(ctx, name, acc); err != nil {
			return err
		}
	}
	for _, p := range []int{s.port, s.port + 1, s.port + 2} {
		if who := s.h.busy(p); who != "" {
			return fmt.Errorf("port %d is in use by %s; stop that program (a trial started with ./fps up stops with ./fps down, as the same user), or choose other ports with: sudo ./fps setup --port N", p, who)
		}
	}
	if free, err := s.h.free(a.at("/var/lib")); err == nil && free < minFree {
		return fmt.Errorf("only %d MB are free below /var/lib and at least %d MB are needed", free>>20, minFree>>20)
	}
	return nil
}

// checkTargets checks the directories that setup writes to, and the data
// directories that it needs.
func (s *installer) checkTargets(ctx context.Context, data ...string) error {
	a := s.a
	// The directories that others could use to swap files under root.
	uids := []int{0}
	if a.env.root != "" {
		uids = append(uids, os.Getuid())
	}
	for _, d := range []string{"/opt", optDir, modulesDir, etcDir, unitDir, "/var/lib", setupData} {
		if exists(a.at(d)) {
			if err := a.checkOwned(ctx, a.at(d), uids, false); err != nil {
				return fmt.Errorf("setup does not write here: %w", err)
			}
		}
	}
	for _, d := range data {
		if fi, err := os.Lstat(a.at(d)); err == nil && !fi.IsDir() {
			return fmt.Errorf("%s is a link or a file; setup needs a directory there", a.at(d))
		}
	}
	// Not a reason to refuse, as some systems are set up so, but the
	// administrator should know who can replace the command that sudo runs.
	bin := filepath.Dir(linkPath)
	if fi, err := os.Stat(a.at(bin)); err == nil && fi.Mode().Perm()&0o002 != 0 {
		a.eprintf("fps: warning: every user of this computer can write to %s, so any of them can replace the command fps that you run with sudo; take that away with: sudo chmod o-w %s\n", bin, bin)
	}
	return nil
}

// checkAccount refuses to run the programs as an account that somebody else
// uses, or to let the members of an existing group read the token.
func (s *installer) checkAccount(ctx context.Context, name string, acc *accounts) error {
	line, err := s.h.run(ctx, "getent", "passwd", name)
	switch {
	case errors.Is(err, errNoEntry):
		if _, err := s.h.run(ctx, "getent", "group", name); errors.Is(err, errNoEntry) {
			return nil
		}
	case err != nil:
		return err
	default:
		if _, err := s.h.run(ctx, "getent", "group", name); errors.Is(err, errNoEntry) {
			return fmt.Errorf("a user %q exists but no group of that name, which the service and the token need; create it with: sudo groupadd --system %s", name, name)
		} else if err != nil {
			return err
		}
		if acc != nil && slices.Contains(acc.Users, name) {
			return nil
		}
		f := strings.Split(strings.TrimSpace(string(line)), ":")
		uid := 0
		if len(f) > 6 {
			uid, _ = strconv.Atoi(f[2])
		}
		if uid <= 0 || uid >= 1000 || (!strings.HasSuffix(f[6], "nologin") && !strings.HasSuffix(f[6], "false")) {
			return fmt.Errorf("a user %q exists already and is not a system account without a login; setup does not take it over", name)
		}
	}
	members, err := s.a.groupMembers(ctx, name)
	if err != nil {
		return err
	}
	for _, m := range members {
		if m != name {
			return fmt.Errorf("the group %q exists already and holds the user %q, who could then read the token; remove the user from the group first", name, m)
		}
	}
	return nil
}

// ids returns the user and group id of an account.
func (s *installer) ids(ctx context.Context, name string) (uid, gid int, err error) {
	line, err := s.h.run(ctx, "getent", "passwd", name)
	if err != nil {
		return 0, 0, fmt.Errorf("the user %s: %w", name, err)
	}
	f := strings.Split(string(line), ":")
	if len(f) < 4 {
		return 0, 0, fmt.Errorf("unexpected answer of getent for the user %s", name)
	}
	// The group of the name, which the units and the token use; it need not be
	// the first group of the user.
	group, err := s.h.run(ctx, "getent", "group", name)
	if err != nil {
		return 0, 0, fmt.Errorf("the group %s: %w", name, err)
	}
	g := strings.Split(strings.TrimSpace(string(group)), ":")
	if len(g) < 3 {
		return 0, 0, fmt.Errorf("unexpected answer of getent for the group %s", name)
	}
	uid, err1 := strconv.Atoi(f[2])
	gid, err2 := strconv.Atoi(g[2])
	if err := errors.Join(err1, err2); err != nil || uid <= 0 {
		return 0, 0, fmt.Errorf("unexpected ids of the user %s", name)
	}
	return uid, gid, nil
}

func (s *installer) install(ctx context.Context, operators []string) error {
	a := s.a
	upgrade := s.upgrading()
	if s.old != nil {
		s.rec = *s.old
		s.rec.Files, s.rec.Dirs = slices.Clone(s.old.Files), slices.Clone(s.old.Dirs)
		s.rec.Operators = slices.Clone(s.old.Operators)
		if !s.old.Complete {
			a.printf("An earlier setup did not finish. This one completes it.\n")
		}
	}
	s.rec.Schema, s.rec.Port, s.rec.Complete = 1, s.port, false

	if !s.dry {
		for _, p := range a.leftovers() {
			a.printf("  remove %s, which an unfinished setup left\n", p)
			if err := os.RemoveAll(p); err != nil {
				return err
			}
		}
	}

	// The record comes first, and goes last on the way back.
	if upgrade && !s.dry && !exists(a.at(setupData)) {
		if err := errors.Join(os.MkdirAll(a.at(setupData), 0o755), os.Chmod(a.at(setupData), 0o755)); err != nil {
			return err
		}
	}
	if err := s.writeRecord(ctx, upgrade); err != nil {
		return err
	}
	ctlUID, ctlGID, agentUID, agentGID, err := s.makeAccounts(ctx, ctlUser, agentUser)
	if err != nil {
		return err
	}
	s.rec.ControllerUID = ctlUID
	hadData := !emptyOrAbsent(a.at(ctlData))
	s.reused = s.old == nil && hadData
	for _, d := range []dataDir{{ctlData, 0o750, ctlUID, ctlGID}, {agentData, 0o700, agentUID, agentGID}} {
		if err := s.makeDataDir(ctx, d); err != nil {
			return err
		}
	}
	versionDir := optDir + "/" + s.version
	if err := s.copyPrograms(ctx, versionDir); err != nil {
		return err
	}
	if upgrade || hadData || exists(a.at(backupDir)) {
		if err := s.saveData(ctx); err != nil {
			return err
		}
	}
	if err := s.writeSettings(ctx, ctlGID); err != nil {
		return err
	}
	if err := s.writeLinksAndUnits(ctx); err != nil {
		return err
	}
	if err := s.start(ctx, versionDir, ctlUID, ctlGID, agentUID, agentGID); err != nil {
		return err
	}
	if err := s.addOperators(ctx, operators); err != nil {
		return err
	}
	return s.finish(ctx, versionDir)
}

// writeRecord writes the record that lists what this setup makes, before it
// makes any of it. upgrade keeps the last complete record beside it.
func (s *installer) writeRecord(ctx context.Context, upgrade bool) error {
	a := s.a
	return s.do(ctx, "write the record of what is installed, "+recordPath, func() error {
		hadDir := exists(a.at(etcDir))
		if !hadDir {
			if err := os.MkdirAll(a.at(etcDir), 0o755); err != nil {
				return err
			}
			s.rec.addDir(etcDir)
		}
		s.onFail("", func(context.Context) error {
			if s.oldData != nil {
				return a.writeFile(a.at(recordPath), s.oldData, 0o644, 0, 0)
			}
			err := os.Remove(a.at(recordPath))
			if !hadDir {
				err = errors.Join(err, os.Remove(a.at(etcDir)))
			}
			return err
		})
		if err := os.Chmod(a.at(etcDir), 0o755); err != nil {
			return err
		}
		// The last complete record stays on the disk until the upgrade ends.
		if upgrade {
			if err := a.writeFile(a.at(previousPath), s.oldData, 0o644, 0, 0); err != nil {
				return err
			}
		} else if err := a.removeIfThere(previousPath); err != nil {
			return err
		}
		return s.saveRecord()
	})
}

type dataDir struct {
	path     string
	mode     os.FileMode
	uid, gid int
}

// makeDataDir makes a data directory of a service, when it is not there.
func (s *installer) makeDataDir(ctx context.Context, d dataDir) error {
	p := s.a.at(d.path)
	if exists(p) {
		return nil
	}
	return s.do(ctx, "create the data directory "+d.path, func() error {
		if err := os.MkdirAll(p, d.mode); err != nil {
			return err
		}
		s.onFail("the directory "+p, func(context.Context) error { return os.RemoveAll(p) })
		f, err := openDir(p)
		if err != nil {
			return err
		}
		return errors.Join(s.h.chown(f, d.uid, d.gid), f.Chmod(d.mode), f.Close())
	})
}

func (s *installer) copyPrograms(ctx context.Context, versionDir string) error {
	return s.do(ctx, "copy the programs and modules to "+versionDir+" and check the copies against "+sumsName, func() error {
		return s.copyBundle(versionDir)
	})
}

func (s *installer) makeAccounts(ctx context.Context, names ...string) (ctlUID, ctlGID, agentUID, agentGID int, err error) {
	a := s.a
	acc, err := a.readAccounts()
	if err != nil {
		return 0, 0, 0, 0, err
	}
	fresh := acc == nil
	if fresh {
		acc = &accounts{}
	}
	var create []string
	for _, name := range names {
		if _, err := s.h.run(ctx, "getent", "passwd", name); errors.Is(err, errNoEntry) {
			create = append(create, name)
			if !slices.Contains(acc.Users, name) {
				acc.Users = append(acc.Users, name)
			}
		} else if err != nil {
			return 0, 0, 0, 0, err
		}
	}
	err = s.do(ctx, "note which accounts and data are made by setup, "+accountsPath, func() error {
		if !exists(a.at(setupData)) {
			if err := errors.Join(os.MkdirAll(a.at(setupData), 0o755), a.syncDir(a.at("/var/lib"))); err != nil {
				return err
			}
		}
		if fresh {
			s.onFail("the directory "+a.at(setupData), func(context.Context) error {
				return errors.Join(os.Remove(a.at(accountsPath)), os.Remove(a.at(setupData)))
			})
		}
		data, err := json.Marshal(acc)
		if err != nil {
			return err
		}
		return errors.Join(os.Chmod(a.at(setupData), 0o755), a.writeFile(a.at(accountsPath), data, 0o644, 0, 0))
	})
	if err != nil {
		return 0, 0, 0, 0, err
	}
	for _, name := range create {
		home := map[string]string{ctlUser: ctlData, agentUser: agentData}[name]
		args := []string{"--system", "--no-create-home", "--home-dir", home, "--shell", "/usr/sbin/nologin"}
		if _, err := s.h.run(ctx, "getent", "group", name); err == nil {
			args = append(args, "--gid", name)
		} else {
			args = append(args, "--user-group")
		}
		err := s.do(ctx, "create the system user and group "+name, func() error {
			if _, err := s.h.run(ctx, "useradd", append(args, name)...); err != nil {
				return err
			}
			s.onFail("the user "+name, func(ctx context.Context) error { return a.removeUser(ctx, name) })
			return nil
		})
		if err != nil {
			return 0, 0, 0, 0, err
		}
	}
	if s.dry {
		return 0, 0, 0, 0, nil
	}
	if slices.Contains(names, ctlUser) {
		if ctlUID, ctlGID, err = s.ids(ctx, ctlUser); err != nil {
			return 0, 0, 0, 0, err
		}
	}
	agentUID, agentGID, err = s.ids(ctx, agentUser)
	return ctlUID, ctlGID, agentUID, agentGID, err
}

// removeUser removes a user and the group of the same name.
func (a *app) removeUser(ctx context.Context, name string) error {
	h := a.host()
	if _, err := h.run(ctx, "getent", "passwd", name); !errors.Is(err, errNoEntry) {
		if _, err := h.run(ctx, "userdel", name); err != nil {
			return err
		}
	}
	if _, err := h.run(ctx, "getent", "group", name); err == nil {
		if _, err := h.run(ctx, "groupdel", name); err != nil {
			return err
		}
	}
	return nil
}

// copyBundle builds the version directory under another name and renames it
// into place when every copy has its checksum.
func (s *installer) copyBundle(versionDir string) error {
	a := s.a
	if opt := a.at("/opt"); !exists(opt) {
		if err := errors.Join(os.MkdirAll(opt, 0o755), os.Chmod(opt, 0o755)); err != nil {
			return err
		}
	}
	for _, d := range []string{optDir, modulesDir} {
		if err := s.mkdir(d, 0o755); err != nil {
			return err
		}
		s.rec.addDir(d) // setup's own, also when an earlier install left it
	}
	staging := a.at(versionDir + ".new")
	if err := os.RemoveAll(staging); err != nil {
		return err
	}
	if err := os.Mkdir(staging, 0o755); err != nil {
		return err
	}
	defer func() { _ = os.RemoveAll(staging) }()
	if err := os.Chmod(staging, 0o755); err != nil {
		return err
	}
	dirs, files := []string{versionDir}, []string{}
	for _, rel := range s.set.dirs {
		p := filepath.Join(staging, filepath.FromSlash(rel))
		if err := os.Mkdir(p, 0o755); err != nil {
			return err
		}
		if err := os.Chmod(p, 0o755); err != nil {
			return err
		}
		dirs = append(dirs, versionDir+"/"+rel)
	}
	for _, rel := range s.set.files {
		mode := os.FileMode(0o644)
		if rel == "fps" || rel == controllerName || rel == agentName {
			mode = 0o755 // the programs
		}
		err := a.copyChecked(filepath.Join(s.set.dir, filepath.FromSlash(rel)), filepath.Join(staging, filepath.FromSlash(rel)), s.set.sums[rel], mode)
		if err != nil {
			return err
		}
		files = append(files, versionDir+"/"+rel)
	}
	for _, d := range dirs {
		s.rec.addDir(d)
	}
	for _, f := range files {
		s.rec.addFile(f)
	}
	if err := s.saveRecord(); err != nil {
		return err
	}
	// So that uninstall knows the directory also without the record.
	if err := a.writeFile(filepath.Join(staging, madeByMarker), []byte(unitMark+"\n"), 0o644, 0, 0); err != nil {
		return err
	}
	s.rec.addFile(versionDir + "/" + madeByMarker)
	if err := s.saveRecord(); err != nil {
		return err
	}
	// The names in the copy are on the disk before the copy gets its name.
	for i := len(dirs) - 1; i >= 0; i-- {
		if err := a.syncDir(staging + strings.TrimPrefix(dirs[i], versionDir)); err != nil {
			return err
		}
	}
	// A directory of this name is left over from a setup that did not finish.
	dst := a.at(versionDir)
	// An agent whose setup was killed may run from it, so a failure of this
	// one leaves it.
	there := s.agentOnly() && exists(dst)
	if err := os.RemoveAll(dst); err != nil {
		return err
	}
	if err := a.rename(staging, dst); err != nil {
		return err
	}
	if !there {
		s.onFail("the directory "+dst, func(context.Context) error { return os.RemoveAll(dst) })
	}
	return nil
}

// saveData makes the restore point before the data or an installed version
// changes. A copy that is there while the record is not complete is the truth:
// it is restored and not copied anew.
func (s *installer) saveData(ctx context.Context) error {
	a := s.a
	if s.upgrading() {
		if err := s.do(ctx, "stop "+agentUnit+" and "+controllerUnit, func() error { return s.stopUnits(ctx) }); err != nil {
			return err
		}
		if err := s.do(ctx, "not start them at boot until the new version runs", func() error { return s.disableUnits(ctx) }); err != nil {
			return err
		}
		return s.do(ctx, "copy the data, settings, and modules to "+backupDir+" until the new version runs", func() error {
			if err := a.dropPoint(); err != nil { // of a setup that ended well
				return err
			}
			return s.makePoint(true)
		})
	}
	undo := func(ctx context.Context) error {
		if err := s.restoreData(ctx); err != nil {
			return err
		}
		if err := a.unmarkRestore(); err != nil {
			return err
		}
		return a.dropPoint()
	}
	if exists(a.at(backupDir)) {
		s.onFail("the data, whose copy is in "+a.at(backupDir), undo)
		return s.do(ctx, "put back the data from before the setup that did not finish", func() error {
			if err := s.restoreData(ctx); err != nil {
				return err
			}
			return a.unmarkRestore()
		})
	}
	if err := s.do(ctx, "stop "+agentUnit+" and "+controllerUnit, func() error { return s.stopUnits(ctx) }); err != nil {
		return err
	}
	return s.do(ctx, "copy the data to "+backupDir+" until the new version runs", func() error {
		if err := s.makePoint(false); err != nil {
			return err
		}
		s.onFail("the data, whose copy is in "+a.at(backupDir), undo)
		return nil
	})
}

// put writes a file of the install, records it, and keeps what was there.
func (s *installer) put(path string, data []byte, mode os.FileMode, gid int) error {
	p := s.a.at(path)
	before, err := readSmall(p)
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	var st os.FileInfo
	if before != nil {
		if st, err = os.Lstat(p); err != nil {
			return err
		}
	}
	s.rec.addFile(path)
	if err := s.saveRecord(); err != nil {
		return err
	}
	s.onFail("the file "+p, func(context.Context) error {
		if st == nil {
			return os.Remove(p)
		}
		uid, gid, _ := owner(st)
		return s.a.writeFile(p, before, st.Mode().Perm(), uid, gid)
	})
	return s.a.writeFile(p, data, mode, 0, gid)
}

func sumOf(data []byte) string {
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:])
}

func (s *installer) writeSettings(ctx context.Context, ctlGID int) error {
	a := s.a
	if !exists(a.at(tokenPath)) {
		err := s.do(ctx, "create the API token "+tokenPath+", readable by root and the group fps", func() error {
			raw := make([]byte, 32)
			if _, err := rand.Read(raw); err != nil {
				return err
			}
			return s.put(tokenPath, []byte(hex.EncodeToString(raw)+"\n"), 0o640, ctlGID)
		})
		if err != nil {
			return err
		}
	}
	cfg := []byte(controllerConfig(s.port))
	if now, err := readSmall(a.at(configPath)); err == nil && s.keeps(now) && sumOf(now) != sumOf(cfg) {
		a.printf("  keep %s, which was changed after the install, by hand or by fps agent add\n", configPath)
		if s.dry {
			return nil
		}
		// So that uninstall knows the file.
		s.rec.addFile(configPath)
		return s.saveRecord()
	}
	return s.do(ctx, "write "+configPath, func() error {
		s.rec.ConfigSum = sumOf(cfg)
		return s.put(configPath, cfg, 0o644, 0)
	})
}

// keeps reports whether a configuration with this content stays as it is.
func (s *installer) keeps(cfg []byte) bool {
	return s.old == nil || sumOf(cfg) != s.old.ConfigSum
}

var listenLine = regexp.MustCompile(`(?m)^(listen|grpc_listen|enroll_listen):[ \t]*["']?([^"'\s#]*)`)

// checkKeptConfig reads the ports of a configuration that stays, because the
// units and the fps commands must use the same ones. A first setup takes its
// port from it.
func (s *installer) checkKeptConfig() error {
	path := s.a.at(configPath)
	cfg, err := readSmall(path)
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	if !s.keeps(cfg) {
		return nil
	}
	ports := map[string]int{}
	for _, m := range listenLine.FindAllStringSubmatch(string(cfg), -1) {
		host, port, err := net.SplitHostPort(m[2])
		n, errPort := strconv.Atoi(port)
		if err != nil || errPort != nil || !slices.Contains([]string{"127.0.0.1", "localhost", "0.0.0.0", "::", ""}, host) {
			return fmt.Errorf("the kept %s has %s: %q, which the agent and the fps commands cannot reach on 127.0.0.1; correct it or move the file away", path, m[1], m[2])
		}
		ports[m[1]] = n
	}
	first := ports["listen"]
	if first < 1024 || first > 65533 || ports["grpc_listen"] != first+1 || ports["enroll_listen"] != first+2 {
		return fmt.Errorf("the kept %s must have listen, grpc_listen, and enroll_listen on three ports in a row, from 1024 up; correct it or move the file away", path)
	}
	want := s.port
	if s.old != nil {
		want = s.old.Port
	}
	if want != 0 && want != first {
		return fmt.Errorf("the kept %s listens on port %d, and this setup uses port %d; correct the file or move it away, or leave out --port", path, first, want)
	}
	s.port = first
	return nil
}

// writeLinks points the link "current" at the version of this setup, and
// links the command fps.
func (s *installer) writeLinks(ctx context.Context) error {
	a := s.a
	return s.do(ctx, "point "+currentDir+" at version "+s.version+" and link "+linkPath, func() error {
		if err := os.MkdirAll(a.at(filepath.Dir(linkPath)), 0o755); err != nil {
			return err
		}
		for _, l := range [][2]string{{currentDir, s.version}, {linkPath, currentDir + "/fps"}} {
			path, target, p := l[0], l[1], a.at(l[0])
			before, err := os.Readlink(p)
			if err != nil && !errors.Is(err, fs.ErrNotExist) {
				return fmt.Errorf("%s is not the link that setup made: %w", p, err)
			}
			s.rec.addFile(path)
			if err := s.saveRecord(); err != nil {
				return err
			}
			if err := a.replaceLink(target, p); err != nil {
				return err
			}
			s.onFail("the link "+p, func(context.Context) error {
				if before == "" {
					return os.Remove(p)
				}
				return a.replaceLink(before, p)
			})
		}
		return nil
	})
}

func (s *installer) writeLinksAndUnits(ctx context.Context) error {
	a := s.a
	if err := s.writeLinks(ctx); err != nil {
		return err
	}
	// Registered first, so that it runs after the old units are back.
	s.onFail("systemd, which needs: systemctl daemon-reload", func(ctx context.Context) error {
		return s.systemctl(ctx, "daemon-reload")
	})
	err := s.do(ctx, "write the units "+controllerUnit+" and "+agentUnit+" in "+unitDir, func() error {
		if err := os.MkdirAll(a.at(unitDir), 0o755); err != nil {
			return err
		}
		return errors.Join(
			s.put(unitDir+"/"+controllerUnit, []byte(controllerUnitText()), 0o644, 0),
			s.put(unitDir+"/"+agentUnit, []byte(agentUnitText(s.port)), 0o644, 0))
	})
	if err != nil {
		return err
	}
	return s.do(ctx, "run systemctl daemon-reload", func() error { return s.systemctl(ctx, "daemon-reload") })
}

// start brings up the controller, installs the modules, and enrolls and starts
// the agent.
func (s *installer) start(ctx context.Context, versionDir string, ctlUID, ctlGID, agentUID, agentGID int) error {
	a := s.a
	s.onFail("the services, which still run", s.stopUnits)
	err := s.do(ctx, "start "+controllerUnit+" and wait until it answers", func() error {
		// Also for an upgrade: with the controller down, another program may
		// have taken a port.
		if err := s.systemctl(ctx, "stop", controllerUnit); err != nil {
			return err
		}
		for _, p := range []int{s.rec.Port, s.rec.Port + 1, s.rec.Port + 2} {
			if who := s.h.busy(p); who != "" {
				return fmt.Errorf("port %d is in use by %s; stop that program and run sudo ./fps setup again", p, who)
			}
		}
		if err := s.startUnit(ctx, controllerUnit); err != nil {
			return err
		}
		return s.h.waitController(ctx, &s.rec)
	})
	if err != nil {
		return err
	}
	err = s.do(ctx, "copy the certificate authority of the controller to "+caPath, func() error {
		ca, err := readBelow(a.at(ctlData), "pki/ca.crt")
		if err != nil {
			return err
		}
		if !strings.HasPrefix(string(ca), "-----BEGIN CERTIFICATE-----") || strings.Contains(string(ca), "PRIVATE") {
			return errors.New("the file is not a certificate")
		}
		return s.put(caPath, ca, 0o644, 0)
	})
	if err != nil {
		return err
	}
	for _, name := range s.set.modules {
		err := s.do(ctx, "install the module "+name, func() error { return s.installModule(ctx, versionDir, name) })
		if err != nil {
			return err
		}
	}
	s.onFail("the file "+a.at(enrollTokenPath), func(context.Context) error {
		if err := os.Remove(a.at(enrollTokenPath)); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return err
		}
		return nil
	})
	return s.enrollLocal(ctx, ctlUID, ctlGID, agentUID, agentGID)
}

// enrollLocal gives the agent of this computer a new token, starts it, and
// waits until it is online. The controller must run.
func (s *installer) enrollLocal(ctx context.Context, ctlUID, ctlGID, agentUID, agentGID int) error {
	a := s.a
	err := s.do(ctx, "enroll the agent "+localAgentID, func() error {
		// As the user of the controller: the socket is below its data, where
		// it could put a link to the socket of another service.
		token, err := s.h.runAs(ctx, ctlUID, ctlGID, a.at(currentDir+"/"+controllerName), "token",
			"-admin-socket", a.at(ctlData+"/pki/admin.sock"), "-agent-id", localAgentID)
		if err != nil {
			return err
		}
		return a.writeFile(a.at(enrollTokenPath), token, 0o600, agentUID, agentGID)
	})
	if err != nil {
		return err
	}
	return s.do(ctx, "start "+agentUnit+" and wait until the agent is online", func() error {
		if err := s.startUnit(ctx, agentUnit); err != nil {
			return err
		}
		if err := s.h.waitAgent(ctx, &s.rec); err != nil {
			return err
		}
		// The enrollment token is used up.
		if err := os.Remove(a.at(enrollTokenPath)); err != nil && !errors.Is(err, fs.ErrNotExist) {
			return err
		}
		return nil
	})
}

// repairAgent enrolls the agent of this computer again when it is not online,
// for example because its certificate expired while the computer was off for
// longer than the controller renews it (bug #1015). Root asked for it by
// running setup, so it also brings back a revoked agent "local", as an
// upgrade does.
func (s *installer) repairAgent(ctx context.Context) error {
	if s.h.waitAgent(ctx, s.old) == nil {
		return nil
	}
	ctlUID, ctlGID, err := s.ids(ctx, ctlUser)
	if err != nil {
		return err
	}
	agentUID, agentGID, err := s.ids(ctx, agentUser)
	if err != nil {
		return err
	}
	err = s.do(ctx, "start "+controllerUnit+" and wait until it answers", func() error {
		if err := s.systemctl(ctx, "start", controllerUnit); err != nil {
			return err
		}
		return s.h.waitController(ctx, s.old)
	})
	if err != nil {
		return err
	}
	// The API did not answer until now, so this may be the first real look at
	// the agent. A healthy one is not touched.
	if s.h.waitAgent(ctx, s.old) == nil {
		return nil
	}
	// A spent or unused token must not stay, also when this fails.
	defer func() { _ = os.Remove(s.a.at(enrollTokenPath)) }()
	return s.enrollLocal(ctx, ctlUID, ctlGID, agentUID, agentGID)
}

// installModule gives the controller the module and the agent its tree. The
// agent keeps its tree of a version that the controller already had.
func (s *installer) installModule(ctx context.Context, versionDir, name string) error {
	a := s.a
	src := a.at(versionDir + "/" + modulesName + "/" + name)
	archive, err := packModule(src)
	if err != nil {
		return err
	}
	added, err := s.h.upload(ctx, &s.rec, archive)
	if err != nil {
		return err
	}
	return s.putModule(src, name, added)
}

// putModule gives the agent the tree of a module. Without added, a tree that
// is there stays.
func (s *installer) putModule(src, name string, added bool) error {
	a := s.a
	tree := modulesDir + "/" + name
	dst := a.at(tree)
	if !added && exists(dst) {
		same, err := sameModule(src, dst)
		if err == nil && !same {
			a.printf("  keep the module %s as it is: the download has other files under the same version, and they are not installed\n", name)
		}
		return err
	}
	tmp, old := a.at(modulesDir+"/.new-"+name), a.at(modulesDir+"/.old-"+name)
	if err := errors.Join(os.RemoveAll(tmp), os.RemoveAll(old), os.Mkdir(tmp, 0o755), os.Chmod(tmp, 0o755)); err != nil {
		return err
	}
	defer func() { _ = os.RemoveAll(tmp) }()
	dirs, files := []string{tree}, []string{}
	err := walkModule(src, func(rel string, dir bool, data []byte) error {
		p := filepath.Join(tmp, filepath.FromSlash(rel))
		if dir {
			dirs = append(dirs, tree+"/"+rel)
			return errors.Join(os.Mkdir(p, 0o755), os.Chmod(p, 0o755))
		}
		files = append(files, tree+"/"+rel)
		return a.writeFile(p, data, 0o644, 0, 0)
	})
	if err != nil {
		return err
	}
	for _, d := range dirs {
		s.rec.addDir(d)
	}
	for _, f := range files {
		s.rec.addFile(f)
	}
	if err := s.saveRecord(); err != nil {
		return err
	}
	had := exists(dst)
	if had {
		if err := a.rename(dst, old); err != nil {
			return err
		}
	}
	s.onFail("the module directory "+dst, func(context.Context) error {
		if err := os.RemoveAll(dst); err != nil || !had {
			return err
		}
		return a.rename(old, dst)
	})
	return a.rename(tmp, dst)
}

func (s *installer) addOperators(ctx context.Context, operators []string) error {
	for _, u := range operators {
		if !s.dry {
			members, err := s.a.groupMembers(ctx, ctlUser)
			if err != nil {
				return err
			}
			if slices.Contains(members, u) {
				continue
			}
		}
		err := s.do(ctx, "add the user "+u+" to the group "+ctlUser+", who can then read the API token", func() error {
			if !slices.Contains(s.rec.Operators, u) {
				s.rec.Operators = append(s.rec.Operators, u)
				if err := s.saveRecord(); err != nil {
					return err
				}
			}
			if _, err := s.h.run(ctx, "usermod", "-a", "-G", ctlUser, u); err != nil {
				return err
			}
			s.onFailAlso("the user "+u+" in the group "+ctlUser, func(ctx context.Context) error {
				_, err := s.h.run(ctx, "gpasswd", "-d", u, ctlUser)
				return err
			})
			return nil
		})
		if err != nil {
			return err
		}
	}
	return nil
}

// finish removes the version before and the copy of the data, and marks the
// record complete.
func (s *installer) finish(ctx context.Context, versionDir string) error {
	a := s.a
	err := s.do(ctx, "mark the install as complete", func() error {
		s.rec.Version, s.rec.Sums, s.rec.Complete = s.version, s.set.id, true
		return s.saveRecord()
	})
	if err != nil {
		return err
	}
	units, what := []string{controllerUnit, agentUnit}, "start both services at every boot"
	if s.agentOnly() {
		units, what = []string{agentUnit}, "start the agent at every boot"
	}
	err = s.do(ctx, what, func() error {
		if !s.upgrading() {
			s.onFail("the units, which still start at boot", func(ctx context.Context) error {
				return s.systemctl(ctx, append([]string{"disable"}, units...)...)
			})
		}
		return s.systemctl(ctx, append([]string{"enable"}, units...)...)
	})
	if err != nil || s.dry {
		return err
	}
	// Nothing below can fail the setup: the new version runs.
	s.undo = nil
	// The version in the note is that of the data of a controller, which an
	// agent install has none of.
	if acc, err := a.readAccounts(); err == nil && acc != nil && !s.agentOnly() {
		acc.Version = s.version
		data, err := json.Marshal(acc)
		if err == nil {
			err = a.writeFile(a.at(accountsPath), data, 0o644, 0, 0)
		}
		if err != nil {
			a.eprintf("fps: could not note the version in %s: %v\n", accountsPath, err)
		}
	}
	ofOther := func(p string) bool {
		rest, ok := strings.CutPrefix(p, optDir+"/")
		top, _, _ := strings.Cut(rest, "/")
		return ok && top != "modules" && top != "current" && p != versionDir && !strings.HasPrefix(p, versionDir+"/")
	}
	gone := map[string]bool{}
	for _, f := range s.rec.Files {
		if ofOther(f) {
			if err := a.removePath(f); err != nil {
				a.eprintf("fps: left %s of the version before: %v\n", f, err)
				continue
			}
		}
		if !exists(a.at(f)) {
			gone[f] = true
		}
	}
	for _, d := range deepestFirst(s.rec.Dirs) {
		if ofOther(d) {
			_ = a.removePath(d)
		}
		if !exists(a.at(d)) {
			gone[d] = true
		}
	}
	isGone := func(p string) bool { return gone[p] }
	s.rec.Files, s.rec.Dirs = slices.DeleteFunc(s.rec.Files, isGone), slices.DeleteFunc(s.rec.Dirs, isGone)
	// An agent install makes no restore point. One that is there holds the
	// data of an earlier controller, and stays.
	if !s.agentOnly() {
		if err := errors.Join(a.removeIfThere(previousPath), a.dropPoint()); err != nil {
			a.eprintf("fps: could not tidy up: %v\n", err)
		}
	}
	left, _ := filepath.Glob(a.at(modulesDir + "/.old-*"))
	for _, p := range left {
		if err := os.RemoveAll(p); err != nil {
			a.eprintf("fps: left %s: %v\n", p, err)
		}
	}
	if err := s.saveRecord(); err != nil {
		a.eprintf("fps: the record lists files of the version before: %v\n", err)
	}
	return nil
}

// printAccess says who can read the token.
func (s *installer) printAccess(ctx context.Context) {
	members, err := s.a.groupMembers(ctx, ctlUser)
	if err != nil {
		s.a.eprintf("fps: cannot list the group %s: %v\n", ctlUser, err)
		return
	}
	members = slices.DeleteFunc(members, func(m string) bool { return m == ctlUser })
	who := "root only; add a user with: sudo " + linkPath + " setup --operator NAME"
	if len(members) > 0 {
		who = "root and " + strings.Join(members, ", ") + " (who must log out and in again after being added)"
	}
	s.a.printf("The API token is in %s. It can be read by: %s\n", tokenPath, who)
}

// printKept names what restores replaced, which nothing else deletes.
func (s *installer) printKept() {
	if kept := s.a.keptAsides(); kept != "" && !s.dry {
		s.a.printf("Data that a restore replaced is kept, delete it when you do not need it: %s\n", kept)
	}
}

func (s *installer) printDone(ctx context.Context) {
	a := s.a
	a.printf(`
FixingPointSystem %s is installed and running, and it starts with the computer.

  Web UI:         %s/
  From elsewhere: ssh -L %d:127.0.0.1:%d <user>@<this computer>, then open the same address
  Password:       sudo /usr/local/bin/fps token
  First test:     sudo /usr/local/bin/fps demo
  Services:       systemctl status %s %s
  Logs:           journalctl -u %s -u %s
  Remove:         sudo /usr/local/bin/fps uninstall    (add --purge to delete the data too)

`, s.version, s.rec.url(), s.port, s.port, controllerUnit, agentUnit, controllerUnit, agentUnit)
	s.printAccess(ctx)
	if s.reused {
		a.printf("This install uses the data of an earlier one. Whoever had access then and is not named above must be added again: sudo %s setup --operator NAME\n", linkPath)
	}
}
