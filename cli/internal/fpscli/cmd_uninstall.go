// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// fps uninstall removes what the record of setup lists, and keeps the data
// unless --purge asks for it. It never removes a path outside the install and
// never goes through a link.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"maps"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"syscall"
)

// ownPath reports whether p is a path that setup can have written.
func ownPath(p string) bool {
	if filepath.Clean(p) != p {
		return false
	}
	switch p {
	case optDir, etcDir, linkPath, unitDir + "/" + controllerUnit, unitDir + "/" + agentUnit:
		return true
	}
	return strings.HasPrefix(p, optDir+"/") || strings.HasPrefix(p, etcDir+"/")
}

// removePath removes one file, link, or empty directory of the install. A link
// is removed itself. A path below a link is refused.
func (a *app) removePath(p string) error {
	if !ownPath(p) {
		return fmt.Errorf("%s is not a path of the install", p)
	}
	for dir := filepath.Dir(p); dir != filepath.Dir(dir); dir = filepath.Dir(dir) {
		fi, err := os.Lstat(a.at(dir))
		if errors.Is(err, fs.ErrNotExist) {
			return nil
		}
		if err != nil {
			return err
		}
		if !fi.IsDir() {
			return fmt.Errorf("%s is below %s, which is not a directory but was one at setup", p, dir)
		}
	}
	err := os.Remove(a.at(p))
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	return err
}

// deepestFirst orders directories so that each comes before its parent.
func deepestFirst(dirs []string) []string {
	out := slices.Clone(dirs)
	slices.SortFunc(out, func(a, b string) int { return len(b) - len(a) })
	return out
}

// uninstaller is one fps uninstall.
type uninstaller struct {
	a    *app
	dry  bool
	left []string
	// kept says what stays of an agent install.
	kept string
}

func (u *uninstaller) do(what string, fn func() error) {
	if u.dry {
		u.a.printf("would %s\n", what)
		return
	}
	u.a.printf("  %s\n", what)
	if err := fn(); err != nil {
		u.left = append(u.left, fmt.Sprintf("could not %s: %v", what, err))
	}
}

func (a *app) uninstallCmd(ctx context.Context, args []string) error {
	fl := a.newFlagSet("fps uninstall")
	dry := fl.Bool("dry-run", false, "print every step and change nothing")
	purge := fl.Bool("purge", false, "also delete the data: tests, runs, reports, captures, and certificates")
	pos, err := parse(fl, args)
	if err != nil {
		return err
	}
	if err := wantArgs("uninstall", pos); err != nil {
		return err
	}
	if !*dry && a.env.Geteuid() != 0 {
		return errors.New("fps uninstall needs root: run sudo /usr/local/bin/fps uninstall. An install of ./fps up stops with ./fps down")
	}
	if !*dry {
		lock, err := os.OpenFile(a.at(lockPath), os.O_CREATE|os.O_RDWR, 0o600) //nolint:gosec // G304: a fixed path
		if err != nil {
			return err
		}
		defer func() { _ = lock.Close() }()
		if err := lockFile(lock); err != nil {
			return errors.New("another fps setup or fps uninstall is at work, try again when it ends")
		}
	}
	defer keepOnAfterBrokenPipe()()
	rec, damaged := a.readRecord()
	// Without a record that can be read, what setup wrote is known only by the
	// fixed names.
	blind := damaged != nil || (rec == nil && (a.ourUnit(controllerUnit) || a.ourUnit(agentUnit)))
	acc, err := a.readAccounts()
	damagedNote := err != nil
	if damagedNote {
		// The note is there, so setup made the data, but not which users.
		a.printf("The note of setup about the accounts cannot be read (%v), so no user and no group is removed.\n", err)
		acc = &accounts{}
	}
	u := &uninstaller{a: a, dry: *dry}
	if damagedNote && !*purge {
		u.do("write the note of setup anew, without users", func() error {
			if rec != nil && rec.Complete {
				acc.Version = rec.Version
			}
			data, err := json.Marshal(acc)
			if err != nil {
				return err
			}
			return a.writeFile(a.at(accountsPath), data, 0o644, 0, 0)
		})
	}
	kept := ""
	agentOnly := rec != nil && rec.Role == roleAgent
	// Without a record, only the unit says that this is a second computer.
	blindAgent := ""
	if blind {
		blindAgent = a.agentOfUnit()
	}
	switch {
	case blind:
		why := "is gone"
		if damaged != nil {
			why = "cannot be read (" + damaged.Error() + ")"
		}
		a.printf("The record of the install, %s, %s. Removing by the fixed names of what setup writes: both services, the units, the programs, the token, and the certificate. A changed %s stays without --purge, and so do modules of your own. The data stays without --purge.\n",
			a.at(recordPath), why, configPath)
		if err := u.stop(ctx, true, agentUnit, controllerUnit); err != nil {
			return err
		}
		u.removeConfigCopy()
		u.removeBlind(ctx, acc, *purge)
	case rec == nil && acc == nil:
		a.printf("There is no permanent install here, so there is nothing to remove.\nAn install of ./fps up stops with ./fps down.\n")
		return nil
	case rec == nil && !*purge:
		a.printf("FixingPointSystem is not installed. Its data is still in %s and %s; delete it with: sudo ./fps uninstall --purge\n", ctlData, agentData)
		return nil
	case agentOnly:
		if err := u.removeAgent(ctx, rec, acc, *purge); err != nil {
			return err
		}
	case rec != nil:
		if err := u.stop(ctx, true, agentUnit, controllerUnit); err != nil {
			return err
		}
		// After a complete setup a copy of the data is of no more use, and
		// the version of the data is noted for a later setup.
		if rec.Complete {
			u.do("note the version of the data", func() error {
				if err := errors.Join(a.removeIfThere(previousPath), a.dropPoint()); err != nil || acc == nil {
					return err
				}
				acc.Version = rec.Version
				data, err := json.Marshal(acc)
				if err != nil {
					return err
				}
				return a.writeFile(a.at(accountsPath), data, 0o644, 0, 0)
			})
		}
		u.removeConfigCopy()
		if u.removeInstall(ctx, rec, *purge) {
			kept = "Your changed " + configPath + " is kept too.\n"
		}
		if !rec.Complete {
			u.do("forget the version before the unfinished setup", func() error { return a.removeIfThere(previousPath) })
		}
		if !rec.Complete && !*purge && exists(a.at(backupDir)) {
			kept += "A setup did not finish. The data from before it, of version " + a.dataVersion(acc) + ", is in " + a.at(backupDir) + ": keep it, the next sudo ./fps setup restores it.\n"
		}
	}
	if asides := a.asides(); len(asides) > 0 && !*purge {
		kept += "Data that a restore replaced is kept too, in " + strings.Join(asides, ", ") + "; --purge deletes it.\n"
	}
	if *purge {
		if rec == nil && !blind {
			// Nothing is deleted below a service that runs.
			if err := u.stop(ctx, false, agentUnit, controllerUnit); err != nil {
				return err
			}
		}
		for _, dir := range a.asides() {
			u.do("delete "+dir+", the data that a restore replaced", func() error { return os.RemoveAll(dir) })
		}
		u.purge(ctx, acc)
		// A configuration that an earlier uninstall kept.
		if rec == nil && exists(a.at(configPath)) {
			u.do("remove "+configPath, func() error {
				if err := a.removePath(configPath); err != nil || !emptyOrAbsent(a.at(etcDir)) {
					return err
				}
				return a.removePath(etcDir)
			})
		}
	}
	if (rec != nil || blind) && len(u.left) == 0 {
		// The record goes last, so that a second try still knows what to do.
		u.do("remove the record "+recordPath, func() error {
			if err := a.removePath(recordPath); err != nil {
				return err
			}
			if emptyOrAbsent(a.at(etcDir)) {
				return a.removePath(etcDir)
			}
			return nil
		})
	}
	if *purge && len(u.left) == 0 {
		defer a.printPersonal(ctx)
	}
	if blindAgent != "" && len(u.left) == 0 {
		defer a.printRemoveOnA(blindAgent)
	}
	switch {
	case len(u.left) > 0:
		return fmt.Errorf("this is left over:\n  %s\nRepair the cause and run the command again", strings.Join(u.left, "\n  "))
	case u.dry:
		a.printf("\nThis was a dry run: nothing was changed.\n")
		if agentOnly {
			a.printRemoveOnA(rec.AgentID)
		}
	case agentOnly:
		if *purge {
			a.printf("FixingPointSystem is removed, with its data.\n")
		} else {
			a.printf("The agent is removed, with its key and certificate.\n%s", u.kept)
		}
		a.printRemoveOnA(rec.AgentID)
	case *purge:
		a.printf("FixingPointSystem is removed, with its data.\n")
	default:
		a.printf("FixingPointSystem is removed. The data is kept in %s and %s, with the users %s and %s that own it.\nDelete them with: sudo ./fps uninstall --purge (from the unpacked download)\n",
			ctlData, agentData, ctlUser, agentUser)
		a.printf("%s", kept)
		if rec != nil && len(rec.Operators) > 0 {
			again := ""
			for _, op := range rec.Operators {
				again += " --operator " + shellWord(op)
			}
			a.printf("%s can no longer use it. To set up again with them: sudo ./fps setup%s (from the unpacked download)\n",
				strings.Join(rec.Operators, ", "), again)
		}
	}
	return nil
}

// printPersonal names the data of the person who ran uninstall, which it never
// deletes: that of a trial with fps up, and the list of uploads.
func (a *app) printPersonal(ctx context.Context) {
	uid := a.env.Geteuid()
	if v, err := strconv.Atoi(a.env.Getenv("SUDO_UID")); err == nil && v > 0 {
		uid = v
	}
	line, err := a.host().run(ctx, "getent", "passwd", strconv.Itoa(uid))
	if err != nil {
		return
	}
	f := strings.Split(strings.TrimSpace(string(line)), ":")
	if len(f) < 7 || !filepath.IsAbs(f[5]) {
		return
	}
	var there, words []string
	for _, d := range []struct{ name, what string }{
		{"fixingpoint", "a trial with ./fps up, with its token and keys"},
		{"fps", "the list of uploaded tests"},
	} {
		p := filepath.Join(f[5], ".local", "state", d.name)
		if exists(a.at(p)) {
			there = append(there, "  "+p+"  ("+d.what+")\n")
			words = append(words, shellWord(p))
		}
	}
	if len(there) > 0 {
		a.printf("\nNot deleted, because it belongs to %s:\n%sIf you do not need it, stop a trial with ./fps down, then: rm -r %s\n",
			f[0], strings.Join(there, ""), strings.Join(words, " "))
	}
}

// stop ends both services. Nothing is removed while they run. A unit file is
// stopped when it is ours; with the record or without the file, the name is
// enough.
func (u *uninstaller) stop(ctx context.Context, installed bool, units ...string) error {
	a := u.a
	for _, unit := range units {
		there := exists(a.at(unitDir + "/" + unit))
		if there && !installed && !a.ourUnit(unit) {
			continue // for example of the VM image
		}
		u.do("stop "+unit+" and do not start it at boot", func() error {
			_, err := a.host().run(ctx, "systemctl", "disable", "--now", unit)
			if err == nil || there {
				return err
			}
			// systemd may know a service whose file is gone, or none at all.
			_, _ = a.host().run(ctx, "systemctl", "stop", unit)
			if _, err := a.host().run(ctx, "systemctl", "is-active", "--quiet", unit); err == nil {
				return errors.New("it still runs")
			}
			return nil
		})
	}
	if len(u.left) > 0 {
		return fmt.Errorf("a service does not stop, so nothing was removed:\n  %s", strings.Join(u.left, "\n  "))
	}
	return nil
}

// removeConfigCopy removes the copy that fps agent add made. It is not in the
// record, so that removing it by hand does not make setup call the install
// broken.
func (u *uninstaller) removeConfigCopy() {
	if exists(u.a.at(configBefore)) {
		u.do("remove "+configBefore, func() error { return u.a.removePath(configBefore) })
	}
}

// removeBlind removes the install without its record, by the fixed names.
func (u *uninstaller) removeBlind(ctx context.Context, acc *accounts, purge bool) {
	a := u.a
	current, _ := os.Readlink(a.at(currentDir))
	// The version of the data, for a later setup.
	if acc != nil && !exists(a.at(backupDir)) && !emptyOrAbsent(a.at(ctlData)) && versionPattern.MatchString(current) {
		u.do("note the version of the data", func() error {
			acc.Version = current
			data, err := json.Marshal(acc)
			if err != nil {
				return err
			}
			return a.writeFile(a.at(accountsPath), data, 0o644, 0, 0)
		})
	}
	files := []string{tokenPath, caPath}
	for _, unit := range []string{agentUnit, controllerUnit} {
		if a.ourUnit(unit) {
			files = append(files, unitDir+"/"+unit)
		}
	}
	if target, err := os.Readlink(a.at(linkPath)); err == nil && strings.HasPrefix(target, optDir+"/") {
		files = append(files, linkPath)
	}
	if purge {
		files = append(files, configPath)
	}
	files = append(files, currentDir)
	for _, f := range files {
		if _, err := os.Lstat(a.at(f)); err == nil {
			u.do("remove "+f, func() error { return a.removePath(f) })
		}
	}
	u.leftovers()
	// The directories of the versions. Setup checked that only root can write
	// to the parent.
	entries, err := os.ReadDir(a.at(optDir))
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		u.left = append(u.left, err.Error())
	}
	for _, e := range entries {
		dir := optDir + "/" + e.Name()
		switch {
		case e.Name() == modulesName || e.Name() == filepath.Base(currentDir):
		case e.IsDir() && exists(a.at(dir+"/"+madeByMarker)):
			u.do("remove "+dir, func() error { return os.RemoveAll(a.at(dir)) })
		default:
			a.printf("  keep %s, which setup did not make\n", dir)
		}
	}
	for _, d := range []string{modulesDir, optDir} {
		if exists(a.at(d)) {
			u.do("remove the directory "+d+" if it is empty", func() error {
				if err := a.removePath(d); err != nil && !errors.Is(err, syscall.ENOTEMPTY) {
					return err
				}
				return nil
			})
		}
	}
	u.do("forget an unfinished upgrade", func() error { return a.removeIfThere(previousPath) })
	u.do("run systemctl daemon-reload", func() error {
		_, err := a.host().run(ctx, "systemctl", "daemon-reload")
		return err
	})
}

func (u *uninstaller) removeInstall(ctx context.Context, rec *record, purge bool) (keptConfig bool) {
	a := u.a
	u.sayFiles(rec.Files)
	for _, f := range rec.Files {
		if f == configPath && !purge {
			if now, err := readSmall(a.at(f)); err == nil && sumOf(now) != rec.ConfigSum {
				keptConfig = true
				a.printf("  keep %s, which was changed after the install, by hand or by fps agent add\n", f)
				continue
			}
		}
		if u.dry || fileGroup(f) == "" {
			u.do("remove "+f, func() error { return a.removePath(f) })
		} else if err := a.removePath(f); err != nil {
			u.left = append(u.left, fmt.Sprintf("could not remove %s: %v", f, err))
		}
	}
	u.leftovers()
	for _, d := range deepestFirst(rec.Dirs) {
		if d == etcDir {
			continue // it goes with the record
		}
		if u.dry {
			u.do("remove the directory "+d+" if it is empty", nil)
			continue
		}
		err := a.removePath(d)
		switch {
		case errors.Is(err, syscall.ENOTEMPTY):
			// Somebody added files, for example a module of their own.
			a.printf("  keep %s, which holds files that setup did not write%s\n", d, a.names(d))
		case err != nil:
			u.left = append(u.left, fmt.Sprintf("could not remove %s: %v", d, err))
		}
	}
	for _, op := range rec.Operators {
		u.do("remove the user "+op+" from the group "+ctlUser, func() error {
			members, err := a.groupMembers(ctx, ctlUser)
			if errors.Is(err, errNoEntry) || (err == nil && !slices.Contains(members, op)) {
				return nil
			}
			if err != nil {
				return err
			}
			_, err = a.host().run(ctx, "gpasswd", "-d", op, ctlUser)
			return err
		})
	}
	u.do("run systemctl daemon-reload", func() error {
		_, err := a.host().run(ctx, "systemctl", "daemon-reload")
		return err
	})
	return keptConfig
}

// fileGroup is the directory under which a real run counts a file, instead of
// naming it: the version or the modules below /opt. It is "" for the few other
// files.
func fileGroup(f string) string {
	rest, ok := strings.CutPrefix(f, optDir+"/")
	top, _, below := strings.Cut(rest, "/")
	if !ok || !below {
		return ""
	}
	return optDir + "/" + top
}

// sayFiles says how many files a real run removes from each directory. A dry
// run names each one.
func (u *uninstaller) sayFiles(files []string) {
	if u.dry {
		return
	}
	count := map[string]int{}
	for _, f := range files {
		if g := fileGroup(f); g != "" {
			count[g]++
		}
	}
	for _, g := range slices.Sorted(maps.Keys(count)) {
		u.a.printf("  remove %d files below %s\n", count[g], g)
	}
}

// names lists what a directory that is kept still holds, so that the person
// knows which module of their own stays. It is empty when it cannot be read.
func (a *app) names(dir string) string {
	entries, err := os.ReadDir(a.at(dir))
	if err != nil || len(entries) == 0 {
		return ""
	}
	names := make([]string, len(entries))
	for i, e := range entries {
		// A name with a control character is quoted: it goes to a terminal.
		names[i] = e.Name()
		if q := strconv.Quote(e.Name()); q != `"`+e.Name()+`"` {
			names[i] = q
		}
	}
	return ": " + strings.Join(names, ", ")
}

// leftovers removes the temporary names that a setup that was killed leaves.
func (u *uninstaller) leftovers() {
	for _, p := range u.a.leftovers() {
		u.do("remove "+p+", which an unfinished setup left", func() error { return os.RemoveAll(p) })
	}
}

// purge deletes the data and the users that setup made.
func (u *uninstaller) purge(ctx context.Context, acc *accounts) {
	a := u.a
	if acc == nil {
		// Without the note of setup, the data may be somebody else's.
		for _, dir := range []string{ctlData, agentData} {
			if exists(a.at(dir)) {
				u.left = append(u.left, dir+" was not deleted, because "+accountsPath+" is gone; delete it by hand if it is yours")
			}
		}
		return
	}
	for _, dir := range []string{ctlData, agentData} {
		if !exists(a.at(dir)) {
			continue
		}
		u.do("delete the data in "+dir, func() error {
			fi, err := os.Lstat(a.at(dir))
			if err != nil {
				return err
			}
			if !fi.IsDir() {
				return errors.New("it is a link or a file and no longer the directory that setup made; delete it by hand")
			}
			return os.RemoveAll(a.at(dir))
		})
	}
	for _, name := range acc.Users {
		if name != ctlUser && name != agentUser {
			continue
		}
		u.do("remove the user and group "+name, func() error { return a.removeUser(ctx, name) })
	}
	if len(u.left) == 0 {
		u.do("delete "+setupData, func() error { return os.RemoveAll(a.at(setupData)) })
	}
}
