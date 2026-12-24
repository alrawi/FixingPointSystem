// SPDX-License-Identifier: GPL-3.0-only

package main

import (
	"os/exec"
	"path/filepath"
	"testing"
)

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
