// SPDX-License-Identifier: GPL-3.0-only

//nolint:gosec // G304: files of the repository and of temporary directories.
package fpscli

import (
	"bytes"
	"flag"
	"io/fs"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
)

var updateTemplate = flag.Bool("update-template", false, "copy modules/_template into the embedded copy")

const templateSource = "../../../modules/_template"

// templateFiles lists what of modules/_template an author outside the
// repository gets: everything but the native Rust crate, which only first party
// modules can use, and the README, which speaks of the repository.
func templateFiles(t *testing.T, root string) []string {
	t.Helper()
	var out []string
	err := fs.WalkDir(os.DirFS(root), ".", func(p string, e fs.DirEntry, err error) error {
		switch {
		case err != nil:
			return err
		case e.IsDir() && p == "native":
			return fs.SkipDir
		case e.IsDir() || p == "README.md":
			return nil
		}
		out = append(out, p)
		return nil
	})
	if err != nil {
		t.Fatal(err)
	}
	return out
}

func TestEmbeddedTemplateIsNotStale(t *testing.T) {
	want := templateFiles(t, templateSource)
	if *updateTemplate {
		if err := os.RemoveAll("template"); err != nil {
			t.Fatal(err)
		}
		for _, f := range want {
			data, err := os.ReadFile(filepath.Join(templateSource, f))
			if err != nil {
				t.Fatal(err)
			}
			dst := filepath.Join("template", f)
			if err := os.MkdirAll(filepath.Dir(dst), 0o750); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(dst, data, 0o600); err != nil {
				t.Fatal(err)
			}
		}
	}
	const fix = "the copy of modules/_template is stale; refresh it with: cd cli && go test ./internal/fpscli -run TestEmbeddedTemplate -update-template"
	got := templateFiles(t, "template")
	if !slices.Equal(got, want) {
		t.Fatalf("%s\nfiles %v, want %v", fix, got, want)
	}
	for _, f := range want {
		a, err1 := os.ReadFile(filepath.Join(templateSource, f))
		b, err2 := os.ReadFile(filepath.Join("template", f))
		if err1 != nil || err2 != nil || !bytes.Equal(a, b) {
			t.Errorf("%s: %s differs (%v %v)", fix, f, err1, err2)
		}
	}
}

// local runs a command with no setting of the machine.
func local(t *testing.T, env map[string]string, args ...string) result {
	t.Helper()
	if env == nil {
		env = map[string]string{}
	}
	if env["HOME"] == "" {
		env["HOME"] = t.TempDir()
	}
	return cliEnv(t, env, "", args...)
}

func TestModuleNewWritesTheTemplate(t *testing.T) {
	parent := t.TempDir()
	res := local(t, nil, "module", "new", "acme_ping", "--dir", parent)
	if res.code != ExitOK {
		t.Fatalf("exit %d, stderr %s", res.code, res.stderr)
	}
	dir := filepath.Join(parent, "acme_ping")
	if !strings.Contains(res.stdout, "Next: fps module test "+dir) && !strings.Contains(res.stdout, "module test "+dir) {
		t.Errorf("no next step: %s", res.stdout)
	}
	manifest := readFile(t, filepath.Join(dir, "manifest.yaml"))
	for _, want := range []string{"\nname: acme_ping\n", "protocol: acme_ping,", "\nversion: 0.1.0\n"} {
		if !strings.Contains(manifest, want) {
			t.Errorf("manifest lacks %q:\n%s", want, manifest)
		}
	}
	scenario := readFile(t, filepath.Join(dir, "scenarios", "request_response.yaml"))
	if !strings.Contains(scenario, "module: acme_ping\n") {
		t.Errorf("scenario: %s", scenario)
	}
	all := manifest + scenario
	for _, not := range []string{"name: template", "module: template", "protocol: template", "make lint", "Copy this directory"} {
		if strings.Contains(all, not) {
			t.Errorf("the module still says %q", not)
		}
	}
	if _, err := os.Stat(filepath.Join(dir, "native")); !os.IsNotExist(err) {
		t.Errorf("the native crate was written: %v", err)
	}
}

func readFile(t *testing.T, path string) string {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	return string(data)
}

func TestModuleNewRefuses(t *testing.T) {
	parent := t.TempDir()
	for name, want := range map[string]string{
		"Acme": "lower case", "1x": "lower case", "a-b": "lower case", "../x": "lower case",
		strings.Repeat("a", 64): "63", "all": "reserved", "vars": "reserved", "true": "reserved", "profiles": "reserved",
	} {
		res := local(t, nil, "module", "new", name, "--dir", parent)
		if res.code != ExitUsage || !strings.Contains(res.stderr, want) {
			t.Errorf("new %q: exit %d, stderr %q, want %q", name, res.code, res.stderr, want)
		}
	}
	if e, _ := os.ReadDir(parent); len(e) != 0 {
		t.Errorf("a refused name wrote %v", e)
	}
}

func TestModuleNewNeverOverwrites(t *testing.T) {
	parent := t.TempDir()
	// An empty directory, a file, and a link all stay as they are.
	if err := os.Mkdir(filepath.Join(parent, "a"), 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(parent, "b"), []byte("mine"), 0o600); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(t.TempDir(), filepath.Join(parent, "c")); err != nil {
		t.Fatal(err)
	}
	for _, name := range []string{"a", "b", "c"} {
		res := local(t, nil, "module", "new", name, "--dir", parent)
		if res.code != ExitFailed || !strings.Contains(res.stderr, "exists") {
			t.Errorf("new %s: exit %d, %s", name, res.code, res.stderr)
		}
	}
	for _, p := range []string{"a", "c"} {
		if e, _ := os.ReadDir(filepath.Join(parent, p)); len(e) != 0 {
			t.Errorf("%s now holds %v", p, e)
		}
	}
	if got := readFile(t, filepath.Join(parent, "b")); got != "mine" {
		t.Errorf("b = %q", got)
	}
}

func TestModuleHelpIsShort(t *testing.T) {
	res := local(t, nil, "module", "--help")
	if res.code != ExitOK {
		t.Fatalf("exit %d, stderr %s", res.code, res.stderr)
	}
	if n := strings.Count(strings.TrimRight(res.stdout, "\n"), "\n") + 1; n > 15 {
		t.Errorf("%d lines, want at most 15:\n%s", n, res.stdout)
	}
	for _, want := range []string{"new", "check", "test", "pack", "install"} {
		if !strings.Contains(res.stdout, "fps module "+want) {
			t.Errorf("help lacks %q:\n%s", want, res.stdout)
		}
	}
}
