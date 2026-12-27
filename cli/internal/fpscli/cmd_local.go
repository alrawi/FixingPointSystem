// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"context"
	"errors"
	"fmt"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"syscall"
	"time"
)

// stopWait is how long a program gets to end after SIGTERM. The controller
// drains for 15 seconds.
const stopWait = 30 * time.Second

// stopProc ends the program p, if it still is the one that fps up started, and
// waits for its end. It reports whether there was one to end.
func stopProc(d localDirs, p localProc) bool {
	if p.PID <= 0 {
		return false
	}
	// The handle is taken before the check, so the signal cannot reach a later
	// program with the same id.
	proc, err := os.FindProcess(p.PID)
	if err != nil || !p.alive(d) {
		return false
	}
	_ = proc.Signal(syscall.SIGTERM)
	gone := func(wait time.Duration) bool {
		deadline := time.Now().Add(wait)
		for time.Now().Before(deadline) {
			if !p.alive(d) {
				return true
			}
			time.Sleep(50 * time.Millisecond)
		}
		return false
	}
	if !gone(stopWait) {
		_ = proc.Signal(syscall.SIGKILL)
		gone(5 * time.Second)
	}
	return true
}

// noArgs parses the command line of a local command without arguments.
func (a *app) noArgs(name string, args []string) error {
	pos, err := parse(a.newFlagSet("fps "+name), args)
	if err != nil {
		return err
	}
	return wantArgs(name, pos)
}

func (a *app) downCmd(_ context.Context, args []string) error {
	if err := a.noArgs("down", args); err != nil {
		return err
	}
	s, d := a.localInstall()
	if p := a.permanent(); p != nil {
		if running, _ := a.runningInstall(); running == nil {
			a.printf("Nothing of ./fps up is running. The permanent install keeps running; stop it with:\n  sudo systemctl stop %s %s\n", agentUnit, controllerUnit)
			return nil
		}
	}
	if s == nil {
		a.printf("Nothing is running.\n")
		return nil
	}
	lock, err := lockState(d)
	if err != nil {
		return err
	}
	defer func() { _ = lock.Close() }()
	if s, err = readState(d); err != nil {
		return err
	}
	// The agent first, so it does not report a lost controller.
	stopped := false
	if stopProc(d, s.Agent) {
		a.printf("stopped the agent\n")
		stopped = true
	}
	if stopProc(d, s.Controller) {
		a.printf("stopped the controller\n")
		stopped = true
	}
	s.Agent, s.Controller = localProc{}, localProc{}
	if err := writeState(d, s); err != nil {
		return err
	}
	if !stopped {
		a.printf("Nothing is running.\n")
		return nil
	}
	a.printf("The data stays in %s. Start again with: ./fps up\n", d.root)
	return nil
}

// localStatus is what fps status reports.
type localStatus struct {
	Controller        bool     `json:"controller_running"`
	Agent             bool     `json:"agent_running"`
	Address           string   `json:"address"`
	ControllerSince   string   `json:"controller_since,omitempty"`
	AgentSince        string   `json:"agent_since,omitempty"`
	ControllerVersion string   `json:"controller_version,omitempty"`
	ClientVersion     string   `json:"fps_version"`
	AgentsOnline      []string `json:"agents_online"`
	DataDir           string   `json:"data_dir"`
	ControllerLog     string   `json:"controller_log"`
	AgentLog          string   `json:"agent_log"`
}

func (a *app) statusCmd(ctx context.Context, args []string) error {
	if err := a.noArgs("status", args); err != nil {
		return err
	}
	s, d := a.localInstall()
	if running, _ := a.runningInstall(); running == nil {
		if err := a.unfinished(); err != nil {
			return err
		}
		if p := a.permanent(); p != nil {
			return a.systemStatusCmd(ctx, p)
		}
		if r, err := a.readRecord(); err == nil && r != nil && r.Role == roleAgent {
			return a.agentStatusCmd(ctx, r)
		}
	}
	if s == nil {
		return &outcomeError{msg: "nothing runs, FixingPointSystem was not started yet" + startWith(s)}
	}
	st := localStatus{
		Controller: s.Controller.alive(d), Agent: s.Agent.alive(d), Address: s.url() + "/",
		ControllerSince: s.Controller.Since, AgentSince: s.Agent.Since,
		ClientVersion: versionName(a.env.Version), AgentsOnline: []string{},
		DataDir: d.root, ControllerLog: d.controllerLog(), AgentLog: d.agentLog(),
	}
	var apiErr error
	if st.Controller && holdsPort(s.Controller.PID, s.Port) {
		c, err := a.localClient(s, d)
		if err != nil {
			return err
		}
		var caps struct {
			Version string `json:"controller_version"`
		}
		var list []apiAgent
		_, apiErr = c.fetchJSON(ctx, request{method: http.MethodGet, path: "/capabilities"}, &caps)
		if apiErr == nil {
			list, apiErr = agents(ctx, c)
		}
		st.ControllerVersion = caps.Version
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
		state := func(up bool, since string) string {
			if up {
				return "running since " + since
			}
			return "not running"
		}
		a.printf("controller  %s\n", state(st.Controller, st.ControllerSince))
		a.printf("agent       %s\n", state(st.Agent, st.AgentSince))
		if st.Controller {
			online := "none"
			if len(st.AgentsOnline) > 0 {
				online = strings.Join(st.AgentsOnline, ", ")
			}
			a.printf("online      %s\n", online)
			a.printf("web UI      %s\n", st.Address)
			a.printf("version     %s\n", firstNonEmpty(st.ControllerVersion, "unknown"))
		}
		a.printf("logs        %s\n            %s\n", st.ControllerLog, st.AgentLog)
		a.printChanged(s, d)
	}
	switch {
	case apiErr != nil:
		return apiErr
	case !st.Controller && !st.Agent:
		return &outcomeError{msg: "nothing runs" + startWith(s)}
	case !st.Controller || !st.Agent || len(st.AgentsOnline) == 0:
		who, log := "the agent", d.agentLog()
		if !st.Controller {
			who, log = "the controller", d.controllerLog()
		}
		return &outcomeError{msg: fmt.Sprintf("a part is not working, repair it with: ./fps up\n%s", logHint(who, log))}
	}
	return nil
}

// printChanged says that a program that runs is no longer the file that it was
// started from, as after a new download was unpacked over the old one.
func (a *app) printChanged(s *localState, d localDirs) {
	for _, p := range []localProc{s.Controller, s.Agent} {
		if !p.alive(d) {
			continue
		}
		running := fmt.Sprintf("/proc/%d/exe", p.PID)
		path, err := os.Readlink(running)
		if err != nil {
			continue
		}
		path = strings.TrimSuffix(path, " (deleted)")
		was, errWas := os.Stat(running)
		is, errIs := os.Stat(path)
		if errWas != nil || errIs != nil || os.SameFile(was, is) {
			continue
		}
		// The same download unpacked again is a new file with the old content.
		old, errOld := fileSum(running)
		now, errNow := fileSum(path)
		if errOld == nil && errNow == nil && old != now {
			a.printf("\nThe download in %s changed, and the programs that run are still the old ones. To change over: ./fps down, then ./fps up\n", filepath.Dir(path))
			return
		}
	}
}

func (a *app) tokenCmd(args []string) error {
	if err := a.noArgs("token", args); err != nil {
		return err
	}
	s, d := a.localInstall()
	file := d.token()
	if running, _ := a.runningInstall(); running == nil {
		if err := a.unfinished(); err != nil {
			return err
		}
		if p := a.permanent(); p != nil {
			if !canRead(a.at(tokenPath)) {
				return errors.New(a.noTokenHint())
			}
			s, file = &localState{Port: p.Port}, a.at(tokenPath)
		}
	}
	if s == nil {
		return errors.New("there is no token yet; start FixingPointSystem with: ./fps up")
	}
	data, err := os.ReadFile(file) //nolint:gosec // G304: the token of an install
	if err != nil {
		return fmt.Errorf("read the token: %w; run ./fps up", err)
	}
	// The one command that shows the token. It goes to standard output alone,
	// so it can also feed another program.
	a.eprintf("This token is the password of your install. Paste it into the sign in page and share it with nobody.\n")
	a.printf("%s\n", strings.TrimSpace(string(data)))
	return nil
}
