// SPDX-License-Identifier: GPL-3.0-only

package html

import (
	"fmt"
	"maps"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// Options adds to a report what the report model does not hold.
type Options struct {
	// Title heads the page. Empty means "Run report <id>".
	Title string
	// Objective describes the load objective of the run, such as
	// "sessions per second 1000". The run record does not hold it, so the
	// caller reads it from the test configuration, for example with
	// FormatObjective.
	Objective string
	// Samples are the per second samples of a run, from
	// metrics.Aggregator.Samples. Only the samples of metrics.RunKey, which
	// stand for the whole run, are drawn.
	Samples []metrics.Sample
	// Realism holds the realism results. The report of CTL-09 has none yet.
	Realism []Realism
}

// FormatObjective formats the objective of a test configuration, whose type
// is one of concurrent_sessions, sessions_per_second, throughput_bps, and
// simulated_users.
func FormatObjective(typ string, value float64) string {
	return strings.ReplaceAll(typ, "_", " ") + " " + strconv.FormatFloat(value, 'f', -1, 64)
}

// chartSpec names a per second series that the page draws when the samples
// hold it.
type chartSpec struct{ title, metric, unit string }

var chartSpecs = []chartSpec{
	{"Concurrent sessions", "sessions.concurrent", "sessions"},
	{"Session rate", "sessions.rate", "sessions per second"},
	{"Throughput", "throughput.bps", "bits per second"},
	{"Failed session ratio", "sessions.failed_ratio", "ratio"},
}

// responseSummary adds the response time of r to p: its rows of the summary,
// the notes on them, and the reason when there is nothing to draw.
func responseSummary(p *Page, r report.Report) {
	rt := report.ResponseTimeOf(r.Totals)
	if rt == nil {
		return
	}
	if rt.State != "" {
		p.Summary = append(p.Summary, KV{"Response time", rt.State})
		p.NoChart = "Response time: " + rt.State
	}
	for i, ms := range rt.Millis {
		p.Summary = append(p.Summary, KV{"Response time " + report.ResponsePercentiles[i], ms + " ms"})
	}
	if rt.Answered != "" {
		p.Summary = append(p.Summary, KV{"Answered", rt.Answered})
	}
	if len(rt.Millis) > 0 {
		if rt.Partial {
			p.Notes = append(p.Notes, report.PartialNote)
		}
		p.Notes = append(p.Notes, report.PercentileNote, report.ResponseRule)
	}
}

// responseChart draws the percentiles of the response time over the run, in
// milliseconds, or nothing when no sample holds one.
func responseChart(samples []metrics.Sample, zero time.Time) (Chart, bool) {
	c := Chart{Title: "Response time", Unit: "milliseconds", Note: report.SinceStart}
	for _, p := range report.ResponsePercentiles {
		pts := points(samples, runs.MetricResponseTime+"."+p, zero)
		for i := range pts {
			pts[i].V /= 1000
		}
		if len(pts) > 0 {
			c.Series = append(c.Series, Line{Name: p, Points: pts})
		}
	}
	return c, len(c.Series) > 0
}

// summarySpecs names the totals of the summary, in order.
var summarySpecs = []struct{ label, metric, unit string }{
	{"Sessions attempted", "sessions.attempted", ""},
	{"Sessions succeeded", "sessions.succeeded", ""},
	{"Sessions failed", "sessions.failed", ""},
	{"Failed ratio", "sessions.failed_ratio", ""},
	{"Concurrent sessions", "sessions.concurrent", ""},
	{"Sessions per second", "sessions.rate", ""},
	{"Throughput", "throughput.bps", "bit/s"},
	{"Bytes sent", "bytes.tx", "bytes"},
	{"Bytes received", "bytes.rx", "bytes"},
}

// backends lists the backend of each agent of run, or nothing while no agent
// reported one. An agent that reported none is listed as unknown.
func backends(run runs.Run) []Backend {
	if len(run.AgentRuns) == 0 {
		return nil
	}
	byAgent := map[string]runs.AgentRun{}
	for _, a := range run.AgentRuns {
		byAgent[a.Agent] = a
	}
	out := make([]Backend, 0, len(run.Agents))
	for _, id := range run.Agents {
		a, ok := byAgent[id]
		if !ok {
			out = append(out, Backend{Agent: id, Backend: "unknown"})
			continue
		}
		b := Backend{Agent: id, Backend: a.Backend, Selected: a.SelectedBackend, Mismatch: a.Mismatch()}
		for _, p := range a.Ports {
			if p.XdpMode != "" {
				b.Ports = append(b.Ports, KV{p.Name, p.XdpMode})
			}
		}
		out = append(out, b)
	}
	return out
}

// FromReport builds the page of r. A report without evaluation has the
// verdict "not evaluated" and no criteria.
func FromReport(r report.Report, o Options) Page {
	run := r.Run
	p := Page{
		Title:        o.Title,
		RunID:        run.ID,
		ConfigID:     run.ConfigID,
		State:        string(run.State),
		Phase:        run.Phase,
		Degraded:     run.Degraded,
		Headline:     r.Headline(),
		Reason:       run.Reason,
		Created:      formatTime(run.CreatedAt),
		Started:      formatTime(run.StartedAt),
		Ended:        formatTime(run.EndedAt),
		Duration:     duration(run.StartedAt, run.EndedAt),
		Seed:         run.Seed,
		Engine:       run.EngineVersion,
		Objective:    o.Objective,
		Agents:       slices.Clone(run.Agents),
		FailedAgents: slices.Clone(run.FailedAgents),
		Verdict:      VerdictNotEvaluated,
		Realism:      slices.Clone(o.Realism),
	}
	for _, a := range run.AgentRuns {
		if a.Version != "" {
			p.AgentVersions = append(p.AgentVersions, KV{a.Agent, a.Version})
		}
	}
	p.Backends = backends(run)
	p.Failures, p.FailuresNote = report.Failures(run), report.FailuresNote
	p.BackendNote = report.PlannedFallbackNote(run)
	p.OSProfileNote = report.OSProfileNote(run)
	if r.Arrival != nil {
		p.Arrival = r.Arrival
		for _, a := range run.AgentPlans {
			p.Roles = append(p.Roles, KV{a.Agent, string(a.Role)})
		}
	}
	for _, name := range slices.Sorted(maps.Keys(run.ModuleVersions)) {
		p.Modules = append(p.Modules, KV{name, run.ModuleVersions[name]})
	}
	for _, s := range summarySpecs {
		v, ok := r.Totals[s.metric]
		if !ok {
			continue
		}
		val := report.Readable(v)
		if s.unit != "" {
			val = Compact(v) + " " + s.unit
		}
		p.Summary = append(p.Summary, KV{s.label, val})
	}
	responseSummary(&p, r)
	if ev := r.Evaluation; ev != nil {
		p.Verdict = VerdictFail
		if r.Passed {
			p.Verdict = VerdictPass
		}
		for _, res := range ev.Results {
			c := Criterion{
				Metric:    res.Metric,
				Where:     whereText(res.Where),
				Op:        res.Op,
				Threshold: plain(res.Value),
				Status:    string(res.Status),
				Reason:    res.Reason,
			}
			if res.Evaluated() {
				c.Observed = report.FormatObserved(res.Observed, res.Op, res.Value)
			}
			p.Criteria = append(p.Criteria, c)
		}
	}
	p.Captures = r.CaptureLines()
	p.Warmup = report.WarmupNote(run.WarmupExcludedS)
	zero := chartZero(o.Samples, run.StartedAt)
	p.Charts = charts(o.Samples, zero)
	if p.Warmup != "" && !run.StartedAt.IsZero() {
		end := run.StartedAt.Sub(zero).Seconds() + run.WarmupExcludedS
		for i := range p.Charts {
			p.Charts[i].WarmupEnd = end
		}
	}
	return p
}

// charts builds one chart per spec from the samples of the whole run, and
// the chart of the response time, in seconds after zero. A metric that no
// sample holds gets no chart.
func charts(samples []metrics.Sample, zero time.Time) []Chart {
	var out []Chart
	for _, spec := range chartSpecs {
		if pts := points(samples, spec.metric, zero); len(pts) > 0 {
			out = append(out, Chart{Title: spec.title, Unit: spec.unit, Series: []Line{{Name: spec.metric, Points: pts}}})
		}
	}
	if c, ok := responseChart(samples, zero); ok {
		out = append(out, c)
	}
	return out
}

// chartZero returns where the time axis of every chart starts: the start of the
// run, as for the warm up. It is the first sample of the whole run when the
// start is unknown, or when that sample lies more than its second before the
// start, because the clock of the controller was set back.
func chartZero(samples []metrics.Sample, started time.Time) time.Time {
	var first time.Time
	for _, s := range samples {
		if s.Key == metrics.RunKey && (first.IsZero() || s.Ts.Before(first)) {
			first = s.Ts
		}
	}
	if !started.IsZero() && (first.IsZero() || started.Sub(first) < time.Second) {
		return started
	}
	return first
}

// points returns the values of metric over the whole run in time order, in
// seconds after zero. The time of a sample is cut to its second, so the first
// one can lie before zero, and then stands at 0.
func points(samples []metrics.Sample, metric string, zero time.Time) []Point {
	var pts []Point
	for _, s := range samples {
		if s.Key != metrics.RunKey {
			continue
		}
		if v, ok := s.Values[metric]; ok {
			pts = append(pts, Point{T: max(0, s.Ts.Sub(zero).Seconds()), V: v})
		}
	}
	slices.SortStableFunc(pts, func(a, b Point) int {
		switch {
		case a.T < b.T:
			return -1
		case a.T > b.T:
			return 1
		}
		return 0
	})
	return pts
}

func formatTime(t time.Time) string {
	if t.IsZero() {
		return ""
	}
	return t.UTC().Format(time.RFC3339)
}

// duration returns the time from start to end, or "" when either is unknown
// or the run ended before it started.
func duration(start, end time.Time) string {
	if start.IsZero() || end.IsZero() || end.Before(start) {
		return ""
	}
	d := end.Sub(start)
	if d >= time.Second {
		d = d.Round(time.Second)
	}
	return d.String()
}

// whereText formats a label filter as name=value pairs sorted by name.
func whereText(where map[string]string) string {
	parts := make([]string, 0, len(where))
	for _, k := range slices.Sorted(maps.Keys(where)) {
		parts = append(parts, fmt.Sprintf("%s=%s", k, where[k]))
	}
	return strings.Join(parts, ",")
}
