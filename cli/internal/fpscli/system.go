// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// The permanent install is what fps setup makes: the programs below
// /opt/fixingpoint, two systemd units, and a record of everything that was
// written. This file holds its paths, the record, what setup asks of the host,
// and how the other commands find the install.

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io/fs"
	"net"
	"net/http"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"syscall"
	"time"
)

// The paths of the permanent install. They are fixed, and uninstall removes
// nothing outside them.
const (
	optDir     = "/opt/fixingpoint"
	currentDir = optDir + "/current"
	modulesDir = optDir + "/modules"
	linkPath   = "/usr/local/bin/fps"
	etcDir     = "/etc/fps"
	recordPath = etcDir + "/install.json"
	configPath = etcDir + "/controller.yaml"
	// madeByMarker is the file that marks a version directory as one of setup.
	madeByMarker = ".made-by-fps-setup"
	// restoreMarker is in the data directory while a restore fills it.
	restoreMarker = ".fps-restoring"
	agentEnvPath  = etcDir + "/agent.env" // an administrator may write it
	tokenPath     = etcDir + "/admin.token"
	caPath        = etcDir + "/ca.crt"
	ctlData       = "/var/lib/fps"
	agentData     = "/var/lib/fps-agent"
	// setupData belongs to root. It says that the data was made by setup, and
	// holds the copy of the data during an upgrade.
	setupData       = "/var/lib/fps-setup"
	accountsPath    = setupData + "/accounts.json"
	backupDir       = setupData + "/backup"
	enrollTokenPath = agentData + "/enroll.token"
	unitDir         = "/etc/systemd/system"
	lockPath        = "/run/fps-setup.lock"
)

const (
	ctlUser   = "fps"
	agentUser = "fps-agent"
)

// record is the file install.json: what setup wrote.
type record struct {
	Schema  int    `json:"schema"`
	Version string `json:"version"`
	// Sums identifies the bundle by the checksum of its SHA256SUMS.
	Sums          string `json:"sums"`
	Port          int    `json:"port"`
	ControllerUID int    `json:"controller_uid"`
	// Complete is false while setup is at work, and after it was killed.
	Complete bool `json:"complete"`
	// Files are the files and links, and Dirs the directories that setup made.
	Files     []string `json:"files"`
	Dirs      []string `json:"dirs"`
	Operators []string `json:"operators,omitempty"`
	// ConfigSum is the checksum of the configuration as setup wrote it.
	ConfigSum string `json:"config_sum,omitempty"`
	// Role is roleAgent for a second computer, which runs the agent only and
	// has no Port. An install with a controller has none.
	Role string `json:"role,omitempty"`
	// Of an agent install: its name, the address of the controller, and the
	// address where its certificate is renewed.
	AgentID    string `json:"agent_id,omitempty"`
	Controller string `json:"controller,omitempty"`
	Enroll     string `json:"enroll,omitempty"`
}

// roleAgent marks the record of an install made with fps setup --join.
const roleAgent = "agent"

func (r *record) addFile(p string) {
	if !slices.Contains(r.Files, p) {
		r.Files = append(r.Files, p)
	}
}

func (r *record) addDir(p string) {
	if !slices.Contains(r.Dirs, p) {
		r.Dirs = append(r.Dirs, p)
	}
}

// at returns where the logical path p is. Only tests set a root.
func (a *app) at(p string) string {
	if a.env.root == "" {
		return p
	}
	return filepath.Join(a.env.root, p)
}

// readRecord returns the record of the permanent install, or nil.
func (a *app) readRecord() (*record, error) {
	data, err := os.ReadFile(a.at(recordPath))
	if errors.Is(err, fs.ErrNotExist) {
		return nil, nil
	}
	if err != nil {
		return nil, fmt.Errorf("read the record of the install: %w", err)
	}
	var r record
	if err := json.Unmarshal(data, &r); err != nil {
		return nil, fmt.Errorf("the record %s is damaged: %w", a.at(recordPath), err)
	}
	return &r, nil
}

// permanent returns the finished permanent install of this host, or nil.
func (a *app) permanent() *record {
	r, err := a.readRecord()
	if err != nil || r == nil || !r.Complete || r.Port == 0 {
		return nil
	}
	return r
}

func (r *record) url() string { return "http://127.0.0.1:" + strconv.Itoa(r.Port) }

// hostOps is what setup and uninstall ask of the host beyond files. Tests
// replace it.
type hostOps struct {
	// run runs a program and returns its standard output. A getent that finds
	// nothing gives errNoEntry.
	run func(ctx context.Context, name string, args ...string) ([]byte, error)
	// runAs runs a program with the rights of that user only.
	runAs func(ctx context.Context, uid, gid int, name string, args ...string) ([]byte, error)
	// chown changes the owner of an open file.
	chown func(f *os.File, uid, gid int) error
	// busy returns who holds the loopback port, or "" when it is free.
	busy            func(port int) string
	waitController  func(ctx context.Context, r *record) error
	waitAgent       func(ctx context.Context, r *record) error
	upload          func(ctx context.Context, r *record, archive []byte) (added bool, err error)
	controllerHolds func(r *record) bool
	// What fps agent add asks: the addresses of this computer, which agents
	// are online and which run has not ended, and whether the controller
	// answers an agent at an address.
	localAddrs      func() ([]net.IP, error)
	controllerState func(ctx context.Context, r *record) (online []string, run string, err error)
	dialTLS         func(ctx context.Context, addr string, ca []byte) error
	// sync puts an open file or directory on the disk, and rename renames: a
	// test reads the order of the two.
	sync func(f *os.File) error
	// dialTCP opens a connection, which an agent install does to see whether
	// the controller can be reached.
	dialTCP func(ctx context.Context, addr string) error
	rename  func(oldpath, newpath string) error
	// free is the space that is left below dir.
	free func(dir string) (uint64, error)
	// settle is how long an agent setup watches the new agent for the first
	// session with the controller.
	settle time.Duration
	// step is for tests: it is called after each step of a setup.
	step func(what string)
}

var errNoEntry = errors.New("no such entry")

func (a *app) host() *hostOps {
	if a.env.host != nil {
		return a.env.host
	}
	return &hostOps{
		run: runProgram,
		runAs: func(ctx context.Context, uid, gid int, name string, args ...string) ([]byte, error) {
			cmd := programCommand(ctx, name, args...)
			asUser(cmd, uid, gid)
			return output(cmd)
		},
		chown: func(f *os.File, uid, gid int) error { return f.Chown(uid, gid) },
		busy: func(port int) string {
			if !portBusy(port) {
				return ""
			}
			return portOwner(port)
		},
		waitController:  a.waitSystemController,
		waitAgent:       a.waitSystemAgent,
		upload:          a.uploadSystemModule,
		controllerHolds: controllerHolds,
		localAddrs:      localAddresses,
		controllerState: a.controllerState,
		dialTLS:         dialController,
		dialTCP:         dialTCP,
		sync:            func(f *os.File) error { return f.Sync() },
		rename:          os.Rename,
		free:            freeBytes,
		settle:          10 * time.Second,
	}
}

// runProgram runs a program of the system by its name, with no shell.
func runProgram(ctx context.Context, name string, args ...string) ([]byte, error) {
	return output(programCommand(ctx, name, args...))
}

func programCommand(ctx context.Context, name string, args ...string) *exec.Cmd {
	cmd := exec.CommandContext(ctx, name, args...) // #nosec G204 -- fixed programs and checked arguments
	cmd.Env = []string{"PATH=/usr/sbin:/usr/bin:/sbin:/bin", "LC_ALL=C"}
	cmd.Dir = "/"
	return cmd
}

func output(cmd *exec.Cmd) ([]byte, error) {
	name, args := cmd.Args[0], cmd.Args[1:]
	out, err := cmd.Output()
	var exit *exec.ExitError
	if errors.As(err, &exit) {
		if filepath.Base(name) == "getent" && exit.ExitCode() == 2 {
			return nil, errNoEntry
		}
		msg := strings.TrimSpace(string(exit.Stderr))
		return out, fmt.Errorf("%s %s: %w: %s", name, strings.Join(args, " "), err, msg)
	}
	if err != nil {
		return out, fmt.Errorf("%s: %w", name, err)
	}
	return out, nil
}

// controllerHolds reports whether every socket on the REST port belongs to the
// user of the controller. A client sends the token only then, so no other user
// of the host can collect it while the service is down.
func controllerHolds(r *record) bool {
	return portHeldBy(r.Port, r.ControllerUID)
}

func portHeldBy(port, uid int) bool {
	ls := listeners(port)
	for _, l := range ls {
		if l.uid != strconv.Itoa(uid) {
			return false
		}
	}
	return len(ls) > 0
}

// otherHolders names who else holds a port of the controller.
func otherHolders(r *record) string {
	var out string
	for port := r.Port; port <= r.Port+2; port++ {
		if portBusy(port) && !portHeldBy(port, r.ControllerUID) {
			out += fmt.Sprintf("; port %d is held by %s", port, portOwner(port))
		}
	}
	return out
}

// systemClient makes a client of the permanent install with its token.
func (a *app) systemClient(r *record) (*Client, error) {
	if !a.host().controllerHolds(r) {
		return nil, &NetError{Err: errors.New("the controller of the permanent install does not run; start it with: sudo systemctl start " + controllerUnit + " " + agentUnit)}
	}
	a.g.URL, a.g.TokenFile, a.g.CAFile = r.url(), a.at(tokenPath), ""
	a.local, a.localToken, a.system = true, a.at(tokenPath), r
	return a.newClient()
}

func (a *app) waitSystemController(ctx context.Context, r *record) error {
	deadline := time.Now().Add(startWait)
	for {
		if portHeldBy(r.Port, r.ControllerUID) && portHeldBy(r.Port+1, r.ControllerUID) &&
			portHeldBy(r.Port+2, r.ControllerUID) && healthy(ctx, &localState{Port: r.Port}) {
			return nil
		}
		if time.Now().After(deadline) {
			return fmt.Errorf("the controller is not ready after %s%s; its log: journalctl -u %s", startWait, otherHolders(r), controllerUnit)
		}
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(200 * time.Millisecond):
		}
	}
}

func (a *app) waitSystemAgent(ctx context.Context, r *record) error {
	c, err := a.systemClient(r)
	if err != nil {
		return err
	}
	deadline := time.Now().Add(startWait)
	for {
		list, err := agents(ctx, c)
		if err != nil {
			return err
		}
		_, active := a.host().run(ctx, "systemctl", "is-active", "--quiet", agentUnit)
		for _, ag := range list {
			if active == nil && ag.ID == localAgentID && ag.State != "offline" {
				return nil
			}
		}
		if time.Now().After(deadline) {
			return fmt.Errorf("the agent is not online after %s; its log: journalctl -u %s", startWait, agentUnit)
		}
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(200 * time.Millisecond):
		}
	}
}

// uploadSystemModule installs a module archive. added is false when the
// controller already had that version.
func (a *app) uploadSystemModule(ctx context.Context, r *record, archive []byte) (bool, error) {
	c, err := a.systemClient(r)
	if err != nil {
		return false, err
	}
	_, err = c.fetch(ctx, request{method: http.MethodPost, path: "/modules", body: archive, ctype: "application/gzip"})
	var apiErr *APIError
	if errors.As(err, &apiErr) && apiErr.Status == http.StatusConflict {
		return false, nil
	}
	return err == nil, err
}

// keepOnAfterBrokenPipe lets setup and uninstall go on when the one who reads
// their output is gone, for example an ssh session without a terminal: a write
// then fails and does not kill the process half way. It returns the undo.
func keepOnAfterBrokenPipe() func() {
	c := make(chan os.Signal, 1)
	signal.Notify(c, syscall.SIGPIPE)
	return func() { signal.Stop(c) }
}

// ourUnit reports whether the unit of this name is one that setup wrote.
func (a *app) ourUnit(unit string) bool {
	data, err := readSmall(a.at(unitDir + "/" + unit))
	return err == nil && strings.HasPrefix(string(data), unitMark)
}

// unfinished returns the reason when a setup of the permanent install did not
// finish.
func (a *app) unfinished() error {
	r, err := a.readRecord()
	if err != nil {
		return fmt.Errorf("%w; remove the install, which keeps the data, with: sudo ./fps uninstall (from the unpacked download), then set up again", err)
	}
	if r != nil && !r.Complete && r.Role == roleAgent {
		return errors.New("a setup of the agent did not finish: run sudo ./fps setup again in the unpacked download, or with --join FILE and a new file of computer A")
	}
	if r != nil && !r.Complete {
		return errors.New("a setup of the permanent install did not finish: run sudo ./fps setup again, in the unpacked download")
	}
	return nil
}

// noTokenHint says what a user who cannot read the token can do.
func (a *app) noTokenHint() string {
	words := []string{"sudo", linkPath}
	for _, arg := range a.args {
		words = append(words, shellWord(arg))
	}
	return "this computer has a permanent install, and you may not read its token " + tokenPath +
		"; run " + strings.Join(words, " ") + ", or let an administrator add you with: sudo " + linkPath + " setup --operator YOUR_NAME (then log in again)"
}

var plainWord = regexp.MustCompile(`^[A-Za-z0-9_@%+=:,./-]+$`)

// shellWord quotes an argument so that a shell reads it as it was.
func shellWord(arg string) string {
	switch {
	case plainWord.MatchString(arg):
		return arg
	case !strings.ContainsAny(arg, "\"$`\\!"):
		return `"` + arg + `"`
	}
	return "'" + strings.ReplaceAll(arg, "'", `'\''`) + "'"
}

// canRead reports whether this user can open the file.
func canRead(path string) bool {
	f, err := os.Open(path) //nolint:gosec // G304: a fixed path of the install
	if err != nil {
		return false
	}
	_ = f.Close()
	return true
}

// systemStatus is what fps status reports for the permanent install.
type systemStatus struct {
	Controller   bool     `json:"controller_running"`
	Agent        bool     `json:"agent_running"`
	Address      string   `json:"address"`
	Version      string   `json:"installed_version"`
	AgentsOnline []string `json:"agents_online"`
}

func (a *app) systemStatusCmd(ctx context.Context, r *record) error {
	active := func(unit string) bool {
		_, err := a.host().run(ctx, "systemctl", "is-active", "--quiet", unit)
		return err == nil
	}
	st := systemStatus{
		Controller: active(controllerUnit), Agent: active(agentUnit),
		Address: r.url() + "/", Version: r.Version, AgentsOnline: []string{},
	}
	var apiErr error
	mayRead := canRead(a.at(tokenPath))
	if st.Controller && mayRead {
		c, err := a.systemClient(r)
		if err != nil {
			return err
		}
		list, err := agents(ctx, c)
		apiErr = err
		for _, ag := range list {
			if ag.State != "offline" {
				st.AgentsOnline = append(st.AgentsOnline, ag.ID)
			}
		}
	}
	if a.g.JSON {
		if err := printValue(a.env.Stdout, st); err != nil {
			return err
		}
	} else {
		state := map[bool]string{true: "running", false: "not running"}
		a.printf("permanent install, version %s\n", st.Version)
		a.printf("controller  %s\nagent       %s\n", state[st.Controller], state[st.Agent])
		if st.Controller && mayRead {
			a.printf("online      %s\n", firstNonEmpty(strings.Join(st.AgentsOnline, ", "), "none"))
		}
		a.printf("web UI      %s\nlogs        journalctl -u %s -u %s\n", st.Address, controllerUnit, agentUnit)
	}
	switch {
	case apiErr != nil:
		return apiErr
	case !st.Controller || !st.Agent || (mayRead && len(st.AgentsOnline) == 0):
		return &outcomeError{msg: "a part is not working; restart it with: sudo systemctl restart " + controllerUnit + " " + agentUnit}
	case !mayRead:
		a.eprintf("fps: %s\n", a.noTokenHint())
	}
	return nil
}
