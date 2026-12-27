// SPDX-License-Identifier: GPL-3.0-only

package runs_test

import "testing"

// A function registered with BeforeRelease runs while the run still holds its
// agents, so no other run can load a plan on them before it returns (#1023).
func TestBeforeReleaseRunsWhileTheRunHoldsItsAgents(t *testing.T) {
	h := newHarness(t, nil)
	a := h.agent(t, "agent-a", nil)
	run := h.start(t, a)
	var holder string
	var calls int
	if !h.orch.BeforeRelease(run.ID, func() {
		calls++
		got, _ := h.mgr.Get("agent-a")
		holder = got.ReservedBy
	}) {
		t.Fatal("BeforeRelease of a running run answered false")
	}
	if err := a.Finish(); err != nil {
		t.Fatal(err)
	}
	h.wait(t, run.ID)
	if calls != 1 || holder != run.ID {
		t.Fatalf("calls = %d, agent held by %q, want one call while %s holds it", calls, holder, run.ID)
	}
	if h.orch.BeforeRelease(run.ID, func() { t.Error("ran for an ended run") }) {
		t.Error("BeforeRelease of an ended run answered true")
	}
	if h.orch.BeforeRelease("run-none", func() {}) {
		t.Error("BeforeRelease of an unknown run answered true")
	}
}
