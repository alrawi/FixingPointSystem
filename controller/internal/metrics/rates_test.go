// SPDX-License-Identifier: GPL-3.0-only

package metrics

import (
	"bytes"
	"io"
	"math"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"

	"google.golang.org/protobuf/types/known/timestamppb"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
)

// at is a snapshot of a run at an agent time of sec seconds after t0, in the
// load phase phase.
func at(agent string, seq uint64, sec float64, phase string, cs ...*agentpb.CounterValue) *agentpb.CounterSnapshot {
	s := snapshot("r/"+agent, seq, cs)
	s.Time = timestamppb.New(t0.Add(time.Duration(sec * float64(time.Second))))
	s.Phase = phase
	return s
}

func attempted(n uint64, kv ...string) *agentpb.CounterValue {
	if len(kv) == 0 {
		kv = webGet
	}
	return cv("sessions.attempted", n, kv...)
}

func rateAgg(t *testing.T) *Aggregator {
	t.Helper()
	a, err := New(Config{})
	if err != nil {
		t.Fatal(err)
	}
	return a
}

// runValue returns the live value and the run value of metric over every series
// that carries kv.
func runValue(t *testing.T, a *Aggregator, metric string, kv ...string) (live, run float64, ok bool) {
	t.Helper()
	ss, err := a.Series("r")
	if err != nil {
		t.Fatal(err)
	}
next:
	for _, s := range ss {
		if s.Metric.Name != metric {
			continue
		}
		for i := 0; i+1 < len(kv); i += 2 {
			if v, _ := s.Label(kv[i]); v != kv[i+1] {
				continue next
			}
		}
		live += s.Value()
		if v, has := s.RunValue(); has {
			run, ok = run+v, true
		}
	}
	return live, run, ok
}

func near(a, b float64) bool { return math.Abs(a-b) < 1e-6 }

// TestRateTwoAgentsDifferentClocks: each rate comes from the clock of its
// agent, so the offset between the agents changes nothing.
func TestRateTwoAgentsDifferentClocks(t *testing.T) {
	a := rateAgg(t)
	for i := range uint64(3) {
		sec := float64(i + 1)
		ctl := t0.Add(time.Duration(i) * time.Second)
		a.Add("a", ctl, at("a", i+1, sec, "steady", attempted(100*(i+1))))
		a.Add("b", ctl, at("b", i+1, sec+0.4, "steady", attempted(50*(i+1))))
		values := latest(t, a)
		if _, has := values["sessions.rate"]; has != (i > 0) {
			t.Fatalf("snapshot %d: rate present %v", i+1, has)
		}
		if i > 0 && !near(values["sessions.rate"], 150) {
			t.Fatalf("snapshot %d: rate %v, want 150", i+1, values["sessions.rate"])
		}
	}
}

func latest(t *testing.T, a *Aggregator) map[string]float64 {
	t.Helper()
	ss, err := a.Latest("r", "scenario")
	if err != nil {
		t.Fatal(err)
	}
	return ss[0].Values
}

// steadyThenDrain is ten snapshots at 100 sessions and 1000 bytes each way per
// second, and two of the drain.
func steadyThenDrain(a *Aggregator, agent string) {
	for i := range uint64(12) {
		n, phase := min(i+1, 10), "steady"
		if i >= 10 {
			phase = ""
		}
		a.Add(agent, t0.Add(time.Duration(i)*time.Second), at(agent, i+1, float64(i+1), phase,
			attempted(100*n), cv("bytes.tx", 1000*n, webGet...), cv("bytes.rx", 1000*n, webGet...)))
	}
}

func TestRateEndValueIsLoadMean(t *testing.T) {
	a := rateAgg(t)
	steadyThenDrain(a, "a")
	if got := latest(t, a); got["sessions.rate"] != 0 || got["throughput.bps"] != 0 {
		t.Fatalf("last sample %v", got)
	}
	totals, err := a.Totals("r")
	if err != nil {
		t.Fatal(err)
	}
	if !near(totals["sessions.rate"], 100) || !near(totals["throughput.bps"], 16000) {
		t.Fatalf("totals %v", totals)
	}
}

func TestRateSourcesSidesAndGaps(t *testing.T) {
	a := rateAgg(t)
	server := append([]string{"side", "server"}, webGet...)
	client := append([]string{"side", "client"}, webGet...)
	dns := []string{"application", "dns", "scenario", "query", "side", "client"}
	worker := func(id uint32, seq uint64, sec float64, cs ...*agentpb.CounterValue) {
		s := at("w", seq, sec, "steady", cs...)
		s.Aggregate, s.WorkerId = false, id
		a.Add("w", t0, s)
	}
	for i := range uint64(3) {
		sec := float64(i + 1)
		worker(1, i+1, sec, attempted(10*i, client...), attempted(7*i, server...), attempted(3*i, dns...))
		worker(2, i+1, sec+0.5, attempted(30*i, client...))
		// A repeated sequence changes nothing.
		worker(2, i+1, sec+0.9, attempted(1000, client...))
	}
	for side, want := range map[string]float64{"client": 43, "server": 7} {
		if _, got, ok := runValue(t, a, "sessions.rate", "side", side); !ok || !near(got, want) {
			t.Errorf("side %s: %v %v, want %v", side, got, ok, want)
		}
	}
	if _, got, _ := runValue(t, a, "sessions.rate", "scenario", "query"); !near(got, 3) {
		t.Errorf("per scenario: %v, want 3", got)
	}

	// A counter that goes back gives no new value.
	b := rateAgg(t)
	seq := uint64(0)
	for _, n := range []uint64{100, 200, 50} {
		seq++
		b.Add("a", t0, at("a", seq, float64(seq), "steady", attempted(n)))
	}
	if live, run, _ := runValue(t, b, "sessions.rate"); !near(live, 100) || !near(run, 100) {
		t.Errorf("after a decrease: %v %v", live, run)
	}

	// One snapshot gives no rate at all, and one interval outside a load
	// phase gives a sample and no mean.
	c := rateAgg(t)
	c.Add("a", t0, at("a", 1, 1, "steady", attempted(5)))
	totals, err := c.Totals("r")
	if err != nil {
		t.Fatal(err)
	}
	if v, ok := totals["sessions.rate"]; ok {
		t.Errorf("one snapshot: rate %v", v)
	}
	c.Add("a", t0, at("a", 2, 2, "", attempted(9)))
	if live, _, ok := runValue(t, c, "sessions.rate"); !near(live, 4) || ok {
		t.Errorf("no load interval: live %v, mean %v", live, ok)
	}
}

func TestRateSurvivesTheArchive(t *testing.T) {
	a := rateAgg(t)
	steadyThenDrain(a, "a")
	var buf bytes.Buffer
	if err := a.Export("r", &buf); err != nil {
		t.Fatal(err)
	}
	b := rateAgg(t)
	b.SetLoader(func(string) (io.ReadCloser, error) { return io.NopCloser(bytes.NewReader(buf.Bytes())), nil })
	if live, run, ok := runValue(t, b, "sessions.rate"); live != 0 || !ok || !near(run, 100) {
		t.Fatalf("restored: live %v, run %v %v", live, run, ok)
	}
}

func TestPrometheusServesTheLiveRate(t *testing.T) {
	a := rateAgg(t)
	for i := range uint64(2) {
		a.Add("a", t0, at("a", i+1, float64(i+1), "steady", attempted(100*(i+1))))
	}
	w := httptest.NewRecorder()
	NewPrometheus(a).ServeHTTP(w, httptest.NewRequest(http.MethodGet, "/metrics", nil))
	want := `fps_sessions_rate{run_id="r",application="http1",scenario="web_get"} 100`
	if !strings.Contains(w.Body.String(), want) {
		t.Fatalf("no %s in\n%s", want, w.Body)
	}
}

// TestRateFinalSnapshotEndsInNoPeak holds the client side counts of a run at
// 105 sessions per second with the released 1.1.0 agent, one second apart and
// the final one 0.995 s after the one before it. The workers publish their
// counters late, so the periodic readings lag and the final one does not:
// taken as an interval, it gave 161 sessions per second.
func TestRateFinalSnapshotEndsInNoPeak(t *testing.T) {
	a := rateAgg(t)
	counts := []uint64{
		52, 167, 274, 376, 479, 594, 695, 795, 892, 997, 1106, 1209, 1291,
		1397, 1498, 1666, 1767, 1814, 1931, 2023, 2125, 2223, 2348, 2456, 2617,
	}
	seq := uint64(0)
	for _, n := range counts {
		seq++
		final := seq == uint64(len(counts))
		sec := float64(seq)
		if final {
			sec -= 0.005
		}
		s := at("a", seq, sec, "steady", attempted(n))
		s.IsFinal = final
		a.Add("a", t0.Add(time.Duration(sec*float64(time.Second))), s)
	}
	live, mean, ok := runValue(t, a, "sessions.rate")
	if !near(live, 108) {
		t.Errorf("last sample %v, want 108, the rate of the interval before the final snapshot", live)
	}
	// The mean ends at the reading before the final one, which is as late as
	// the first one. The run made 104.7 sessions per second, and the final
	// reading would give 106.9.
	if want := (2456 - 52) / 23.0; !ok || !near(mean, want) {
		t.Errorf("mean %v %v, want %v", mean, ok, want)
	}
}

// TestRateFinalSnapshotAsTheOnlySecondReading: a run too short for a second
// periodic snapshot inside the load takes its mean from the final one.
func TestRateFinalSnapshotAsTheOnlySecondReading(t *testing.T) {
	a := rateAgg(t)
	a.Add("a", t0, at("a", 1, 1, "steady", attempted(105)))
	s := at("a", 2, 2, "steady", attempted(200))
	s.IsFinal = true
	a.Add("a", t0, s)
	if live, mean, ok := runValue(t, a, "sessions.rate"); !ok || !near(mean, 95) || !near(live, 95) {
		t.Errorf("live %v, mean %v %v, want 95", live, mean, ok)
	}
}
