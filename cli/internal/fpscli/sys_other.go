// SPDX-License-Identifier: GPL-3.0-only

//go:build !linux

package fpscli

import (
	"errors"
	"os"
	"os/exec"
)

// The local install needs Linux, as the agent does. The client of a remote
// controller builds for other systems.

var errNotLinux = errors.New("the local install needs Linux")

func detach(*exec.Cmd) {}

func lockFile(*os.File) error { return errNotLinux }

func freeBytes(string) (uint64, error) { return 0, errNotLinux }

func checkPrivateDir(string) error { return errNotLinux }

func openNoFollow(string) (*os.File, error) { return nil, errNotLinux }

func owner(os.FileInfo) (int, int, bool) { return 0, 0, false }

func hasACL(string) bool { return true }

func openAt(*os.File, string, int, os.FileMode) (*os.File, error) { return nil, errNotLinux }

func mkdirAt(*os.File, string, os.FileMode) error { return errNotLinux }

func notForCopy(error) bool { return false }

func links(os.FileInfo) uint64 { return 0 }

func asUser(*exec.Cmd, int, int) {}

func isInputTerminal(*os.File) bool { return false }
