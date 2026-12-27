// SPDX-License-Identifier: GPL-3.0-only

package runs

import (
	"maps"
	"slices"
	"strconv"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
)

// The warm up of a test, timeline.warmup_s, is left out of the verdict, the
// summary, and the report (issue #1038). The counters are cumulative, so the
// orchestrator takes a baseline of every agent once its warm up is over, and
// subtracts it when the run stops.

// wholeRunMetrics count what an agent kept from running to stay inside its
// memory limit. They stay whole, so that a
// run whose load was not made in the warm up still says so.
var wholeRunMetrics = []string{metricNotStarted, metricAcceptsRefused}

// WholeRunMetric reports whether metric counts the whole run, warm up
// included.
func WholeRunMetric(metric string) bool { return slices.Contains(wholeRunMetrics, metric) }

// pastWarmup takes the baseline of a at the first snapshot that is not the
// final one and whose time is at least the warm up after the start of the
// load, and drops the baseline of a counter that fell below it, because the
// agent restarted. The caller holds the lock.
func (a *runAgent) pastWarmup(snap *agentpb.CounterSnapshot) {
	if a.base != nil {
		for key, b := range a.base {
			if a.series[key].Value < b.Value {
				delete(a.base, key)
			}
		}
		return
	}
	if a.warmup <= 0 || a.loadStart.IsZero() || snap.GetIsFinal() || snap.GetTime() == nil {
		return
	}
	since := snap.GetTime().AsTime().Sub(a.loadStart)
	if since < a.warmup {
		return
	}
	a.base, a.excluded = maps.Clone(a.series), since
	if a.baseline != nil {
		a.baseline(a.id, snap)
	}
}

// measured is what is left of the counters of a run without its warm up.
type measured struct {
	series []Series
	totals map[string]float64
	// base is the baseline that was subtracted, summed over the agents, and
	// excluded the time that it covers, the longest of any agent. Both are
	// zero when nothing was left out.
	base     []Series
	excluded time.Duration
}

// leaveOutWarmup subtracts the baselines of the agents of r from the whole
// series and totals of a stopped run. An agent without a baseline counts
// whole. The caller holds the lock.
func leaveOutWarmup(r *run, series []Series, totals map[string]float64) measured {
	out := measured{series: series, totals: totals}
	bases := map[string]map[string]Series{}
	for id, a := range r.agents {
		if a.base == nil {
			continue
		}
		base := maps.Clone(a.base)
		maps.DeleteFunc(base, func(_ string, s Series) bool { return WholeRunMetric(s.Metric) })
		bases[id] = base
		out.excluded = max(out.excluded, a.excluded)
	}
	if len(bases) == 0 {
		return out
	}
	out.base = sumSeries(bases, nil)
	at := map[string]float64{}
	for _, s := range out.base {
		at[seriesKey(s.Metric, s.Labels)] = s.Value
	}
	out.series = slices.Clone(series)
	// A metric that has a total of its own keeps it apart from its labeled
	// series, as finishTotals does.
	own := map[string]bool{}
	for i, s := range out.series {
		out.series[i].Value = max(0, s.Value-at[seriesKey(s.Metric, s.Labels)])
		own[s.Metric] = own[s.Metric] || len(s.Labels) == 0
	}
	out.totals = maps.Clone(totals)
	for _, b := range out.base {
		if len(b.Labels) == 0 || (!own[b.Metric] && b.Labels[LabelSide] != SideServer) {
			if v, ok := out.totals[b.Metric]; ok {
				out.totals[b.Metric] = max(0, v-b.Value)
			}
		}
	}
	out.totals = finishTotals(out.totals, out.series)
	LimitShares(out.totals)
	return out
}

// LimitShares keeps the shares of totals that are differences between two
// readings within 100 %. A session that started in the warm up can fail after
// it, so more sessions can fail than start, and the ratio is then 1.
func LimitShares(totals map[string]float64) {
	failed, attempted := totals[MetricSessionsFailed], totals[MetricSessionsAttempted]
	switch {
	case attempted > 0:
		totals[MetricSessionsFailedRatio] = min(1, max(0, failed/attempted))
	case failed > 0:
		totals[MetricSessionsFailedRatio] = 1
	}
	if n, ok := totals[MetricTransactionsAttempted]; ok && totals[MetricTransactionsSucceeded] > n {
		totals[MetricTransactionsSucceeded] = n
	}
}

// warmupMissed is the reason of a run that ended before any agent was past
// the warm up of seconds.
func warmupMissed(seconds float64) string {
	return "The test ended before the " + strconv.FormatFloat(seconds, 'f', -1, 64) + " s warm up was over, so nothing was measured."
}
