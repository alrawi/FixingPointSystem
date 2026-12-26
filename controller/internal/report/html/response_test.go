// SPDX-License-Identifier: GPL-3.0-only

package html

import (
	"strings"
	"testing"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
)

func TestResponseTimeOfThePage(t *testing.T) {
	at := func(s int, values map[string]float64) metrics.Sample {
		return metrics.Sample{Ts: time.Unix(int64(s), 0), Key: metrics.RunKey, Values: values}
	}
	samples := []metrics.Sample{
		at(1, map[string]float64{"sessions.concurrent": 1}),
		at(2, map[string]float64{"sessions.response_time.p50": 12345, "sessions.response_time.p99": 50000}),
	}
	p := FromReport(report.Report{Totals: map[string]float64{
		"sessions.attempted": 10, "transactions.attempted": 1000, "transactions.succeeded": 998,
		"sessions.response_time.p50": 12345.678901234567, "sessions.response_time.p90": 20000,
		"sessions.response_time.p99": 50000,
	}}, Options{Samples: samples})
	page, err := Render(p)
	if err != nil {
		t.Fatal(err)
	}
	for _, want := range []string{
		"Response time p50</dt><dd class=\"num\">12.3 ms", "Response time p99</dt><dd class=\"num\">50 ms",
		"Answered</dt><dd class=\"num\">99.8 %", report.PartialNote, "check Answered too.", report.PercentileNote, report.SinceStart,
		"Response time <span class=\"unit\">(milliseconds)",
	} {
		if !strings.Contains(string(page), want) {
			t.Errorf("the page lacks %q", want)
		}
	}

	none := FromReport(report.Report{Totals: map[string]float64{
		"sessions.attempted": 10, "transactions.attempted": 0, "transactions.succeeded": 0,
	}}, Options{})
	if none.NoChart != "Response time: "+report.NoRequests || len(none.Notes) != 0 {
		t.Errorf("a run without requests: chart %q, notes %q", none.NoChart, none.Notes)
	}
}
