// SPDX-License-Identifier: GPL-3.0-only

package report

import "testing"

func TestFormatObserved(t *testing.T) {
	for _, c := range []struct {
		v     float64
		op    string
		value float64
		want  string
	}{
		{105.74998305356522, ">", 100, "105.75"},
		{1048, "==", 1048, "1048"},
		{0.0012345678, "<", 0.01, "0.0012345678"},
		// Rounded, these would contradict the answer of the rule.
		{99.999, "<", 100, "99.999"},
		{100.001, ">", 100, "100.001"},
		{100.001, "==", 100, "100.001"},
		{3718234.5678, ">=", 1000000, "3718234.57"},
	} {
		if got := FormatObserved(c.v, c.op, c.value); got != c.want {
			t.Errorf("%v %s %v: %s, want %s", c.v, c.op, c.value, got, c.want)
		}
	}
}
