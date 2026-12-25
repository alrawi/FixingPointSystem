// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// A module tree becomes an archive with manifest.yaml at its root. The same
// tree gives the same bytes: the entries are sorted and carry no time and no
// owner. What an editor, a version control system, or a build leaves in the
// tree stays out.

import (
	"archive/tar"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
)

var (
	// entryName is what the registry accepts as a part of a path.
	entryName = regexp.MustCompile(`^[A-Za-z0-9_.\-]+$`)
	// moduleVersion keeps a version usable in a file name. The controller has
	// the full rule.
	moduleVersion = regexp.MustCompile(`^[0-9A-Za-z][0-9A-Za-z.+\-]{0,63}$`)
)

// treeFile is one file or directory of a module tree.
type treeFile struct {
	rel  string // slash separated path below the tree
	dir  bool
	data []byte
}

// moduleTree is a module as it is uploaded and placed.
type moduleTree struct {
	name, version string
	files         []treeFile
	left          []string // what was left out
}

func (m *moduleTree) file(rel string) []byte {
	for _, f := range m.files {
		if f.rel == rel && !f.dir {
			return f.data
		}
	}
	return nil
}

// leftOut reports whether a module archive leaves out the entry of this name.
func leftOut(name string, dir bool) bool {
	switch {
	case strings.HasPrefix(name, "."):
		return true
	case dir:
		return skipped(name)
	case strings.HasSuffix(name, "~"), strings.HasPrefix(name, "#") && strings.HasSuffix(name, "#"):
		return true
	}
	return slices.Contains([]string{".bak", ".orig", ".rej", ".swp", ".swo"}, filepath.Ext(name))
}

// yamlValue returns the value of a top level key of a YAML document, without
// its quotes and its comment.
func yamlValue(data []byte, key string) string {
	m := regexp.MustCompile(`(?m)^` + regexp.QuoteMeta(key) + `:[ \t]*([^\r\n]*)`).FindSubmatch(data)
	if m == nil {
		return ""
	}
	return yamlScalar(string(m[1]))
}

func yamlScalar(s string) string {
	s = strings.TrimSpace(s)
	if len(s) > 0 && (s[0] == '"' || s[0] == '\'') {
		if v, _, ok := strings.Cut(s[1:], s[:1]); ok {
			return v
		}
	}
	if strings.HasPrefix(s, "#") {
		return ""
	}
	s, _, _ = strings.Cut(s, " #")
	return strings.TrimSpace(s)
}

// readTree reads the module in dir. skip names a file that stays out, the
// archive that is about to be written.
func readTree(dir string, skip os.FileInfo) (*moduleTree, error) {
	root, err := os.OpenRoot(dir)
	if err != nil {
		return nil, fmt.Errorf("open the module: %w", err)
	}
	defer func() { _ = root.Close() }()
	fsys := root.FS()
	if st, err := root.Lstat("manifest.yaml"); err != nil || !st.Mode().IsRegular() {
		return nil, fmt.Errorf("%s holds no file manifest.yaml, so it is not the directory of a module", dir)
	}
	manifest, err := fs.ReadFile(fsys, "manifest.yaml")
	if err != nil {
		return nil, err
	}
	m := &moduleTree{name: yamlValue(manifest, "name"), version: yamlValue(manifest, "version")}
	if !moduleNamePattern.MatchString(m.name) {
		return nil, fmt.Errorf("the name %q in manifest.yaml is not a module name; write it as: name: my_module", m.name)
	}
	if !moduleVersion.MatchString(m.version) {
		return nil, fmt.Errorf("the version %q in manifest.yaml is not a version; write it as: version: 0.1.0", m.version)
	}
	// An archive that an earlier pack wrote into the module.
	oldArchive := regexp.MustCompile(`^` + m.name + `-\d+\.\d+\.\d+[0-9A-Za-z.+\-]*\.tar\.gz$`)
	err = fs.WalkDir(fsys, ".", func(p string, e fs.DirEntry, err error) error {
		if err != nil || p == "." {
			return err
		}
		out := leftOut(e.Name(), e.IsDir()) || oldArchive.MatchString(p) || p == agentsName
		if !out && skip != nil {
			if st, err := e.Info(); err == nil && os.SameFile(st, skip) {
				out = true
			}
		}
		switch {
		case out && e.IsDir():
			m.left = append(m.left, p+"/")
			return fs.SkipDir
		case out:
			m.left = append(m.left, p)
			return nil
		case !e.IsDir() && !e.Type().IsRegular():
			return fmt.Errorf("%s is a link or a special file, and a module holds regular files and directories only", p)
		case !entryName.MatchString(e.Name()):
			return fmt.Errorf("the name of %q holds a character that a module does not allow; use letters, digits, _ . and - only", p)
		case e.IsDir():
			m.files = append(m.files, treeFile{rel: p, dir: true})
			return nil
		}
		data, err := fs.ReadFile(fsys, p)
		if err != nil {
			return err
		}
		m.files = append(m.files, treeFile{rel: p, data: data})
		return nil
	})
	if err != nil {
		return nil, fmt.Errorf("read the module %s: %w", dir, err)
	}
	return m, nil
}

func (m *moduleTree) archive() ([]byte, error) {
	var buf bytes.Buffer
	zw := gzip.NewWriter(&buf)
	tw := tar.NewWriter(zw)
	var errs []error
	for _, f := range m.files {
		h := &tar.Header{Name: f.rel, Mode: 0o644, Size: int64(len(f.data)), Typeflag: tar.TypeReg}
		if f.dir {
			h.Name, h.Mode, h.Typeflag = f.rel+"/", 0o755, tar.TypeDir
		}
		errs = append(errs, tw.WriteHeader(h))
		_, err := tw.Write(f.data)
		errs = append(errs, err)
	}
	if err := errors.Join(append(errs, tw.Close(), zw.Close())...); err != nil {
		return nil, fmt.Errorf("pack the module: %w", err)
	}
	return buf.Bytes(), nil
}

// digest is the tree digest of rule 1 of the plan rules in contracts/README.md,
// which the controller and the agent compute.
func (m *moduleTree) digest() string {
	lines := map[string]string{}
	var paths []string
	for _, f := range m.files {
		if f.dir {
			continue
		}
		sum := sha256.Sum256(f.data)
		lines[f.rel] = hex.EncodeToString(sum[:]) + "  " + f.rel + "\n"
		paths = append(paths, f.rel)
	}
	slices.Sort(paths)
	var b strings.Builder
	for _, p := range paths {
		b.WriteString(lines[p])
	}
	sum := sha256.Sum256([]byte(b.String()))
	return "sha256:" + hex.EncodeToString(sum[:])
}

func (m *moduleTree) archiveName() string { return m.name + "-" + m.version + ".tar.gz" }

func (a *app) modulePack(args []string) error {
	fl := a.newFlagSet("fps module pack")
	output := fl.String("output", "", "archive `FILE` to write (default NAME-VERSION.tar.gz here)")
	pos, err := parse(fl, args)
	if err != nil {
		return err
	}
	if err := wantArgs("module pack", pos, "DIR"); err != nil {
		return err
	}
	dir := pos[0]
	var skip os.FileInfo
	if *output != "" {
		skip, _ = os.Stat(*output)
	}
	tree, err := readTree(dir, skip)
	if err != nil {
		return err
	}
	data, err := tree.archive()
	if err != nil {
		return err
	}
	out := firstNonEmpty(*output, tree.archiveName())
	if err := writeShared(out, data); err != nil {
		return fmt.Errorf("write the archive: %w", err)
	}
	next := a.self() + " module install " + shellWord(dir)
	if a.g.JSON {
		return printValue(a.env.Stdout, map[string]any{
			"name": tree.name, "version": tree.version, "file": out, "digest": tree.digest(),
			"left_out": append([]string{}, tree.left...), "next": next,
		})
	}
	files := 0
	for _, f := range tree.files {
		if !f.dir {
			files++
		}
	}
	a.printf("wrote %s: %s %s, %s files\ndigest: %s\n", out, tree.name, tree.version, strconv.Itoa(files), tree.digest())
	if len(tree.left) > 0 {
		a.printf("left out: %s\n", strings.Join(tree.left, ", "))
	}
	a.printf("Next: %s\n", next)
	return nil
}
