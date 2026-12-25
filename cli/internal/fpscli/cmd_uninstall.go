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
	"os"
	"path/filepath"
	"slices"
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
		return errors.New("fps uninstall needs root: run sudo fps uninstall. An install of ./fps up stops with ./fps down")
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
	rec, err := a.readRecord()
	if err != nil {
		return err
	}
	acc, err := a.readAccounts()
	if err != nil {
		return err
	}
	u := &uninstaller{a: a, dry: *dry}
	kept := ""
	switch {
	case rec == nil && acc == nil:
		a.printf("There is no permanent install here, so there is nothing to remove.\nAn install of ./fps up stops with ./fps down.\n")
		return nil
	case rec == nil && !*purge:
		a.printf("FixingPointSystem is not installed. Its data is still in %s and %s; delete it with: sudo ./fps uninstall --purge\n", ctlData, agentData)
		return nil
	case rec != nil:
		if err := u.stop(ctx); err != nil {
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
		if u.removeInstall(ctx, rec, *purge) {
			kept = "Your changed " + configPath + " is kept too.\n"
		}
		if !rec.Complete {
			u.do("forget the version before the unfinished setup", func() error { return a.removeIfThere(previousPath) })
		}
		if !rec.Complete && !*purge && exists(a.at(backupDir)) {
			kept += "A setup did not finish. The data from before it is in " + a.at(backupDir) + ": keep it, the next sudo ./fps setup restores it.\n"
		}
	}
	if *purge {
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
	if rec != nil && len(u.left) == 0 {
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
	switch {
	case len(u.left) > 0:
		return fmt.Errorf("this is left over:\n  %s\nRepair the cause and run the command again", strings.Join(u.left, "\n  "))
	case u.dry:
		a.printf("\nThis was a dry run: nothing was changed.\n")
	case *purge:
		a.printf("FixingPointSystem is removed, with its data.\n")
	default:
		a.printf("FixingPointSystem is removed. The data is kept in %s and %s, with the users %s and %s that own it.\nDelete them with: sudo ./fps uninstall --purge (from the unpacked download)\n",
			ctlData, agentData, ctlUser, agentUser)
		a.printf("%s", kept)
	}
	return nil
}

// stop ends both services. Nothing is removed while they run.
func (u *uninstaller) stop(ctx context.Context) error {
	for _, unit := range []string{agentUnit, controllerUnit} {
		if !exists(u.a.at(unitDir + "/" + unit)) {
			continue
		}
		u.do("stop "+unit+" and do not start it at boot", func() error {
			_, err := u.a.host().run(ctx, "systemctl", "disable", "--now", unit)
			return err
		})
	}
	if len(u.left) > 0 {
		return fmt.Errorf("a service does not stop, so nothing was removed:\n  %s", strings.Join(u.left, "\n  "))
	}
	return nil
}

func (u *uninstaller) removeInstall(ctx context.Context, rec *record, purge bool) (keptConfig bool) {
	a := u.a
	for _, f := range rec.Files {
		if f == configPath && !purge {
			if now, err := readSmall(a.at(f)); err == nil && sumOf(now) != rec.ConfigSum {
				keptConfig = true
				a.printf("  keep %s, which was changed by hand\n", f)
				continue
			}
		}
		u.do("remove "+f, func() error { return a.removePath(f) })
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
			a.printf("  keep %s, which holds files that setup did not write\n", d)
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

// leftovers removes the temporary names that a setup that was killed leaves.
func (u *uninstaller) leftovers() {
	a := u.a
	for _, pattern := range []string{optDir + "/*.new", modulesDir + "/.new-*", modulesDir + "/.old-*"} {
		found, _ := filepath.Glob(a.at(pattern))
		for _, p := range found {
			u.do("remove "+p+", which an unfinished setup left", func() error { return os.RemoveAll(p) })
		}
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
