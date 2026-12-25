// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"context"
	"errors"
	"fmt"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"time"
)

const (
	demoReport = "report.html"
	// demoServer is the address that the server side of the sample test
	// listens on, with the port of the scenario.
	demoServer = "127.92.0.1:8080"
)

// demoTest is the sample test: 100 HTTP fetches a second for 10 seconds, with
// both sides on the local agent and every address on loopback.
const demoTest = `# The sample test of fps demo. It stays on this computer.
apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: demo }
topology: app_sim
network:
  ports:
    - { name: client0, location: %[1]s }
    - { name: server0, location: %[1]s }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: 127.91.0.0/24, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: 127.92.0.0/24, count: 1 }
profile:
  basis: sessions
  mix:
    - { scenario: http1/single_fetch, weight: 1 }
load:
  objective: { type: sessions_per_second, value: 100 }
  phases:
    - { name: steady, duration_s: 10, shape: hold }
timeline: { seed: 7 }
criteria:
  - { metric: sessions.failed_ratio, op: "==", value: 0 }
`

func (a *app) demoCmd(ctx context.Context, args []string) error {
	if err := a.noArgs("demo", args); err != nil {
		return err
	}
	s, d := a.localInstall()
	var sys *record
	if running, _ := a.runningInstall(); running == nil {
		if err := a.unfinished(); err != nil {
			return err
		}
		if p := a.permanent(); p != nil {
			sys, s = p, &localState{Port: p.Port}
		}
	}
	if sys == nil && (s == nil || !s.Controller.alive(d) || !holdsPort(s.Controller.PID, s.Port)) {
		return errors.New("FixingPointSystem is not running" + startWith(s))
	}
	if a.g.URL != "" && !isLocalURL(a.g.URL, s) {
		return usagef("fps demo runs on the install of this computer, and --url or FPS_URL names %s; unset it", a.g.URL)
	}
	if sys != nil && !canRead(a.at(tokenPath)) {
		return errors.New(a.noTokenHint())
	}
	agentLog := func() string {
		if sys != nil {
			return "the log of the agent: journalctl -u " + agentUnit
		}
		return logHint("the agent", d.agentLog())
	}
	// Refuse before the run, not after it, when the report has no place.
	probe, err := os.CreateTemp(".", ".report-*")
	if err != nil {
		return fmt.Errorf("cannot write %s here; change to a directory of yours, such as your home directory: %w", demoReport, err)
	}
	_ = probe.Close()
	_ = os.Remove(probe.Name())

	var c *Client
	if sys != nil {
		c, err = a.systemClient(sys)
	} else {
		c, err = a.localClient(s, d)
	}
	if err != nil {
		return err
	}
	list, err := agents(ctx, c)
	if err != nil {
		return err
	}
	iface := ""
	for _, ag := range list {
		if ag.ID != localAgentID || ag.State == "offline" || (sys == nil && !s.Agent.alive(d)) {
			continue
		}
		if usable(ag) {
			iface = loopbackPort(ag)
		} else {
			// A computer with no network card: the agent reports no
			// interface, and the controller then accepts any.
			iface = loopbackName()
		}
	}
	if iface == "" {
		return fmt.Errorf("the local agent is not ready, see fps status\n%s", agentLog())
	}
	if l, err := net.Listen("tcp4", demoServer); err != nil {
		return fmt.Errorf("the sample test needs %s, and %s uses it; stop that program and try again", demoServer, portOwner(8080))
	} else if err := l.Close(); err != nil {
		return err
	}
	test := fmt.Appendf(nil, demoTest, localAgentID+"/"+iface)
	a.printf("Sample test: 100 HTTP fetches a second for 10 seconds, on this computer only.\n")
	if sys == nil {
		if err := writePrivate(d.path("demo.yaml"), test); err != nil {
			return err
		}
		a.printf("The test is in %s\n", d.path("demo.yaml"))
	}
	ref, _, err := a.upload(ctx, c, test, "application/yaml", "demo.yaml")
	if err != nil {
		return err
	}
	var run Run
	body := []byte(`{"config_id":` + quote(ref.ID) + `,"agents":[` + quote(localAgentID) + `]}`)
	if _, err := c.fetchJSON(ctx, request{method: http.MethodPost, path: "/runs", body: body, ctype: "application/json"}, &run); err != nil {
		return err
	}
	run, err = a.follow(ctx, c, run)
	if err != nil {
		return err
	}
	q := url.Values{}
	q.Set("format", "html")
	html, err := c.fetch(ctx, request{method: http.MethodGet, path: "/runs/" + run.ID + "/report", query: q, accept: "text/html"})
	if err != nil {
		return err
	}
	path, err := filepath.Abs(demoReport)
	if err != nil {
		return err
	}
	if err := writeShared(path, html); err != nil {
		return fmt.Errorf("write the report: %w", err)
	}
	verdict := "failed"
	outcome := run.outcome()
	if outcome == nil {
		verdict = "passed"
	}
	a.printf("\nSessions: %.0f succeeded, %.0f failed\nVerdict:  %s\nReport:   %s\n",
		run.Summary["sessions_succeeded"], run.Summary["sessions_failed"], verdict, path)
	a.printf("Open the report in a web browser, or see the run in the web UI at %s/\n", s.url())
	if outcome != nil {
		a.eprintf("fps: %s\n", agentLog())
	}
	return outcome
}

// usable reports whether a test can name the agent: it is online and reports
// an interface.
func usable(ag apiAgent) bool { return ag.State != "offline" && len(ag.Ports) > 0 }

// loopbackPort is the interface that a test over loopback names on a usable
// agent: lo when the agent reports it, else its first one. Loopback traffic
// ignores the interface, but the test must name one that the agent reports.
func loopbackPort(ag apiAgent) string {
	for _, p := range ag.Ports {
		if p.Name == "lo" {
			return p.Name
		}
	}
	return ag.Ports[0].Name
}

// loopbackName is the name of the loopback interface of this computer, or ""
// when it has none.
func loopbackName() string {
	list, err := net.Interfaces()
	if err != nil {
		return ""
	}
	for _, i := range list {
		if i.Flags&net.FlagLoopback != 0 {
			return i.Name
		}
	}
	return ""
}

// follow waits for the end of a run and says every two seconds that it still
// runs. An interrupt stops the run.
func (a *app) follow(ctx context.Context, c *Client, run Run) (Run, error) {
	id := run.ID
	start := a.env.Now()
	tick := time.NewTicker(time.Second)
	defer tick.Stop()
	for n := 1; !finalState(run.State); n++ {
		select {
		case <-ctx.Done():
			stop, cancel := context.WithTimeout(context.WithoutCancel(ctx), 5*time.Second)
			defer cancel()
			if _, err := c.fetch(stop, request{method: http.MethodPost, path: "/runs/" + id + ":stop", body: []byte(`{}`), ctype: "application/json"}); err == nil {
				a.eprintf("fps: stopping the sample run %s\n", id)
			}
			return run, ctx.Err()
		case <-tick.C:
		}
		var err error
		if run, _, err = a.getRun(ctx, c, id); err != nil {
			return run, err
		}
		if n%2 == 0 && !finalState(run.State) {
			a.printf("  %s, %d s\n", run.State, int(a.env.Now().Sub(start).Seconds()))
		}
	}
	return run, nil
}

// writeShared replaces path with a file that others may read, as a report is
// meant to be passed on. It never writes through a link.
func writeShared(path string, data []byte) error {
	f, err := os.CreateTemp(filepath.Dir(path), ".report-*")
	if err != nil {
		return err
	}
	_, err = f.Write(data)
	err = errors.Join(err, f.Chmod(0o644), f.Close())
	if err == nil {
		err = os.Rename(f.Name(), path)
	}
	if err != nil {
		_ = os.Remove(f.Name())
	}
	return err
}
