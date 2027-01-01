// SPDX-License-Identifier: GPL-3.0-only

package runs_test

import (
	"net/http"
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
)

// TestFailureSamplesReachTheRun checks CON-45: what a heartbeat says of the
// failed sessions is in the run and in the REST body. A control character that
// a peer of the test sent does not get that far, and an unknown side neither.
func TestFailureSamplesReachTheRun(t *testing.T) {
	h := newHarness(t, nil)
	sample := func(side, detail string) *agentpb.FailureSample {
		return &agentpb.FailureSample{
			MixEntry: "visit", Scenario: "web/visit", Flow: "page", Side: side,
			Action: "action 5: assert", Reason: "pattern_mismatch", Detail: detail, Count: 3,
		}
	}
	many := []*agentpb.FailureSample{sample("client", "the value is \x1b[31m403\n"), sample("nobody", "x")}
	for range 40 {
		many = append(many, sample("server", strings.Repeat("\u00e9", 2000)))
	}
	a, err := fakeagent.Start(testContext(t), fakeagent.Options{
		ID: "agent-a", Dial: h.dial, RunBackend: agentpb.Backend_BACKEND_KERNEL, Failures: many,
	})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(a.Close)
	run := h.start(t, a)
	got := h.reported(t, run.ID, 1).AgentRuns[0].Failures
	if len(got) != 24 {
		t.Fatalf("%d samples, want the bound of 24", len(got))
	}
	if got[0].Detail != "the value is  [31m403 " || got[0].Count != 3 || got[0].Scenario != "web/visit" {
		t.Errorf("sample %+v", got[0])
	}
	if n := len(got[2].Detail); n != 512 {
		t.Errorf("a detail of %d bytes, want 512", n)
	}

	rh := newRESTHarness(t, h.orch)
	rec := rh.call(t, http.MethodGet, "/runs/{id}", map[string]string{"id": run.ID}, "", true)
	body := decodeRun(t, rec)
	if body.Agents == nil || (*body.Agents)[0].FailureSamples == nil {
		t.Fatalf("no samples in %s", rec.Body)
	}
	samples := *(*body.Agents)[0].FailureSamples
	if len(samples) != 23 || samples[0].Flow != "page" || samples[0].Action != "action 5: assert" || samples[1].Side != "server" {
		t.Errorf("samples of the body: %d, %+v", len(samples), samples[0])
	}
}
