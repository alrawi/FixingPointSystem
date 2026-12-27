// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"reflect"
	"testing"
)

func TestMillis(t *testing.T) {
	for us, want := range map[float64]string{
		0: "0", 1: "0.001", 121: "0.121", 1000: "1", 12345.678901234567: "12.3", 50000: "50",
		99960: "100", 1234567: "1230",
	} {
		if got := Millis(us); got != want {
			t.Errorf("%v us: %s, want %s", us, got, want)
		}
	}
}

func TestResponseTimeOf(t *testing.T) {
	totals := func(attempted, succeeded float64) map[string]float64 {
		m := map[string]float64{
			"sessions.attempted": 10, "transactions.attempted": attempted, "transactions.succeeded": succeeded,
		}
		if succeeded > 0 {
			m["sessions.response_time.p50"] = 1000
			m["sessions.response_time.p90"] = 2000
			m["sessions.response_time.p99"] = 3000
		}
		return m
	}
	ms := []string{"1", "2", "3"}
	for name, c := range map[string]struct {
		totals map[string]float64
		want   *ResponseTime
	}{
		"all":       {totals(500, 500), &ResponseTime{Millis: ms, Answered: "100 %"}},
		"one lost":  {totals(100000, 99999), &ResponseTime{Millis: ms, Answered: "99.9 %", Partial: true}},
		"none":      {totals(5, 0), &ResponseTime{State: NoAnswers, Answered: "0 %", Partial: true}},
		"no sends":  {totals(0, 0), &ResponseTime{State: NoRequests}},
		"old agent": {map[string]float64{"sessions.attempted": 10}, &ResponseTime{State: NotMeasured}},
		"nothing":   {map[string]float64{}, nil},
	} {
		if got := ResponseTimeOf(c.totals); !reflect.DeepEqual(got, c.want) {
			t.Errorf("%s: %+v, want %+v", name, got, c.want)
		}
	}
}
