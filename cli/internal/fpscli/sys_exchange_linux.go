// SPDX-License-Identifier: GPL-3.0-only

//go:build linux && amd64

package fpscli

import (
	"errors"
	"syscall"
	"unsafe"
)

// The system call renameat2 and its flag, which package syscall does not name.
const (
	sysRenameat2   = 316
	renameExchange = 2
)

// exchange swaps two paths in one step. The error is errors.ErrUnsupported
// when the file system cannot.
func exchange(a, b string) error {
	pa, err1 := syscall.BytePtrFromString(a)
	pb, err2 := syscall.BytePtrFromString(b)
	if err := errors.Join(err1, err2); err != nil {
		return err
	}
	cwd := -100 // AT_FDCWD
	//nolint:gosec // G103: two C strings for one system call
	_, _, errno := syscall.Syscall6(sysRenameat2, uintptr(cwd), uintptr(unsafe.Pointer(pa)), uintptr(cwd), uintptr(unsafe.Pointer(pb)), renameExchange, 0)
	switch errno {
	case 0:
		return nil
	case syscall.ENOSYS, syscall.EINVAL, syscall.EOPNOTSUPP:
		return errors.ErrUnsupported
	}
	return errno
}
