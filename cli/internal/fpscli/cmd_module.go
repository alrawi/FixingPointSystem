// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// fps module is the loop of a module author: new writes the template, check and
// test call the fps-agent that belongs to this fps, pack builds the archive,
// and install uploads it and places its tree for the agent.

import (
	"bytes"
	"context"
	"embed"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
)

// moduleTemplate is a copy of modules/_template without the parts that only a
// checkout can use. TestEmbeddedTemplateIsNotStale fails when it is stale.
//
//go:embed template
var moduleTemplate embed.FS

// moduleGuideText is a copy of modules/AGENTS.md, which fps module guide prints,
// because an author with a download has no checkout. TestEmbeddedGuideIsNotStale
// fails when it is stale.
//
//go:embed module_guide.md
var moduleGuideText string

const moduleGuide = "https://github.com/alrawi/FixingPointSystem/wiki/Module-Development"

const moduleUsage = `fps module writes, checks, and installs a module. Read first: fps module guide
  fps module new NAME [--dir DIR]      write a module that passes check and test
  fps module check DIR                 find what a run would refuse or get wrong
  fps module test DIR                  run its scenarios in memory, without a controller
  fps module install DIR [--bump] [--run]
                                       check, upload, give it to the local agent, and run its test
  fps module pack DIR [--output FILE]  only build the archive, for another computer
Edit, then check, test, and install --bump again. install writes NAME-test.yaml
beside the module, and prints the command that runs it or, with --run, runs it.
Reference: ` + moduleGuide + `
`

// exitStatus is the exit code of a program that fps ran for the user. The
// program printed its own words.
type exitStatus int

func (e exitStatus) Error() string { return fmt.Sprintf("exit status %d", int(e)) }

func (a *app) moduleCmd(ctx context.Context, args []string) error {
	if len(args) > 0 && (args[0] == "help" || args[0] == "-h" || args[0] == "--help") {
		a.printf("%s", moduleUsage)
		return nil
	}
	sub, rest, err := subcommand("module", args, "guide", "new", "check", "test", "pack", "install")
	if err != nil {
		return err
	}
	switch sub {
	case "guide":
		if err := a.noArgs("module guide", rest); err != nil {
			return err
		}
		a.printf("%s", moduleGuideText)
		return nil
	case "new":
		return a.moduleNew(rest)
	case "pack":
		return a.modulePack(rest)
	case "install":
		return a.moduleInstall(ctx, rest)
	default:
		return a.moduleRun(ctx, sub, rest)
	}
}

// moduleNamePattern and reservedNames are the rules of the manifest schema and
// of the registry for a module name.
var (
	moduleNamePattern = regexp.MustCompile(`^[a-z][a-z0-9_]{0,62}$`)
	reservedNames     = []string{"vars", "session", "last", "profiles", "dist", "true", "false", "all"}
)

func (a *app) checkModuleName(name string) error {
	switch {
	case !moduleNamePattern.MatchString(name):
		return usagef("%q is not a module name: it starts with a lower case letter, holds only lower case letters, digits, and underscores, and has at most 63 characters", name)
	case slices.Contains(reservedNames, name):
		return usagef("the name %q is reserved, as are %s; choose another", name, strings.Join(reservedNames, ", "))
	}
	if dir := a.ownDir(); dir != "" && exists(filepath.Join(dir, modulesName, name, "manifest.yaml")) {
		return usagef("%q is a module that comes with FixingPointSystem, and yours would replace it; choose another name", name)
	}
	return nil
}

var templateName = regexp.MustCompile(`\b(name|module|protocol): template\b`)

func (a *app) moduleNew(args []string) error {
	fl := a.newFlagSet("fps module new")
	parent := fl.String("dir", ".", "`directory` in which the directory of the module is made")
	pos, err := parse(fl, args)
	if err != nil {
		return err
	}
	if err := wantArgs("module new", pos, "NAME"); err != nil {
		return err
	}
	name := pos[0]
	if err := a.checkModuleName(name); err != nil {
		return err
	}
	if err := os.MkdirAll(*parent, 0o755); err != nil { //nolint:gosec // G301: a source tree of the user
		return err
	}
	dir := filepath.Join(*parent, name)
	if err := os.Mkdir(dir, 0o755); err != nil { //nolint:gosec // G301: a source tree of the user
		if errors.Is(err, fs.ErrExist) {
			return fmt.Errorf("%s exists, and fps module new never overwrites; choose another name or --dir", dir)
		}
		return err
	}
	if err := writeTemplate(dir, name); err != nil {
		_ = os.RemoveAll(dir) // it was made just above
		return err
	}
	a.printf("wrote the module %[1]s in %[2]s\nHow to change it: %[3]s module guide\nNext: %[3]s module test %[4]s\n", name, shownDir(dir), a.self(), shellWord(shownDir(dir)))
	return nil
}

// agentsName is a note to an agent that works in the directory of a module. It
// is no part of the module, so an archive leaves it out.
const agentsName = "AGENTS.md"

const moduleAgents = `# The FixingPointSystem module %[1]s

Run ` + "`fps module guide`" + ` before you change a file here. It prints how to write a
module, the mistakes that no tool finds, and how to prove the protocol. fps is
in the download of FixingPointSystem.

After each change, run ` + "`fps module check`, then `fps module test`" + `, on this directory.

This file is for you and not a part of the module: the archive leaves it out.
`

func writeTemplate(dir, name string) error {
	if err := os.WriteFile(filepath.Join(dir, agentsName), fmt.Appendf(nil, moduleAgents, name), 0o644); err != nil { //nolint:gosec // G306: a source file of the user
		return err
	}
	return fs.WalkDir(moduleTemplate, "template", func(p string, e fs.DirEntry, err error) error {
		if err != nil || p == "template" {
			return err
		}
		dst := filepath.Join(dir, filepath.FromSlash(strings.TrimPrefix(p, "template/")))
		if e.IsDir() {
			return os.Mkdir(dst, 0o755) //nolint:gosec // G301: a source tree of the user
		}
		data, err := moduleTemplate.ReadFile(p)
		if err != nil {
			return err
		}
		if p == "template/manifest.yaml" {
			data = ownHeader(data, name)
		}
		data = templateName.ReplaceAll(data, []byte("${1}: "+name))
		return os.WriteFile(dst, data, 0o644) //nolint:gosec // G306: a source file of the user
	})
}

// ownHeader replaces the first comment of the template manifest, which speaks
// to a reader of the repository.
func ownHeader(data []byte, name string) []byte {
	lines := strings.SplitAfter(string(data), "\n")
	for len(lines) > 0 && strings.HasPrefix(lines[0], "#") {
		lines = lines[1:]
	}
	head := "# Manifest of the module " + name + ", written by fps module new. Read first what\n" +
		"# fps module guide prints. Every field: " + moduleGuide + "\n" +
		"# A version that a controller has cannot change: raise it, or install with --bump.\n"
	return []byte(head + strings.Join(lines, ""))
}

// shownDir writes a relative directory as ./name, which reads as a path.
func shownDir(dir string) string {
	if filepath.IsAbs(dir) || strings.HasPrefix(dir, ".") {
		return dir
	}
	return "." + string(filepath.Separator) + dir
}

// self is how the user can call this program again.
func (a *app) self() string {
	exe := a.env.Executable
	me, err := os.Stat(exe)
	if err != nil {
		return shellWord(exe)
	}
	same := func(p string) bool {
		st, err := os.Stat(p)
		return err == nil && os.SameFile(me, st)
	}
	for _, dir := range filepath.SplitList(a.env.Getenv("PATH")) {
		p := filepath.Join(dir, "fps")
		if _, err := os.Stat(p); err == nil {
			if same(p) {
				return "fps"
			}
			break
		}
	}
	if same("fps") {
		return "./fps"
	}
	return shellWord(exe)
}

// ownDir is the directory of this program, with links resolved: the bundle, or
// the version of the permanent install.
func (a *app) ownDir() string {
	exe := a.env.Executable
	if exe == "" {
		return ""
	}
	if p, err := filepath.EvalSymlinks(exe); err == nil {
		exe = p
	}
	return filepath.Dir(exe)
}

// findAgent returns the fps-agent that belongs to this fps.
func (a *app) findAgent() (string, error) {
	var looked []string
	for _, p := range []string{filepath.Join(a.ownDir(), agentName), a.at(currentDir + "/" + agentName)} {
		if st, err := os.Stat(p); err == nil && st.Mode().IsRegular() && st.Mode().Perm()&0o111 != 0 {
			return p, nil
		}
		looked = append(looked, p)
	}
	return "", fmt.Errorf("no fps-agent found; looked for %s; run the fps of the unpacked download, which has fps-agent beside it", strings.Join(looked, " and "))
}

// requiresDir is the modules directory in which the check and the test find the
// modules of `requires`: that of the install that the other commands would talk
// to, or that of the download. It is "" when there is none.
func (a *app) requiresDir() string {
	s, d := a.localInstall()
	running, _ := a.runningInstall()
	var dirs []string
	if running != nil {
		dirs = append(dirs, d.path(modulesName))
	}
	if a.permanent() != nil {
		dirs = append(dirs, a.at(modulesDir))
	}
	if s != nil {
		dirs = append(dirs, d.path(modulesName))
	}
	dirs = append(dirs, filepath.Join(a.ownDir(), modulesName))
	for _, dir := range dirs {
		if st, err := os.Stat(dir); err == nil && st.IsDir() {
			return dir
		}
	}
	return ""
}

// agentModule runs `fps-agent module sub args` and returns its exit code.
func (a *app) agentModule(ctx context.Context, sub string, args []string, stdout io.Writer) (int, error) {
	agent, err := a.findAgent()
	if err != nil {
		return 0, err
	}
	argv := append([]string{"module", sub}, args...)
	if !slices.Contains(args, "--modules") && !slices.Contains(args, "--rules") {
		if dir := a.requiresDir(); dir != "" {
			argv = append(argv, "--modules", dir)
		}
	}
	cmd := exec.CommandContext(ctx, agent, argv...) // #nosec G204 -- the agent of this install, with the user's own options
	cmd.Stdout, cmd.Stderr = stdout, a.env.Stderr
	for _, e := range os.Environ() {
		if !strings.HasPrefix(e, "FPS_TOKEN") {
			cmd.Env = append(cmd.Env, e)
		}
	}
	err = cmd.Run()
	var exit *exec.ExitError
	switch {
	case ctx.Err() != nil:
		return 0, ctx.Err()
	case errors.As(err, &exit) && exit.ExitCode() >= 0:
		return exit.ExitCode(), nil
	case err != nil:
		return 0, fmt.Errorf("%s: %w", agent, err)
	}
	return 0, nil
}

// agentHints rewrites the hints of the agent, which name fps-agent, for a user
// who has fps. The agent writes its report at once, so no hint is cut in two.
type agentHints struct {
	w    io.Writer
	self string
}

var checkNext = regexp.MustCompile(`\. Next: fps-agent module test [^\n]*`)

func (h agentHints) Write(p []byte) (int, error) {
	// The next step of the check is dropped: fps names it itself, and in the
	// middle of an install there is none.
	out := checkNext.ReplaceAll(p, nil)
	out = bytes.ReplaceAll(out, []byte("fps-agent module "), []byte(h.self+" module "))
	if _, err := h.w.Write(out); err != nil {
		return 0, err
	}
	return len(p), nil
}

// moduleDirArg returns the directory in the options of check and test.
func moduleDirArg(args []string) string {
	for i := 0; i < len(args); i++ {
		switch args[i] {
		case "--modules", "--scenario", "--transcript", "--seed":
			i++
		default:
			if !strings.HasPrefix(args[i], "-") {
				return args[i]
			}
		}
	}
	return ""
}

// moduleRun is check and test, which pass every option to the agent.
func (a *app) moduleRun(ctx context.Context, sub string, args []string) error {
	if slices.Contains(args, "-h") || slices.Contains(args, "--help") {
		extra := " [--scenario NAME] [--transcript DIR] [--write-expected-bytes]"
		if sub == "check" {
			extra = " | check --rules"
		}
		a.printf("Usage: fps module %s DIR [--modules DIR] [--json]%s\nThe options are those of fps-agent module %s.\n", sub, extra, sub)
		return nil
	}
	if a.g.JSON && !slices.Contains(args, "--json") {
		args = append(args, "--json")
	}
	out := a.env.Stdout
	if !slices.Contains(args, "--json") {
		out = agentHints{w: out, self: a.self()}
	}
	code, err := a.agentModule(ctx, sub, args, out)
	if err != nil {
		return err
	}
	dir := moduleDirArg(args)
	if dir != "" {
		// JSON on standard output stays one document.
		out := a.env.Stdout
		if slices.Contains(args, "--json") {
			out = a.env.Stderr
		}
		next := map[string]string{"check": "test", "test": "install"}[sub]
		switch code {
		case ExitOK:
			_, _ = fmt.Fprintf(out, "Next: %s module %s %s\n", a.self(), next, shellWord(dir))
		case ExitFailed:
			_, _ = fmt.Fprintf(out, "Next: correct what is named above, then: %s module %s %s\n", a.self(), sub, shellWord(dir))
		default:
			_, _ = fmt.Fprintf(out, "Next: correct the command line, see: %s module %s --help\n", a.self(), sub)
		}
	}
	if code != ExitOK {
		return exitStatus(code)
	}
	return nil
}
