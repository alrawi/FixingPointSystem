// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// The local install is one controller and one agent that fps up started as the
// user. Its state directory holds the settings, the API token, the data of the
// controller, and the logs. The other commands read it to find the controller
// without a flag.

import (
	"bufio"
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"net/url"
	"os"
	"os/user"
	"path/filepath"
	"strconv"
	"strings"
)

// localAgentID is the identity of the agent that fps up enrolls.
const localAgentID = "local"

// defaultPort is the REST port of the local install. The agent service and the
// enrollment service listen on the two ports after it.
const defaultPort = 8443

// localProc identifies a started program. The start time of /proc tells a
// program from a later one that got the same process id.
type localProc struct {
	PID     int    `json:"pid,omitempty"`
	Start   string `json:"start,omitempty"`
	Since   string `json:"since,omitempty"`
	Version string `json:"version,omitempty"`
}

// localState is the file state.json of the state directory.
type localState struct {
	Port       int       `json:"port"`
	Controller localProc `json:"controller"`
	Agent      localProc `json:"agent"`
}

func (s *localState) url() string { return "http://127.0.0.1:" + strconv.Itoa(s.Port) }

// localDirs are the paths of the state directory.
type localDirs struct{ root string }

func (d localDirs) path(name string) string { return filepath.Join(d.root, name) }

func (d localDirs) state() string         { return d.path("state.json") }
func (d localDirs) token() string         { return d.path("token") }
func (d localDirs) controllerLog() string { return d.path("controller.log") }
func (d localDirs) agentLog() string      { return d.path("agent.log") }

// stateRoot returns the state directory of the local install, or "" when the
// environment names no home directory.
func (a *app) stateRoot() string {
	if d := a.env.Getenv("XDG_STATE_HOME"); filepath.IsAbs(d) {
		return filepath.Join(d, "fixingpoint")
	}
	if h := a.env.Getenv("HOME"); filepath.IsAbs(h) {
		return filepath.Join(h, ".local", "state", "fixingpoint")
	}
	return ""
}

// localInstall returns the local install of the user, or nil when fps up never
// ran or the state is not a private directory of this user.
func (a *app) localInstall() (*localState, localDirs) {
	d := localDirs{root: a.stateRoot()}
	if d.root == "" || checkPrivateDir(d.root) != nil {
		return nil, d
	}
	s, err := readState(d)
	if err != nil || s.Port == 0 {
		return nil, d
	}
	return s, d
}

func readState(d localDirs) (*localState, error) {
	data, err := os.ReadFile(d.state())
	if errors.Is(err, os.ErrNotExist) {
		return &localState{}, nil
	}
	if err != nil {
		return nil, err
	}
	var s localState
	if err := json.Unmarshal(data, &s); err != nil {
		return nil, fmt.Errorf("the file %s is damaged, delete it and run ./fps up: %w", d.state(), err)
	}
	return &s, nil
}

func writeState(d localDirs, s *localState) error {
	data, err := json.MarshalIndent(s, "", "  ")
	if err != nil {
		return err
	}
	return writePrivate(d.state(), append(data, '\n'))
}

// writePrivate replaces path with a file that only its owner can read.
func writePrivate(path string, data []byte) error {
	f, err := os.CreateTemp(filepath.Dir(path), ".new-*") // mode 0600
	if err != nil {
		return err
	}
	_, err = f.Write(data)
	err = errors.Join(err, f.Close())
	if err == nil {
		err = os.Rename(f.Name(), path)
	}
	if err != nil {
		_ = os.Remove(f.Name())
	}
	return err
}

// alive reports whether p still is the program that fps up started. Its command
// line names the state directory, and its start time is the recorded one.
func (p localProc) alive(d localDirs) bool {
	if p.PID <= 0 || p.Start == "" {
		return false
	}
	state, start, ok := procStat(p.PID)
	if !ok || start != p.Start || state == "Z" || state == "X" {
		return false
	}
	cmdline, err := os.ReadFile(fmt.Sprintf("/proc/%d/cmdline", p.PID))
	return err == nil && bytes.Contains(cmdline, []byte(d.root+string(filepath.Separator)))
}

// procStat returns the state letter and the start time of a process.
func procStat(pid int) (state, start string, ok bool) {
	data, err := os.ReadFile(fmt.Sprintf("/proc/%d/stat", pid))
	if err != nil {
		return "", "", false
	}
	// The second field is the program name in parentheses and may hold spaces.
	i := bytes.LastIndexByte(data, ')')
	if i < 0 {
		return "", "", false
	}
	f := strings.Fields(string(data[i+1:]))
	if len(f) < 20 {
		return "", "", false
	}
	return f[0], f[19], true
}

// listener is one listening TCP socket of /proc/net.
type listener struct {
	uid   string
	inode string
}

// listeners returns the sockets that would stop a program from listening on
// 127.0.0.1:port, which are those of the loopback and the wildcard addresses.
func listeners(port int) []listener {
	var out []listener
	for _, file := range []string{"/proc/net/tcp", "/proc/net/tcp6"} {
		f, err := os.Open(file) //nolint:gosec // G304: a fixed path
		if err != nil {
			continue
		}
		sc := bufio.NewScanner(f)
		for sc.Scan() {
			v := strings.Fields(sc.Text())
			if len(v) < 10 || v[3] != "0A" { // 0A is LISTEN
				continue
			}
			addr, p, ok := strings.Cut(v[1], ":")
			if n, err := strconv.ParseInt(p, 16, 32); !ok || err != nil || int(n) != port {
				continue
			}
			switch addr {
			case "0100007F", "00000000", "00000000000000000000000000000000", "0000000000000000FFFF00000100007F":
				out = append(out, listener{uid: v[7], inode: v[9]})
			}
		}
		_ = f.Close()
	}
	return out
}

// socketInodes returns the sockets that the process holds open.
func socketInodes(pid string) map[string]bool {
	dir := "/proc/" + pid + "/fd"
	entries, err := os.ReadDir(dir)
	if err != nil {
		return nil
	}
	out := map[string]bool{}
	for _, e := range entries {
		if t, err := os.Readlink(filepath.Join(dir, e.Name())); err == nil {
			if inode, ok := strings.CutPrefix(t, "socket:["); ok {
				out[strings.TrimSuffix(inode, "]")] = true
			}
		}
	}
	return out
}

// holdsPort reports whether the process listens on the port. The client sends
// the token of the local install only to a port that its own controller holds,
// so another program on this host cannot collect it.
func holdsPort(pid, port int) bool {
	ls := listeners(port)
	if len(ls) == 0 {
		return false
	}
	held := socketInodes(strconv.Itoa(pid))
	for _, l := range ls {
		if !held[l.inode] {
			return false
		}
	}
	return true
}

// portOwner describes the program that listens on the port, as far as this
// user can read it.
func portOwner(port int) string {
	ls := listeners(port)
	if len(ls) == 0 {
		return "another program"
	}
	procs, _ := os.ReadDir("/proc")
	for _, p := range procs {
		if _, err := strconv.Atoi(p.Name()); err != nil {
			continue
		}
		held := socketInodes(p.Name())
		for _, l := range ls {
			if held[l.inode] {
				comm, _ := os.ReadFile("/proc/" + p.Name() + "/comm")
				return fmt.Sprintf("the program %q (process %s, user %s)", strings.TrimSpace(string(comm)), p.Name(), userName(l.uid))
			}
		}
	}
	return "a program of the user " + userName(ls[0].uid)
}

// userName is the name of the user with this id, or the id.
func userName(uid string) string {
	if u, err := user.LookupId(uid); err == nil {
		return u.Username
	}
	return "with id " + uid
}

// portBusy reports whether nothing can listen on 127.0.0.1:port now.
func portBusy(port int) bool {
	l, err := net.Listen("tcp4", "127.0.0.1:"+strconv.Itoa(port))
	if err != nil {
		return true
	}
	_ = l.Close()
	return false
}

// isLocalURL reports whether raw names the REST server of the local install.
func isLocalURL(raw string, s *localState) bool {
	u, err := url.Parse(strings.TrimRight(raw, "/"))
	return err == nil && u.Scheme == "http" && u.Path == "" && u.User == nil &&
		(u.Hostname() == "127.0.0.1" || u.Hostname() == "localhost") && u.Port() == strconv.Itoa(s.Port)
}

// startWith ends the message that nothing runs with the command that starts it.
// A plain fps up uses the port of the last one, so with that port taken the
// command names a free one.
func startWith(s *localState) string {
	port := defaultPort
	if s != nil && s.Port != 0 {
		port = s.Port
	}
	for p := port; p <= port+2; p++ {
		if portBusy(p) {
			free := 9443
			for free < 65533 && (portBusy(free) || portBusy(free+1) || portBusy(free+2)) {
				free += 1000
			}
			return fmt.Sprintf(", and port %d is in use; start it with: ./fps up --port %d", p, free)
		}
	}
	return "; start it with: ./fps up"
}

// runningInstall returns the install of fps up when a part of it runs.
func (a *app) runningInstall() (*localState, localDirs) {
	s, d := a.localInstall()
	if s == nil || (!s.Controller.alive(d) && !s.Agent.alive(d)) {
		return nil, d
	}
	return s, d
}

// resolveURL sets the controller URL of a command that has no --url and no
// FPS_URL. The install of fps up of this user comes first while it runs, then
// the permanent install of the host, then a stopped install of fps up. A
// command for one of them also gets its token when no flag and no variable
// names one.
func (a *app) resolveURL() error {
	s, d := a.localInstall()
	explicit := a.g.URL != ""
	named := firstNonEmpty(a.g.TokenFile, a.env.Getenv("FPS_TOKEN_FILE"), a.env.Getenv("FPS_TOKEN")) != ""
	if p := a.permanent(); p != nil {
		running, _ := a.runningInstall()
		mine := explicit && isLocalURL(a.g.URL, &localState{Port: p.Port}) && (running == nil || running.Port != p.Port)
		if mine || (!explicit && running == nil) {
			switch {
			case named:
				a.g.URL, a.local, a.system = p.url(), true, p
				return nil
			case canRead(a.at(tokenPath)):
				if !a.host().controllerHolds(p) {
					return &NetError{Err: errors.New("the controller of the permanent install does not run; start it with: sudo systemctl start " + controllerUnit + " " + agentUnit)}
				}
				a.g.URL, a.local, a.system, a.localToken = p.url(), true, p, a.at(tokenPath)
				return nil
			case s == nil:
				return &NetError{Err: errors.New(a.noTokenHint())}
			}
		}
	}
	if s == nil || (explicit && !isLocalURL(a.g.URL, s)) {
		if !explicit {
			a.g.URL, a.defaulted = defaultURL, true
		}
		return nil
	}
	a.g.URL = s.url()
	a.local = true
	if named {
		return nil
	}
	if s.Controller.alive(d) && holdsPort(s.Controller.PID, s.Port) {
		a.localToken = d.token()
		return nil
	}
	if explicit {
		return nil
	}
	return &NetError{Err: errors.New("the local controller is not running, start it with: ./fps up")}
}

// agentHint says where to look when the local agent cannot take a run.
func (a *app) agentHint() string {
	if a.system != nil {
		return "name the local agent with --agent " + localAgentID + ", and see its log with: journalctl -u " + agentUnit
	}
	s, d := a.localInstall()
	if s == nil || !a.local {
		return "look at the log of the agent on its host"
	}
	var b strings.Builder
	if s.Agent.alive(d) {
		b.WriteString("name the local agent with --agent " + localAgentID + ", and see its state with: ./fps status")
	} else {
		b.WriteString("the local agent is not running, start it again with: ./fps up")
	}
	b.WriteString("\n" + logHint("the agent", d.agentLog()))
	return b.String()
}

// logHint names a log and its last error line.
func logHint(who, path string) string {
	s := "the log of " + who + " is " + path
	if line := lastErrorLine(path); line != "" {
		s += "\nits last error: " + line
	}
	return s
}

// lastErrorLine returns the last line of a log that reports an error, in
// words. It reads the JSON lines of both programs and their plain lines.
func lastErrorLine(path string) string {
	f, err := os.Open(path) //nolint:gosec // G304: a log of the state directory
	if err != nil {
		return ""
	}
	defer func() { _ = f.Close() }()
	if st, err := f.Stat(); err == nil && st.Size() > 64<<10 {
		if _, err := f.Seek(-64<<10, 2); err != nil {
			return ""
		}
	}
	last := ""
	sc := bufio.NewScanner(f)
	sc.Buffer(nil, 64<<10)
	for sc.Scan() {
		line := sc.Text()
		var rec struct {
			Level  string `json:"level"`
			Msg    string `json:"msg"`
			Error  string `json:"error"`
			Fields struct {
				Message string `json:"message"`
				Error   string `json:"error"`
			} `json:"fields"`
		}
		switch {
		case json.Unmarshal([]byte(line), &rec) == nil:
			if rec.Level == "ERROR" {
				last = strings.Trim(firstNonEmpty(rec.Msg, rec.Fields.Message)+": "+firstNonEmpty(rec.Error, rec.Fields.Error), ": ")
			}
		case strings.Contains(line, "error") || strings.Contains(line, "panicked"):
			last = line
		}
	}
	if len(last) > 400 {
		last = last[:400] + "..."
	}
	return last
}
