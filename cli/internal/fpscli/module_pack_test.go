// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G304, G306: files of a temporary directory.
package fpscli

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"io"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"syscall"
	"testing"
	"time"
)

// newModule writes the template module acme below a new directory.
func newModule(t *testing.T) string {
	t.Helper()
	parent := t.TempDir()
	if res := local(t, nil, "module", "new", "acme", "--dir", parent); res.code != ExitOK {
		t.Fatalf("new: %d %s", res.code, res.stderr)
	}
	return filepath.Join(parent, "acme")
}

func put(t *testing.T, path, content string) {
	t.Helper()
	if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, []byte(content), 0o644); err != nil {
		t.Fatal(err)
	}
}

// archiveFiles returns the entries of a module archive, files with contents.
func archiveFiles(t *testing.T, data []byte) map[string]string {
	t.Helper()
	zr, err := gzip.NewReader(bytes.NewReader(data))
	if err != nil {
		t.Fatal(err)
	}
	out := map[string]string{}
	for tr := tar.NewReader(zr); ; {
		h, err := tr.Next()
		if errors.Is(err, io.EOF) {
			return out
		}
		if err != nil {
			t.Fatal(err)
		}
		if h.Typeflag != tar.TypeReg && h.Typeflag != tar.TypeDir {
			t.Errorf("%s has type %c", h.Name, h.Typeflag)
		}
		content, err := io.ReadAll(tr)
		if err != nil {
			t.Fatal(err)
		}
		out[h.Name] = string(content)
	}
}

// wantDigest is rule 1 of the plan rules of contracts/README.md, written again
// here from the text.
func wantDigest(files map[string]string) string {
	var names []string
	for n := range files {
		if !strings.HasSuffix(n, "/") {
			names = append(names, n)
		}
	}
	slices.Sort(names)
	var b strings.Builder
	for _, n := range names {
		sum := sha256.Sum256([]byte(files[n]))
		b.WriteString(hex.EncodeToString(sum[:]) + "  " + n + "\n")
	}
	sum := sha256.Sum256([]byte(b.String()))
	return "sha256:" + hex.EncodeToString(sum[:])
}

func TestModulePack(t *testing.T) {
	dir := newModule(t)
	for _, f := range []string{
		".git/config", ".env", "scenarios/.hidden.swp", "manifest.yaml~", "scenarios/#draft.yaml#",
		"notes.bak", "x.orig", "native/target/big", "tools/__pycache__/x.pyc", "acme-0.0.9.tar.gz",
	} {
		put(t, filepath.Join(dir, f), "left")
	}
	put(t, filepath.Join(dir, "README.md"), "kept")
	// Only the one at the root is the note that fps module new writes.
	put(t, filepath.Join(dir, "tools", "AGENTS.md"), "kept")
	out := filepath.Join(t.TempDir(), "a.tar.gz")
	res := local(t, nil, "module", "pack", dir, "--output", out)
	if res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	first := []byte(readFile(t, out))
	files := archiveFiles(t, first)
	var names []string
	for n := range files {
		names = append(names, n)
	}
	slices.Sort(names)
	want := []string{"README.md", "manifest.yaml", "native/", "scenarios/", "scenarios/length_prefix.yaml", "scenarios/request_response.yaml", "tools/", "tools/AGENTS.md"}
	if !slices.Equal(names, want) {
		t.Errorf("entries %v, want %v", names, want)
	}
	for _, left := range []string{".git", ".env", ".hidden.swp", "manifest.yaml~", "#draft.yaml#", "notes.bak", "x.orig", "native/target", "__pycache__", "acme-0.0.9.tar.gz", "left out: ", " AGENTS.md"} {
		if !strings.Contains(res.stdout, left) {
			t.Errorf("the output does not say that %s was left out:\n%s", left, res.stdout)
		}
	}
	if d := wantDigest(files); !strings.Contains(res.stdout, d) {
		t.Errorf("digest %s is not in %s", d, res.stdout)
	}
	if !strings.Contains(res.stdout, "Next: ") || !strings.Contains(res.stdout, "module install "+dir) {
		t.Errorf("next step: %s", res.stdout)
	}

	// The same tree gives the same bytes, whatever the times and modes.
	old := time.Unix(1000000, 0)
	if err := os.Chtimes(filepath.Join(dir, "manifest.yaml"), old, old); err != nil {
		t.Fatal(err)
	}
	if err := os.Chmod(filepath.Join(dir, "README.md"), 0o600); err != nil {
		t.Fatal(err)
	}
	if res := local(t, nil, "module", "pack", dir, "--output", out); res.code != ExitOK || !bytes.Equal(first, []byte(readFile(t, out))) {
		t.Errorf("a second pack differs (exit %d)", res.code)
	}
}

func TestModulePackNamesTheArchive(t *testing.T) {
	dir := newModule(t)
	t.Chdir(dir) // inside the module, where the archive must not pack itself
	res := local(t, nil, "module", "pack", ".")
	if res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	first := readFile(t, filepath.Join(dir, "acme-0.1.0.tar.gz"))
	if res := local(t, nil, "module", "pack", "."); res.code != ExitOK {
		t.Fatalf("exit %d, %s", res.code, res.stderr)
	}
	if readFile(t, filepath.Join(dir, "acme-0.1.0.tar.gz")) != first {
		t.Error("the archive holds itself")
	}
}

func TestModulePackRefuses(t *testing.T) {
	for what, tc := range map[string]struct {
		change func(t *testing.T, dir string)
		want   string
	}{
		"a link": {func(t *testing.T, dir string) {
			if err := os.Symlink("/etc/passwd", filepath.Join(dir, "asset")); err != nil {
				t.Fatal(err)
			}
		}, "asset"},
		"a pipe": {func(t *testing.T, dir string) {
			if err := syscall.Mkfifo(filepath.Join(dir, "pipe"), 0o600); err != nil {
				t.Fatal(err)
			}
		}, "pipe"},
		"a space": {func(t *testing.T, dir string) { put(t, filepath.Join(dir, "my notes"), "x") }, "my notes"},
		"no manifest": {func(t *testing.T, dir string) {
			if err := os.Remove(filepath.Join(dir, "manifest.yaml")); err != nil {
				t.Fatal(err)
			}
		}, "manifest.yaml"},
		"a name that is a path": {func(t *testing.T, dir string) {
			put(t, filepath.Join(dir, "manifest.yaml"), "name: ../x\nversion: 0.1.0\n")
		}, "name"},
		"a version that is a path": {func(t *testing.T, dir string) {
			put(t, filepath.Join(dir, "manifest.yaml"), "name: acme\nversion: ../../x\n")
		}, "version"},
	} {
		dir := newModule(t)
		tc.change(t, dir)
		out := filepath.Join(t.TempDir(), "a.tar.gz")
		res := local(t, nil, "module", "pack", dir, "--output", out)
		if res.code != ExitFailed || !strings.Contains(res.stderr, tc.want) {
			t.Errorf("%s: exit %d, stderr %s", what, res.code, res.stderr)
		}
		if _, err := os.Stat(out); !os.IsNotExist(err) {
			t.Errorf("%s: an archive was written", what)
		}
	}
}
