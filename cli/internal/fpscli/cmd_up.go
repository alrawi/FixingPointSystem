// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"
	"time"
)

const (
	// startWait is how long fps up waits for a program to be ready.
	startWait = 30 * time.Second
	// rejoinWait is how long a running agent gets to reconnect before fps up
	// starts it again.
	rejoinWait = 10 * time.Second
	// maxLog is the size at which a log moves aside at the next start.
	maxLog = 10 << 20
)

// apiAgent is the part of an agent of the API that the local commands read.
type apiAgent struct {
	ID    string `json:"id"`
	State string `json:"state"`
	Ports []struct {
		Name string `json:"name"`
	} `json:"ports"`
	// TakesModules says that the agent runs a module that the controller sends
	// (REST 0.23.0).
	TakesModules bool `json:"takes_modules"`
}

// lockState takes the lock that keeps two fps up or down commands apart.
func lockState(d localDirs) (*os.File, error) {
	f, err := os.OpenFile(d.path("lock"), os.O_CREATE|os.O_RDWR, 0o600)
	if err != nil {
		return nil, err
	}
	if err := lockFile(f); err != nil {
		_ = f.Close()
		return nil, errors.New("another fps up or fps down is at work, try again in a moment")
	}
	return f, nil
}

// prepareState creates the state directory, which only its owner can open.
func (a *app) prepareState() (localDirs, error) {
	d := localDirs{root: a.stateRoot()}
	if d.root == "" {
		return d, errors.New("HOME is not set, so there is no place for the data; set HOME to your home directory")
	}
	if err := os.MkdirAll(d.root, 0o700); err != nil {
		return d, fmt.Errorf("cannot create the data directory, check the rights of your home directory: %w", err)
	}
	// A directory that is open to others is closed, which fails for the
	// directory of another user.
	if err := os.Chmod(d.root, 0o700); err != nil { //nolint:gosec // G302: a directory needs the owner's search bit
		return d, fmt.Errorf("the data directory %s is not yours: %w", d.root, err)
	}
	if err := checkPrivateDir(d.root); err != nil {
		return d, fmt.Errorf("the data directory %s must be a directory of yours that nobody else can open: %w", d.root, err)
	}
	return d, nil
}

func (a *app) upCmd(ctx context.Context, args []string) error {
	fs := a.newFlagSet("fps up")
	port := fs.Int("port", 0, "REST `port`, with the agent ports on the two after it (default 8443, or the port of the last fps up)")
	pos, err := parse(fs, args)
	if err != nil {
		return err
	}
	if err := wantArgs("up", pos); err != nil {
		return err
	}
	if *port < 0 || *port > 65533 || (*port > 0 && *port < 1024) {
		return usagef("--port must be between 1024 and 65533")
	}
	if a.env.Geteuid() == 0 {
		return errors.New("fps up does not run as root: run it as your own user, without sudo. For a permanent install as root use: fps setup")
	}
	if err := a.unfinished(); err != nil {
		a.eprintf("fps: note: %v\n", err)
	}
	release, _ := os.ReadFile("/proc/sys/kernel/osrelease")
	if err := checkPlatform(runtime.GOOS, runtime.GOARCH, string(release)); err != nil {
		return err
	}
	b, err := openBundle(a.env.Executable)
	if err != nil {
		return err
	}
	d, err := a.prepareState()
	if err != nil {
		return err
	}
	if free, err := freeBytes(d.root); err == nil && free < minFree {
		return fmt.Errorf("only %d MB are free for %s and at least %d MB are needed; delete files and try again", free>>20, d.root, minFree>>20)
	}
	lock, err := lockState(d)
	if err != nil {
		return err
	}
	defer func() { _ = lock.Close() }()

	s, err := readState(d)
	if err != nil {
		return err
	}
	ctlUp, agentUp := s.Controller.alive(d), s.Agent.alive(d)
	switch {
	case (ctlUp || agentUp) && *port != 0 && *port != s.Port:
		return fmt.Errorf("the install already runs on port %d; stop it with ./fps down before you change the port", s.Port)
	case *port != 0:
		s.Port = *port
	case s.Port == 0:
		s.Port = defaultPort
	}
	if !ctlUp {
		for _, p := range []int{s.Port, s.Port + 1, s.Port + 2} {
			if portBusy(p) {
				if sys := a.permanent(); sys != nil && p >= sys.Port && p <= sys.Port+2 {
					return fmt.Errorf("this computer has a permanent install, which uses port %d; use it (sudo ./fps demo), or run a second one of your own with: ./fps up --port N", p)
				}
				return fmt.Errorf("port %d is in use by %s; stop that program, or choose other ports with: ./fps up --port N", p, portOwner(p))
			}
		}
	}
	token, err := ensureToken(d)
	if err != nil {
		return err
	}
	u := &upRun{a: a, d: d, s: s, b: b, token: token}
	already := ctlUp && agentUp
	restarted, err := u.start(ctx, ctlUp, agentUp)
	if err != nil {
		u.undo()
		return err
	}
	a.printUp(s, already && !restarted)
	// The note on another version already says how to change over.
	versionNoted := already && !restarted && s.Controller.Version != versionName(a.env.Version)
	if !versionNoted {
		a.printChanged(s, d)
	}
	return nil
}

// upRun is one fps up.
type upRun struct {
	a     *app
	d     localDirs
	s     *localState
	b     *bundle
	token string
	// started lists the programs that this command started, so a failure
	// leaves none of them behind.
	started []*localProc
}

func (u *upRun) undo() {
	for i := len(u.started) - 1; i >= 0; i-- {
		stopProc(u.d, *u.started[i])
		*u.started[i] = localProc{}
	}
	if len(u.started) > 0 {
		_ = writeState(u.d, u.s)
	}
}

// start brings up what does not run, installs the missing modules, and waits
// until the agent is online. restarted reports whether it replaced a running
// agent.
func (u *upRun) start(ctx context.Context, ctlUp, agentUp bool) (restarted bool, err error) {
	if !ctlUp {
		if err := u.startController(ctx); err != nil {
			return false, err
		}
	} else if !holdsPort(u.s.Controller.PID, u.s.Port) {
		return false, fmt.Errorf("the controller runs but does not listen; run ./fps down and then ./fps up\n%s", logHint("the controller", u.d.controllerLog()))
	}
	if err := writeState(u.d, u.s); err != nil {
		return false, err
	}
	c, err := u.a.localClient(u.s, u.d)
	if err != nil {
		return false, err
	}
	if err := u.installModules(ctx, c); err != nil {
		return false, err
	}
	if agentUp {
		err := waitAgent(ctx, c, u.d, u.s.Agent, rejoinWait)
		if err == nil || ctx.Err() != nil {
			return false, err
		}
		u.a.eprintf("fps: the agent does not answer, starting it again\n")
		stopProc(u.d, u.s.Agent)
		restarted = true
	}
	if err := u.startAgent(ctx); err != nil {
		return restarted, err
	}
	if err := waitAgent(ctx, c, u.d, u.s.Agent, startWait); err != nil {
		return restarted, err
	}
	// The enrollment token is used up.
	_ = os.Remove(u.d.path("agent.token"))
	return restarted, nil
}

func (u *upRun) startController(ctx context.Context) error {
	socket, err := adminSocket(u.d, u.a.env.Geteuid())
	if err != nil {
		return err
	}
	cfg := fmt.Sprintf(`# Written by fps up. Changes are lost at the next start.
listen: %s
grpc_listen: %s
enroll_listen: %s
data_dir: %s
admin_socket: %s
tokens:
  - { name: admin, scope: admin, token_file: %s }
`, quote(loopback(u.s.Port)), quote(loopback(u.s.Port+1)), quote(loopback(u.s.Port+2)),
		quote(u.d.path("data")), quote(socket), quote(u.d.token()))
	if err := writePrivate(u.d.path("controller.yaml"), []byte(cfg)); err != nil {
		return err
	}
	exited, err := u.spawn(&u.s.Controller, controllerName, u.d.controllerLog(), "-config", u.d.path("controller.yaml"))
	if err != nil {
		return err
	}
	failed := func(what string) error {
		return fmt.Errorf("the controller %s\n%s", what, logHint("the controller", u.d.controllerLog()))
	}
	deadline := time.After(startWait)
	for {
		p := u.s.Controller.PID
		if holdsPort(p, u.s.Port) && holdsPort(p, u.s.Port+1) && holdsPort(p, u.s.Port+2) && healthy(ctx, u.s) {
			return nil
		}
		select {
		case <-exited:
			return failed("stopped right after its start")
		case <-deadline:
			return failed("is not ready after " + startWait.String())
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(50 * time.Millisecond):
		}
	}
}

func (u *upRun) startAgent(ctx context.Context) error {
	socket, err := adminSocket(u.d, u.a.env.Geteuid())
	if err != nil {
		return err
	}
	// A new enrollment token every time, so the agent also comes back after its
	// certificate expired. An agent with a certificate accepts it too.
	ctx, cancel := context.WithTimeout(ctx, startWait)
	defer cancel()
	// #nosec G204 -- the program beside this one, with arguments of this code.
	enroll, err := exec.CommandContext(ctx, filepath.Join(u.b.dir, controllerName), "token",
		"-admin-socket", socket, "-agent-id", localAgentID).Output()
	if err != nil {
		var exit *exec.ExitError
		if errors.As(err, &exit) {
			err = errors.New(strings.TrimSpace(string(exit.Stderr)))
		}
		return fmt.Errorf("the controller made no enrollment token for the agent: %w\n%s", err, logHint("the controller", u.d.controllerLog()))
	}
	if err := writePrivate(u.d.path("agent.token"), enroll); err != nil {
		return err
	}
	_, err = u.spawn(&u.s.Agent, agentName, u.d.agentLog(),
		"connect", "--controller", "https://"+loopback(u.s.Port+1), "--enroll-address", loopback(u.s.Port+2),
		"--agent-id", localAgentID, "--modules", u.d.path(modulesName), "--backend", "kernel",
		"--cert-dir", u.d.path("agent-pki"), "--tls-ca", u.d.path("data/pki/ca.crt"),
		"--enroll-token-file", u.d.path("agent.token"))
	if err != nil {
		return err
	}
	return writeState(u.d, u.s)
}

// spawn starts a program of the bundle in its own session, with its output in
// the log, and records it in p. The channel closes when the program ends
// while this command still runs.
func (u *upRun) spawn(p *localProc, name, logPath string, args ...string) (<-chan struct{}, error) {
	if st, err := os.Stat(logPath); err == nil && st.Size() > maxLog {
		_ = os.Rename(logPath, logPath+".1")
	}
	log, err := os.OpenFile(logPath, os.O_CREATE|os.O_WRONLY|os.O_APPEND, 0o600) //nolint:gosec // G304: a log of the state directory
	if err != nil {
		return nil, err
	}
	defer func() { _ = log.Close() }()
	cmd := exec.Command(filepath.Join(u.b.dir, name), args...) // #nosec G204 -- a program of the bundle
	cmd.Dir = u.d.root
	cmd.Stdout, cmd.Stderr = log, log
	for _, e := range os.Environ() {
		if !strings.HasPrefix(e, "FPS_TOKEN") {
			cmd.Env = append(cmd.Env, e)
		}
	}
	detach(cmd)
	if err := cmd.Start(); err != nil {
		return nil, fmt.Errorf("cannot start %s: %w; unpack the download again", cmd.Path, err)
	}
	_, start, _ := procStat(cmd.Process.Pid)
	*p = localProc{PID: cmd.Process.Pid, Start: start, Since: u.a.env.Now().UTC().Format(time.RFC3339), Version: versionName(u.a.env.Version)}
	u.started = append(u.started, p)
	exited := make(chan struct{})
	go func() {
		_ = cmd.Wait()
		close(exited)
	}()
	return exited, nil
}

// versionName is the version of this program as --version prints it.
func versionName(version string) string { return firstNonEmpty(version, "dev") }

// installModules uploads each module of the bundle that the controller lacks,
// and keeps a copy of its tree for the agent.
func (u *upRun) installModules(ctx context.Context, c *Client) error {
	for _, name := range u.b.modules {
		src := filepath.Join(u.b.dir, modulesName, name)
		dst := u.d.path(filepath.Join(modulesName, name))
		archive, err := packModule(src)
		if err != nil {
			return fmt.Errorf("read the module %s: %w", name, err)
		}
		_, err = c.fetch(ctx, request{method: http.MethodPost, path: "/modules", body: archive, ctype: "application/gzip"})
		var apiErr *APIError
		installed := errors.As(err, &apiErr) && apiErr.Status == http.StatusConflict
		if err != nil && !installed {
			return fmt.Errorf("the controller refused the module %s: %w", name, err)
		}
		// The agent keeps its tree of a version that the controller already had.
		if installed {
			if _, err := os.Stat(dst); err == nil {
				continue
			}
		}
		if err := copyModule(src, dst); err != nil {
			return fmt.Errorf("copy the module %s for the agent: %w", name, err)
		}
	}
	return nil
}

// printUp says what runs and what to do next.
func (a *app) printUp(s *localState, already bool) {
	if already {
		a.printf("FixingPointSystem is already running.\n")
		if v := s.Controller.Version; v != versionName(a.env.Version) {
			a.printf("It runs version %s, and this is %s. To change over: ./fps down, then ./fps up\n", v, versionName(a.env.Version))
		}
	} else {
		a.printf("FixingPointSystem is running. It keeps running when you close this terminal.\n")
	}
	a.printf(`
  Web UI:       %s/
  Sign in with: the token that ./fps token shows
  Elsewhere:    ssh -L %d:127.0.0.1:%d <user>@<this computer>, then open the same address
  Next:         ./fps demo
  Stop:         ./fps down
`, s.url(), s.Port, s.Port)
	// Every command above starts with ./fps, which only works in one directory.
	exe := a.env.Executable
	if p, err := filepath.EvalSymlinks(exe); err == nil {
		exe = p
	}
	a.printf("  New terminal: cd %s\n", shellWord(filepath.Dir(exe)))
	sys := a.permanent()
	if s.Port != defaultPort {
		a.printf("  Port:         %d, which later ./fps up uses again.", s.Port)
		if sys == nil || defaultPort < sys.Port || defaultPort > sys.Port+2 {
			a.printf(" Back to %d: ./fps down, then ./fps up --port %d", defaultPort, defaultPort)
		}
		a.printf("\n")
	}
	if sys != nil {
		has := "this computer also has a permanent install"
		if _, err := a.host().run(context.Background(), "systemctl", "is-active", "--quiet", controllerUnit); err == nil {
			has = "a permanent install runs on this computer too"
		}
		a.printf("\nNote: %s, and this is a second copy of your own. To use the permanent one instead: ./fps down, then sudo %s demo\n", has, linkPath)
	}
	if v := a.env.Getenv("FPS_URL"); v != "" && !isLocalURL(v, s) {
		a.printf("\nNote: FPS_URL is set, so other commands talk to %s. Unset it to use this install.\n", v)
	}
	if a.env.Getenv("FPS_TOKEN") != "" || a.env.Getenv("FPS_TOKEN_FILE") != "" {
		a.printf("\nNote: FPS_TOKEN or FPS_TOKEN_FILE is set and overrides the token of this install. Unset it.\n")
	}
}

// localClient makes a client of the local install, whatever the flags and the
// variables say.
func (a *app) localClient(s *localState, d localDirs) (*Client, error) {
	a.g.URL, a.g.TokenFile, a.g.CAFile = s.url(), d.token(), ""
	a.local, a.localToken = true, d.token()
	return a.newClient()
}

// ensureToken creates the API token of the install once.
func ensureToken(d localDirs) (string, error) {
	data, err := os.ReadFile(d.token())
	if token := strings.TrimSpace(string(data)); err == nil && len(token) >= 32 {
		return token, os.Chmod(d.token(), 0o600)
	}
	if err != nil && !errors.Is(err, os.ErrNotExist) {
		return "", err
	}
	raw := make([]byte, 32)
	if _, err := rand.Read(raw); err != nil {
		return "", err
	}
	token := hex.EncodeToString(raw)
	return token, writePrivate(d.token(), []byte(token+"\n"))
}

// adminSocket returns the path of the admin socket of the controller. A unix
// socket path is short, so a long state directory puts it below /tmp.
func adminSocket(d localDirs, uid int) (string, error) {
	p := d.path("admin.sock")
	if len(p) <= 100 {
		return p, nil
	}
	sum := sha256.Sum256([]byte(d.root))
	dir := "/tmp/fps-" + strconv.Itoa(uid) + "-" + hex.EncodeToString(sum[:6])
	if err := os.Mkdir(dir, 0o700); err != nil && !errors.Is(err, os.ErrExist) {
		return "", err
	}
	if err := checkPrivateDir(dir); err != nil {
		return "", fmt.Errorf("the directory %s belongs to someone else, remove it: %w", dir, err)
	}
	return dir + "/admin.sock", nil
}

func loopback(port int) string { return "127.0.0.1:" + strconv.Itoa(port) }

// quote writes s as a YAML string.
func quote(s string) string {
	b, _ := json.Marshal(s)
	return string(b)
}

// healthy asks the controller, which needs no token for this.
func healthy(ctx context.Context, s *localState) bool {
	ctx, cancel := context.WithTimeout(ctx, time.Second)
	defer cancel()
	req, err := http.NewRequestWithContext(ctx, http.MethodGet, s.url()+"/healthz", nil)
	if err != nil {
		return false
	}
	resp, err := http.DefaultClient.Do(req)
	if err != nil {
		return false
	}
	_ = resp.Body.Close()
	return resp.StatusCode == http.StatusOK
}

// agents returns the agents that the controller knows.
func agents(ctx context.Context, c *Client) ([]apiAgent, error) {
	var out []apiAgent
	_, err := c.fetchJSON(ctx, request{method: http.MethodGet, path: "/agents"}, &out)
	return out, err
}

// waitAgent waits until the controller shows the local agent online.
func waitAgent(ctx context.Context, c *Client, d localDirs, p localProc, wait time.Duration) error {
	deadline := time.Now().Add(wait)
	for {
		list, err := agents(ctx, c)
		if err != nil {
			return err
		}
		alive := p.alive(d)
		for _, ag := range list {
			if alive && ag.ID == localAgentID && ag.State != "offline" {
				return nil
			}
		}
		if !alive || time.Now().After(deadline) {
			what := "is not online after " + wait.String()
			if !alive {
				what = "stopped right after its start"
			}
			return fmt.Errorf("the agent %s\n%s", what, logHint("the agent", d.agentLog()))
		}
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-time.After(100 * time.Millisecond):
		}
	}
}
