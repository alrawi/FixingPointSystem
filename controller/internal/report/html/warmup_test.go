// SPDX-License-Identifier: GPL-3.0-only

package html

import (
	"math"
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
	out, err := Render(warmupModel(excluded, 0))
	if err != nil {
		t.Fatal(err)
	}
	return string(out)
}

// warmupModel is the page of a run whose ten samples, one a second, start one
// second and shift after the start of the run.
func warmupModel(excluded float64, shift time.Duration) Page {
	start := time.Date(2026, 12, 27, 12, 0, 0, 0, time.UTC)
	rep := report.Report{
		Run:    runs.Run{ID: "run_1", State: runs.Completed, StartedAt: start, WarmupExcludedS: excluded},
		Totals: map[string]float64{"sessions.attempted": 3},
	}
	var samples []metrics.Sample
	for i := 1; i <= 10; i++ {
		samples = append(samples, metrics.Sample{Ts: start.Add(time.Duration(i)*time.Second + shift), Key: metrics.RunKey,
			Values: map[string]float64{"sessions.concurrent": float64(i)}})
	}
	return FromReport(rep, Options{Samples: samples})
}

// The sentence stands with the summary and with the charts, and each chart
// marks the end of the warm up.
func TestWarmupSentenceAndMark(t *testing.T) {
	page := warmupPage(t, 5)
	summary, charts, ok := strings.Cut(page, `<h2 id="charts">`)
	if !ok || !strings.Contains(summary, warmupSentence) || !strings.Contains(charts, warmupSentence) {
		t.Fatalf("the sentence is missing at the summary or the charts:\n%s", page)
	}
	// 5 s of the 10 s on the axis, which is its middle.
	if !strings.Contains(charts, `<line class="warmup" x1="345.0"`) {
		t.Fatalf("no mark at the end of the warm up:\n%s", charts)
	}
}

func TestNoWarmupSentenceWithoutExcludedTime(t *testing.T) {
	if page := warmupPage(t, 0); strings.Contains(page, "warm up and do not count") || strings.Contains(page, `class="warmup"`) {
		t.Fatal("a run that left nothing out says so")
	}
}

// The axis counts from the start of the run, so the mark stands at the number
// of seconds that the sentence names (issue #1049).
func TestChartsCountFromTheStartOfTheRun(t *testing.T) {
	for name, tc := range map[string]struct {
		shift       time.Duration
		first, mark float64
	}{
		"samples after the start": {0, 1, 5},
		"a late first sample":     {1200 * time.Millisecond, 2.2, 5},
		// The time of a sample is cut to its second, which can lie before the
		// start of the run.
		"first sample in the second of the start": {-1900 * time.Millisecond, 0, 5},
		// A clock that was set back cannot place the start, so the axis counts
		// from the first sample, and the mark moves with it.
		"a clock set back": {-4 * time.Second, 0, 8},
	} {
		t.Run(name, func(t *testing.T) {
			c := warmupModel(5, tc.shift).Charts[0]
			if got := c.Series[0].Points[0].T; math.Abs(got-tc.first) > 1e-6 {
				t.Errorf("first point at %v s, want %v", got, tc.first)
			}
			if math.Abs(c.WarmupEnd-tc.mark) > 1e-6 {
				t.Errorf("mark at %v s, want %v", c.WarmupEnd, tc.mark)
			}
		})
	}
}
