// SPDX-License-Identifier: GPL-3.0-only

package metrics

import (
	"encoding/gob"
	"errors"
	"fmt"
	"io"
	"slices"
	"time"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
)

// Loader opens the metrics that Export wrote for a run. It returns a nil
// reader and no error when it holds none.
type Loader func(runID string) (io.ReadCloser, error)

// SetLoader makes the aggregator read the metrics of a run that it does not
// hold through load. A run that was read takes no more snapshots.
func (a *Aggregator) SetLoader(load Loader) {
	a.mu.Lock()
	defer a.mu.Unlock()
	a.load = load
}

// The stored form of the metrics of a run is one storedRun followed by Points
// values of storedPoint, in gob. The points come one at a time, so the
// encoder never holds a long run a second time.
type storedRun struct {
	Updated time.Time
	Dropped int
	Series  []storedSeries
	Points  int
	// Measured holds the series without the warm up. It is nil for a run
	// that left nothing out, and in a file of an older controller.
	Measured []storedSeries
}

type storedSeries struct {
	Metric  string
	Labels  []Label
	Count   uint64
	Gauge   float64
	N       int
	Total   uint64
	Indexes []uint64
	Counts  []uint64
	// Mean, HasMean, and Derived are zero in a file of an older controller.
	Mean             float64
	HasMean, Derived bool
}

type storedPoint struct {
	TS    time.Time
	Views []storedView
}

type storedView struct {
	View    string
	Side    string
	Keys    []string
	Samples []map[string]float64
}

// store converts series to their stored form, and gives nil for none.
func store(series []*Series) []storedSeries {
	var out []storedSeries
	for _, s := range series {
		x := storedSeries{Metric: s.Metric.Name, Labels: s.Labels, Count: s.Count, Gauge: s.Gauge, N: s.n, Total: s.Hist.total, Mean: s.Mean, HasMean: s.hasMean, Derived: s.derived}
		for _, b := range s.Hist.buckets {
			x.Indexes, x.Counts = append(x.Indexes, b.index), append(x.Counts, b.count)
		}
		out = append(out, x)
	}
	return out
}

// restore reads stored series. A series of a metric that the catalog no
// longer has is left out.
func (a *Aggregator) restore(stored []storedSeries) ([]*Series, error) {
	out := []*Series{}
	for _, x := range stored {
		m := a.cfg.Catalog.Lookup(x.Metric)
		if m == nil {
			continue
		}
		if len(x.Indexes) != len(x.Counts) {
			return nil, errors.New("histogram indexes and counts differ in length")
		}
		s := &Series{Metric: m, Labels: x.Labels, Count: x.Count, Gauge: x.Gauge, n: x.N, key: seriesKey(x.Metric, x.Labels),
			Mean: x.Mean, hasMean: x.HasMean, derived: x.Derived}
		s.Hist.total = x.Total
		for i := range x.Indexes {
			s.Hist.buckets = append(s.Hist.buckets, bucket{index: x.Indexes[i], count: x.Counts[i]})
		}
		out = append(out, s)
	}
	return out, nil
}

// Export writes everything that the queries of a run answer from: the merged
// series, the measured ones when they differ, and the views of every second. It returns ErrRunUnknown for a run
// that the aggregator holds no metrics of.
func (a *Aggregator) Export(runID string, w io.Writer) error {
	a.mu.Lock()
	r := a.runs[runID]
	if r == nil {
		a.mu.Unlock()
		return fmt.Errorf("export metrics of run %s: %w", runID, ErrRunUnknown)
	}
	a.finalize(r)
	merged := a.mergedLocked(r)
	var measured []*Series
	if r.marked {
		measured = a.measuredLocked(r)
	}
	// A finalized point never changes its map, so a copy of the slice is
	// enough to encode outside the lock.
	points := slices.Clone(r.points)
	head := storedRun{Updated: r.updated, Dropped: r.dropped, Points: len(points)}
	a.mu.Unlock()

	head.Series, head.Measured = store(merged), store(measured)
	enc := gob.NewEncoder(w)
	if err := enc.Encode(head); err != nil {
		return fmt.Errorf("export metrics of run %s: %w", runID, err)
	}
	for _, p := range points {
		sp := storedPoint{TS: p.ts}
		for _, v := range Views {
			for _, side := range []string{SideClient, SideServer} {
				samples := p.views[sideView{v, side}]
				if len(samples) == 0 {
					continue
				}
				sv := storedView{View: string(v), Side: side}
				for _, s := range samples {
					sv.Keys, sv.Samples = append(sv.Keys, s.Key), append(sv.Samples, s.Values)
				}
				sp.Views = append(sp.Views, sv)
			}
		}
		if err := enc.Encode(sp); err != nil {
			return fmt.Errorf("export metrics of run %s: %w", runID, err)
		}
	}
	return nil
}

// decode reads what Export wrote.
func (a *Aggregator) decode(runID string, rd io.Reader) (*runMetrics, error) {
	dec := gob.NewDecoder(rd)
	var head storedRun
	if err := dec.Decode(&head); err != nil {
		return nil, err
	}
	r := &runMetrics{id: runID, restored: true, updated: head.Updated, dropped: head.Dropped}
	var err error
	if r.merged, err = a.restore(head.Series); err != nil {
		return nil, err
	}
	if head.Measured != nil {
		r.marked = true
		if r.measured, err = a.restore(head.Measured); err != nil {
			return nil, err
		}
	}
	for range head.Points {
		var sp storedPoint
		if err := dec.Decode(&sp); err != nil {
			return nil, err
		}
		p := point{ts: sp.TS.UTC(), views: map[sideView][]Sample{}}
		for _, sv := range sp.Views {
			if len(sv.Keys) != len(sv.Samples) {
				return nil, errors.New("sample keys and values differ in length")
			}
			view := api.MetricView(sv.View)
			for i, values := range sv.Samples {
				if values == nil {
					values = map[string]float64{}
				}
				k := sideView{view, sv.Side}
				p.views[k] = append(p.views[k], Sample{Ts: p.ts, View: view, Key: sv.Keys[i], Values: values})
			}
		}
		r.points = append(r.points, p)
	}
	return r, nil
}

// find returns the metrics of a run, reading them through the loader when the
// aggregator does not hold them, and nil when there are none. A stored run
// that cannot be read is logged and counts as none.
func (a *Aggregator) find(runID string) *runMetrics {
	a.mu.Lock()
	r, load := a.runs[runID], a.load
	a.mu.Unlock()
	if r != nil || load == nil {
		return r
	}
	rd, err := load(runID)
	if err == nil && rd == nil {
		return nil
	}
	if err == nil {
		r, err = a.decode(runID, rd)
		err = errors.Join(err, rd.Close())
	}
	if err != nil {
		a.log.Warn("stored run metrics cannot be read", "run_id", runID, "error", err)
		return nil
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	if cur := a.runs[runID]; cur != nil {
		return cur
	}
	a.runs[runID] = r
	a.evict(r)
	return r
}
