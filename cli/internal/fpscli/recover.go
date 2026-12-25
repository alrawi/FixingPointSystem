// SPDX-License-Identifier: GPL-3.0-only

//nolint:gosec // G301, G302: modules are for every user to read; the copy of the data is root only.
package fpscli

// The way back of an upgrade, and of a setup that was killed. Before a setup
// changes data or an installed version, it puts a restore point on the disk:
//
//	/var/lib/fps-setup/previous.json  the last complete record (upgrade only)
//	/var/lib/fps-setup/backup/data    the data of the controller
//	/var/lib/fps-setup/backup/version the version that wrote that data
//	/var/lib/fps-setup/backup/record.json the record that the copy was made from (upgrade only)
//	/var/lib/fps-setup/backup/files   the settings and units (upgrade only)
//	/var/lib/fps-setup/backup/modules the modules of the agent (upgrade only)
//
// While the record is absent or not complete, the copy of the data is the
// truth: it is restored before anything else, and only a complete setup, or a
// complete way back, removes it. A kill at any point leaves it in place.

import (
	"bytes"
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

const (
	previousPath = setupData + "/previous.json"
	pointData    = backupDir + "/data"
	pointFiles   = backupDir + "/files"
	pointModules = backupDir + "/modules"
	pointRecord  = backupDir + "/record.json"
	pointVersion = backupDir + "/version"
)

// dataVersion is the version that wrote the data: that of the copy when there
// is one, else the one that was noted. It is empty when nobody knows.
func (a *app) dataVersion(acc *accounts) string {
	if data, err := readSmall(a.at(pointVersion)); err == nil {
		return strings.TrimSpace(string(data))
	}
	if acc != nil {
		return acc.Version
	}
	return ""
}

// foreignPoint refuses to restore a copy over an install that it was not made
// from, whose data it may not be.
func (a *app) foreignPoint(prev []byte) error {
	made, err := readSmall(a.at(pointRecord))
	if err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	if err == nil && bytes.Equal(made, prev) {
		return nil
	}
	version := a.dataVersion(nil)
	if version == "" {
		version = "unknown"
	}
	return &foreignPointError{fmt.Sprintf("the copy in %s is not of the install that an upgrade left: it holds the data of version %s. So nothing was changed. Keep the copy; its data is in %s",
		a.at(backupDir), version, a.at(pointData))}
}

type foreignPointError struct{ msg string }

func (e *foreignPointError) Error() string { return e.msg }

// restored lists the files outside the version directory that an upgrade
// changes.
var restored = []string{configPath, caPath, unitDir + "/" + controllerUnit, unitDir + "/" + agentUnit}

// readPrevious returns the record of the last complete install, when an
// upgrade from it did not end.
func (a *app) readPrevious() (*record, []byte, error) {
	data, err := os.ReadFile(a.at(previousPath))
	if errors.Is(err, fs.ErrNotExist) {
		return nil, nil, nil
	}
	if err != nil {
		return nil, nil, err
	}
	var r record
	if err := json.Unmarshal(data, &r); err != nil || !r.Complete {
		return nil, nil, fmt.Errorf("the file %s is damaged; the copy of the data is in %s", a.at(previousPath), a.at(backupDir))
	}
	return &r, data, nil
}

func (s *installer) disableUnits(ctx context.Context) error {
	for _, u := range []string{controllerUnit, agentUnit} {
		if exists(s.a.at(unitDir + "/" + u)) {
			if err := s.systemctl(ctx, "disable", u); err != nil {
				return err
			}
		}
	}
	return nil
}

// makePoint copies the data of the controller, and for an upgrade also the
// settings, units, and modules. The copy gets its name only when it is whole.
func (s *installer) makePoint(whole bool) error {
	a := s.a
	part := a.at(backupDir + ".part")
	mkdir := func(dirs ...string) error {
		for _, d := range dirs {
			if err := os.Mkdir(filepath.Join(part, d), 0o700); err != nil {
				return err
			}
		}
		return nil
	}
	if err := errors.Join(os.RemoveAll(part), os.Mkdir(part, 0o700), mkdir("data")); err != nil {
		return err
	}
	// Gone after the rename; else no half copy stays.
	defer func() { _ = os.RemoveAll(part) }()
	if err := a.copyData(a.at(ctlData), filepath.Join(part, "data"), "captures"); err != nil {
		return err
	}
	version := ""
	if whole {
		version = s.old.Version
		if err := a.writeFile(filepath.Join(part, "record.json"), s.oldData, 0o600, 0, 0); err != nil {
			return err
		}
	} else {
		acc, err := a.readAccounts()
		if err != nil {
			return err
		}
		version = a.dataVersion(acc)
	}
	if err := a.writeFile(filepath.Join(part, "version"), []byte(version+"\n"), 0o600, 0, 0); err != nil {
		return err
	}
	if whole {
		if err := mkdir("files", "modules"); err != nil {
			return err
		}
		for _, f := range restored {
			data, err := readSmall(a.at(f))
			if errors.Is(err, fs.ErrNotExist) {
				continue
			}
			if err == nil {
				err = a.writeFile(filepath.Join(part, "files", filepath.Base(f)), data, 0o600, 0, 0)
			}
			if err != nil {
				return err
			}
		}
		if exists(a.at(modulesDir)) {
			if err := a.copyData(a.at(modulesDir), filepath.Join(part, "modules")); err != nil {
				return err
			}
		}
	}
	if err := a.syncDir(part); err != nil {
		return err
	}
	return a.rename(part, a.at(backupDir))
}

// dropPoint removes the restore point. The name goes first and in one step, so
// that a kill never leaves half a copy that looks whole.
func (a *app) dropPoint() error {
	done := a.at(backupDir + ".done")
	if err := os.RemoveAll(done); err != nil {
		return err
	}
	if err := a.rename(a.at(backupDir), done); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	return os.RemoveAll(done)
}

// checkPoint fails when the restore point lacks a part, before anything that
// it is to replace is touched.
func (a *app) checkPoint(whole bool) error {
	parts := []string{pointData}
	if whole {
		parts = append(parts, pointFiles, pointModules)
	}
	for _, p := range parts {
		f, err := openDir(a.at(p))
		if err != nil {
			return fmt.Errorf("the copy in %s is not whole, so nothing was restored from it: %w", a.at(backupDir), err)
		}
		if err := f.Close(); err != nil {
			return err
		}
	}
	return nil
}

// asideData matches the directories that hold what restores replaced.
const asideData = setupData + "/replaced-*"

func (a *app) asides() []string {
	found, _ := filepath.Glob(a.at(asideData))
	return found
}

// moveAside moves the data of the controller, without the captures, into a new
// directory beside the copy, which only root can read. It returns the directory,
// or "" when there was nothing to move. The directory of the data stays, as it
// may be a mount point.
func (a *app) moveAside() (string, error) {
	from, err := openDir(a.at(ctlData))
	if errors.Is(err, fs.ErrNotExist) {
		return "", nil
	}
	if err != nil {
		return "", err
	}
	defer func() { _ = from.Close() }()
	names, err := from.Readdirnames(-1)
	if err != nil {
		return "", err
	}
	names = slices.DeleteFunc(names, func(n string) bool { return n == "captures" })
	if len(names) == 0 {
		return "", nil
	}
	base := a.at(setupData + "/replaced-" + a.env.Now().UTC().Format("20060102T150405Z"))
	aside := base
	for n := 2; ; n++ {
		if err = os.Mkdir(aside, 0o700); !errors.Is(err, fs.ErrExist) {
			break
		}
		aside = fmt.Sprintf("%s-%d", base, n)
	}
	if err := errors.Join(err, a.syncDir(filepath.Dir(aside))); err != nil {
		return "", err
	}
	to, err := openDir(aside)
	if err != nil {
		return "", err
	}
	defer func() { _ = to.Close() }()
	for _, name := range names {
		old := filepath.Join(a.at(ctlData), name)
		err := a.rename(old, filepath.Join(aside, name))
		if errors.Is(err, syscall.EXDEV) {
			// The data is on a file system of its own.
			err = errors.Join(a.copyEntry(from, to, name), a.host().sync(to))
			if err == nil {
				err = os.RemoveAll(old)
			}
		}
		if err != nil {
			return "", err
		}
	}
	return aside, nil
}

// copyNeeds is the space that an upgrade needs for the copy of the data and
// for a restore from it, which keeps what it replaces.
func (a *app) copyNeeds() (uint64, error) {
	var sum uint64
	for _, dir := range []string{ctlData, modulesDir} {
		err := filepath.WalkDir(a.at(dir), func(p string, e fs.DirEntry, err error) error {
			switch {
			case errors.Is(err, fs.ErrNotExist): // the controller still runs
				return nil
			case err != nil:
				return err
			case e.IsDir() && p == a.at(ctlData+"/captures"):
				return fs.SkipDir
			case !e.Type().IsRegular():
				return nil
			}
			info, err := e.Info()
			if errors.Is(err, fs.ErrNotExist) {
				return nil
			}
			if err != nil {
				return err
			}
			sum += uint64(info.Size()) //nolint:gosec // G115: a size is not negative
			return nil
		})
		if err != nil {
			return 0, err
		}
	}
	return 2*sum + 64<<20, nil
}

// restoreData puts the data of the restore point back. The point stays, so
// that a restore that fails can be done again.
func (s *installer) restoreData(ctx context.Context) error {
	a := s.a
	if err := a.checkPoint(false); err != nil {
		return err
	}
	if err := s.stopUnits(ctx); err != nil {
		return err
	}
	aside, err := a.moveAside()
	if err != nil {
		return err
	}
	if aside != "" {
		a.printf("  the data as it was before the restore is in %s\n", aside)
	}
	s.step("the data is moved aside")
	return a.copyData(a.at(pointData), a.at(ctlData))
}

// restoreModules puts the module trees of the restore point back.
func (s *installer) restoreModules() error {
	a := s.a
	entries, err := os.ReadDir(a.at(pointModules))
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	// The working directories of a module that was being installed.
	for _, pattern := range []string{"/.new-*", "/.old-*"} {
		left, _ := filepath.Glob(a.at(modulesDir + pattern))
		for _, p := range left {
			if err := os.RemoveAll(p); err != nil {
				return err
			}
		}
	}
	for _, e := range entries {
		from, to := filepath.Join(a.at(pointModules), e.Name()), filepath.Join(a.at(modulesDir), e.Name())
		if !e.IsDir() || strings.HasPrefix(e.Name(), ".") {
			continue
		}
		if err := errors.Join(os.RemoveAll(to), os.Mkdir(to, 0o755), os.Chmod(to, 0o755), a.copyData(from, to), a.syncDir(a.at(modulesDir))); err != nil {
			return err
		}
	}
	return nil
}

// putBack goes back to the last complete install, from what is on the disk. It
// is the way back of a failed upgrade and of one that was killed, and it can be
// repeated when it stops half way. The services are left to the caller to
// start.
func (s *installer) putBack(ctx context.Context, prev *record, prevData []byte) error {
	a := s.a
	cur, err := a.readRecord()
	if err != nil {
		return err
	}
	// Without the point, no file of the old version and no data was changed.
	if exists(a.at(backupDir)) {
		if err := a.foreignPoint(prevData); err != nil {
			return err
		}
		if err := a.checkPoint(true); err != nil {
			return err
		}
		if err := errors.Join(s.stopUnits(ctx), s.disableUnits(ctx)); err != nil {
			return err
		}
		if err := a.replaceLink(prev.Version, a.at(currentDir)); err != nil {
			return err
		}
		for _, f := range restored {
			data, err := readSmall(a.at(pointFiles + "/" + filepath.Base(f)))
			if errors.Is(err, fs.ErrNotExist) {
				continue
			}
			if err == nil {
				err = a.writeFile(a.at(f), data, 0o644, 0, 0)
			}
			if err != nil {
				return err
			}
		}
		s.step("the settings and units are back")
		if err := s.restoreModules(); err != nil {
			return err
		}
		if err := s.restoreData(ctx); err != nil {
			return err
		}
		s.step("the data is back")
	}
	// The token with which the agent of the new version was to enroll.
	if err := a.removeIfThere(enrollTokenPath); err != nil {
		return err
	}
	if cur != nil {
		for _, f := range cur.Files {
			if !slices.Contains(prev.Files, f) {
				if err := a.removePath(f); err != nil {
					return err
				}
			}
		}
		for _, d := range deepestFirst(cur.Dirs) {
			if !slices.Contains(prev.Dirs, d) {
				if err := a.removePath(d); err != nil && !errors.Is(err, syscall.ENOTEMPTY) {
					return err
				}
			}
		}
	}
	if err := s.systemctl(ctx, "daemon-reload"); err != nil {
		return err
	}
	if err := a.writeFile(a.at(recordPath), prevData, 0o644, 0, 0); err != nil {
		return err
	}
	s.step("the record is back")
	if err := s.systemctl(ctx, "enable", controllerUnit, agentUnit); err != nil {
		return err
	}
	if err := a.removeIfThere(previousPath); err != nil {
		return err
	}
	return a.dropPoint()
}

// comeUp starts both services and waits for them.
func (s *installer) comeUp(ctx context.Context, r *record) error {
	if err := s.systemctl(ctx, "start", controllerUnit); err != nil {
		return err
	}
	if err := s.h.waitController(ctx, r); err != nil {
		return err
	}
	if err := s.systemctl(ctx, "start", agentUnit); err != nil {
		return err
	}
	return s.h.waitAgent(ctx, r)
}

// recoverFirst goes back to the last complete install before anything else,
// when an upgrade from it was killed.
func (s *installer) recoverFirst(ctx context.Context) error {
	if s.old == nil || s.old.Complete {
		return nil
	}
	prev, data, err := s.a.readPrevious()
	if err != nil || prev == nil {
		return err
	}
	if s.dry {
		s.a.printf("would put version %s back first, because an upgrade from it did not finish\n", prev.Version)
		s.old, s.oldData = prev, data
		return nil
	}
	if exists(s.a.at(backupDir)) {
		if err := s.a.foreignPoint(data); err != nil {
			return err
		}
	}
	s.a.printf("An upgrade from version %s did not finish. Putting that version and its data back first.\n", prev.Version)
	if err := s.putBack(ctx, prev, data); err != nil {
		return fmt.Errorf("version %s could not be put back: %w\n%s", prev.Version, err, s.a.safeData())
	}
	if err := s.comeUp(ctx, prev); err != nil {
		s.a.eprintf("fps: version %s is back but does not come up: %v\n", prev.Version, err)
	}
	return s.readOld()
}

// safeData says what to do when the way back did not work. It never names
// uninstall.
func (a *app) safeData() string {
	return "The data from before is safe in " + a.at(backupDir) + ". Do not delete it. Repair the cause and run sudo ./fps setup again, which restores it."
}
