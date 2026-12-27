// SPDX-License-Identifier: GPL-3.0-only

package main

import (
	"bytes"
	"context"
	"encoding/binary"
	"fmt"
	"io"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
	"strings"
	"testing"
	"time"

	"google.golang.org/grpc"
	"google.golang.org/grpc/credentials/insecure"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
)

// responseHistogram returns the HdrHistogram V2 encoding, as an agent sends
// it, of count answers that each took us microseconds. us is below 2048,
// where the index of a bucket is its value.
func responseHistogram(us, count int64) []byte {
	if count == 0 {
		return histogramBytes(nil)
	}
	zigzag := func(b []byte, v int64) []byte { return binary.AppendVarint(b, v) }
	return histogramBytes(zigzag(zigzag(nil, -us), count))
}

func histogramBytes(payload []byte) []byte {
	var b bytes.Buffer
	for _, v := range []any{
		uint32(0x1c849303 | 0x10), uint32(len(payload)), uint32(0), uint32(3), //nolint:gosec // G115: a few bytes
		uint64(1), uint64(3_600_000_000), float64(1),
	} {
		_ = binary.Write(&b, binary.BigEndian, v)
	}
	b.Write(payload)
	return b.Bytes()
}

// TestResponseTimeRule starts runs with a pass rule on
// sessions.response_time.p99 against a fake agent, and reads the verdict and
// the summary of each: a rule that holds, one that does not, a run whose
// requests got no answer, and an agent that measures no response time.
func TestResponseTimeRule(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("SIGTERM is not deliverable on Windows")
	}
	if testing.Short() {
		t.Skip("builds the binary")
	}
	bin := filepath.Join(t.TempDir(), "fps-controller")
	if out, err := exec.Command("go", "build", "-o", bin, ".").CombinedOutput(); err != nil {
		t.Fatalf("go build: %v\n%s", err, out)
	}
	cfgPath := writeConfig(t, fmt.Sprintf(`listen: 127.0.0.1:0
grpc_listen: 127.0.0.1:0
insecure_plain_grpc: true
shutdown_timeout: 10s
data_dir: %s
tokens:
  - { name: admin, scope: admin, token: %s }
`, filepath.Join(t.TempDir(), "data"), e2eAdminToken))
	p := startController(t, bin, cfgPath)
	p.postJSON(t, "/v1/agents", e2eAdminToken, `{"id":"local"}`, http.StatusCreated, nil)
	ctx, cancel := context.WithTimeout(context.Background(), time.Minute)
	defer cancel()
	caps := fakeagent.DefaultCapabilities()
	caps.EngineApi = api.EngineAPIVersion
	caps.Ports = []*agentpb.PortInfo{{Name: "lo", Driver: "loopback", SpeedMbps: 10000, Mtu: 65536}}
	ag, err := fakeagent.Start(ctx, fakeagent.Options{
		ID:            "local",
		Capabilities:  caps,
		AutoHeartbeat: true,
		Dial: func(context.Context) (*grpc.ClientConn, error) {
			return grpc.NewClient(p.grpcAddr, grpc.WithTransportCredentials(insecure.NewCredentials()))
		},
	})
	if err != nil {
		t.Fatalf("fake agent registration: %v", err)
	}
	defer ag.Close()
	for _, name := range []string{"http1", "dns"} {
		p.call(t, http.MethodPost, "/v1/modules", e2eAdminToken, "application/gzip",
			bytes.NewReader(moduleArchive(t, filepath.Join(examplesDir, "modules", name))), http.StatusCreated, nil)
	}
	smoke, err := os.ReadFile(filepath.Join(examplesDir, "tests", "http_smoke.yaml"))
	if err != nil {
		t.Fatal(err)
	}
	smoke = append(smoke, []byte(`  - { metric: sessions.response_time.p99, op: "<=", value: 1500 }`+"\n")...)
	var ref struct {
		ID string `json:"id"`
	}
	p.call(t, http.MethodPost, "/v1/configs", e2eAdminToken, "application/yaml", bytes.NewReader(smoke), http.StatusCreated, &ref)

	for _, c := range []struct {
		name      string
		measured  bool
		us        int64
		attempted uint64
		succeeded uint64
		state     api.RunState
		passed    *bool
		reason    string
	}{
		{"holds", true, 1000, 100, 100, api.RunStateCompleted, ptrTo(true), "observed 1000 <= 1500 holds for side=client"},
		{"does not hold", true, 2000, 100, 99, api.RunStateFailed, ptrTo(false), "observed 2000 <= 1500 does not hold for side=client"},
		{"nothing answered", true, 0, 100, 0, api.RunStateFailed, ptrTo(false), "no request was answered"},
		{"older agent", false, 0, 0, 0, api.RunStateCompleted, nil, "not measured by this agent"},
	} {
		t.Run(c.name, func(t *testing.T) {
			var run api.Run
			p.postJSON(t, "/v1/runs", e2eAdminToken, fmt.Sprintf(`{"config_id":%q,"agents":["local"]}`, ref.ID), http.StatusAccepted, &run)
			deadline := time.Now().Add(20 * time.Second)
			for run.State != api.RunStateRunning && time.Now().Before(deadline) {
				time.Sleep(20 * time.Millisecond)
				p.call(t, http.MethodGet, "/v1/runs/"+run.Id, e2eAdminToken, "", nil, http.StatusOK, &run)
			}
			waitFakeAgentState(t, ag, agentpb.AgentState_AGENT_STATE_RUNNING)

			labels := map[string]string{"application": "http1", "scenario": "web_get", "side": "client"}
			count := func(metric string, v uint64) *agentpb.CounterValue {
				return &agentpb.CounterValue{Metric: metric, Labels: labels, Value: &agentpb.CounterValue_Count{Count: v}}
			}
			counters := []*agentpb.CounterValue{count("sessions.attempted", 100), count("sessions.succeeded", 100)}
			var histograms []*agentpb.HistogramValue
			if c.measured {
				counters = append(counters,
					count("transactions.attempted", c.attempted), count("transactions.succeeded", c.succeeded))
				histograms = []*agentpb.HistogramValue{{
					Metric: "sessions.response_time", Labels: labels, Count: c.succeeded,
					HdrV2: responseHistogram(c.us, int64(c.succeeded)), //nolint:gosec // G115: small
				}}
			}
			if _, err := ag.SnapshotHistograms(histograms, counters...); err != nil {
				t.Fatalf("fake agent snapshot: %v", err)
			}
			waitAttempted(t, p, run.Id)
			p.postJSON(t, "/v1/runs/"+run.Id+":stop", e2eAdminToken, "{}", http.StatusAccepted, nil)

			var final api.Run
			deadline = time.Now().Add(20 * time.Second)
			for final.State != c.state && time.Now().Before(deadline) {
				time.Sleep(20 * time.Millisecond)
				p.call(t, http.MethodGet, "/v1/runs/"+run.Id, e2eAdminToken, "", nil, http.StatusOK, &final)
			}
			if final.State != c.state || final.Verdict == nil || final.Verdict.Criteria == nil {
				t.Fatalf("run ended %s with verdict %+v, want %s; logs:\n%s", final.State, final.Verdict, c.state, p.logs.String())
			}
			rule := (*final.Verdict.Criteria)[len(*final.Verdict.Criteria)-1]
			if (rule.Passed == nil) != (c.passed == nil) || (c.passed != nil && *rule.Passed != *c.passed) {
				t.Errorf("passed = %v, want %v", rule.Passed, c.passed)
			}
			if rule.Reason == nil || *rule.Reason != c.reason {
				t.Errorf("reason = %v, want %q", deref(rule.Reason), c.reason)
			}
			if answered := c.succeeded > 0; (rule.Observed != nil) != answered {
				t.Errorf("observed = %v, answered %v", deref(rule.Observed), answered)
			}
			if c.name == "nothing answered" {
				checkNoObserved(t, p, run.Id)
			}
			var rep api.RunReport
			p.call(t, http.MethodGet, "/v1/runs/"+run.Id+"/report", e2eAdminToken, "", nil, http.StatusOK, &rep)
			for where, s := range map[string]*api.RunSummary{"run": final.Summary, "report": rep.Run.Summary} {
				if s == nil {
					t.Fatalf("%s has no summary", where)
				}
				if (s.TransactionsAttempted != nil) != c.measured {
					t.Errorf("%s: transactions_attempted = %v, measured %v", where, deref(s.TransactionsAttempted), c.measured)
				}
				if answered := c.succeeded > 0; (s.ResponseTimeP99Us != nil) != answered {
					t.Errorf("%s: response_time_p99_us = %v, answered %v", where, deref(s.ResponseTimeP99Us), answered)
				} else if answered && *s.ResponseTimeP99Us != float32(c.us) {
					t.Errorf("%s: response_time_p99_us = %v, want %d", where, *s.ResponseTimeP99Us, c.us)
				}
			}
		})
	}
	p.stop(t)
}

// checkNoObserved reads the CSV and the HTML report of a run whose rule on the
// response time compared no value: neither shows an observed one.
func checkNoObserved(t *testing.T, p *controllerProcess, runID string) {
	t.Helper()
	report := func(format string) string {
		req, err := http.NewRequest(http.MethodGet, "http://"+p.restAddr+"/v1/runs/"+runID+"/report?format="+format, nil)
		if err != nil {
			t.Fatal(err)
		}
		req.Header.Set("Authorization", "Bearer "+e2eAdminToken)
		res, err := http.DefaultClient.Do(req)
		if err != nil {
			t.Fatal(err)
		}
		defer func() { _ = res.Body.Close() }()
		body, err := io.ReadAll(res.Body)
		if err != nil || res.StatusCode != http.StatusOK {
			t.Fatalf("%s report: status %d, %v", format, res.StatusCode, err)
		}
		return string(body)
	}
	if want := "criterion,sessions.response_time.p99,<=,1500,,fail,no request was answered"; !strings.Contains(report("csv"), want) {
		t.Errorf("the CSV report lacks %q:\n%s", want, report("csv"))
	}
	_, rule, ok := strings.Cut(report("html"), "<code>sessions.response_time.p99</code>")
	rule, _, _ = strings.Cut(rule, "</tr>")
	if !ok || !strings.Contains(rule, `<td class="r num">-</td>`) {
		t.Errorf("the HTML row of the rule: %s", rule)
	}
}

func ptrTo(v bool) *bool { return &v }

func deref[T any](v *T) any {
	if v == nil {
		return nil
	}
	return *v
}

// waitAttempted waits until the run metrics hold the sessions of the snapshot.
func waitAttempted(t *testing.T, p *controllerProcess, runID string) {
	t.Helper()
	var set struct {
		Samples []struct {
			Values map[string]float64 `json:"values"`
		} `json:"samples"`
	}
	deadline := time.Now().Add(20 * time.Second)
	for time.Now().Before(deadline) {
		p.call(t, http.MethodGet, "/v1/runs/"+runID+"/metrics?view=application", e2eAdminToken, "", nil, http.StatusOK, &set)
		if len(set.Samples) > 0 && set.Samples[0].Values["sessions.attempted"] > 0 {
			return
		}
		time.Sleep(50 * time.Millisecond)
	}
	t.Fatalf("run %s shows no sample", runID)
}
