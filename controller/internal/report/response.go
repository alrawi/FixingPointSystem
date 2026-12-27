// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"math"
	"strconv"
	"strings"

	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// The texts that say why a report has no response time.
const (
	NotMeasured = "not measured by this agent"
	NoRequests  = "No requests in this test"
	NoAnswers   = "No request was answered"
)

// PartialNote goes with the percentiles of a run that did not get an answer to
// every request. PercentileNote says what a percentile is, ResponseRule how to
// read the numbers, and SinceStart what a point of their chart covers.
const (
	PartialNote    = "The percentiles cover the answered requests only."
	PercentileNote = "p50: half of the answers came at least this fast. p99: 99 of 100 did."
	ResponseRule   = "Only answered requests count. A stalled device can hold back or drop requests " +
		"without raising these numbers, so check Answered too."
	SinceStart = "Each point covers the run up to that moment."
)

// ResponsePercentiles are the percentiles of the response time that a run
// shows.
var ResponsePercentiles = []string{"p50", "p90", "p99"}

// ResponseTime is the response time of a run in words.
type ResponseTime struct {
	// State says why there are no percentiles: NotMeasured, NoRequests, or
	// NoAnswers. It is empty when the run has them.
	State string
	// Millis holds the percentiles in the order of ResponsePercentiles, in
	// milliseconds, or nothing when State says why.
	Millis []string
	// Answered is the share of the requests that were answered, such as
	// "99.8 %", or empty when the run sent none or does not count them.
	Answered string
	// Partial is true when some request got no answer.
	Partial bool
}

// ResponseTimeOf reads the response time from the totals of a run. It returns
// nil for totals without sessions, which have nothing to say about it.
func ResponseTimeOf(totals map[string]float64) *ResponseTime {
	var rt ResponseTime
	for _, p := range ResponsePercentiles {
		if v, ok := totals[runs.MetricResponseTime+"."+p]; ok {
			rt.Millis = append(rt.Millis, Millis(v))
		}
	}
	attempted, counted := totals[runs.MetricTransactionsAttempted]
	switch {
	case counted && attempted == 0:
		rt.State, rt.Millis = NoRequests, nil
	case counted:
		succeeded := totals[runs.MetricTransactionsSucceeded]
		rt.Answered = Share(succeeded, attempted)
		rt.Partial = succeeded < attempted
		if succeeded == 0 {
			rt.State, rt.Millis = NoAnswers, nil
		}
	case len(rt.Millis) == 0:
		if totals[runs.MetricSessionsAttempted] == 0 {
			return nil
		}
		rt.State = NotMeasured
	}
	return &rt
}

// Share renders part of whole in percent with one decimal. It rounds down, so
// that a run with a lost answer never reads as 100 %.
func Share(part, whole float64) string {
	v := math.Floor(1000*part/whole) / 10
	if v == 0 && part > 0 {
		return "below 0.1 %"
	}
	return strconv.FormatFloat(v, 'f', -1, 64) + " %"
}

// Millis renders a time in microseconds as milliseconds with three significant
// digits, such as 0.121, 12.3, and 1230.
func Millis(us float64) string {
	ms := us / 1000
	if ms <= 0 || math.IsInf(ms, 0) || math.IsNaN(ms) {
		return "0"
	}
	exp := int(math.Floor(math.Log10(ms)))
	scale := math.Pow10(exp - 2)
	s := strconv.FormatFloat(math.Round(ms/scale)*scale, 'f', max(0, 2-exp), 64)
	if strings.Contains(s, ".") {
		s = strings.TrimRight(strings.TrimRight(s, "0"), ".")
	}
	return s
}
