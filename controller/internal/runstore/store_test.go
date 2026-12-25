// SPDX-License-Identifier: GPL-3.0-only

package runstore

import (
	"context"
	"database/sql"
	"math"
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/compiler"
	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

func open(t *testing.T, path string) *Store {
	t.Helper()
	s, err := Open(context.Background(), path, nil)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = s.Close() })
	return s
}

// fullRun returns a run with every field set.
func fullRun(id string) runs.Run {
	at := time.Date(2026, 12, 24, 10, 0, 0, 123456789, time.UTC)
	crit := runs.Criterion{
		CriterionConfig: compiler.CriterionConfig{Metric: "sessions.failed", Op: "==", Value: 0, Where: map[string]string{"application": "dns"}},
		Where:           map[string]string{"application": "dns"},
	}
	return runs.Run{
		ID: id, ConfigID: "cfg_1", State: runs.Completed, Degraded: true, Phase: "steady",
		Labels: map[string]string{"a": "b"}, CreatedAt: at, StartedAt: at.Add(time.Second), EndedAt: at.Add(time.Minute),
		Seed: math.MaxUint64, EngineVersion: "0.2.0", ModuleVersions: map[string]string{"dns": "0.1.0"},
		Agents: []string{"a", "b"}, FailedAgents: []string{"b"}, Reason: "why",
		Calibration: []runs.CalibrationStep{{Time: at, Factor: 1.5, Target: 2, SessionsPerSecond: 3, Multipliers: map[string]float64{"x": 1}}},
		AgentRuns:   []runs.AgentRun{{Agent: "a", Backend: "kernel", SelectedBackend: "af_xdp", Ports: []runs.AgentRunPort{{Name: "p", InterfaceName: "eth0", XdpMode: "native"}}}},
		Totals:      map[string]float64{"sessions.attempted": 3},
		Series:      []runs.Series{{Metric: "sessions.attempted", Value: 3}, {Metric: "bytes.tx", Labels: map[string]string{"side": "client"}, Value: 1 << 60}},
		Verdict:     &runs.Verdict{Passed: true, Criteria: []runs.CriterionResult{{Criterion: crit, Evaluated: true, Observed: 0, Passed: true, Reason: "r"}}},
	}
}

func TestRecordRoundTripAndSequence(t *testing.T) {
	path := filepath.Join(t.TempDir(), "runs.db")
	s := open(t, path)
	want := fullRun("run_1")
	for seq, id := range []string{"run_1", "run_2"} {
		if err := s.Save(runs.Stored{Seq: uint64(seq + 1), Run: fullRun(id)}); err != nil { //nolint:gosec // G115: seq is 0 or 1
			t.Fatal(err)
		}
	}
	// The highest sequence outlives the run that held it.
	if err := s.Delete([]string{"run_2"}); err != nil {
		t.Fatal(err)
	}
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}
	got, last, err := open(t, path).Load()
	if err != nil {
		t.Fatal(err)
	}
	if last != 2 || len(got) != 1 || got[0].Seq != 1 {
		t.Fatalf("Load = %d runs, last %d, want run_1 and last 2", len(got), last)
	}
	if !reflect.DeepEqual(got[0].Run, want) {
		t.Errorf("run = %+v\nwant %+v", got[0].Run, want)
	}
}

func TestSaveDropsValuesThatJSONCannotHold(t *testing.T) {
	s := open(t, filepath.Join(t.TempDir(), "runs.db"))
	run := fullRun("run_1")
	run.Totals["bad"] = math.NaN()
	run.Series = append(run.Series, runs.Series{Metric: "bad", Value: math.Inf(1)})
	if err := s.Save(runs.Stored{Seq: 1, Run: run}); err != nil {
		t.Fatal(err)
	}
	if _, ok := run.Totals["bad"]; !ok {
		t.Error("Save changed the totals of the caller")
	}
}

func TestOpenRefusesNewerAndDamagedStores(t *testing.T) {
	dir := t.TempDir()
	newer := filepath.Join(dir, "newer.db")
	db, err := sql.Open("sqlite", "file:"+newer)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := db.ExecContext(context.Background(), `PRAGMA user_version = 2`); err != nil {
		t.Fatal(err)
	}
	if err := db.Close(); err != nil {
		t.Fatal(err)
	}
	damaged := filepath.Join(dir, "damaged.db")
	if err := os.WriteFile(damaged, []byte(strings.Repeat("damaged ", 1024)), 0o600); err != nil {
		t.Fatal(err)
	}
	for path, want := range map[string]string{newer: "schema version 2 is newer than 1", damaged: "not a database"} {
		_, err := Open(context.Background(), path, nil)
		if err == nil || !strings.Contains(err.Error(), want) || !strings.Contains(err.Error(), path) {
			t.Errorf("Open(%s) = %v, want %q with the path", path, err, want)
		}
	}
}

func TestFailedWritesAreReportedAndRealismStaysReadable(t *testing.T) {
	s := open(t, filepath.Join(t.TempDir(), "runs.db"))
	if err := s.db.Close(); err != nil {
		t.Fatal(err)
	}
	if err := s.Save(runs.Stored{Seq: 1, Run: fullRun("run_1")}); err == nil {
		t.Error("Save on a closed database = nil")
	}
	s.Replace("run_1", []byte("{}"), []api.RealismResult{{Property: "p"}})
	if got := s.Results("run_1"); len(got) != 1 || got[0].Property != "p" {
		t.Errorf("Results = %+v, want the report held in memory", got)
	}
}

// TestSnapshotAfterTheEndIsSaved checks that a late snapshot reaches the
// disk, and that the metrics that were read back answer as before.
func TestSnapshotAfterTheEndIsSaved(t *testing.T) {
	path := filepath.Join(t.TempDir(), "runs.db")
	s := open(t, path)
	agg, err := metrics.New(metrics.Config{})
	if err != nil {
		t.Fatal(err)
	}
	s.SetMetrics(agg)
	add := func(a *metrics.Aggregator, seq, n uint64) agents.Event {
		snap := &agentpb.CounterSnapshot{PlanId: "run_1/a", Sequence: seq, Aggregate: true, Counters: []*agentpb.CounterValue{
			{Metric: "sessions.attempted", Value: &agentpb.CounterValue_Count{Count: n}},
		}}
		ev := agents.Event{Kind: agents.EventSnapshot, AgentID: "a", Snapshot: snap, Time: time.Unix(int64(seq), 0)} //nolint:gosec // G115: small test values
		a.Observe(ev)
		return ev
	}
	add(agg, 1, 5)
	if err := s.Save(runs.Stored{Seq: 1, Run: fullRun("run_1")}); err != nil {
		t.Fatal(err)
	}
	s.Observe(add(agg, 2, 9))
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}

	s2 := open(t, path)
	if _, _, err := s2.Load(); err != nil {
		t.Fatal(err)
	}
	read, err := metrics.New(metrics.Config{})
	if err != nil {
		t.Fatal(err)
	}
	read.SetLoader(s2.Metrics)
	// A snapshot after the restart does not replace what was stored.
	add(read, 3, 1)
	want, err := agg.Samples("run_1", api.MetricViewApplication, metrics.Window{})
	if err != nil {
		t.Fatal(err)
	}
	got, err := read.Samples("run_1", api.MetricViewApplication, metrics.Window{})
	if err != nil {
		t.Fatal(err)
	}
	if len(want) == 0 || !reflect.DeepEqual(got, want) {
		t.Errorf("samples = %+v, want %+v", got, want)
	}
	if ids := read.Runs(); len(ids) != 0 {
		t.Errorf("Runs = %v, want none for a run that was read back", ids)
	}
}
