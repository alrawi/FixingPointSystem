// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"time"
)

const (
	// captureHeaderTimeout is how long a download may take to begin. The
	// controller first fetches the file of each agent.
	captureHeaderTimeout = 10 * time.Minute
	// maxCaptureSession is the largest max_session_bytes of REST 0.21.0.
	maxCaptureSession = 32 << 20
)

// noCaptureNote is said of the file of an agent older than 1.2.
const noCaptureNote = "This agent does not say whether sessions are missing in the file. An agent from version 1.2 on does."

// serverPorts matches the server ports that a capture takes in place of the
// name of a port of the test: 80, 80,443, or 8000-8999.
var serverPorts = regexp.MustCompile(`^[0-9]+(-[0-9]+)?(, *[0-9]+(-[0-9]+)?)*$`)

// captureOptions are the capture flags of run start.
type captureOptions struct {
	file    string
	port    string
	session int
}

func (a *app) captureFlags(fs *flag.FlagSet) *captureOptions {
	co := &captureOptions{}
	fs.StringVar(&co.file, "capture", "", "record the traffic of the run in this pcapng `FILE`, for Wireshark; follows the run as --watch does")
	fs.StringVar(&co.port, "capture-port", "", "what to record: the name of a port of the test, or server ports such as 80,443 (default: the port of the clients)")
	fs.IntVar(&co.session, "capture-session-bytes", 0, "how many `BYTES` of each session to record, up to 33554432 (default 1048576)")
	return co
}

// check refuses the flags that cannot work, before anything runs.
func (co *captureOptions) check() error {
	if co.file == "" {
		if co.port != "" || co.session != 0 {
			return usagef("--capture-port and --capture-session-bytes need --capture FILE")
		}
		return nil
	}
	if co.session < 0 || co.session > maxCaptureSession {
		return usagef("--capture-session-bytes must be between 1 and %d", maxCaptureSession)
	}
	if st, err := os.Stat(co.file); err == nil && !st.Mode().IsRegular() {
		return usagef("--capture %s is not a regular file", co.file)
	}
	probe, err := os.CreateTemp(filepath.Dir(co.file), ".capture-*")
	if err != nil {
		return usagef("--capture %s cannot be written: %v", co.file, err)
	}
	_ = probe.Close()
	_ = os.Remove(probe.Name())
	return nil
}

// choosePort checks the port of the flag against the test, or takes the port
// of the clients, whose sessions hold both directions of the traffic.
func (co *captureOptions) choosePort(ctx context.Context, c *Client, configID string) error {
	var test testDoc
	if _, err := c.fetchJSON(ctx, request{method: http.MethodGet, path: "/configs/" + configID}, &test); err != nil {
		return err
	}
	var names, clients []string
	for _, p := range test.Network.Ports {
		names = append(names, p.Name)
	}
	for _, p := range test.Network.Pools {
		if p.Role == "client" && !slices.Contains(clients, p.Port) {
			clients = append(clients, p.Port)
		}
	}
	switch {
	case co.port != "":
		if !slices.Contains(names, co.port) && !serverPorts.MatchString(co.port) {
			return usagef("--capture-port %q is not a port of the test (%s) and not a list of server ports such as 80,443", co.port, printable(strings.Join(names, ", ")))
		}
	case len(clients) == 1:
		co.port = clients[0]
	default:
		return usagef("the test has %d ports with clients, name the one to record with --capture-port: %s", len(clients), printable(strings.Join(names, ", ")))
	}
	return nil
}

// startCapture waits until run id runs, and starts the capture. It returns ""
// and no error when the run ended before.
func (a *app) startCapture(ctx context.Context, c *Client, id string, co *captureOptions) (string, error) {
	body := map[string]any{"port": co.port}
	if co.session > 0 {
		body["max_session_bytes"] = co.session
	}
	data, err := json.Marshal(body)
	if err != nil {
		return "", err
	}
	for {
		run, _, err := a.getRun(ctx, c, id)
		if err != nil {
			return "", err
		}
		if finalState(run.State) || run.State == "stopping" {
			return "", nil
		}
		if run.State == "running" {
			break
		}
		select {
		case <-ctx.Done():
			return "", ctx.Err()
		case <-time.After(50 * time.Millisecond):
		}
	}
	var started runCapture
	_, err = c.fetchJSON(ctx, request{method: http.MethodPost, path: "/runs/" + id + "/captures", body: data, ctype: "application/json"}, &started)
	if err == nil && !idPattern.MatchString(started.ID) {
		err = fmt.Errorf("the controller answered with the capture id %q", started.ID)
	}
	return started.ID, err
}

// watchAndCapture follows run id as watch does, records its traffic, and
// writes the file when the run ended. A run that failed is the result of the
// command, and else a capture without a file.
func (a *app) watchAndCapture(ctx context.Context, c *Client, id string, wo *watchOptions, co *captureOptions) error {
	capture, capErr := a.startCapture(ctx, c, id, co)
	switch {
	case ctx.Err() != nil:
	case capErr != nil:
		a.eprintf("fps: the capture did not start, and the run goes on without it: %v\n", printableError(capErr))
	case capture == "":
		capErr = errors.New("the run ended before the capture could start")
	}
	err := a.watch(ctx, c, id, wo)
	if ctx.Err() != nil {
		if capture != "" {
			a.eprintf("fps: %s was not written, the capture %s stays on the controller\n", co.file, capture)
		}
		return err
	}
	if capErr == nil {
		capErr = a.saveCapture(ctx, c, id, capture, co.file)
	}
	if capErr == nil {
		return err
	}
	a.eprintf("fps: %s was not written\n", co.file)
	if err != nil {
		a.eprintf("fps: %v\n", printableError(capErr))
		return err
	}
	return capErr // the caller prints it with its hint
}

// saveCapture downloads a capture into file and says what it holds.
func (a *app) saveCapture(ctx context.Context, c *Client, id, capture, file string) error {
	patient := *c
	hc := *c.http
	if tr, ok := hc.Transport.(*http.Transport); ok {
		tr = tr.Clone()
		tr.ResponseHeaderTimeout = captureHeaderTimeout
		hc.Transport = tr
	}
	patient.http = &hc
	resp, err := patient.do(ctx, request{method: http.MethodGet, path: "/runs/" + id + "/captures/" + capture, accept: "application/vnd.tcpdump.pcap"})
	if err != nil {
		return err
	}
	defer func() { _ = resp.Body.Close() }()
	f, err := os.CreateTemp(filepath.Dir(file), ".capture-*")
	if err != nil {
		return err
	}
	n, err := io.Copy(f, resp.Body)
	if err != nil {
		err = c.netError(err)
	}
	// Wireshark mostly runs as another user than a `sudo fps`. The file has no
	// TLS keys, because the command does not ask for them.
	err = errors.Join(err, f.Chmod(0o644), f.Close())
	if err == nil {
		err = os.Rename(f.Name(), file)
	}
	if err != nil {
		_ = os.Remove(f.Name())
		return err
	}
	a.eprintf("wrote %s (%d bytes)\n", file, n)
	if missing := resp.Header.Get("X-FPS-Capture-Missing"); missing != "" {
		a.eprintf("It lacks the traffic of these agents, whose files could not be fetched: %s\n", printable(missing))
	}
	var list []runCapture
	if _, err := c.fetchJSON(ctx, request{method: http.MethodGet, path: "/runs/" + id + "/captures"}, &list); err != nil {
		a.eprintf("What the capture holds could not be read: %v\n", printableError(err))
		return nil
	}
	for _, x := range list {
		if x.ID != capture {
			continue
		}
		for _, f := range x.Files {
			who := ""
			if len(x.Files) > 1 {
				who = f.Agent + ": "
			}
			switch {
			case f.Error != "":
				a.eprintf("%s\n", printable(who+"not recorded: "+f.Error))
			case f.Note != "":
				a.eprintf("%s\n", printable(who+f.Note))
			default:
				a.eprintf("%s\n", printable(who+noCaptureNote))
			}
		}
	}
	return nil
}
