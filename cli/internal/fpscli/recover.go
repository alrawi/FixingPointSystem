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
	"crypto/rand"
	"encoding/hex"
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
	pointID      = backupDir + "/id" // a random name of this copy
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
	return &foreignPointError{fmt.Sprintf("the copy in %s is not of the install that an upgrade left: it holds the data of version %s. So nothing was changed. Keep the copy; its data is in %s.\nThe way out: sudo %s uninstall (without --purge, the data stays), then sudo ./fps setup in the download of that version or a newer one, which restores the copy",
		a.at(backupDir), version, a.at(pointData), linkPath)}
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
	if err := a.copyData(a.at(ctlData), filepath.Join(part, "data"), "captures", restoreMarker); err != nil {
		return err
	}
	id := make([]byte, 16)
	if _, err := rand.Read(id); err != nil {
		return err
	}
	if err := a.writeFile(filepath.Join(part, "id"), []byte(hex.EncodeToString(id)+"\n"), 0o600, 0, 0); err != nil {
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

// A restore first moves what is there aside and only then copies the point
// back, in this order:
//
//	move, or across file systems copy, into replaced-<time>.part
//	write the marker into the data directory, which names the point
//	rename .part away, and clear what was copied across file systems
//	copy the point back
//
// While the marker is there, what the data directory holds is a half copy of
// this point, or what was copied aside as a whole: it may be cleared. Without
// it nothing is cleared, and a move that was cut off goes on into the same
// .part, so that the data stays together. The marker is removed before
// anything may write to the data again.

const asidePart = ".part"

// halfRestored reports whether the data directory holds only what may go: the
// marker of this very point is in it. The name of the point is in a file that
// only root can read, so no service can make such a marker.
func (a *app) halfRestored() bool {
	id, err := readSmall(a.at(pointID))
	if err != nil || len(id) == 0 {
		return false
	}
	mark, err := readSmall(a.at(ctlData + "/" + restoreMarker))
	return err == nil && bytes.Equal(mark, id)
}

func (a *app) markRestore() error {
	id, err := readSmall(a.at(pointID))
	if err != nil {
		return err
	}
	return a.writeFile(a.at(ctlData+"/"+restoreMarker), id, 0o600, 0, 0)
}

func (a *app) unmarkRestore() error { return a.removeIfThere(ctlData + "/" + restoreMarker) }

// dataNames are the entries of the data directory that a restore replaces.
func dataNames(dir *os.File) ([]string, error) {
	names, err := dir.Readdirnames(-1)
	return slices.DeleteFunc(names, func(n string) bool {
		return n == "captures" || strings.HasPrefix(n, restoreMarker)
	}), err
}

// parts are the directories of moves aside that did not end.
func (a *app) parts() []string {
	found, _ := filepath.Glob(a.at(asideData + asidePart))
	return found
}

// newPart makes a directory for what a restore replaces.
func (a *app) newPart() (string, error) {
	base := a.at(setupData + "/replaced-" + a.env.Now().UTC().Format("20060102T150405Z"))
	name := base
	for n := 2; ; n++ {
		if !exists(name) {
			err := os.Mkdir(name+asidePart, 0o700)
			if err == nil {
				return name + asidePart, a.syncDir(filepath.Dir(name))
			}
			if !errors.Is(err, fs.ErrExist) {
				return "", err
			}
		}
		name = fmt.Sprintf("%s-%d", base, n)
	}
}

// finishAside gives a whole directory of replaced data its name.
func (a *app) finishAside(part string) error {
	name := strings.TrimSuffix(part, asidePart)
	if err := a.rename(part, name); err != nil {
		return err
	}
	a.printf("  the data as it was before the restore is in %s\n", name)
	return nil
}

// otherDevice reports whether nothing can be renamed from the data directory
// into part, because it is on a file system of its own.
func (a *app) otherDevice(part string) (bool, error) {
	f, err := os.CreateTemp(a.at(ctlData), restoreMarker+"-*")
	if err != nil {
		return false, err
	}
	probe := f.Name()
	to := filepath.Join(part, filepath.Base(probe))
	defer func() { _, _ = os.Remove(probe), os.Remove(to) }()
	if err := f.Close(); err != nil {
		return false, err
	}
	err = a.rename(probe, to)
	if errors.Is(err, syscall.EXDEV) {
		return true, nil
	}
	return false, err
}

// moveAside brings the data of the controller, without the captures, into a
// .part directory beside the copy, which only root can read. Across file
// systems it copies, and the source stays until the marker is written. The
// directory of the data itself stays, as it may be a mount point.
func (a *app) moveAside() error {
	from, err := openDir(a.at(ctlData))
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	defer func() { _ = from.Close() }()
	names, err := dataNames(from)
	if err != nil || len(names) == 0 {
		return err
	}
	var part string
	if found := a.parts(); len(found) > 0 {
		part = found[0]
	} else if part, err = a.newPart(); err != nil {
		return err
	}
	other, err := a.otherDevice(part)
	if err != nil {
		return err
	}
	// Something new under a name that was moved already is data of its own.
	if !other && slices.ContainsFunc(names, func(n string) bool { return exists(filepath.Join(part, n)) }) {
		if err := a.finishAside(part); err != nil {
			return err
		}
		if part, err = a.newPart(); err != nil {
			return err
		}
	}
	to, err := openDir(part)
	if err != nil {
		return err
	}
	defer func() { _ = to.Close() }()
	for _, name := range names {
		if !other {
			err = a.rename(filepath.Join(a.at(ctlData), name), filepath.Join(part, name))
		} else {
			// A copy that was cut off is made again: its source is whole.
			err = errors.Join(os.RemoveAll(filepath.Join(part, name)), a.copyEntry(from, to, name), a.host().sync(to))
		}
		if err != nil {
			return err
		}
	}
	return nil
}

// clearData removes what the marker says may go.
func (a *app) clearData() error {
	dir, err := openDir(a.at(ctlData))
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	defer func() { _ = dir.Close() }()
	names, err := dir.Readdirnames(-1)
	if err != nil {
		return err
	}
	for _, name := range names {
		if name == "captures" || name == restoreMarker {
			continue
		}
		if err := os.RemoveAll(filepath.Join(a.at(ctlData), name)); err != nil {
			return err
		}
	}
	return a.host().sync(dir)
}

// keptAsides names what restores replaced, with its size.
func (a *app) keptAsides() string {
	var out []string
	for _, dir := range a.asides() {
		size, err := treeSize(dir, "")
		if err != nil {
			out = append(out, dir)
			continue
		}
		out = append(out, fmt.Sprintf("%s (%d MB)", dir, (size+1<<20-1)>>20))
	}
	return strings.Join(out, ", ")
}

// treeSize is the size of the files below dir, without the directory skip.
func treeSize(dir, skip string) (uint64, error) {
	var sum uint64
	err := filepath.WalkDir(dir, func(p string, e fs.DirEntry, err error) error {
		switch {
		case errors.Is(err, fs.ErrNotExist): // the controller still runs
			return nil
		case err != nil:
			return err
		case e.IsDir() && p == skip:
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
	return sum, err
}

// copyNeeds is the space that an upgrade needs for the copy of the data and
// for a restore from it, which keeps what it replaces.
func (a *app) copyNeeds() (uint64, error) {
	var sum uint64
	for _, dir := range []string{ctlData, modulesDir} {
		size, err := treeSize(a.at(dir), a.at(ctlData+"/captures"))
		if err != nil {
			return 0, err
		}
		sum += size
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
	if !a.halfRestored() {
		if err := a.moveAside(); err != nil {
			return err
		}
		if err := a.markRestore(); err != nil {
			return err
		}
	}
	s.step("the data may be replaced")
	for _, part := range a.parts() {
		if err := a.finishAside(part); err != nil {
			return err
		}
	}
	if err := a.clearData(); err != nil {
		return err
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
	if err := errors.Join(a.unmarkRestore(), a.removeIfThere(previousPath)); err != nil {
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
