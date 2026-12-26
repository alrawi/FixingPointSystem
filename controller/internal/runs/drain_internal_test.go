// SPDX-License-Identifier: GPL-3.0-only

package runs

import "testing"

func TestDrainHint(t *testing.T) {
	failed := func(side, reason string, n float64) Series {
		return Series{Metric: MetricSessionsFailed, Labels: map[string]string{LabelSide: side, LabelReason: reason}, Value: n}
	}
	ninety := 90
	for _, tc := range []struct {
		name   string
		total  float64
		series []Series
		drain  *int
		want   string
	}{
		{"all", 12, []Series{failed("client", "aborted", 12), failed("server", "aborted", 7)}, nil,
			"All 12 failed sessions were still running when the test ended. Give them more time with load.drain_s, now 30 s."},
		{"one", 1, []Series{failed("client", "aborted", 1)}, &ninety,
			"The 1 failed session was still running when the test ended. Give it more time with load.drain_s, now 90 s."},
		{"some", 12, []Series{failed("client", "aborted", 3), failed("client", "timeout", 9)}, nil,
			"3 of 12 failed sessions were still running when the test ended. Give them more time with load.drain_s, now 30 s."},
		{"one of many", 12, []Series{failed("client", "aborted", 1)}, nil,
			"1 of 12 failed sessions was still running when the test ended. Give it more time with load.drain_s, now 30 s."},
		{"none aborted", 4, []Series{failed("client", "timeout", 4)}, nil, ""},
		{"nothing failed", 0, []Series{failed("server", "aborted", 4)}, nil, ""},
		{"numbers that disagree", 2, []Series{failed("client", "aborted", 4)}, nil, ""},
		{"no labels", 4, nil, nil, ""},
	} {
		if got := drainHint(map[string]float64{MetricSessionsFailed: tc.total}, tc.series, tc.drain); got != tc.want {
			t.Errorf("%s: %q, want %q", tc.name, got, tc.want)
		}
	}
}
