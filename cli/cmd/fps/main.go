// SPDX-License-Identifier: GPL-3.0-only

// Command fps is the command line client of the FixingPointSystem controller.
package main

import (
	"context"
	"os"
	"os/signal"
	"syscall"

	"github.com/alrawi/FixingPointSystem/cli/internal/fpscli"
)

// version is set by the release build with -ldflags "-X main.version=...".
var version = "dev"

func main() {
	ctx, stop := signalContext()
	code := fpscli.Execute(ctx, os.Args[1:], fpscli.Env{Stdin: os.Stdin, Stdout: os.Stdout, Stderr: os.Stderr, Version: version})
	stop()
	os.Exit(code)
}

// signalContext ends at Ctrl-C, at a termination, and when the terminal or the
// ssh session goes away, so that a command takes back what it did half. A
// hang-up that is ignored, as under nohup, stays ignored.
func signalContext() (context.Context, context.CancelFunc) {
	signals := []os.Signal{os.Interrupt, syscall.SIGTERM}
	if !signal.Ignored(syscall.SIGHUP) {
		signals = append(signals, syscall.SIGHUP)
	}
	return signal.NotifyContext(context.Background(), signals...)
}
