// SPDX-License-Identifier: GPL-3.0-only

package metrics

import (
	"bytes"
	"io"
	"os"
	"testing"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
)

func TestHistSub(t *testing.T) {
	decode := func(values ...uint64) Hist {
		h, err := DecodeHist(record(values...))
		if err != nil {
			t.Fatal(err)
		}
		return h
	}
	all := decode(100, 200, 200, 400)
	got := all.sub(decode(100, 200))
	if got.Count() != 2 || got.Min() != 200 || got.Max() < 400 {
		t.Errorf("difference: count %d, min %d, max %d", got.Count(), got.Min(), got.Max())
	}
	if all.Count() != 4 {
		t.Errorf("sub changed its receiver: %d", all.Count())
	}
	if n := decode(100).sub(decode(100, 100, 500)).Count(); n != 0 {
		t.Errorf("a larger base leaves %d values", n)
	}
	if n := all.sub(Hist{}).Count(); n != 4 {
		t.Errorf("empty base leaves %d values", n)
	}
}

// warmupSnapshot is snapshot seq of agent at second seq. The sessions of the
// first two seconds are a burst that all fail, and after that 100 sessions
// start and succeed every second.
func warmupSnapshot(agent string, seq uint64) *agentpb.CounterSnapshot {
	attempts, failures := uint64(500), uint64(500)
	values := []uint64{5000, 5000}
	if seq > 2 {
		attempts += 100 * (seq - 2)
		for range seq - 2 {
			values = append(values, 100)
		}
	}
	s := at(agent, seq, float64(seq), "steady", attempted(attempts),
		cv("sessions.failed", failures, append([]string{"reason", "timeout"}, webGet...)...),
		cv("bytes.tx", 10*attempts, webGet...))
	s.Histograms = []*agentpb.HistogramValue{hist("sessions.response_time", record(values...), webGet...)}
	return s
}

// warmedUp is a run of one agent whose warm up ends with snapshot 2, and four
// further seconds.
func warmedUp(t *testing.T) *Aggregator {
	t.Helper()
	a := rateAgg(t)
	a.Add("a", t0, warmupSnapshot("a", 1))
	a.Mark("a", warmupSnapshot("a", 2))
	// The aggregator observes the same event after the orchestrator did.
	if a.Add("a", t0, warmupSnapshot("a", 2)) {
		t.Fatal("the snapshot of Mark was added twice")
	}
	for seq := uint64(3); seq <= 6; seq++ {
		a.Add("a", t0.Add(time.Duration(seq)*time.Second), warmupSnapshot("a", seq))
	}
	return a
}

// sum adds up the series of one metric.
func sum(ss []*Series, metric string) (count uint64, mean float64, hasMean bool, h Hist) {
	for _, s := range ss {
		if s.Metric.Name == metric {
			count += s.Count
			h = Merge(h, s.Hist)
			if v, ok := s.RunValue(); ok {
				mean, hasMean = mean+v, true
			}
		}
	}
	return count, mean, hasMean, h
}

func checkWarmedUp(t *testing.T, a *Aggregator) {
	t.Helper()
	whole, err := a.Series("r")
	if err != nil {
		t.Fatal(err)
	}
	measured, err := a.Measured("r")
	if err != nil {
		t.Fatal(err)
	}
	for metric, want := range map[string][2]uint64{
		"sessions.attempted": {900, 400},
		"sessions.failed":    {500, 0},
		"bytes.tx":           {9000, 4000},
	} {
		w, _, _, _ := sum(whole, metric)
		m, _, _, _ := sum(measured, metric)
		if w != want[0] || m != want[1] {
			t.Errorf("%s: whole %d, measured %d, want %v", metric, w, m, want)
		}
	}
	// The mean starts at the baseline.
	if _, mean, ok, _ := sum(measured, "sessions.rate"); !ok || !near(mean, 100) {
		t.Errorf("measured rate %v %v, want 100", mean, ok)
	}
	_, _, _, wh := sum(whole, "sessions.response_time")
	_, _, _, mh := sum(measured, "sessions.response_time")
	if wh.Count() != 6 || mh.Count() != 4 || mh.Max() > 101 {
		t.Errorf("response time: whole %d, measured %d with max %d", wh.Count(), mh.Count(), mh.Max())
	}
	// A ratio is computed from the differences.
	_, ratio, _, _ := sum(measured, "sessions.failed_ratio")
	for _, s := range measured {
		if s.Metric.Name == "sessions.failed_ratio" {
			ratio = s.Gauge
		}
	}
	if ratio != 0 {
		t.Errorf("measured failed ratio %v", ratio)
	}
	totals, err := a.Totals("r")
	if err != nil {
		t.Fatal(err)
	}
	if totals["sessions.attempted"] != 400 || totals["sessions.failed"] != 0 || !near(totals["sessions.rate"], 100) {
		t.Errorf("totals are not measured: %v", totals)
	}
}

func TestMeasuredLeavesTheWarmupOut(t *testing.T) { checkWarmedUp(t, warmedUp(t)) }

// Prometheus reads Series, which stays whole and so never falls at the
// baseline.
func TestSeriesStaysWholeAtTheBaseline(t *testing.T) {
	a := rateAgg(t)
	var last uint64
	for seq := uint64(1); seq <= 5; seq++ {
		if seq == 2 {
			a.Mark("a", warmupSnapshot("a", seq))
		} else {
			a.Add("a", t0, warmupSnapshot("a", seq))
		}
		ss, err := a.Series("r")
		if err != nil {
			t.Fatal(err)
		}
		n, _, _, _ := sum(ss, "sessions.attempted")
		if n < last {
			t.Fatalf("snapshot %d: %d after %d", seq, n, last)
		}
		last = n
	}
	if last != 800 {
		t.Fatalf("whole count %d", last)
	}
}

func TestMeasuredWithoutABaselineIsSeries(t *testing.T) {
	a := rateAgg(t)
	for seq := uint64(1); seq <= 3; seq++ {
		a.Add("a", t0, warmupSnapshot("a", seq))
	}
	ss, err := a.Measured("r")
	if err != nil {
		t.Fatal(err)
	}
	if n, _, _, _ := sum(ss, "sessions.attempted"); n != 600 {
		t.Fatalf("attempted %d", n)
	}
	if _, err := a.Measured("other"); err == nil {
		t.Fatal("unknown run: no error")
	}
}

// A rate without a snapshot after the baseline has no mean, and never the mean
// of the whole run.
func TestNoRateMeanWithoutASnapshotAfterTheBaseline(t *testing.T) {
	a := rateAgg(t)
	a.Add("a", t0, warmupSnapshot("a", 1))
	a.Mark("a", warmupSnapshot("a", 2))
	ss, err := a.Measured("r")
	if err != nil {
		t.Fatal(err)
	}
	if _, mean, ok, _ := sum(ss, "sessions.rate"); ok {
		t.Fatalf("mean %v", mean)
	}
}

// Mark takes the baseline of every stream of the agent, and of no other agent.
func TestMarkCoversEveryWorkerStream(t *testing.T) {
	a := rateAgg(t)
	worker := func(agent string, id uint32, seq, n uint64) *agentpb.CounterSnapshot {
		s := at(agent, seq, float64(seq), "steady", attempted(n))
		s.Aggregate, s.WorkerId = false, id
		return s
	}
	a.Add("a", t0, worker("a", 1, 1, 10))
	a.Add("a", t0, worker("a", 2, 1, 20))
	a.Add("b", t0, worker("b", 1, 1, 5))
	a.Mark("a", worker("a", 1, 2, 30))
	a.Add("a", t0, worker("a", 1, 3, 130))
	a.Add("a", t0, worker("a", 2, 3, 220))
	ss, err := a.Measured("r")
	if err != nil {
		t.Fatal(err)
	}
	// Worker 1 adds 100, worker 2 adds 200, and agent b counts whole.
	if n, _, _, _ := sum(ss, "sessions.attempted"); n != 305 {
		t.Fatalf("measured %d, want 305", n)
	}
}

// A counter below its baseline means that the agent restarted, so it counts
// whole from then on.
func TestACounterBelowItsBaselineDropsIt(t *testing.T) {
	a := rateAgg(t)
	a.Mark("a", at("a", 1, 1, "steady", attempted(100)))
	a.Add("a", t0, at("a", 2, 2, "steady", attempted(40)))
	a.Add("a", t0, at("a", 3, 3, "steady", attempted(150)))
	ss, err := a.Measured("r")
	if err != nil {
		t.Fatal(err)
	}
	if n, _, _, _ := sum(ss, "sessions.attempted"); n != 150 {
		t.Fatalf("measured %d, want 150", n)
	}
}

func restored(t *testing.T, data []byte) *Aggregator {
	t.Helper()
	a := rateAgg(t)
	a.SetLoader(func(string) (io.ReadCloser, error) { return io.NopCloser(bytes.NewReader(data)), nil })
	return a
}

func TestMeasuredSurvivesTheArchive(t *testing.T) {
	var buf bytes.Buffer
	if err := warmedUp(t).Export("r", &buf); err != nil {
		t.Fatal(err)
	}
	checkWarmedUp(t, restored(t, buf.Bytes()))
}

// testdata/archive_v1.1.1.gob was written by Export of the tag v1.1.1: four
// snapshots of the agents a and b, each with 100 more sessions a second, 10
// failed ones, and three response times. It reads as before: nothing is left
// out.
func TestArchiveOfVersion111(t *testing.T) {
	data, err := os.ReadFile("testdata/archive_v1.1.1.gob")
	if err != nil {
		t.Fatal(err)
	}
	a := restored(t, data)
	whole, err := a.Series("r")
	if err != nil {
		t.Fatal(err)
	}
	measured, err := a.Measured("r")
	if err != nil {
		t.Fatal(err)
	}
	for name, ss := range map[string][]*Series{"whole": whole, "measured": measured} {
		attempted, _, _, _ := sum(ss, "sessions.attempted")
		failed, _, _, _ := sum(ss, "sessions.failed")
		_, rate, ok, _ := sum(ss, "sessions.rate")
		_, _, _, h := sum(ss, "sessions.response_time")
		if attempted != 800 || failed != 20 || !ok || !near(rate, 200) || h.Count() != 6 {
			t.Errorf("%s: attempted %d, failed %d, rate %v %v, response times %d", name, attempted, failed, rate, ok, h.Count())
		}
	}
}

// sessions.not_started and sessions.accepts_refused stay whole, and a ratio
// of differences stays within 0 and 1.
func TestMeasuredKeepsWholeCountersAndLimitsTheRatio(t *testing.T) {
	a := rateAgg(t)
	snap := func(seq, attempts, failures uint64) *agentpb.CounterSnapshot {
		return at("a", seq, float64(seq), "steady", attempted(attempts),
			cv("sessions.failed", failures, append([]string{"reason", "timeout"}, webGet...)...),
			cv("sessions.not_started", 7), cv("sessions.accepts_refused", 3))
	}
	a.Mark("a", snap(1, 100, 0))
	a.Add("a", t0, snap(2, 110, 50))
	ss, err := a.Measured("r")
	if err != nil {
		t.Fatal(err)
	}
	kept, _, _, _ := sum(ss, "sessions.not_started")
	refused, _, _, _ := sum(ss, "sessions.accepts_refused")
	if kept != 7 || refused != 3 {
		t.Errorf("not started %d, refused %d", kept, refused)
	}
	for _, s := range ss {
		if s.Metric.Name == "sessions.failed_ratio" && s.Gauge != 1 {
			t.Errorf("ratio %v, want 1", s.Gauge)
		}
	}
}
