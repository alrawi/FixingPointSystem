// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"math"
	"strconv"
)

// WarmupNote is the sentence that stands beside the numbers of a run that left
// its warm up out, with the seconds that were left out, or "" for 0, as for a
// run without a warm up and one that 1.1 stored.
func WarmupNote(excludedSeconds float64) string {
	if excludedSeconds <= 0 {
		return ""
	}
	return "The first " + strconv.FormatFloat(math.Round(excludedSeconds*10)/10, 'f', -1, 64) +
		" s were warm up and do not count."
}
