// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"fmt"
	"io"
	"math"
	"strconv"
	"strings"
)

// The texts that say why a run shows no response time. The report of the
// controller uses the same.
const (
	notMeasured  = "not measured by this agent"
	noRequests   = "No requests in this test"
	noAnswers    = "No request was answered"
	partialNote  = "The percentiles cover the answered requests only."
	responseTime = "sessions.response_time."
)

var percentiles = []string{"p50", "p90", "p99"}

// fmtMillis renders a time in microseconds as milliseconds with three
// significant digits.
func fmtMillis(us float64) string {
	ms := us / 1000
	if ms <= 0 || math.IsInf(ms, 0) || math.IsNaN(ms) {
		return "0 ms"
	}
	exp := int(math.Floor(math.Log10(ms)))
	scale := math.Pow10(exp - 2)
	s := strconv.FormatFloat(math.Round(ms/scale)*scale, 'f', max(0, 2-exp), 64)
	if strings.Contains(s, ".") {
		s = strings.TrimRight(strings.TrimRight(s, "0"), ".")
	}
	return s + " ms"
}

// fmtShare renders part of whole in percent with one decimal. It rounds down,
// so that a run with a lost answer never reads as 100 %.
func fmtShare(part, whole float64) string {
	v := math.Floor(1000*part/whole) / 10
	if v == 0 && part > 0 {
		return "below 0.1 %"
	}
	return strconv.FormatFloat(v, 'f', -1, 64) + " %"
}

// writeResponseTime prints the response time of the summary of a run.
func writeResponseTime(w io.Writer, summary map[string]float64) {
	attempted, counted := summary["transactions_attempted"]
	succeeded := summary["transactions_succeeded"]
	_, _ = fmt.Fprintln(w, "\nResponse time:")
	switch {
	case counted && attempted == 0:
		_, _ = fmt.Fprintln(w, "  "+noRequests)
		return
	case counted && succeeded == 0:
		_, _ = fmt.Fprintf(w, "  %s (Answered: 0 %%)\n", noAnswers)
		return
	case !counted && summary["sessions_attempted"] > 0:
		_, _ = fmt.Fprintln(w, "  "+notMeasured)
		return
	}
	tw := newTable(w)
	for _, p := range percentiles {
		if v, ok := summary["response_time_"+p+"_us"]; ok {
			_, _ = fmt.Fprintf(tw, "  %s\t%s\n", p, fmtMillis(v))
		}
	}
	_ = tw.Flush()
	if counted {
		_, _ = fmt.Fprintf(w, "  Answered: %s\n", fmtShare(succeeded, attempted))
		if succeeded < attempted {
			_, _ = fmt.Fprintln(w, "  "+partialNote)
		}
	}
}

// metricText renders the value of a metric of a sample. Response times show in
// milliseconds.
func metricText(name string, v float64) string {
	if strings.HasPrefix(name, responseTime) && name != responseTime+"count" {
		return fmtMillis(v)
	}
	return fmtNum(v)
}

// responseRows returns the lines that watch adds to the headline metrics of a
// sample that counts sessions: the answered share, or why there is no response
// time.
func responseRows(values map[string]float64) [][2]string {
	if _, ok := values["sessions.attempted"]; !ok {
		return nil
	}
	attempted, counted := values["transactions.attempted"]
	succeeded := values["transactions.succeeded"]
	switch {
	case !counted:
		return [][2]string{{"response_time", notMeasured}}
	case attempted == 0:
		return [][2]string{{"response_time", "no requests yet"}}
	}
	rows := [][2]string{{"answered", fmtShare(succeeded, attempted)}}
	if succeeded < attempted && succeeded > 0 {
		rows = append(rows, [2]string{"note", partialNote})
	}
	return rows
}
