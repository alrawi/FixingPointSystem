// SPDX-License-Identifier: GPL-3.0-only

package compiler

import (
	"errors"
	"path/filepath"
	"strings"
	"testing"
)

// The warm up is left out of every result, so a warm up as long as the load
// would leave nothing to measure.
func TestWarmupAsLongAsTheLoadIsRefused(t *testing.T) {
	cfg := loadConfig(t, filepath.Join("testdata", "distributions.yaml"))
	load := 0.0
	for _, p := range cfg.Load.Phases {
		load += p.DurationS
	}
	agents := []Agent{{ID: "local", Cores: 1, Interfaces: []string{"lo"}}}
	compile := func(warmup float64) error {
		cfg.Timeline.WarmupS = warmup
		_, err := Compile(Request{RunID: "run-0001", Config: cfg, Agents: agents, Scenarios: exampleCatalog(t)})
		return err
	}
	if err := compile(load - 0.5); err != nil {
		t.Fatalf("warm up shorter than the load: %v", err)
	}
	for _, warmup := range []float64{load, load + 10} {
		err := compile(warmup)
		if !errors.Is(err, ErrInvalidConfig) {
			t.Fatalf("warm up %v of load %v: got %v", warmup, load, err)
		}
		for _, want := range []string{"timeline.warmup_s", formatSeconds(warmup) + " s", formatSeconds(load) + " s", "Make the warm up shorter than the load"} {
			if !strings.Contains(err.Error(), want) {
				t.Errorf("message %q lacks %q", err, want)
			}
		}
	}
}
