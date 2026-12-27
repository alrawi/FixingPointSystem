// SPDX-License-Identifier: GPL-3.0-only

package captures_test

import (
	"context"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"path/filepath"
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/captures"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
	"github.com/alrawi/FixingPointSystem/controller/internal/runstore"
)

// ending makes agent answer a stop as an agent of protocol 0.2.13 does.
func ending(a *fakeagent.Agent, cause agentpb.CaptureEndCause) {
	a.SetCaptureOptions(fakeagent.CaptureOptions{Bytes: 1000, ChunkBytes: 100, Ending: &fakeagent.Ending{Cause: cause}})
}

func onlyFile(t *testing.T, cs []api.Capture) api.CaptureFile {
	t.Helper()
	if len(cs) != 1 || cs[0].Files == nil || len(*cs[0].Files) != 1 {
		t.Fatalf("captures %+v, want one with one file", cs)
	}
	return (*cs[0].Files)[0]
}

func causeOf(f api.CaptureFile) string {
	if f.EndedBy == nil {
		return ""
	}
	return string(*f.EndedBy)
}

// TestACaptureNeverStoppedIsSettledAtTheEndOfTheRun checks issue #1023: the
// run end stops the capture without anybody asking, the report names it, and
// it still does after the run store is opened again. The fake agent answers
// "stop", as the real one does when the stop of the controller arrives before
// its own end of the run, and nobody stopped the capture, so it is the run end.
func TestACaptureNeverStoppedIsSettledAtTheEndOfTheRun(t *testing.T) {
	path := filepath.Join(t.TempDir(), "runs.db")
	db, err := runstore.Open(context.Background(), path, nil)
	if err != nil {
		t.Fatal(err)
	}
	r := newRig(t, []string{"agent-a"}, rigOptions{mutate: func(c *captures.Config) { c.Records = db }})
	ending(r.agents["agent-a"], agentpb.CaptureEndCause_CAPTURE_END_CAUSE_STOP)
	run, _ := r.runs.Get("run-1")
	if err := db.Save(runs.Stored{Seq: 1, Run: run}); err != nil {
		t.Fatal(err)
	}
	c := r.start(`{"port":"eth1","export_tls_keys":false}`)

	if f := onlyFile(t, r.svc.Recorded("run-1")); f.Note == nil || *f.Note != "The capture was still running when this report was made." {
		t.Fatalf("record of a running capture: %+v", f)
	}
	r.runs.end("run-1")
	if stops, _ := countCommands(r.agents["agent-a"]); stops != 1 {
		t.Fatalf("%d stop commands at the end of the run, want 1", stops)
	}
	if f := onlyFile(t, r.svc.Recorded("run-1")); causeOf(f) != "run_end" || f.Bytes == nil || *f.Bytes != 1000 {
		t.Fatalf("record after the run end: %+v", f)
	}

	if err := db.Close(); err != nil {
		t.Fatal(err)
	}
	if db, err = runstore.Open(context.Background(), path, nil); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = db.Close() })
	// A new process: the service knows no capture, and the store does.
	svc, err := captures.New(captures.Config{Agents: r.mgr, Runs: r.runs, Dir: t.TempDir(), Records: db})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(svc.Close)
	eval, err := report.NewEvaluator(nil)
	if err != nil {
		t.Fatal(err)
	}
	rep := report.NewAPI(eval, r.runs, nil)
	rep.UseCaptures(svc)
	rec := httptest.NewRecorder()
	rep.GetRunReport(rec, httptest.NewRequest(http.MethodGet, "/v1/runs/run-1/report", nil), "run-1", api.GetRunReportParams{})
	var got api.RunReport
	if err := json.Unmarshal(rec.Body.Bytes(), &got); err != nil || got.Captures == nil {
		t.Fatalf("report %d %s: %v", rec.Code, rec.Body, err)
	}
	f := onlyFile(t, *got.Captures)
	if (*got.Captures)[0].Id != c.Id || causeOf(f) != "run_end" || !strings.HasPrefix(*f.Note, "It ran until the test ended.") {
		t.Fatalf("report names %+v, file %+v", (*got.Captures)[0], f)
	}
	csv := api.GetRunReportParamsFormatCsv
	rec = httptest.NewRecorder()
	rep.GetRunReport(rec, httptest.NewRequest(http.MethodGet, "/v1/runs/run-1/report?format=csv", nil), "run-1", api.GetRunReportParams{Format: &csv})
	if row := "capture," + c.Id + " agent-a,,,10,completed,\"port eth1, 1000 bytes. It ran until the test ended."; !strings.Contains(rec.Body.String(), row) {
		t.Fatalf("no %q in the CSV:\n%s", row, rec.Body)
	}
}

// A capture that the store holds as running, and that no process runs any
// more, has unknown size and losses.
func TestARunningRecordOfAnEarlierProcessIsUnknown(t *testing.T) {
	r := newRig(t, []string{"agent-a"}, rigOptions{})
	store := captures.NewMemoryRecords()
	store.SetCaptures("run-1", []api.Capture{{Id: "cap-old", Port: "eth1", State: api.CaptureStateRunning,
		Files: &[]api.CaptureFile{{Agent: "agent-a", Started: ptrTo(true), Note: ptrTo("The capture was still running when this report was made.")}}}})
	svc, err := captures.New(captures.Config{Agents: r.mgr, Runs: r.runs, Dir: t.TempDir(), Records: store})
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(svc.Close)
	got := svc.Recorded("run-1")
	f := onlyFile(t, got)
	if got[0].State != api.CaptureStateFailed || f.Note == nil || *f.Note != "The agent no longer has this capture, so its size and losses are unknown." {
		t.Fatalf("%+v %+v", got[0], f)
	}
	if svc.Recorded("run-2") != nil {
		t.Error("a run without captures has some")
	}
}

func ptrTo[T any](v T) *T { return &v }

// A user's stop stays a user's stop, also after the run ends, and a second
// capture keeps the record of the first.
func TestAUserStopIsRecordedAsSuch(t *testing.T) {
	r := newRig(t, []string{"agent-a"}, rigOptions{})
	ending(r.agents["agent-a"], agentpb.CaptureEndCause_CAPTURE_END_CAUSE_STOP)
	first := r.start(`{"port":"eth1","export_tls_keys":false}`)
	decodeCapture(t, r.stop(first.Id))
	second := r.start(`{"port":"eth1","export_tls_keys":false}`)
	r.runs.end("run-1")
	got := r.svc.Recorded("run-1")
	if len(got) != 2 || got[0].Id != first.Id || got[1].Id != second.Id {
		t.Fatalf("records %+v", got)
	}
	if a, b := causeOf((*got[0].Files)[0]), causeOf((*got[1].Files)[0]); a != "stop" || b != "run_end" {
		t.Fatalf("causes %q and %q, want stop and run_end", a, b)
	}
}

// A capture that starts while the run is ending is settled at once.
func TestACaptureOnAnEndingRunIsSettledAtOnce(t *testing.T) {
	r := newRig(t, []string{"agent-a"}, rigOptions{mutate: func(c *captures.Config) { c.Runs = endingRuns{c.Runs} }})
	c := r.start(`{"port":"eth1","export_tls_keys":false}`)
	if c.State != api.CaptureStateCompleted {
		t.Fatalf("state %s", c.State)
	}
}

// endingRuns is a RunSource whose runs are all ending already.
type endingRuns struct{ captures.RunSource }

func (endingRuns) BeforeRelease(string, func()) bool { return false }
