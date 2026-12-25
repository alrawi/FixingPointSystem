// SPDX-License-Identifier: GPL-3.0-only

package main

import (
	"bufio"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"syscall"
	"testing"
	"time"
)

const hangupChild = "FPS_TEST_HANGUP_CHILD"

// TestMain lets the test binary be the program that gets the hang-up.
func TestMain(m *testing.M) {
	if os.Getenv(hangupChild) != "" {
		ctx, stop := signalContext()
		defer stop()
		fmt.Println("ready")
		select {
		case <-ctx.Done():
			fmt.Println("cancelled")
		case <-time.After(time.Second):
			fmt.Println("went on")
		}
		return
	}
	os.Exit(m.Run())
}

// A dropped ssh session cancels the command, which can then take back its
// changes; under nohup the command goes on.
func TestHangup(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("no hang-up on Windows")
	}
	for _, tc := range []struct {
		name, script, want string
	}{
		{"session ends", `exec "$0"`, "cancelled"},
		{"nohup", `trap "" HUP; exec "$0"`, "went on"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			// #nosec G204 G702 -- the test binary itself.
			cmd := exec.Command("sh", "-c", tc.script, os.Args[0])
			cmd.Env = append(os.Environ(), hangupChild+"=1")
			out, err := cmd.StdoutPipe()
			if err != nil {
				t.Fatal(err)
			}
			if err := cmd.Start(); err != nil {
				t.Fatal(err)
			}
			lines := bufio.NewScanner(out)
			if !lines.Scan() || lines.Text() != "ready" {
				t.Fatalf("the child said %q", lines.Text())
			}
			if err := cmd.Process.Signal(syscall.SIGHUP); err != nil {
				t.Fatal(err)
			}
			lines.Scan()
			if got := strings.TrimSpace(lines.Text()); got != tc.want {
				t.Errorf("the child said %q, want %q", got, tc.want)
			}
			if err := cmd.Wait(); err != nil {
				t.Error(err)
			}
		})
	}
}

// TestVersionFlag builds the command as a release does and reads what it reports.
func TestVersionFlag(t *testing.T) {
	for _, tc := range []struct{ name, ldflags, want string }{
		{"default", "", "fps dev\n"},
		{"stamped", "-X main.version=1.2.3", "fps 1.2.3\n"},
	} {
		t.Run(tc.name, func(t *testing.T) {
			bin := filepath.Join(t.TempDir(), "fps")
			// #nosec G204 -- the arguments are constants of this test.
			if out, err := exec.Command("go", "build", "-ldflags", tc.ldflags, "-o", bin, ".").CombinedOutput(); err != nil {
				t.Fatalf("go build: %v\n%s", err, out)
			}
			// #nosec G204 -- the binary was just built by this test.
			out, err := exec.Command(bin, "--version").Output()
			if err != nil {
				t.Fatalf("fps --version: %v", err)
			}
			if string(out) != tc.want {
				t.Errorf("fps --version printed %q, want %q", out, tc.want)
			}
		})
	}
}
