// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"
)

func TestRunShowsTheWarmup(t *testing.T) {
	const sentence = "The first 5.5 s were warm up and do not count."
	var r Run
	if err := json.Unmarshal([]byte(`{"id":"r","state":"completed","warmup_excluded_s":5.537,"summary":{"sessions_attempted":10}}`), &r); err != nil {
		t.Fatal(err)
	}
	var out bytes.Buffer
	writeRun(&out, &r)
	before, _, ok := strings.Cut(out.String(), "Totals:")
	if !ok || !strings.Contains(before, sentence) {
		t.Fatalf("no sentence before the totals:\n%s", out.String())
	}
	out.Reset()
	writeRun(&out, &Run{ID: "r", Summary: map[string]float64{"sessions_attempted": 10}})
	if strings.Contains(out.String(), "warm up") {
		t.Fatalf("a run that left nothing out says so:\n%s", out.String())
	}
}

// The counts of the servers cover the whole run and the sessions of the
// summary do not, so the two are not compared.
func TestWarmupDoesNotCompareTheServerCounts(t *testing.T) {
	var out bytes.Buffer
	a := &app{env: Env{Stdout: &out}}
	a.writeSplit(&Run{ID: "r", State: "completed", WarmupExcludedS: 5, Agents: []reportAgent{{Agent: "a", Role: "clients"}, {Agent: "b", Role: "servers"}},
		Summary: map[string]float64{"sessions_attempted": 10, "sessions_succeeded": 10, "server_sessions_arrived": 14, "server_sessions_finished": 14}})
	want := "14 sessions arrived, 14 finished, warm up included"
	if !strings.Contains(out.String(), want) || strings.Contains(out.String(), "of 10") || strings.Contains(out.String(), "did not") {
		t.Fatalf("at the servers:\n%s", out.String())
	}
}
