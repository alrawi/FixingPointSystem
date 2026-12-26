// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import "testing"

func TestFmtNum(t *testing.T) {
	for v, want := range map[float64]string{
		1048: "1048", 105.74998305356522: "105.7", 0.00123456: "0.001235", 3718234.5678: "3718235", 1000.4: "1000",
	} {
		if got := fmtNum(v); got != want {
			t.Errorf("%v: %s, want %s", v, got, want)
		}
	}
}
