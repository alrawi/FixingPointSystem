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

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/app"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
)

const splitTestConfig = `apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: split }
topology: app_sim
network:
  ports:
    - { name: client0, location: agent-a/eth1 }
    - { name: server0, location: agent-b/eth1 }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: 16.0.0.0/24, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: 48.0.0.0/24, count: 4 }
profile:
  basis: sessions
  mix:
    - { scenario: http1/web_get, weight: 1 }
load:
  objective: { type: sessions_per_second, value: 10 }
  phases:
    - { name: steady, duration_s: 30, shape: hold }
criteria:
  - { metric: sessions.failed_ratio, op: "<", value: 0.1 }
`

// splitController runs a controller with agent-a and agent-b, the clock of
// agent-b half a second ahead, and returns its handler and the id of the
// stored split configuration.
func splitController(t *testing.T, engine string, mutate func(*app.Config)) (http.Handler, string) {
	t.Helper()
	cfg := testConfig(t, t.TempDir())
	cfg.AgentAutoEnroll = true
	if mutate != nil {
		mutate(&cfg)
	}
	c := newController(t, cfg)
	h := newHandler(t, c)
	installExamples(t, c.Registry)
	ctx, cancel := context.WithCancel(context.Background())
	ln, err := c.ListenGRPC(ctx)
	if err != nil {
		t.Fatal(err)
	}
	done := make(chan error, 1)
	go func() { done <- c.Run(ctx, ln) }()
	t.Cleanup(func() {
		cancel()
		<-done
	})
	for id, skew := range map[string]time.Duration{"agent-a": 0, "agent-b": 500 * time.Millisecond} {
		caps := fakeagent.DefaultCapabilities()
		caps.EngineApi = engine
		ag, err := fakeagent.Start(ctx, fakeagent.Options{ID: id, ClockSkew: skew, Capabilities: caps, Dial: func(context.Context) (*grpc.ClientConn, error) {
			return grpc.NewClient(ln.Addr().String(), grpc.WithTransportCredentials(insecure.NewCredentials()))
		}})
		if err != nil {
			t.Fatal(err)
		}
		t.Cleanup(ag.Close)
		if err := ag.Heartbeat(ctx); err != nil {
			t.Fatal(err)
		}
	}
	return h, createConfigYAML(t, h, "split", splitTestConfig)
}

// TestCheckReportsAnAgentTooOldForASplit covers the check of a test: the
// agents have engine_api 0.1.0, and a split needs 0.2.10.
func TestCheckReportsAnAgentTooOldForASplit(t *testing.T) {
	h, id := splitController(t, "0.1.0", nil)
	rec := do(t, h, http.MethodPost, "/v1/configs/"+id+":validate", adminToken, "")
	var rep api.ValidationReport
	if err := json.Unmarshal(rec.Body.Bytes(), &rep); err != nil {
		t.Fatalf("decode %s: %v", rec.Body, err)
	}
	if rep.Valid || !strings.Contains(rec.Body.String(), "0.2.10") {
		t.Fatalf("report %s, want an error that names engine_api 0.2.10", rec.Body)
	}
}

func TestClockLimitIsASetting(t *testing.T) {
	start := func(t *testing.T, mutate func(*app.Config)) (int, string) {
		t.Helper()
		h, id := splitController(t, "0.2.10", mutate)
		var rec = do(t, h, http.MethodPost, "/v1/runs", adminToken, `{"config_id":"`+id+`","agents":["agent-a","agent-b"]}`)
		return rec.Code, rec.Body.String()
	}
	code, body := start(t, nil)
	if code != http.StatusConflict || !strings.Contains(body, "max_clock_offset") || !strings.Contains(body, "limit 10ms") {
		t.Fatalf("default limit: %d %s, want 409 that names the setting", code, body)
	}
	code, body = start(t, func(c *app.Config) { c.MaxClockOffset = app.Duration(2 * time.Second) })
	if code != http.StatusAccepted {
		t.Fatalf("limit of 2s: %d %s, want the clock check to pass", code, body)
	}
}
