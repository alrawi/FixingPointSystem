// SPDX-License-Identifier: GPL-3.0-only

package metrics

import (
	"slices"
	"testing"
)

// A response time without an answered request has a count and no percentile,
// and the reference that the Rust engine wrote still holds the histogram, so
// that TestMergeMatchesReference keeps its merge exact.
func TestResponseTimeHistogram(t *testing.T) {
	c, err := DefaultCatalog()
	if err != nil {
		t.Fatal(err)
	}
	gr := &group{series: map[string]*Series{responseTime: {Metric: c.Lookup(responseTime)}}}
	values := gr.values()
	if _, ok := values[responseTime+".p99"]; ok || values[responseTime+".count"] != 0 {
		t.Errorf("values of an empty response time: %v", values)
	}
	if !slices.ContainsFunc(loadReference(t).Merged.Histograms, func(h refHist) bool { return h.Metric == responseTime }) {
		t.Error("the reference merge holds no response time")
	}
}
