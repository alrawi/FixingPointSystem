// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"bytes"
	"encoding/json"
	"testing"
)

// TestWriteFailures checks CON-45: the text of a run names what the first
// failed sessions saw, the clients first, and a run without any says nothing.
func TestWriteFailures(t *testing.T) {
	var run Run
	body := `{"agents": [{"agent": "old"}, {"agent": "b", "failure_samples": [
		{"scenario": "web/visit", "flow": "page", "side": "server", "action": "action 3: expect", "reason": "unexpected_reset", "detail": "", "count": 60},
		{"scenario": "web/visit", "flow": "page", "side": "client", "action": "action 5: assert", "reason": "pattern_mismatch", "detail": "the value is 403", "count": 4}]}]}`
	if err := json.Unmarshal([]byte(body), &run); err != nil {
		t.Fatal(err)
	}
	var out bytes.Buffer
	writeFailures(&out, run.Agents)
	want := "\nWhy sessions failed (the first failures of each scenario):\n" +
		"  4 x web/visit, client, flow page, action 5: assert: pattern_mismatch\n      the value is 403\n" +
		"  60 x web/visit, server, flow page, action 3: expect: unexpected_reset\n"
	if out.String() != want {
		t.Errorf("got %q, want %q", out.String(), want)
	}
	out.Reset()
	writeFailures(&out, run.Agents[:1])
	if out.Len() != 0 {
		t.Errorf("got %q for a run without failures", out.String())
	}
}
