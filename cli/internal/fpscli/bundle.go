// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// The bundle is the directory that a user unpacks. It holds fps,
// fps-controller, fps-agent, the modules as one plain tree each below
// modules/, and SHA256SUMS. Plain trees serve both programs: the agent reads
// them as they are, and fps packs each one into the archive that the
// controller takes.

import (
	"archive/tar"
	"bufio"
	"bytes"
	"compress/gzip"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"strconv"
	"strings"
)

const (
	controllerName = "fps-controller"
	agentName      = "fps-agent"
	modulesName    = "modules"
	sumsName       = "SHA256SUMS"
	noticesName    = "notices"
	// minFree is the space that fps up wants in the state directory, for the
	// programs' data, the logs, and a first capture.
	minFree = 500 << 20
	// minKernel is the oldest kernel that the agent runs on.
	minKernelMajor, minKernelMinor = 6, 3
)

// checkPlatform fails on a system that cannot run the programs.
func checkPlatform(goos, goarch, release string) error {
	if goos != "linux" || goarch != "amd64" {
		return fmt.Errorf("FixingPointSystem runs on x86_64 Linux, and this computer is %s %s; use an x86_64 Linux machine or virtual machine", goos, goarch)
	}
	major, rest, _ := strings.Cut(strings.TrimSpace(release), ".")
	minor := rest
	if i := strings.IndexFunc(rest, func(r rune) bool { return r < '0' || r > '9' }); i >= 0 {
		minor = rest[:i]
	}
	ma, err1 := strconv.Atoi(major)
	mi, err2 := strconv.Atoi(minor)
	if err1 != nil || err2 != nil {
		return nil // the agent checks again and says what it found
	}
	if ma < minKernelMajor || (ma == minKernelMajor && mi < minKernelMinor) {
		return fmt.Errorf("the Linux kernel %s is too old, the agent needs %d.%d or newer; use a newer system, for example Ubuntu 24.04",
			strings.TrimSpace(release), minKernelMajor, minKernelMinor)
	}
	return nil
}

// bundle is an unpacked bundle directory.
type bundle struct {
	dir     string
	modules []string // names of the module trees
}

// openBundle checks the files beside the program.
func openBundle(exe string) (*bundle, error) {
	if p, err := filepath.EvalSymlinks(exe); err == nil {
		exe = p
	}
	b := &bundle{dir: filepath.Dir(exe)}
	again := "; unpack the whole download again and run ./fps up in that directory"
	for _, name := range []string{controllerName, agentName} {
		p := filepath.Join(b.dir, name)
		st, err := os.Stat(p)
		if err != nil || !st.Mode().IsRegular() {
			return nil, fmt.Errorf("the file %s is missing beside fps%s", p, again)
		}
		if st.Mode().Perm()&0o100 == 0 {
			return nil, fmt.Errorf("the file %s may not be run; allow it with: chmod +x %s", p, p)
		}
	}
	dir := filepath.Join(b.dir, modulesName)
	entries, _ := os.ReadDir(dir)
	for _, e := range entries {
		if !e.IsDir() || strings.HasPrefix(e.Name(), "_") || strings.HasPrefix(e.Name(), ".") {
			continue
		}
		if _, err := os.Stat(filepath.Join(dir, e.Name(), "manifest.yaml")); err == nil {
			b.modules = append(b.modules, e.Name())
		}
	}
	if len(b.modules) == 0 {
		return nil, fmt.Errorf("the directory %s holds no module%s", dir, again)
	}
	if err := verifySums(b.dir); err != nil {
		return nil, fmt.Errorf("%w%s", err, again)
	}
	return b, nil
}

// verifySums checks every file that SHA256SUMS in dir lists. A directory
// without that file has nothing to check.
func verifySums(dir string) error {
	f, err := os.Open(filepath.Join(dir, sumsName)) //nolint:gosec // G304: the file of the bundle
	if errors.Is(err, os.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	defer func() { _ = f.Close() }()
	sc := bufio.NewScanner(f)
	for sc.Scan() {
		sum, name, ok := strings.Cut(strings.TrimSpace(sc.Text()), " ")
		if !ok {
			continue
		}
		name = strings.TrimPrefix(strings.TrimLeft(name, " "), "*")
		if !filepath.IsLocal(name) {
			return fmt.Errorf("%s names a file outside the directory: %q", sumsName, name)
		}
		got, err := fileSum(filepath.Join(dir, name))
		if err != nil {
			return fmt.Errorf("a file of the download cannot be read: %w", err)
		}
		if got != strings.ToLower(sum) {
			return fmt.Errorf("the file %s is damaged or was changed, its checksum is not the one of %s", filepath.Join(dir, name), sumsName)
		}
	}
	return sc.Err()
}

func fileSum(path string) (string, error) {
	f, err := os.Open(path) //nolint:gosec // G304: a file of the bundle
	if err != nil {
		return "", err
	}
	defer func() { _ = f.Close() }()
	h := sha256.New()
	if _, err := io.Copy(h, f); err != nil {
		return "", err
	}
	return hex.EncodeToString(h.Sum(nil)), nil
}

// skipped reports whether a directory of a module tree holds build output,
// which a module archive leaves out.
func skipped(name string) bool { return name == "target" || name == "__pycache__" }

// walkModule calls fn for every directory and regular file of a module tree,
// with its slash separated path below the tree.
func walkModule(root string, fn func(rel string, dir bool, data []byte) error) error {
	fsys := os.DirFS(root)
	return fs.WalkDir(fsys, ".", func(path string, e fs.DirEntry, err error) error {
		switch {
		case err != nil:
			return err
		case path == ".":
			return nil
		case e.IsDir() && skipped(e.Name()):
			return fs.SkipDir
		case e.IsDir():
			return fn(path, true, nil)
		case !e.Type().IsRegular():
			return fmt.Errorf("%s is not a regular file", filepath.Join(root, path))
		}
		data, err := fs.ReadFile(fsys, path)
		if err != nil {
			return err
		}
		return fn(path, false, data)
	})
}

// sameModule reports whether two module trees hold the same files.
func sameModule(a, b string) (bool, error) {
	one, err := packModule(a)
	if err != nil {
		return false, err
	}
	two, err := packModule(b)
	return bytes.Equal(one, two), err
}

// packModule returns the archive of a module tree, with manifest.yaml at its
// root.
func packModule(root string) ([]byte, error) {
	var buf bytes.Buffer
	zw := gzip.NewWriter(&buf)
	tw := tar.NewWriter(zw)
	err := walkModule(root, func(rel string, dir bool, data []byte) error {
		h := &tar.Header{Name: rel, Mode: 0o644, Size: int64(len(data)), Typeflag: tar.TypeReg}
		if dir {
			h.Name, h.Mode, h.Typeflag = rel+"/", 0o755, tar.TypeDir
		}
		if err := tw.WriteHeader(h); err != nil {
			return err
		}
		_, err := tw.Write(data)
		return err
	})
	if err := errors.Join(err, tw.Close(), zw.Close()); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// copyModule replaces the tree dst with a copy of the tree src.
func copyModule(src, dst string) error {
	if err := os.MkdirAll(filepath.Dir(dst), 0o700); err != nil {
		return err
	}
	tmp, err := os.MkdirTemp(filepath.Dir(dst), ".new-*")
	if err != nil {
		return err
	}
	defer func() { _ = os.RemoveAll(tmp) }()
	err = walkModule(src, func(rel string, dir bool, data []byte) error {
		p := filepath.Join(tmp, filepath.FromSlash(rel))
		if dir {
			return os.Mkdir(p, 0o700)
		}
		return os.WriteFile(p, data, 0o600)
	})
	if err != nil {
		return err
	}
	if err := os.RemoveAll(dst); err != nil {
		return err
	}
	return os.Rename(tmp, dst)
}
