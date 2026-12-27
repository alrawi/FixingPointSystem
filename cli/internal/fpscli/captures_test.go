// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"net/http"
	"strings"
	"testing"
)

// `fps run show` prints each capture of the run and its note (issue #1023).
func TestRunShowPrintsTheCaptures(t *testing.T) {
	report := `{"captures":[{"id":"cap-1","port":"18681","state":"completed","files":[
		{"agent":"local","started":true,"packets":40,"bytes":5300,"note":"A user stopped it."},
		{"agent":"b","started":false,"error":"no such port\u001b[2J"}]}]}`
	srv := newStub(t, func(w http.ResponseWriter, r *http.Request) {
		if strings.HasSuffix(r.URL.Path, "/report") {
			writeJSON(w, 200, report)
			return
		}
		writeJSON(w, 200, `{"id":"r1","config_id":"c1","state":"completed"}`)
	})
	res := cli(t, srv.URL, "", "run", "show", "r1")
	if res.code != ExitOK {
		t.Fatalf("exit %d, stderr %s", res.code, res.stderr)
	}
	for _, want := range []string{
		"Captures:", "cap-1, port 18681, agent local: completed, 40 packets, 5300 bytes\n    A user stopped it.\n",
		"cap-1, port 18681, agent b: not started: no such port",
	} {
		if !strings.Contains(res.stdout, want) {
			t.Errorf("no %q in:\n%s", want, res.stdout)
		}
	}
	if strings.Contains(res.stdout, "\x1b") {
		t.Error("a control character reaches the terminal")
	}

	// A run without captures gets no section, and a controller without the
	// report does not fail the command.
	for _, status := range []int{http.StatusOK, http.StatusNotFound, http.StatusInternalServerError} {
		srv := newStub(t, func(w http.ResponseWriter, r *http.Request) {
			if strings.HasSuffix(r.URL.Path, "/report") {
				if status != http.StatusOK {
					problem(w, status, "no report")
					return
				}
				writeJSON(w, 200, `{}`)
				return
			}
			writeJSON(w, 200, `{"id":"r1","config_id":"c1","state":"completed"}`)
		})
		res := cli(t, srv.URL, "", "run", "show", "r1")
		if res.code != ExitOK || strings.Contains(res.stdout, "Captures") {
			t.Errorf("status %d: exit %d\n%s%s", status, res.code, res.stdout, res.stderr)
		}
		if failed := strings.Contains(res.stderr, "could not be read"); failed != (status == http.StatusInternalServerError) {
			t.Errorf("status %d: stderr %q", status, res.stderr)
		}
	}
}
