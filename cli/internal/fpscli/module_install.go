// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// fps module install checks a module, uploads it, and places its tree where the
// local agent reads it. The API of the controller does not say which files a
// version holds, so fps learns that from the index of a registry on this
// computer, or from its own note of what it uploaded.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
)

const (
	// registryIndex is the index of the module registry below the data
	// directory of a controller.
	registryIndex = "modules/index.json"
	// uploadsName is the note of what this user uploaded, beside the history.
	uploadsName = "modules.json"
)

// install is one fps module install.
type moduleInstaller struct {
	a     *app
	dir   string
	tree  *moduleTree
	force bool
	bump  bool
	run   bool
	// flags are the global flags of the command line, which a printed command
	// repeats.
	flags []string
}

func (a *app) moduleInstall(ctx context.Context, args []string) error {
	fl := a.newFlagSet("fps module install")
	force := fl.Bool("force", false, "upload although the check failed")
	bump := fl.Bool("bump", false, "when the version is taken by other files, raise the patch number in manifest.yaml")
	run := fl.Bool("run", false, "then run the test of the module, follow it, and exit by its outcome")
	pos, err := parse(fl, args)
	if err != nil {
		return err
	}
	if err := wantArgs("module install", pos, "DIR"); err != nil {
		return err
	}
	in := &moduleInstaller{a: a, dir: pos[0], force: *force, bump: *bump, run: *run, flags: a.givenFlags()}
	if err := in.check(ctx); err != nil {
		return err
	}
	if in.tree, err = readTree(in.dir, nil); err != nil {
		return err
	}
	if err := a.unfinished(); err != nil {
		return err
	}
	c, err := a.newClient()
	if err != nil {
		return err
	}
	list := in.listAgents(ctx, c)
	if in.run && !a.local && !in.sent(list) {
		return usagef("--run needs the module at an agent, and no agent of %s takes this one from its controller. Start a controller here with %s up, or install without --run, which prints how to copy the module", a.g.URL, a.self())
	}
	if err := in.upload(ctx, c); err != nil {
		return err
	}
	switch {
	case a.system != nil && a.env.Geteuid() != 0:
		// The agent of this computer needs no file when it takes the module.
		if !in.sent(list) {
			return in.askRoot(ctx, c)
		}
	case a.system != nil:
		err = in.placeSystem()
	case a.local:
		err = in.placeLocal()
	default:
		err = in.sayCopy(list)
	}
	if err != nil {
		return err
	}
	return in.finish(ctx, c)
}

// check runs the check of the agent and refuses a module with an error.
func (in *moduleInstaller) check(ctx context.Context) error {
	a := in.a
	// With --json standard output is the one document of install.
	out := a.env.Stdout
	if a.g.JSON {
		out = a.env.Stderr
	}
	code, err := a.agentModule(ctx, "check", []string{in.dir}, agentHints{w: out, self: a.self()})
	switch {
	case ctx.Err() != nil:
		return ctx.Err()
	case in.force && (err != nil || code != 0):
		if err != nil {
			a.eprintf("fps: %v\n", err)
		}
		a.eprintf("fps: the check did not pass, and --force uploads the module anyway\n")
		return nil
	case err != nil:
		return fmt.Errorf("the module was not checked, so nothing was uploaded: %w; --force uploads it without a check", err)
	case code != 0:
		a.eprintf("fps: the check did not pass, so nothing was uploaded\nNext: correct what is named above, then run this command again, or add --force to upload it as it is\n")
		return exitStatus(code)
	}
	return nil
}

// upload gives the tree to the controller. A version that the controller has
// with the same files is fine.
func (in *moduleInstaller) upload(ctx context.Context, c *Client) error {
	a := in.a
	for tries := 0; ; tries++ {
		data, err := in.tree.archive()
		if err != nil {
			return err
		}
		_, err = c.fetch(ctx, request{method: http.MethodPost, path: "/modules", body: data, ctype: "application/gzip"})
		var apiErr *APIError
		switch {
		case err == nil:
			a.noteUpload(in.uploadKey(c), in.tree.digest())
			in.say("uploaded %s %s\n", in.tree.name, in.tree.version)
			return nil
		case !errors.As(err, &apiErr) || apiErr.Status != http.StatusConflict:
			return err
		}
		have, why := in.controllerDigest(c)
		if have == in.tree.digest() {
			in.say("the controller already has %s %s with these files\n", in.tree.name, in.tree.version)
			return nil
		}
		next, ok := nextPatch(in.tree.version)
		manifest := filepath.Join(in.dir, "manifest.yaml")
		if !in.bump || !ok || tries >= 100 {
			if !ok {
				next = "a higher one"
			}
			return &outcomeError{msg: in.taken(have, why, manifest, next)}
		}
		if err := bumpManifest(manifest); err != nil {
			return err
		}
		old := in.tree.version
		if in.tree, err = readTree(in.dir, nil); err != nil {
			return err
		}
		if in.tree.version != next {
			return fmt.Errorf("could not raise the version in %s; raise it by hand", manifest)
		}
		in.say("%s is taken by other files: raised the version %s to %s in %s\n", old, old, next, manifest)
	}
}

// say prints progress, which --json keeps off standard output.
func (in *moduleInstaller) say(format string, args ...any) {
	if in.a.g.JSON {
		in.a.eprintf(format, args...)
		return
	}
	in.a.printf(format, args...)
}

var versionPatch = regexp.MustCompile(`^(\d+\.\d+\.)(\d+)(.*)$`)

// nextPatch raises the patch number of a semantic version.
func nextPatch(version string) (string, bool) {
	m := versionPatch.FindStringSubmatch(version)
	if m == nil {
		return "", false
	}
	n, err := strconv.ParseUint(m[2], 10, 63)
	if err != nil {
		return "", false
	}
	return m[1] + strconv.FormatUint(n+1, 10) + m[3], true
}

var versionLine = regexp.MustCompile(`(?m)^(version:[ \t]*["']?)(\d+\.\d+\.\d+)`)

// bumpManifest raises the patch number of the version line and changes no
// other byte of the file.
func bumpManifest(path string) error {
	st, err := os.Lstat(path)
	if err != nil || !st.Mode().IsRegular() {
		return fmt.Errorf("%s is not a regular file", path)
	}
	data, err := os.ReadFile(path) //nolint:gosec // G304: the manifest of the module
	if err != nil {
		return err
	}
	at := versionLine.FindSubmatchIndex(data)
	if at == nil {
		return fmt.Errorf("%s has no line `version: X.Y.Z`; raise the version by hand", path)
	}
	next, ok := nextPatch(string(data[at[4]:at[5]]))
	if !ok {
		return fmt.Errorf("cannot raise the version in %s; raise it by hand", path)
	}
	out := slices.Concat(data[:at[4]], []byte(next), data[at[5]:])
	// The file stays itself, with its owner and mode, also under sudo.
	return os.WriteFile(path, out, st.Mode().Perm()) //nolint:gosec // G306: the mode that the file has
}

func (in *moduleInstaller) uploadKey(c *Client) string {
	return c.base.String() + " " + in.tree.name + " " + in.tree.version
}

// taken says that the controller has the version, and what to do. have is its
// digest, or "" when nothing tells it, and why is then the reason when the
// registry is one that fps reads.
func (in *moduleInstaller) taken(have string, why error, manifest, next string) string {
	a := in.a
	has := fmt.Sprintf("the controller already has %s %s", in.tree.name, in.tree.version)
	bump := a.self() + " module install --bump " + shellWord(in.dir)
	switch {
	case have != "":
		return fmt.Sprintf("%s, with other files. A version never changes: raise `version` in %s, for example to %s, or run: %s", has, manifest, next, bump)
	case a.system != nil && a.env.Geteuid() != 0:
		return fmt.Sprintf("%s, and only root can read which files it holds. Run: sudo %s module install %s", has, a.self(), shellWord(in.dir))
	case a.system != nil:
		return fmt.Sprintf("%s, and fps cannot read which files it holds, so no tree was placed: %v. Correct data_dir in %s, which names the directory that holds %s, and run this again; or send the files as version %s with: sudo %s",
			has, why, a.at(configPath), registryIndex, next, bump)
	case why != nil:
		return fmt.Sprintf("%s, and fps cannot read which files it holds: %v. To send the files as version %s, run: %s", has, why, next, bump)
	}
	return fmt.Sprintf("%s, and its API does not tell which files it holds; this computer did not send these. To send them as version %s, run: %s", has, next, bump)
}

// systemDataDir is the data directory of the controller of the permanent
// install, as its configuration names it.
func (a *app) systemDataDir() (string, error) {
	data, err := readSmall(a.at(configPath))
	if errors.Is(err, fs.ErrNotExist) {
		return ctlData, nil
	}
	if err != nil {
		return "", err
	}
	dir := yamlValue(data, "data_dir")
	switch {
	case dir == "":
		return ctlData, nil
	case !filepath.IsAbs(dir):
		return "", fmt.Errorf("data_dir %q in %s is not an absolute path", dir, a.at(configPath))
	}
	return dir, nil
}

// readIndex returns the digest of the version in the registry that fps can
// read on this computer. Both are empty when there is no such registry.
func (in *moduleInstaller) readIndex() (string, error) {
	a := in.a
	var path string
	var data []byte
	var err error
	switch {
	case a.system != nil:
		if a.env.Geteuid() != 0 {
			return "", nil
		}
		dir, derr := a.systemDataDir()
		if derr != nil {
			return "", derr
		}
		path = filepath.Join(a.at(dir), registryIndex)
		data, err = readBelow(a.at(dir), registryIndex)
	case a.local:
		_, d := a.localInstall()
		path = d.path("data/" + registryIndex)
		data, err = os.ReadFile(path) //nolint:gosec // G304: the registry of fps up
	default:
		return "", nil
	}
	var index struct {
		Modules []struct{ Name, Version, Digest string } `json:"modules"`
	}
	if err == nil {
		err = json.Unmarshal(data, &index)
	}
	if err != nil {
		return "", fmt.Errorf("read %s: %w", path, err)
	}
	for _, m := range index.Modules {
		if m.Name == in.tree.name && m.Version == in.tree.version {
			return m.Digest, nil
		}
	}
	return "", fmt.Errorf("%s does not list the version", path)
}

// controllerDigest returns the tree digest of the version that the controller
// has, or "" when nothing on this computer tells it, with the reason when its
// registry was to be read.
func (in *moduleInstaller) controllerDigest(c *Client) (string, error) {
	digest, err := in.readIndex()
	if digest == "" {
		digest = in.a.uploads()[in.uploadKey(c)]
	}
	return digest, err
}

func (a *app) uploadsPath() string {
	h := a.historyPath()
	if h == "" {
		return ""
	}
	return filepath.Join(filepath.Dir(h), uploadsName)
}

func (a *app) uploads() map[string]string {
	out := map[string]string{}
	if data, err := os.ReadFile(a.uploadsPath()); err == nil {
		_ = json.Unmarshal(data, &out)
	}
	return out
}

// noteUpload remembers the files of an upload. A failure only costs a later
// answer, so it is a warning.
func (a *app) noteUpload(key, digest string) {
	path := a.uploadsPath()
	if path == "" {
		return
	}
	all := a.uploads()
	all[key] = digest
	data, err := json.MarshalIndent(all, "", "  ")
	if err == nil {
		err = os.MkdirAll(filepath.Dir(path), 0o700)
	}
	if err == nil {
		err = writePrivate(path, append(data, '\n'))
	}
	if err != nil {
		a.eprintf("fps: warning: could not note the upload in %s: %v\n", path, err)
	}
}

// treeWriter writes the files of a placed tree.
type treeWriter struct {
	dirMode, fileMode os.FileMode
	write             func(path string, data []byte, mode os.FileMode) error
	rename            func(oldpath, newpath string) error
}

// place replaces the tree parent/name in one step, so that an agent reads the
// old one or the new one and never a half of each. It does nothing when the
// files are the same.
func (w treeWriter) place(parent string, tree *moduleTree) error {
	dst := filepath.Join(parent, tree.name)
	if st, err := os.Lstat(dst); err == nil && st.IsDir() {
		if have, err := readPlaced(dst); err == nil && have == tree.digest() {
			return nil
		}
	}
	// The names that setup removes, so a killed install leaves nothing behind.
	stage, err := os.MkdirTemp(parent, ".new-*")
	if err != nil {
		return err
	}
	// After the replacement the stage holds the old tree.
	defer func() { _ = os.RemoveAll(stage) }()
	if err := os.Chmod(stage, w.dirMode); err != nil {
		return err
	}
	for _, f := range tree.files {
		p := filepath.Join(stage, filepath.FromSlash(f.rel))
		if f.dir {
			err = errors.Join(os.Mkdir(p, w.dirMode), os.Chmod(p, w.dirMode))
		} else {
			err = w.write(p, f.data, w.fileMode)
		}
		if err != nil {
			return err
		}
	}
	if _, err := os.Lstat(dst); errors.Is(err, fs.ErrNotExist) {
		return w.rename(stage, dst)
	}
	err = exchange(stage, dst)
	if errors.Is(err, errors.ErrUnsupported) {
		// A file system without the exchange: the tree is gone for a moment,
		// and never half there.
		old := filepath.Join(parent, ".old-"+filepath.Base(stage))
		if err := w.rename(dst, old); err != nil {
			return err
		}
		defer func() { _ = os.RemoveAll(old) }()
		return w.rename(stage, dst)
	}
	return err
}

// readPlaced returns the digest of every file of a tree, also of those that an
// archive leaves out, as the agent does.
func readPlaced(dir string) (string, error) {
	var tree moduleTree
	err := walkAll(dir, func(rel string, data []byte) {
		tree.files = append(tree.files, treeFile{rel: rel, data: data})
	})
	return tree.digest(), err
}

func walkAll(dir string, fn func(rel string, data []byte)) error {
	root, err := os.OpenRoot(dir)
	if err != nil {
		return err
	}
	defer func() { _ = root.Close() }()
	return fs.WalkDir(root.FS(), ".", func(p string, e fs.DirEntry, err error) error {
		if err != nil || e.IsDir() {
			return err
		}
		if !e.Type().IsRegular() {
			return fmt.Errorf("%s is not a regular file", p)
		}
		data, err := fs.ReadFile(root.FS(), p)
		fn(p, data)
		return err
	})
}

func (in *moduleInstaller) placeLocal() error {
	_, d := in.a.localInstall()
	parent := d.path(modulesName)
	if err := os.MkdirAll(parent, 0o700); err != nil {
		return err
	}
	w := treeWriter{
		dirMode: 0o700, fileMode: 0o600, rename: os.Rename,
		write: func(path string, data []byte, mode os.FileMode) error { return os.WriteFile(path, data, mode) },
	}
	if err := w.place(parent, in.tree); err != nil {
		return fmt.Errorf("give the module to the local agent: %w", err)
	}
	in.say("the local agent reads it from %s\n", filepath.Join(parent, in.tree.name))
	return nil
}

// placeSystem places the tree for the agent of the permanent install, under
// the lock of setup and uninstall.
func (in *moduleInstaller) placeSystem() error {
	a := in.a
	lock, err := (&installer{a: a}).lock()
	if err != nil {
		return err
	}
	defer func() { _ = lock.Close() }()
	if a.permanent() == nil {
		return errors.New("the permanent install changed while fps was at work; run this command again")
	}
	parent := a.at(modulesDir)
	w := treeWriter{
		dirMode: 0o755, fileMode: 0o644, rename: a.rename,
		write: func(path string, data []byte, mode os.FileMode) error { return a.writeFile(path, data, mode, 0, 0) },
	}
	if err := errors.Join(w.place(parent, in.tree), a.syncDir(parent)); err != nil {
		return fmt.Errorf("give the module to the agent: %w", err)
	}
	in.say("the agent reads it from %s\n", filepath.Join(parent, in.tree.name))
	return nil
}

// givenFlags are the global flags that a later command needs again, those that
// no variable of the environment holds.
func (a *app) givenFlags() []string {
	var out []string
	add := func(flag, value, env string) {
		if value != "" && value != a.env.Getenv(env) {
			out = append(out, flag, shellWord(value))
		}
	}
	add("--url", a.g.URL, "FPS_URL")
	add("--token-file", a.g.TokenFile, "FPS_TOKEN_FILE")
	add("--ca-file", a.g.CAFile, "FPS_CA_FILE")
	if a.g.InsecureHTTP && !truthy(a.env.Getenv("FPS_INSECURE_HTTP")) {
		out = append(out, "--insecure-http")
	}
	return out
}

// askRoot prints the command that places the tree, which only root can do.
func (in *moduleInstaller) askRoot(ctx context.Context, c *Client) error {
	a := in.a
	exe := a.at(linkPath)
	mine, err1 := os.Stat(a.env.Executable)
	theirs, err2 := os.Stat(exe)
	if err1 != nil || err2 != nil || !os.SameFile(mine, theirs) {
		exe = a.env.Executable
	}
	dir, err := filepath.Abs(in.dir)
	if err != nil {
		return err
	}
	// sudo drops the variables, so the command names what they held.
	words := []string{"sudo", shellWord(exe)}
	if a.g.URL != a.system.url() {
		words = append(words, "--url", shellWord(a.g.URL))
	}
	words = append(words, "module", "install")
	if in.force {
		words = append(words, "--force")
	}
	if in.run {
		words = append(words, "--run")
	}
	command := strings.Join(append(words, shellWord(dir)), " ")
	list := in.listAgents(ctx, c)
	test, err := in.writeTest(list)
	noAgent := errors.Is(err, errNoAgent)
	if err != nil && !noAgent {
		a.eprintf("fps: warning: %v\n", err)
	}
	if a.g.JSON {
		return printValue(a.env.Stdout, map[string]any{
			"name": in.tree.name, "version": in.tree.version, "digest": in.tree.digest(),
			"placed": false, "test_file": test, "next": command,
		})
	}
	a.printf("The agent does not have it yet: only root writes %s.\n", a.at(modulesDir))
	if test != "" && !in.run {
		a.printf("After the next command, run the test %s with:\n  %s\n", test, in.runCommand(test, in.runAgent(list)))
	}
	if noAgent {
		a.printf("No agent is online, so no test file is written yet; the next command writes the test file.\n")
	}
	a.printf("Next: %s\n", command)
	return nil
}

// sendable reports whether an agent can take the module from its controller. An
// agent refuses a module with an extension, and one whose native functions it
// holds. fps does not know the names of those, and each of them lists functions
// in its manifest, so it counts every module with functions as one.
func (m *moduleTree) sendable() bool {
	return m.file("extension.wasm") == nil && !ownFunctions.Match(m.file("manifest.yaml"))
}

// ownFunctions matches the key functions of a manifest, unless its list is empty.
var ownFunctions = regexp.MustCompile(`(?m)^functions:[ \t]*(#.*)?$|^functions:[ \t]*[^ \t#\r\n\[]|^functions:[ \t]*\[[ \t]*[^ \t\]]`)

// sent reports whether the agent that runs the test gets the module from the
// controller, so that nobody needs to copy it.
func (in *moduleInstaller) sent(list []apiAgent) bool {
	id, _, ok := in.testAgent(list)
	return ok && in.tree.sendable() && slices.ContainsFunc(list, func(ag apiAgent) bool { return ag.ID == id && ag.TakesModules })
}

// sayCopy prints how each agent that the controller does not send the module to
// gets the tree, and writes the archive for them.
func (in *moduleInstaller) sayCopy(list []apiAgent) error {
	ids := []string{}
	took := false
	for _, ag := range list {
		switch {
		case !idPattern.MatchString(ag.ID):
		case ag.TakesModules && in.tree.sendable():
			took = true
		default:
			ids = append(ids, ag.ID)
		}
	}
	if len(ids) == 0 {
		if took {
			in.say("the agents get it from the controller when a test uses it\n")
			return nil
		}
		ids = []string{"AGENT"}
	}
	data, err := in.tree.archive()
	if err != nil {
		return err
	}
	file := in.tree.archiveName()
	if err := writeShared(file, data); err != nil {
		return fmt.Errorf("write the archive for the agents: %w", err)
	}
	why := "The controller does not send it to these agents, so each one needs the files."
	if !in.tree.sendable() {
		why = "A controller does not send a module with functions of its own, so each agent needs the files."
	}
	in.say("\n%s Run this for each one,\nwith its host name, and its --modules directory when that is not %s:\n", why, modulesDir)
	for _, id := range ids {
		in.say("  # agent %s\n  ssh HOST_OF_%s 'sudo sh -c \"d=%s; rm -rf $d/.new-%[4]s && mkdir -p $d/.new-%[4]s && tar -xzf - -C $d/.new-%[4]s && rm -rf $d/%[4]s && mv $d/.new-%[4]s $d/%[4]s\"' < %[5]s\n",
			id, id, modulesDir, in.tree.name, file)
	}
	return nil
}

// errNoAgent means that no agent is there for a test file to name.
var errNoAgent = errors.New("no agent is online")

// testAgent picks the agent and the interface that the test file names: the
// local agent for a controller on this computer, else the first usable one.
func (in *moduleInstaller) testAgent(list []apiAgent) (id, port string, ok bool) {
	var pick *apiAgent
	for i, ag := range list {
		if !usable(ag) || !idPattern.MatchString(ag.ID) {
			continue
		}
		// Elsewhere an agent that takes the module comes before one that needs
		// a copy of it.
		if pick == nil || (in.a.local && ag.ID == localAgentID) ||
			(!in.a.local && ag.TakesModules && !pick.TakesModules && in.tree.sendable()) {
			pick = &list[i]
		}
	}
	if pick == nil {
		return "", "", false
	}
	return pick.ID, loopbackPort(*pick), true
}

// runAgent is the agent of the printed run command. A test file that was there
// before can be run while no agent is listed, then on the local one.
func (in *moduleInstaller) runAgent(list []apiAgent) string {
	if id, _, ok := in.testAgent(list); ok {
		return id
	}
	return localAgentID
}

// listAgents returns the agents, or none with a warning.
func (in *moduleInstaller) listAgents(ctx context.Context, c *Client) []apiAgent {
	list, err := agents(ctx, c)
	if err != nil {
		in.a.eprintf("fps: warning: could not list the agents: %v\n", err)
	}
	return list
}

// scenarioInfo is what the test file needs of one scenario.
type scenarioInfo struct {
	name string
	port int // the default of server_port, or 0 when it has none
}

var (
	serverPortVar = regexp.MustCompile(`(?m)^[ \t]+server_port:[ \t]*(\d{1,5})[ \t]*(?:#.*)?\r?$`)
	listItem      = regexp.MustCompile(`^[ \t]*-[ \t]+(.*)$`)
)

// scenarioFiles returns the files that the manifest lists.
func scenarioFiles(manifest []byte) []string {
	var out []string
	in := false
	for _, line := range strings.Split(string(manifest), "\n") {
		line = strings.TrimRight(line, "\r")
		if rest, ok := strings.CutPrefix(line, "scenarios:"); ok {
			rest = yamlScalar(rest)
			if flow, ok := strings.CutPrefix(rest, "["); ok {
				for _, v := range strings.Split(strings.TrimSuffix(flow, "]"), ",") {
					out = append(out, yamlScalar(v))
				}
				return out
			}
			in = true
			continue
		}
		if !in {
			continue
		}
		if m := listItem.FindStringSubmatch(line); m != nil {
			out = append(out, yamlScalar(m[1]))
		} else if t := strings.TrimSpace(line); t != "" && !strings.HasPrefix(t, "#") {
			break
		}
	}
	return out
}

func (m *moduleTree) scenarios() []scenarioInfo {
	var out []scenarioInfo
	for _, file := range scenarioFiles(m.file("manifest.yaml")) {
		data := m.file(strings.TrimPrefix(file, "./"))
		name := yamlValue(data, "scenario")
		if !moduleNamePattern.MatchString(name) {
			continue
		}
		s := scenarioInfo{name: name}
		if p := serverPortVar.FindSubmatch(data); p != nil && strings.Contains(string(m.file("manifest.yaml")), "server_port:") {
			s.port, _ = strconv.Atoi(string(p[1]))
		}
		out = append(out, s)
	}
	return out
}

// testText is a complete test of the module: every scenario over loopback.
func testText(module, location string, scenarios []scenarioInfo, lowPorts bool) string {
	var mix strings.Builder
	used := map[int]bool{}
	left := false
	for i, s := range scenarios {
		entry := fmt.Sprintf("{ scenario: %s/%s, weight: 1 }", module, s.name)
		// Two entries cannot share a server port, and an agent without root
		// cannot listen below 1024.
		port := s.port
		if port > 0 {
			if port < 1024 && !lowPorts {
				port += 20000
			}
			for used[port] {
				port++
			}
			used[port] = true
			entry = fmt.Sprintf("{ scenario: %s/%s, weight: 1, params: { server_port: %d } }", module, s.name, port)
		}
		if i > 0 && s.port == 0 {
			// Without a server_port parameter it would take the port of another.
			fmt.Fprintf(&mix, "    # Run it in place of the first: it has no server_port parameter.\n    # - %s\n", entry)
			left = true
			continue
		}
		fmt.Fprintf(&mix, "    - %s\n", entry)
	}
	note := ""
	if left {
		note = "# A scenario that is commented out needs a test of its own.\n"
	}
	return fmt.Sprintf(`# A test of the module %[1]s over loopback, written by fps module install.
# It is yours to change. Delete it, and the next install writes a new one.
%[2]sapiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: %[1]s_test }
topology: app_sim
network:
  ports:
    - { name: client0, location: %[3]s }
    - { name: server0, location: %[3]s }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: 127.93.0.0/24, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: 127.94.0.0/24, count: 1 }
profile:
  basis: sessions
  mix:
%[4]sload:
  objective: { type: sessions_per_second, value: 10 }
  phases:
    - { name: steady, duration_s: 5, shape: hold }
timeline: { seed: 1 }
criteria:
  - { metric: sessions.failed_ratio, op: "==", value: 0 }
`, module, note, location, mix.String())
}

// writeTest writes the test file beside the module, unless there is one, and
// returns its path.
func (in *moduleInstaller) writeTest(list []apiAgent) (string, error) {
	dir, err := filepath.Abs(in.dir)
	if err != nil {
		return "", err
	}
	path := filepath.Join(filepath.Dir(dir), in.tree.name+"-test.yaml")
	scenarios := in.tree.scenarios()
	if len(scenarios) == 0 {
		return "", errors.New("the manifest lists no scenario, so there is no test to write")
	}
	if old, err := os.ReadFile(path); err == nil { //nolint:gosec // G304: the test file beside the module
		if !slices.ContainsFunc(scenarios, func(s scenarioInfo) bool {
			return strings.Contains(string(old), in.tree.name+"/"+s.name)
		}) {
			if in.run {
				return "", fmt.Errorf("%s names no scenario of this module; delete it, and install --run writes a new one", path)
			}
			in.a.eprintf("fps: warning: %s names no scenario of this module; delete it, and the next install writes a new one\n", path)
		}
		return path, nil
	}
	id, port, ok := in.testAgent(list)
	if !ok {
		return "", errNoAgent
	}
	text := testText(in.tree.name, id+"/"+port, scenarios, in.a.system != nil)
	f, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, 0o644) //nolint:gosec // G302, G304: a test file of the user
	if err != nil {
		return "", fmt.Errorf("write the test file: %w", err)
	}
	_, err = f.WriteString(text)
	// Under sudo the file belongs to the user, not to root.
	uid, err1 := strconv.Atoi(in.a.env.Getenv("SUDO_UID"))
	gid, err2 := strconv.Atoi(in.a.env.Getenv("SUDO_GID"))
	if in.a.env.Geteuid() == 0 && err1 == nil && err2 == nil {
		err = errors.Join(err, in.a.host().chown(f, uid, gid))
	}
	return path, errors.Join(err, f.Close())
}

// runCommand uploads the test and runs it.
func (in *moduleInstaller) runCommand(test, agent string) string {
	self := strings.Join(append([]string{in.a.self()}, in.flags...), " ")
	return fmt.Sprintf("%s run start \"$(%s config upload %s)\" --agent %s --watch", self, self, shellWord(test), agent)
}

// finish writes the test file and prints the command that runs it.
func (in *moduleInstaller) finish(ctx context.Context, c *Client) error {
	a := in.a
	list := in.listAgents(ctx, c)
	test, err := in.writeTest(list)
	next := ""
	if test != "" {
		next = in.runCommand(test, in.runAgent(list))
	}
	noAgent := errors.Is(err, errNoAgent)
	if noAgent {
		next = a.self() + " module install " + shellWord(in.dir)
	} else if err != nil {
		a.eprintf("fps: warning: %v\n", err)
	}
	if in.run {
		return in.runTest(ctx, test, in.runAgent(list), err)
	}
	if a.g.JSON {
		return printValue(a.env.Stdout, map[string]any{
			"name": in.tree.name, "version": in.tree.version, "digest": in.tree.digest(),
			"placed": a.local, "test_file": test, "next": next,
		})
	}
	if noAgent {
		a.printf("No agent is online, so no test file is written. Run install again when one is:\nNext: %s\n", next)
		return nil
	}
	if next == "" {
		a.printf("Next: write a test that uses the module, then: %s run start \"$(%s config upload TEST.yaml)\" --watch\n", a.self(), a.self())
		return nil
	}
	done, when := "installed", ""
	if !a.local && !in.sent(list) {
		done, when = "uploaded", " after the copy,"
	}
	a.printf("%s %s %s\nThe test of this module is %s;%s run it with:\nNext: %s\n", done, in.tree.name, in.tree.version, test, when, next)
	return nil
}

// runTest does what the printed command does: it uploads the test file, runs
// it, and follows it. why is the reason when there is no test file.
func (in *moduleInstaller) runTest(ctx context.Context, test, agent string, why error) error {
	a := in.a
	if test == "" {
		if why == nil {
			why = errors.New("there is no test file")
		}
		return fmt.Errorf("%s %s is installed, and its test did not run: %w", in.tree.name, in.tree.version, why)
	}
	if !a.g.JSON {
		a.printf("installed %s %s\nThe test of this module is %s\n", in.tree.name, in.tree.version, test)
	}
	data, ctype, source, err := a.readDocument(test, "")
	if err != nil {
		return err
	}
	c, err := a.newClient()
	if err != nil {
		return err
	}
	ref, _, err := a.upload(ctx, c, data, ctype, source)
	if err != nil {
		return err
	}
	return a.runStart(ctx, []string{ref.ID, "--agent", agent, "--watch"})
}
