// SPDX-License-Identifier: GPL-3.0-only

package compiler

import (
	"errors"
	"path/filepath"
	"strings"
	"testing"
)

// TestDrainTimeoutReachesThePlans checks BUG-1007: load.drain_s becomes
// Plan.drainTimeout in every plan. Absent and 30, the time of every agent,
// write no field, and another time needs DrainEngineAPI on every agent.
func TestDrainTimeoutReachesThePlans(t *testing.T) {
	req := func(t *testing.T, drain *int, engine ...string) Request {
		cfg := loadConfig(t, filepath.Join("testdata", "two_agents.yaml"))
		cfg.Load.DrainS = drain
		r := Request{RunID: "r", Config: cfg, Scenarios: exampleCatalog(t)}
		for i, v := range engine {
			r.Agents = append(r.Agents, Agent{ID: string(rune('a' + i)), Cores: 1, EngineAPI: v})
		}
		return r
	}
	n := func(v int) *int { return &v }
	for _, tc := range []struct {
		name  string
		drain *int
		want  string
	}{
		{"absent", nil, ""},
		{"the default", n(30), ""},
		{"zero", n(0), `"drainTimeout": "0s"`},
		{"long", n(300), `"drainTimeout": "300s"`},
	} {
		t.Run(tc.name, func(t *testing.T) {
			engine := DrainEngineAPI
			if tc.want == "" {
				engine = "0.2.10"
			}
			plans, err := Compile(req(t, tc.drain, engine, engine))
			if err != nil {
				t.Fatal(err)
			}
			for _, p := range plans {
				data, err := p.MarshalCanonical()
				if err != nil {
					t.Fatal(err)
				}
				has := strings.Contains(string(data), "drainTimeout")
				if has != (tc.want != "") || !strings.Contains(string(data), tc.want) {
					t.Errorf("plan %s: want %q in %s", p.PlanID, tc.want, data)
				}
			}
		})
	}
	for _, drain := range []int{0, 300} {
		_, err := Compile(req(t, n(drain), DrainEngineAPI, "0.2.10"))
		if !errors.Is(err, ErrAgentTooOld) {
			t.Fatalf("drain %d: error %v, want ErrAgentTooOld", drain, err)
		}
		for _, want := range []string{"load.drain_s", "agent b", "0.2.10", "0.2.11"} {
			if !strings.Contains(err.Error(), want) {
				t.Errorf("error %q lacks %q", err, want)
			}
		}
	}
	// An agent that names no version passes, as in the other version checks.
	if _, err := Compile(req(t, n(300), "")); err != nil {
		t.Fatal(err)
	}
	for _, bad := range []int{-1, 3601} {
		if _, err := Compile(req(t, n(bad), DrainEngineAPI)); !errors.Is(err, ErrInvalidConfig) {
			t.Errorf("drain %d: error %v, want ErrInvalidConfig", bad, err)
		}
	}
}
