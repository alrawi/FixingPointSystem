// SPDX-License-Identifier: GPL-3.0-only

package wiring

import (
	"context"
	"encoding/json"
	"net/http"
	"strings"
	"testing"
	"time"

	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"
	"google.golang.org/protobuf/types/known/timestamppb"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
)

// A run with a warm up, on a controller wired as the binary wires it: the
// stored verdict and the report that computes it again agree, and both leave
// the warm up out, while the metrics of the run stay whole.
func TestWarmupInTheStoredRunAndTheReport(t *testing.T) {
	cfg := testConfig(t, t.TempDir())
	cfg.AgentAutoEnroll = true
	c := newController(t, cfg)
	agg, err := metrics.New(metrics.Config{})
	if err != nil {
		t.Fatal(err)
	}
	c.Observe(agg.Observe)
	c.UseMetrics(agg)
	c.SetReport(report.NewAPI(c.Evaluator, c.Runs, agg))
	h := newHandler(t, c)
	installExamples(t, c.Registry)
	ctx, cancel := context.WithCancel(context.Background())
	ln, err := c.ListenGRPC(ctx)
	if err != nil {
		t.Fatal(err)
	}
	done := make(chan error, 1)
	go func() { done <- c.Run(ctx, ln) }()
	defer func() {
		cancel()
		<-done
	}()
	ag, err := fakeagent.Start(ctx, fakeagent.Options{ID: "agent-a", Dial: func(context.Context) (*grpc.ClientConn, error) {
		return grpc.NewClient(ln.Addr().String(), grpc.WithTransportCredentials(insecure.NewCredentials()))
	}})
	if err != nil {
		t.Fatal(err)
	}
	defer ag.Close()
	if err := ag.Heartbeat(ctx); err != nil {
		t.Fatal(err)
	}

	body := strings.NewReplacer("agent-b/", "agent-a/", "criteria:", "timeline: { warmup_s: 5 }\ncriteria:",
		`op: "<", value: 0.1`, `op: "==", value: 0`).Replace(splitTestConfig)
	configID := createConfigYAML(t, h, "warm", body)
	get := func(url string, into any) {
		t.Helper()
		rec := do(t, h, http.MethodGet, url, readToken, "")
		if err := json.Unmarshal(rec.Body.Bytes(), into); err != nil {
			t.Fatalf("GET %s: %d %s", url, rec.Code, rec.Body)
		}
	}
	rec := do(t, h, http.MethodPost, "/v1/runs", adminToken, `{"config_id":"`+configID+`","agents":["agent-a"]}`)
	var run api.Run
	if err := json.Unmarshal(rec.Body.Bytes(), &run); err != nil || run.Id == "" {
		t.Fatalf("start: %d %s", rec.Code, rec.Body)
	}
	await := func(state api.RunState) {
		t.Helper()
		for deadline := time.Now().Add(10 * time.Second); run.State != state; time.Sleep(5 * time.Millisecond) {
			if time.Now().After(deadline) {
				t.Fatalf("run is %s, want %s", run.State, state)
			}
			get("/v1/runs/"+run.Id, &run)
		}
	}
	await(api.RunStateRunning)
	_, plan := ag.State()
	seq := uint64(100)
	for _, s := range []struct {
		after                        time.Duration
		attempted, succeeded, failed uint64
	}{{2 * time.Second, 50, 0, 50}, {6 * time.Second, 100, 0, 100}, {9 * time.Second, 400, 300, 100}} {
		labels := map[string]string{"application": "http1", "scenario": "web_get", "side": "client"}
		count := func(metric string, n uint64) *agentpb.CounterValue {
			return &agentpb.CounterValue{Metric: metric, Labels: labels, Value: &agentpb.CounterValue_Count{Count: n}}
		}
		err := ag.SendSnapshot(&agentpb.CounterSnapshot{
			PlanId: plan, Sequence: seq, Aggregate: true, Phase: "steady",
			Time: timestamppb.New(time.Now().Add(s.after)),
			Counters: []*agentpb.CounterValue{count("sessions.attempted", s.attempted),
				count("sessions.succeeded", s.succeeded), count("sessions.failed", s.failed)},
		})
		if err != nil {
			t.Fatal(err)
		}
		if err := ag.Heartbeat(ctx); err != nil {
			t.Fatal(err)
		}
		seq++
	}
	do(t, h, http.MethodPost, "/v1/runs/"+run.Id+":stop", adminToken, `{"force":false}`)
	await(api.RunStateCompleted)

	var rep api.RunReport
	get("/v1/runs/"+run.Id+"/report", &rep)
	for name, got := range map[string]api.Run{"run": run, "report": rep.Run} {
		if got.Verdict == nil || !*got.Verdict.Passed || got.WarmupExcludedS == nil || *got.WarmupExcludedS < 5 || got.Summary == nil ||
			*got.Summary.SessionsAttempted != 300 || *got.Summary.SessionsFailed != 0 {
			raw, _ := json.Marshal(got)
			t.Errorf("%s: %s", name, raw)
			continue
		}
		// 300 sessions in the 3 seconds after the warm up. The whole run
		// gives 50 a second.
		if r := got.Summary.SessionsPerSecond; r == nil || *r < 95 || *r > 105 {
			raw, _ := json.Marshal(got.Summary)
			t.Errorf("%s: rate in %s", name, raw)
		}
	}
	if rep.Scenarios == nil || len(*rep.Scenarios) != 1 || (*rep.Scenarios)[0].SessionsAttempted != 300 {
		raw, _ := json.Marshal(rep.Scenarios)
		t.Errorf("scenario table %s", raw)
	}
	whole, err := agg.Series(run.Id)
	if err != nil {
		t.Fatal(err)
	}
	for _, s := range whole {
		if s.Metric.Name == "sessions.attempted" && s.Count != 400 {
			t.Errorf("metrics of the run: %d sessions, want the whole 400", s.Count)
		}
	}
}
