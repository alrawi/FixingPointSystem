// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"bytes"
	"strings"
	"testing"
)

func TestFmtMillis(t *testing.T) {
	for us, want := range map[float64]string{121: "0.121 ms", 12345.678901234567: "12.3 ms", 1234567: "1230 ms"} {
		if got := fmtMillis(us); got != want {
			t.Errorf("%v: %s, want %s", us, got, want)
		}
	}
}

func TestRunShowsTheResponseTime(t *testing.T) {
	all := map[string]float64{
		"sessions_attempted": 10, "transactions_attempted": 1000, "transactions_succeeded": 998,
		"response_time_p50_us": 12345.678901234567, "response_time_p90_us": 20000, "response_time_p99_us": 50000,
	}
	for name, c := range map[string]struct {
		summary map[string]float64
		want    []string
	}{
		"partial": {all, []string{"p50  12.3 ms", "p99  50 ms", "Answered: 99.8 %", partialNote}},
		"none": {
			map[string]float64{"sessions_attempted": 1, "transactions_attempted": 5, "transactions_succeeded": 0},
			[]string{noAnswers, "Answered: 0 %"},
		},
		"no sends":  {map[string]float64{"sessions_attempted": 1, "transactions_attempted": 0}, []string{noRequests}},
		"old agent": {map[string]float64{"sessions_attempted": 1}, []string{notMeasured}},
	} {
		var out bytes.Buffer
		writeRun(&out, &Run{ID: "r", Summary: c.summary})
		for _, want := range c.want {
			if !strings.Contains(out.String(), want) {
				t.Errorf("%s: %q is not in:\n%s", name, want, out.String())
			}
		}
	}
}

func TestRunShowsNoObservedValueWithoutAnswers(t *testing.T) {
	failed := false
	var out bytes.Buffer
	writeRun(&out, &Run{ID: "r", Verdict: &Verdict{Passed: &failed, Criteria: []CriterionResult{{
		Metric: "sessions.response_time.p99", Op: "<=", Value: []byte("1500"), Passed: &failed,
		Reason: "no request was answered",
	}}}})
	got := strings.Join(strings.Fields(out.String()), " ")
	if want := "fail sessions.response_time.p99 <= 1500 - no request was answered"; !strings.Contains(got, want) {
		t.Errorf("%q is not in:\n%s", want, out.String())
	}
}

func TestWatchShowsTheResponseTime(t *testing.T) {
	d := &display{wo: &watchOptions{}}
	line := d.formatValues(map[string]float64{
		"sessions.attempted": 4, "transactions.attempted": 8, "transactions.succeeded": 8,
		"sessions.response_time.p50": 12345, "sessions.response_time.p99": 50000,
	})
	for _, want := range []string{`sessions.response_time.p50="12.3 ms"`, `answered="100 %"`} {
		if !strings.Contains(line, want) {
			t.Errorf("%q is not in %s", want, line)
		}
	}
	if line := d.formatValues(map[string]float64{"sessions.attempted": 4}); !strings.Contains(line, notMeasured) {
		t.Errorf("an older agent: %s", line)
	}
}
