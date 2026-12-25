// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"os"
	"os/exec"
	"syscall"
)

// detach puts the program into a session of its own, so it keeps running when
// the terminal closes.
func detach(cmd *exec.Cmd) { cmd.SysProcAttr = &syscall.SysProcAttr{Setsid: true} }

// lockFile takes an exclusive lock, which ends when f closes.
func lockFile(f *os.File) error {
	return syscall.Flock(int(f.Fd()), syscall.LOCK_EX|syscall.LOCK_NB) //nolint:gosec // G115: a file descriptor fits an int
}

// freeBytes returns the space that this user can still use below dir.
func freeBytes(dir string) (uint64, error) {
	var st syscall.Statfs_t
	if err := syscall.Statfs(dir, &st); err != nil {
		return 0, err
	}
	return st.Bavail * uint64(st.Bsize), nil //nolint:gosec // G115: a block size is positive
}

// checkPrivateDir fails unless dir is a directory of this user that no other
// user can open.
func checkPrivateDir(dir string) error {
	st, err := os.Stat(dir)
	if err != nil {
		return err
	}
	sys, ok := st.Sys().(*syscall.Stat_t)
	if !st.IsDir() || !ok || int(sys.Uid) != os.Geteuid() || st.Mode().Perm()&0o077 != 0 {
		return &os.PathError{Op: "use", Path: dir, Err: os.ErrPermission}
	}
	return nil
}
