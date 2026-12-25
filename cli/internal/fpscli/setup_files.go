// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// How setup reads a bundle as root and writes files. Every write makes a new
// file with a new name and renames it into place, so it never goes through a
// link that somebody else put there.

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
)

// bundleRule is the rule in words, for the messages and the wiki.
const bundleRule = "setup runs as root, so only root and you may be able to change what it installs: " +
	"the files of the bundle, its directory, and every directory above it must belong to root or to you, " +
	"and no other user may write to them (a shared directory with the sticky bit, such as /tmp, may be above it)"

// sumList maps each file of SHA256SUMS to its checksum.
type sumList map[string]string

// readSums reads SHA256SUMS, which must exist, and returns its entries and the
// checksum of the file itself.
func readSums(dir string) (sumList, string, error) {
	f, err := openNoFollow(filepath.Join(dir, sumsName))
	if errors.Is(err, os.ErrNotExist) {
		return nil, "", fmt.Errorf("%s has no %s, so setup cannot check what it would install; unpack the whole download again", dir, sumsName)
	}
	if err != nil {
		return nil, "", err
	}
	defer func() { _ = f.Close() }()
	if st, err := f.Stat(); err != nil || !st.Mode().IsRegular() {
		return nil, "", fmt.Errorf("%s is not a regular file", f.Name())
	}
	data, err := io.ReadAll(io.LimitReader(f, 1<<20))
	if err != nil {
		return nil, "", err
	}
	sums := sumList{}
	for _, line := range strings.Split(string(data), "\n") {
		sum, name, ok := strings.Cut(strings.TrimSpace(line), " ")
		if !ok {
			continue
		}
		name = strings.TrimPrefix(strings.TrimLeft(name, " "), "*")
		name = strings.TrimPrefix(name, "./")
		if !filepath.IsLocal(name) {
			return nil, "", fmt.Errorf("%s names a file outside the directory: %q", sumsName, name)
		}
		sums[name] = strings.ToLower(sum)
	}
	total := sha256.Sum256(data)
	return sums, hex.EncodeToString(total[:]), nil
}

// installSet is what setup copies out of a bundle.
type installSet struct {
	dir     string // the bundle, with links resolved
	sums    sumList
	id      string   // checksum of SHA256SUMS
	modules []string // names of the module trees
	// dirs and files are slash separated paths below dir, parents first.
	dirs  []string
	files []string
}

// readBundle lists what setup installs and checks it against SHA256SUMS.
func readBundle(exe string) (*installSet, error) {
	b, err := openBundle(exe)
	if err != nil {
		return nil, errors.New(strings.ReplaceAll(err.Error(), "./fps up", "sudo ./fps setup"))
	}
	set := &installSet{dir: b.dir, modules: b.modules, files: []string{"fps", controllerName, agentName}, dirs: []string{modulesName}}
	if set.sums, set.id, err = readSums(b.dir); err != nil {
		return nil, err
	}
	for _, name := range b.modules {
		root := modulesName + "/" + name
		set.dirs = append(set.dirs, root)
		err := walkModule(filepath.Join(b.dir, modulesName, name), func(rel string, dir bool, _ []byte) error {
			if dir {
				set.dirs = append(set.dirs, root+"/"+rel)
			} else {
				set.files = append(set.files, root+"/"+rel)
			}
			return nil
		})
		if err != nil {
			return nil, fmt.Errorf("read the module %s: %w", name, err)
		}
	}
	for _, rel := range set.files {
		want, ok := set.sums[rel]
		if !ok {
			return nil, fmt.Errorf("the file %s is not listed in %s, so setup does not install it; unpack the whole download again into an empty directory", filepath.Join(b.dir, rel), sumsName)
		}
		got, err := fileSum(filepath.Join(b.dir, filepath.FromSlash(rel)))
		if err != nil {
			return nil, err
		}
		if got != want {
			return nil, fmt.Errorf("the file %s is damaged or was changed; unpack the whole download again", filepath.Join(b.dir, rel))
		}
	}
	return set, nil
}

// checkOwned fails unless only root and the users of uids can change path.
// parent allows the sticky bit of a shared directory.
func (a *app) checkOwned(ctx context.Context, path string, uids []int, parent bool) error {
	fi, err := os.Lstat(path)
	if err != nil {
		return err
	}
	uid, gid, ok := owner(fi)
	if !ok {
		return fmt.Errorf("cannot tell who owns %s", path)
	}
	if fi.Mode()&os.ModeSymlink != 0 {
		return fmt.Errorf("%s is a link, and setup does not follow it", path)
	}
	if !slices.Contains(uids, uid) {
		return fmt.Errorf("%s belongs to another user (user id %d)", path, uid)
	}
	sticky := parent && fi.IsDir() && fi.Mode()&os.ModeSticky != 0
	perm := fi.Mode().Perm()
	if sticky || perm&0o022 == 0 {
		return nil
	}
	if perm&0o002 != 0 {
		return fmt.Errorf("every user of this computer can write to %s; take that away with: chmod o-w %s", path, path)
	}
	// Many systems give each user a group of their own and let it write.
	if hasACL(path) || !a.privateGroup(ctx, gid, uid) {
		return fmt.Errorf("other users of the group of %s can write to it; take that away with: chmod g-w %s", path, path)
	}
	return nil
}

// privateGroup reports whether nobody but the user uid is in the group gid.
func (a *app) privateGroup(ctx context.Context, gid, uid int) bool {
	h := a.host()
	line, err := h.run(ctx, "getent", "passwd", strconv.Itoa(uid))
	if err != nil {
		return false
	}
	name, _, _ := strings.Cut(string(line), ":")
	members, err := a.groupMembers(ctx, strconv.Itoa(gid))
	if err != nil {
		return false
	}
	for _, m := range members {
		if m != name {
			return false
		}
	}
	return true
}

// groupMembers returns the users of a group, named or by id: those that the
// group lists and those that have it as their own.
func (a *app) groupMembers(ctx context.Context, group string) ([]string, error) {
	h := a.host()
	line, err := h.run(ctx, "getent", "group", group)
	if err != nil {
		return nil, err
	}
	f := strings.Split(strings.TrimSpace(string(line)), ":")
	if len(f) < 4 {
		return nil, fmt.Errorf("unexpected answer of getent for the group %s", group)
	}
	var out []string
	if f[3] != "" {
		out = strings.Split(f[3], ",")
	}
	all, err := h.run(ctx, "getent", "passwd")
	if err != nil {
		return nil, err
	}
	for _, l := range strings.Split(string(all), "\n") {
		if p := strings.Split(l, ":"); len(p) > 3 && p[3] == f[2] && !slices.Contains(out, p[0]) {
			out = append(out, p[0])
		}
	}
	return out, nil
}

// checkDirs applies bundleRule to the directory of the bundle and to every
// directory above it.
func (a *app) checkDirs(ctx context.Context, dir string, uids []int) error {
	if err := a.checkOwned(ctx, dir, uids, false); err != nil {
		return fmt.Errorf("%w\n%s", err, bundleRule)
	}
	for p := filepath.Dir(dir); ; p = filepath.Dir(p) {
		if err := a.checkOwned(ctx, p, uids, true); err != nil {
			return fmt.Errorf("%w\n%s\nAn easy way: unpack the download in your home directory", err, bundleRule)
		}
		if p == filepath.Dir(p) {
			return nil
		}
	}
}

// checkBundle applies bundleRule to the files that setup installs.
func (a *app) checkBundle(ctx context.Context, set *installSet, uids []int) error {
	paths := []string{filepath.Join(set.dir, sumsName)}
	for _, rel := range append(slices.Clone(set.dirs), set.files...) {
		paths = append(paths, filepath.Join(set.dir, filepath.FromSlash(rel)))
	}
	for _, p := range paths {
		if err := a.checkOwned(ctx, p, uids, false); err != nil {
			return fmt.Errorf("%w\n%s", err, bundleRule)
		}
	}
	return nil
}

// copyChecked copies src to dst, which gets the mode, checks the checksum of
// the copy, and only then renames it into place.
func (a *app) copyChecked(src, dst, sum string, mode os.FileMode) error {
	in, err := openNoFollow(src)
	if err != nil {
		return err
	}
	defer func() { _ = in.Close() }()
	if st, err := in.Stat(); err != nil || !st.Mode().IsRegular() {
		return fmt.Errorf("%s is not a regular file", src)
	}
	out, err := os.CreateTemp(filepath.Dir(dst), ".new-*")
	if err != nil {
		return err
	}
	defer func() { _ = os.Remove(out.Name()) }() // gone after the rename
	_, err = io.Copy(out, in)
	if err := errors.Join(err, out.Chmod(mode), a.host().sync(out), out.Close()); err != nil {
		return err
	}
	got, err := fileSum(out.Name())
	if err != nil {
		return err
	}
	if got != sum {
		return fmt.Errorf("the copy of %s does not have the checksum of %s: the file changed while setup read it", src, sumsName)
	}
	return a.rename(out.Name(), dst)
}

// syncDir puts the names that a directory holds on the disk.
func (a *app) syncDir(path string) error {
	f, err := openDir(path)
	if err != nil {
		return err
	}
	return errors.Join(a.host().sync(f), f.Close())
}

// rename renames and puts the new name on the disk before anything that
// relies on it, so that a loss of power keeps the order.
func (a *app) rename(oldpath, newpath string) error {
	if err := a.host().rename(oldpath, newpath); err != nil {
		return err
	}
	if err := a.syncDir(filepath.Dir(newpath)); err != nil {
		return err
	}
	if from := filepath.Dir(oldpath); from != filepath.Dir(newpath) {
		return a.syncDir(from)
	}
	return nil
}

// writeFile replaces path with a new file of the given mode and owner.
func (a *app) writeFile(path string, data []byte, mode os.FileMode, uid, gid int) error {
	f, err := os.CreateTemp(filepath.Dir(path), ".new-*")
	if err != nil {
		return err
	}
	defer func() { _ = os.Remove(f.Name()) }()
	_, err = f.Write(data)
	// Owner and mode are set on the open file: in a directory of a service
	// user, the name can stand for something else a moment later.
	if err := errors.Join(err, a.host().chown(f, uid, gid), f.Chmod(mode), a.host().sync(f), f.Close()); err != nil {
		return err
	}
	return a.rename(f.Name(), path)
}

// removeIfThere removes the file at the logical path p, if there is one, and
// puts that on the disk.
func (a *app) removeIfThere(p string) error {
	if err := os.Remove(a.at(p)); err != nil {
		if errors.Is(err, fs.ErrNotExist) {
			return nil
		}
		return err
	}
	return a.syncDir(filepath.Dir(a.at(p)))
}

// leftovers are the temporary names that a setup that was killed leaves. A
// name in a directory that others use counts only when setup wrote it.
func (a *app) leftovers() []string {
	var out []string
	for _, pattern := range []string{
		optDir + "/*.new", modulesDir + "/.new-*", modulesDir + "/.old-*",
		etcDir + "/.new-[0-9]*", setupData + "/.new-[0-9]*", unitDir + "/.new-[0-9]*", linkPath + ".new",
	} {
		found, _ := filepath.Glob(a.at(pattern))
		for _, p := range found {
			switch {
			case strings.HasPrefix(pattern, unitDir):
				data, err := readSmall(p)
				if err != nil || !strings.HasPrefix(string(data), unitMark) && !strings.HasPrefix(unitMark, string(data)) {
					continue
				}
			case strings.HasPrefix(pattern, linkPath):
				if target, err := os.Readlink(p); err != nil || !strings.HasPrefix(target, optDir+"/") {
					continue
				}
			}
			out = append(out, p)
		}
	}
	return out
}

// replaceLink points the link at target in one step.
func (a *app) replaceLink(target, link string) error {
	tmp := link + ".new"
	if err := os.Remove(tmp); err != nil && !errors.Is(err, fs.ErrNotExist) {
		return err
	}
	if err := os.Symlink(target, tmp); err != nil {
		return err
	}
	return a.rename(tmp, link)
}

// readSmall reads a regular file of at most 1 MB and does not follow a link.
func readSmall(path string) ([]byte, error) {
	f, err := openNoFollow(path)
	if err != nil {
		return nil, err
	}
	defer func() { _ = f.Close() }()
	if st, err := f.Stat(); err != nil || !st.Mode().IsRegular() {
		return nil, fmt.Errorf("%s is not a regular file", path)
	}
	return io.ReadAll(io.LimitReader(f, 1<<20))
}

// openDir opens the directory path, whose parent only root can change.
func openDir(path string) (*os.File, error) {
	f, err := openNoFollow(path)
	if err != nil {
		return nil, err
	}
	if st, err := f.Stat(); err != nil || !st.IsDir() {
		_ = f.Close()
		return nil, fmt.Errorf("%s is not a directory", path)
	}
	return f, nil
}

// readBelow reads the regular file rel, of at most 1 MB, below the directory
// dir of a service user. No part of the path may be a link.
func readBelow(dir, rel string) ([]byte, error) {
	f, err := openDir(dir)
	if err != nil {
		return nil, err
	}
	for _, name := range strings.Split(rel, "/") {
		next, err := openAt(f, name, os.O_RDONLY, 0)
		_ = f.Close()
		if err != nil {
			return nil, err
		}
		f = next
	}
	defer func() { _ = f.Close() }()
	if st, err := f.Stat(); err != nil || !st.Mode().IsRegular() {
		return nil, fmt.Errorf("%s is not a regular file", f.Name())
	}
	return io.ReadAll(io.LimitReader(f, 1<<20))
}

// copyData copies the regular files and directories of src into dst with their
// modes and owners, without the top entries that skip names. The copy is on the
// disk when it returns. One of the two
// belongs to a service user, so every entry is opened from the open handle of
// its directory without following a link, and nothing is done by path.
func (a *app) copyData(src, dst string, skip ...string) error {
	from, err := openDir(src)
	if err != nil {
		return err
	}
	defer func() { _ = from.Close() }()
	to, err := openDir(dst)
	if err != nil {
		return err
	}
	defer func() { _ = to.Close() }()
	if err := a.copyTree(from, to, skip); err != nil {
		return err
	}
	return a.host().sync(to)
}

func (a *app) copyTree(from, to *os.File, skip []string) error {
	names, err := from.Readdirnames(-1)
	if err != nil {
		return err
	}
	for _, name := range names {
		if slices.Contains(skip, name) {
			continue
		}
		if err := a.copyEntry(from, to, name); err != nil {
			return err
		}
	}
	return nil
}

// copyEntry copies one entry. Links, sockets, and pipes stay behind.
func (a *app) copyEntry(from, to *os.File, name string) error {
	in, err := openAt(from, name, os.O_RDONLY, 0)
	if notForCopy(err) {
		return nil
	}
	if err != nil {
		return err
	}
	defer func() { _ = in.Close() }()
	fi, err := in.Stat()
	if err != nil {
		return err
	}
	var out *os.File
	switch {
	case fi.IsDir():
		// A directory that is there already is taken only when it is a real
		// one: opening a link fails.
		if err := mkdirAt(to, name, 0o700); err != nil && !errors.Is(err, fs.ErrExist) {
			return err
		}
		if out, err = openAt(to, name, os.O_RDONLY, 0); err != nil {
			return fmt.Errorf("%s is in the way and is not a directory: %w", filepath.Join(to.Name(), name), err)
		}
		defer func() { _ = out.Close() }()
		if st, err := out.Stat(); err != nil || !st.IsDir() {
			return fmt.Errorf("%s is in the way and is not a directory", out.Name())
		}
		if err := a.copyTree(in, out, nil); err != nil {
			return err
		}
	case fi.Mode().IsRegular():
		if links(fi) > 1 {
			return fmt.Errorf("%s has a second name (a hard link), which the controller never makes; remove it", in.Name())
		}
		if out, err = openAt(to, name, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o600); err != nil {
			return err
		}
		defer func() { _ = out.Close() }()
		if _, err := io.Copy(out, in); err != nil {
			return err
		}
	default:
		return nil
	}
	uid, gid, _ := owner(fi)
	if err := errors.Join(a.host().chown(out, uid, gid), out.Chmod(fi.Mode().Perm())); err != nil {
		return err
	}
	return a.host().sync(out)
}

// clearDir removes what dir holds, without the entries that keep names. A link
// is removed and not followed.
func clearDir(dir string, keep ...string) error {
	entries, err := os.ReadDir(dir)
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	if err != nil {
		return err
	}
	var errs []error
	for _, e := range entries {
		if !slices.Contains(keep, e.Name()) {
			errs = append(errs, os.RemoveAll(filepath.Join(dir, e.Name())))
		}
	}
	return errors.Join(errs...)
}
