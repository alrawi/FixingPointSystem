// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"syscall"
	"unsafe"
)

// detach puts the program into a session of its own, so it keeps running when
// the terminal closes.
func detach(cmd *exec.Cmd) { cmd.SysProcAttr = &syscall.SysProcAttr{Setsid: true} }

// lockFile takes an exclusive lock, which ends when f closes.
func lockFile(f *os.File) error {
	return syscall.Flock(int(f.Fd()), syscall.LOCK_EX|syscall.LOCK_NB) //nolint:gosec // G115: a file descriptor fits an int
}

// isInputTerminal reports whether f is a terminal, which /dev/null is not.
func isInputTerminal(f *os.File) bool {
	var t syscall.Termios
	_, _, errno := syscall.Syscall(syscall.SYS_IOCTL, f.Fd(), syscall.TCGETS, uintptr(unsafe.Pointer(&t))) //nolint:gosec // G103: the kernel fills t
	return errno == 0
}

// freeBytes returns the space that this user can still use below dir.
func freeBytes(dir string) (uint64, error) {
	var st syscall.Statfs_t
	if err := syscall.Statfs(dir, &st); err != nil {
		return 0, err
	}
	return st.Bavail * uint64(st.Bsize), nil //nolint:gosec // G115: a block size is positive
}

// openNoFollow opens a file for reading and fails when path is a link. It does
// not wait on a pipe.
func openNoFollow(path string) (*os.File, error) {
	return os.OpenFile(path, os.O_RDONLY|syscall.O_NOFOLLOW|syscall.O_NONBLOCK, 0) //nolint:gosec // G304: the callers choose the path
}

// openAt opens name in the open directory dir. It never follows a link and
// does not wait on a pipe. Every step below a directory of a service user goes
// through it, so that the user cannot redirect root while root is at work.
func openAt(dir *os.File, name string, flags int, perm os.FileMode) (*os.File, error) {
	path := filepath.Join(dir.Name(), name)
	fd, err := syscall.Openat(int(dir.Fd()), name, flags|syscall.O_NOFOLLOW|syscall.O_NONBLOCK|syscall.O_CLOEXEC, uint32(perm)) //nolint:gosec // G115: a file descriptor fits an int
	if err != nil {
		return nil, &os.PathError{Op: "open", Path: path, Err: err}
	}
	return os.NewFile(uintptr(fd), path), nil //nolint:gosec // G115: a descriptor is not negative
}

// mkdirAt makes a directory in the open directory dir.
func mkdirAt(dir *os.File, name string, perm os.FileMode) error {
	if err := syscall.Mkdirat(int(dir.Fd()), name, uint32(perm)); err != nil { //nolint:gosec // G115: a file descriptor fits an int
		return &os.PathError{Op: "mkdir", Path: filepath.Join(dir.Name(), name), Err: err}
	}
	return nil
}

// notForCopy reports whether err of openAt means a link or a socket.
func notForCopy(err error) bool {
	return errors.Is(err, syscall.ELOOP) || errors.Is(err, syscall.ENXIO)
}

// links returns the number of names of a file.
func links(fi os.FileInfo) uint64 {
	if sys, ok := fi.Sys().(*syscall.Stat_t); ok {
		return uint64(sys.Nlink) //nolint:unconvert // the type differs between systems
	}
	return 0
}

// asUser makes the program run as that user, without other groups.
func asUser(cmd *exec.Cmd, uid, gid int) {
	cmd.SysProcAttr = &syscall.SysProcAttr{Credential: &syscall.Credential{Uid: uint32(uid), Gid: uint32(gid)}} //nolint:gosec // G115: ids of getent
}

// owner returns the user and the group of a file.
func owner(fi os.FileInfo) (uid, gid int, ok bool) {
	sys, ok := fi.Sys().(*syscall.Stat_t)
	if !ok {
		return 0, 0, false
	}
	return int(sys.Uid), int(sys.Gid), true
}

// hasACL reports whether path has an access list, which can let more users
// write than its mode shows.
func hasACL(path string) bool {
	n, err := syscall.Getxattr(path, "system.posix_acl_access", nil)
	return err == nil && n > 0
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
