// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"bytes"
	"encoding/csv"
	"encoding/json"
	"fmt"
	"maps"
	"math"
	"slices"
	"strconv"
	"strings"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/compiler"
	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// Report is the report of one run.
type Report struct {
	// Run is the run as the orchestrator holds it. Its Totals and Verdict
	// are replaced by the values of the report.
	Run runs.Run
	// Totals holds the run metrics that the report shows, keyed by catalog
	// name with histogram statistics under <metric>.<stat>, after the
	// catalog formulas are derived.
	Totals map[string]float64
	// Evaluation is the result of the criteria, or nil when the run never
	// reached the criteria, as for a run that is still under way or aborted.
	Evaluation *Evaluation
	// Passed is the verdict of the report. It holds when the evaluation
	// passed and at least one agent of the run survived.
	Passed bool
	// Scenarios is the scenarios table, with the sessions and the bytes of
	// every scenario of the run, or nil for a report that has no labeled
	// series. FileJSON and the CSV report carry it in this form.
	Scenarios []ScenarioCount
	// ScenarioTotals is the same table in the form of the REST report, with
	// the application and the scenario apart, the three session counts, and
	// both byte directions, or nil for a report that has no labeled series.
	// API sends it as RunReport.scenarios.
	ScenarioTotals []api.ScenarioTotals
	// Realism holds the realism results that the controller stores for the
	// run, in the order of the realism report that carried them, or nil when
	// it holds none. API sends them as RunReport.realism. GetRunReport fills
	// the field from the RealismStore that attachRealismReport writes (CTL-41).
	Realism []api.RealismResult
	// Captures holds the captures of the run that are on record, or nil. API
	// sends them as RunReport.captures.
	Captures []api.Capture
	// Declared holds the arrival and size declarations of the test
	// configuration, which are the targets of the realism check. It is nil
	// when the test declares none or the report has no source for them.
	Declared *compiler.Declarations
	// Arrival says how many sessions reached the servers. It is nil unless
	// clients and servers of the run are on different agents.
	Arrival *Arrival

	// servers holds the session counts of a run whose plans run servers, for
	// the summary of the REST report.
	servers *runs.SessionCounts

	cat *metrics.Catalog
}

// Build returns the report of run over the merged metrics of the
// aggregator, which may be nil. The metrics carry no labels, so a criterion
// with a where filter has no result. BuildSeries serves labeled metrics.
//
// The counters of run.Totals take precedence over the aggregator, because
// the orchestrator counts the open sessions of a failed agent as failed and
// sees the final snapshot of every agent. Gauges and histogram statistics
// come from the aggregator, which averages ratio gauges and merges
// histograms, and every derived gauge is computed again from the result.
func (e *Evaluator) Build(run runs.Run, merged map[string]float64) Report {
	totals := maps.Clone(merged)
	if totals == nil {
		totals = map[string]float64{}
	}
	for name, v := range run.Totals {
		_, inAgg := totals[name]
		m := e.cat.Lookup(name)
		if !inAgg || (m != nil && m.Kind == metrics.Counter) {
			totals[name] = v
		}
	}
	totals = e.Derive(totals)
	rep := e.report(run, totals, Data{Totals: totals})
	rep.countSides(run.Series)
	return rep
}

// BuildSeries returns the report of run over the merged series of the
// aggregator, which may be nil, and the counters that the orchestrator holds
// in run.Series. Each criterion selects among the series by its where filter.
// A criterion without a side counts the client side only where its metric has
// the side label, and so do the totals of the report, because a total over
// both sides counts each session twice.
//
// The counters of the orchestrator take precedence, as in Build. Gauges that
// only run.Totals holds join the series without labels.
func (e *Evaluator) BuildSeries(run runs.Run, agg []*metrics.Series) Report {
	series := e.mergeSeries(agg, run.Series, run.Totals)
	totals := e.seriesTotals(series)
	if run.WarmupExcludedS > 0 {
		runs.LimitShares(totals)
	}
	rep := e.report(run, totals, Data{Series: series, Labeled: true})
	rows := scenarioRows(series)
	rep.Scenarios = scenarioTable(rows)
	rep.ScenarioTotals = scenarioTotals(rows)
	rep.countSides(sessionSeries(series))
	return rep
}

// countSides fills the server side counts and the arrival from series. Both
// compare whole counts, so what the warm up left out is added back.
func (r *Report) countSides(series []runs.Series) {
	series = slices.Concat(series, r.Run.WarmupBase)
	if n, ok := runs.CountSessions(r.Run.AgentPlans, series); ok {
		r.servers = &n
	}
	r.Arrival = arrival(r.Run, series)
}

// report evaluates the criteria of run over d and assembles the report with
// totals as the metrics that it shows.
func (e *Evaluator) report(run runs.Run, totals map[string]float64, d Data) Report {
	rep := Report{Run: run, Totals: totals, cat: e.cat}
	rep.Run.Totals = totals
	rep.Run.Verdict = nil
	if run.Verdict != nil {
		criteria := make([]runs.Criterion, len(run.Verdict.Criteria))
		for i, c := range run.Verdict.Criteria {
			criteria[i] = c.Criterion
		}
		d.WarmupExcluded = run.WarmupExcludedS > 0
		ev := e.EvaluateData(criteria, d)
		// A run that ended before its warm up measured nothing to pass with.
		alive := !run.WarmupMissed && (len(run.Agents) == 0 || len(run.FailedAgents) < len(run.Agents))
		v := ToVerdict(ev, alive)
		rep.Evaluation, rep.Passed, rep.Run.Verdict = &ev, v.Passed, &v
	}
	return rep
}

// API returns the RunReport schema of the REST contract. The criteria of the
// verdict carry observed and passed only when they compared a value, so a
// missing metric shows neither and an invalid criterion shows passed false.
// Each criterion also carries its reason and, when the configuration gives
// the criterion a label filter, that filter as where.
//
// The scenarios property is always present, as the contract requires of a
// controller of 0.9.0 or later, and empty for a report without labeled
// series. The realism property is always present too, and empty until a client
// attaches a realism report to the run.
func (r Report) API() api.RunReport {
	out := api.RunReport{Run: runs.ToAPI(r.Run)}
	out.Run.Summary = summary(r.Totals)
	if r.servers != nil {
		if out.Run.Summary == nil {
			out.Run.Summary = &api.RunSummary{}
		}
		runs.AddServerSessions(out.Run.Summary, *r.servers)
	}
	if v, stored := out.Run.Verdict, r.Run.Verdict; v != nil && v.Criteria != nil && stored != nil {
		cs := *v.Criteria
		for i, c := range stored.Criteria {
			if len(c.Where) > 0 && i < len(cs) {
				cs[i].Where = ptr(maps.Clone(c.Where))
			}
		}
	}
	scenarios := make([]api.ScenarioTotals, 0, len(r.ScenarioTotals))
	out.Scenarios = ptr(append(scenarios, r.ScenarioTotals...))
	out.Realism = append(make([]api.RealismResult, 0, len(r.Realism)), r.Realism...)
	if len(r.Captures) > 0 {
		out.Captures = ptr(slices.Clone(r.Captures))
	}
	return out
}

// JSON renders the report as indented JSON of the RunReport schema with a
// final newline. Operators such as < stay unescaped, because the report is
// served as application/json and never embedded in HTML.
func (r Report) JSON() ([]byte, error) {
	var buf bytes.Buffer
	enc := json.NewEncoder(&buf)
	enc.SetEscapeHTML(false)
	enc.SetIndent("", "  ")
	if err := enc.Encode(r.API()); err != nil {
		return nil, fmt.Errorf("encode report of run %s: %w", r.Run.ID, err)
	}
	return buf.Bytes(), nil
}

// CSVHeader is the header row of the CSV report.
var CSVHeader = []string{"kind", "name", "op", "threshold", "value", "result", "detail"}

// CSV renders the report as one table with the columns of CSVHeader. Rows
// of kind run describe the run in name and value, rows of kind criterion hold
// one criterion with its observed value, result, and reason, and rows of
// kind scenario hold one row of the scenarios table with the scenario in name,
// the sessions in value, and the payload bytes as bytes=<n> in detail, rows of
// kind capture hold one file of a capture with the capture and agent in name,
// the packets in value, the state in result, and the note in detail, rows of
// kind failure hold one of Failures with the scenario and the side in name, its
// count in value, the reason in result, and the place and what the session saw
// in detail, and rows
// of kind metric hold one run total in catalog order.
func (r Report) CSV() ([]byte, error) {
	var buf bytes.Buffer
	w := csv.NewWriter(&buf)
	rows := [][]string{CSVHeader}
	field := func(name, value string) { rows = append(rows, []string{"run", name, "", "", value, "", ""}) }
	text := func(name, value string) { field(name, cellText(value)) }
	run := r.Run
	text("id", run.ID)
	text("config_id", run.ConfigID)
	field("state", string(run.State))
	field("degraded", strconv.FormatBool(run.Degraded))
	text("reason", run.Reason)
	field("created_at", formatTime(run.CreatedAt))
	field("started_at", formatTime(run.StartedAt))
	field("ended_at", formatTime(run.EndedAt))
	field("seed", strconv.FormatUint(run.Seed, 10))
	text("engine_version", run.EngineVersion)
	for _, name := range slices.Sorted(maps.Keys(run.ModuleVersions)) {
		text("module."+name, run.ModuleVersions[name])
	}
	text("agents", strings.Join(run.Agents, " "))
	text("failed_agents", strings.Join(run.FailedAgents, " "))
	rows = append(rows, r.backendRows()...)
	if a := r.Arrival; a != nil {
		for _, p := range run.AgentPlans {
			text("role."+p.Agent, string(p.Role))
		}
		field("arrived_at_servers", fmt.Sprintf("%d of %d sessions", a.Arrived, a.Started))
		field("finished_at_servers", fmt.Sprintf("%d sessions", a.Finished))
		if a.Conclusion != "" {
			text("arrival", a.Conclusion)
		}
	}
	if note := PlannedFallbackNote(run); note != "" {
		text("backend_note", note)
	}
	if note := OSProfileNote(run); note != "" {
		text("os_profile_note", note)
	}
	verdict := "not evaluated"
	if r.Evaluation != nil {
		verdict = "fail"
		if r.Passed {
			verdict = "pass"
		}
	}
	field("verdict", verdict)
	rows = append(rows, r.responseRows()...)
	rows = append(rows, r.captureRows()...)
	for _, f := range Failures(run) {
		rows = append(rows, []string{
			"failure", cellText(f.Scenario + " " + f.Side), "", "", strconv.FormatUint(uint64(f.Count), 10), cellText(f.Reason),
			cellText(f.Agent + ": " + f.Where + ": " + f.Detail),
		})
	}
	if r.Evaluation != nil {
		for _, res := range r.Evaluation.Results {
			value := ""
			if res.Evaluated() {
				value = formatNumber(res.Observed)
			}
			rows = append(rows, []string{"criterion", res.Metric, res.Op, formatNumber(res.Value), value, string(res.Status), cellText(res.Reason)})
		}
	}
	for _, sc := range r.Scenarios {
		rows = append(rows, []string{"scenario", sc.Scenario, "", "", strconv.FormatUint(sc.Sessions, 10), "", "bytes=" + strconv.FormatUint(sc.Bytes, 10)})
	}
	for _, name := range r.metricOrder() {
		rows = append(rows, []string{"metric", name, "", "", formatNumber(r.Totals[name]), "", ""})
	}
	if err := w.WriteAll(rows); err != nil {
		return nil, fmt.Errorf("encode csv report of run %s: %w", run.ID, err)
	}
	return buf.Bytes(), nil
}

// responseRows returns the run rows that give the response time in
// milliseconds and the answered share, or say why there is none. The metric
// rows carry the same numbers in microseconds, as the catalog does.
func (r Report) responseRows() [][]string {
	rt := ResponseTimeOf(r.Totals)
	if rt == nil {
		return nil
	}
	var rows [][]string
	field := func(name, value string) { rows = append(rows, []string{"run", name, "", "", value, "", ""}) }
	if rt.State != "" {
		field("response_time", rt.State)
	}
	for i, ms := range rt.Millis {
		field("response_time_"+ResponsePercentiles[i]+"_ms", ms)
	}
	if rt.Answered != "" {
		field("answered", rt.Answered)
	}
	if rt.Partial && len(rt.Millis) > 0 {
		field("response_time_note", PartialNote)
	}
	return rows
}

// backendRows returns the run rows that name the backend that each agent ran,
// the XDP mode of each port, and whether the backend differs from the one that
// the inventory listed. They are empty while no agent reported a backend.
// Once one did, an agent that did not report is listed as unknown, and never
// as the kernel backend.
func (r Report) backendRows() [][]string {
	if len(r.Run.AgentRuns) == 0 {
		return nil
	}
	byAgent := map[string]runs.AgentRun{}
	for _, a := range r.Run.AgentRuns {
		byAgent[a.Agent] = a
	}
	var rows [][]string
	field := func(name, value string) { rows = append(rows, []string{"run", name, "", "", value, "", ""}) }
	for _, id := range r.Run.Agents {
		a, ok := byAgent[id]
		if !ok {
			field("backend."+id, "unknown")
			continue
		}
		if a.Version != "" {
			field("agent_version."+id, cellText(a.Version))
		}
		field("backend."+id, a.Backend)
		if a.SelectedBackend != "" {
			field("selected_backend."+id, a.SelectedBackend)
		}
		field("backend_mismatch."+id, strconv.FormatBool(a.Mismatch()))
		for _, p := range a.Ports {
			if p.XdpMode != "" {
				field("xdp_mode."+id+"."+p.Name, p.XdpMode)
			}
		}
	}
	return rows
}

// metricOrder returns the keys of the totals in catalog order, histogram
// statistics in the order of metrics.Stats, and other names sorted last.
func (r Report) metricOrder() []string {
	seen := map[string]bool{}
	var out []string
	add := func(name string) {
		if _, ok := r.Totals[name]; ok && !seen[name] {
			seen[name] = true
			out = append(out, name)
		}
	}
	if r.cat != nil {
		for _, m := range r.cat.Metrics() {
			if m.Kind != metrics.Histogram {
				add(m.Name)
				continue
			}
			for _, s := range metrics.Stats {
				add(m.Name + "." + s.Name)
			}
		}
	}
	for _, name := range slices.Sorted(maps.Keys(r.Totals)) {
		add(name)
	}
	return out
}

// summary fills the RunSummary schema from the totals, or returns nil when
// the totals hold none of its metrics.
func summary(t map[string]float64) *api.RunSummary {
	s := &api.RunSummary{}
	found := false
	count := func(metric string) *int {
		if v, ok := t[metric]; ok && v >= 0 && v <= math.MaxInt64 {
			found = true
			return ptr(int(v))
		}
		return nil
	}
	gauge := func(metric string) *float32 {
		if v, ok := t[metric]; ok && !math.IsNaN(v) && !math.IsInf(v, 0) {
			found = true
			return ptr(float32(v))
		}
		return nil
	}
	s.SessionsAttempted = count(runs.MetricSessionsAttempted)
	s.SessionsSucceeded = count(runs.MetricSessionsSucceeded)
	s.SessionsFailed = count(runs.MetricSessionsFailed)
	s.BytesTx = count(runs.MetricBytesTx)
	s.BytesRx = count(runs.MetricBytesRx)
	s.ConcurrentSessions = count("sessions.concurrent")
	s.ThroughputBps = gauge("throughput.bps")
	s.SessionsPerSecond = gauge("sessions.rate")
	s.TransactionsAttempted = count(runs.MetricTransactionsAttempted)
	s.TransactionsSucceeded = count(runs.MetricTransactionsSucceeded)
	s.ResponseTimeP50Us = gauge(runs.MetricResponseTime + ".p50")
	s.ResponseTimeP90Us = gauge(runs.MetricResponseTime + ".p90")
	s.ResponseTimeP99Us = gauge(runs.MetricResponseTime + ".p99")
	if !found {
		return nil
	}
	return s
}

// cellText guards a text cell against formula injection in spreadsheets. A
// value that starts with =, +, -, @, a tab, or a carriage return gets a
// leading apostrophe, which spreadsheets show as text. Numbers stay as they
// are, because they come from the report and not from a client.
func cellText(s string) string {
	if s != "" && strings.ContainsRune("=+-@\t\r", rune(s[0])) {
		return "'" + s
	}
	return s
}

func formatTime(t time.Time) string {
	if t.IsZero() {
		return ""
	}
	return t.UTC().Format(time.RFC3339Nano)
}

func ptr[T any](v T) *T { return &v }
