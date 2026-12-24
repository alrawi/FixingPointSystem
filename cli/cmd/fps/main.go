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
	ctx, stop := signal.NotifyContext(context.Background(), os.Interrupt, syscall.SIGTERM)
	code := fpscli.Execute(ctx, os.Args[1:], fpscli.Env{Stdin: os.Stdin, Stdout: os.Stdout, Stderr: os.Stderr, Version: version})
	stop()
	os.Exit(code)
}
