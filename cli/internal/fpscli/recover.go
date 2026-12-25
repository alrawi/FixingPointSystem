// SPDX-License-Identifier: GPL-3.0-only

//nolint:gosec // G301: the copy of the data is below a directory of root only.
package fpscli

// The copy of the data of the controller that setup keeps while it works, in
// /var/lib/fps-setup/backup/data. While the record is absent or not complete,
// that copy is the truth: it is restored before anything else, no path
// removes or overwrites it, and only a complete setup, or a restore that
// ended well, drops it. A kill at any point leaves it in place.

import (
	"context"
	"errors"
	"io/fs"
	"os"
	"path/filepath"
)

const pointData = backupDir + "/data"

// makePoint copies the data of the controller. The copy gets its name only
// when it is whole.
func (s *installer) makePoint() error {
	a := s.a
	part := a.at(backupDir + ".part")
	if err := errors.Join(os.RemoveAll(part), os.Mkdir(part, 0o700), os.Mkdir(filepath.Join(part, "data"), 0o700)); err != nil {
		return err
	}
	if err := a.copyData(a.at(ctlData), filepath.Join(part, "data"), "captures"); err != nil {
		return errors.Join(err, os.RemoveAll(part))
	}
	return os.Rename(part, a.at(backupDir))
}

// dropPoint removes the copy. The name goes first and in one step, so that a
// kill never leaves half a copy that looks whole.
func (a *app) dropPoint() error {
	done := a.at(backupDir + ".done")
	if err := os.RemoveAll(done); err != nil {
		return err
	}
	if err := os.Rename(a.at(backupDir), done); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	return os.RemoveAll(done)
}

// restoreData puts the copy of the data back. The copy stays, so that a
// restore that fails can be done again.
func (s *installer) restoreData(ctx context.Context) error {
	a := s.a
	if err := s.stopUnits(ctx); err != nil {
		return err
	}
	if err := clearDir(a.at(ctlData), "captures"); err != nil {
		return err
	}
	return a.copyData(a.at(pointData), a.at(ctlData))
}

// safeData says what to do when the way back did not work. It never names
// uninstall.
func (a *app) safeData() string {
	return "The data from before is safe in " + a.at(backupDir) + ". Do not delete it. Repair the cause and run sudo ./fps setup again, which restores it."
}
