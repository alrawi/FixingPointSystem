// SPDX-License-Identifier: GPL-3.0-only

package html

import (
	"strings"
	"testing"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

const warmupSentence = "The first 5 s were warm up and do not count."

func warmupPage(t *testing.T, excluded float64) string {
	t.Helper()
	start := time.Date(2026, 12, 27, 12, 0, 0, 0, time.UTC)
	rep := report.Report{
		Run:    runs.Run{ID: "run_1", State: runs.Completed, StartedAt: start, WarmupExcludedS: excluded},
		Totals: map[string]float64{"sessions.attempted": 3},
	}
	var samples []metrics.Sample
	for i := 1; i <= 10; i++ {
		samples = append(samples, metrics.Sample{Ts: start.Add(time.Duration(i) * time.Second), Key: metrics.RunKey,
			Values: map[string]float64{"sessions.concurrent": float64(i)}})
	}
	out, err := Render(FromReport(rep, Options{Samples: samples}))
	if err != nil {
		t.Fatal(err)
	}
	return string(out)
}

// The sentence stands with the summary and with the charts, and each chart
// marks the end of the warm up.
func TestWarmupSentenceAndMark(t *testing.T) {
	page := warmupPage(t, 5)
	summary, charts, ok := strings.Cut(page, `<h2 id="charts">`)
	if !ok || !strings.Contains(summary, warmupSentence) || !strings.Contains(charts, warmupSentence) {
		t.Fatalf("the sentence is missing at the summary or the charts:\n%s", page)
	}
	// 5 s after the start is 4 s after the first sample, of 9 s on the axis.
	if !strings.Contains(charts, `<line class="warmup" x1="`) || !strings.Contains(charts, `x1="313.8"`) {
		t.Fatalf("no mark at the end of the warm up:\n%s", charts)
	}
}

func TestNoWarmupSentenceWithoutExcludedTime(t *testing.T) {
	if page := warmupPage(t, 0); strings.Contains(page, "warm up and do not count") || strings.Contains(page, `class="warmup"`) {
		t.Fatal("a run that left nothing out says so")
	}
}
