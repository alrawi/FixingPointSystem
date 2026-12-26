// SPDX-License-Identifier: GPL-3.0-only

package metrics

import "time"

// The agents send no rates. The controller derives sessions.rate and
// throughput.bps from the cumulative counters of each source, on the clock of
// the agent, so that the delay of the network and a difference between two
// clocks do not change them. A sample holds the rate of the last interval, and
// the run holds the load mean: what the counter gained up to the newest
// snapshot inside a load phase, divided by the time since the first snapshot.
// A scenario that appears after the first snapshot of its source starts its own
// mean at its first reading.
//
// An agent reads the counters of its workers exactly in the final snapshot and
// a little late in every other one, so the final one gives no sample and stays
// out of the mean: its interval would hold more than its time. It counts only
// when the run has no other second reading inside the load.
const (
	metricAttempted  = "sessions.attempted"
	metricBytesTx    = "bytes.tx"
	metricBytesRx    = "bytes.rx"
	metricRate       = "sessions.rate"
	metricThroughput = "throughput.bps"
)

// reading is a counter value at an agent time.
type reading struct {
	count uint64
	at    time.Time
}

// track follows the counter behind one rate series of a source.
type track struct {
	first, prev, load reading
	rate              float64
	sampled, loaded   bool
}

// derive updates the rate series of the source after a snapshot at the agent
// time at. inLoad is true when the snapshot names a load phase, and final when
// it is the last one of the run. A rate series appears with the second
// snapshot that is not the final one, because one reading gives no rate.
func (src *source) derive(c *Catalog, at time.Time, inLoad, final bool, put func(*Series)) {
	rate, throughput := c.Lookup(metricRate), c.Lookup(metricThroughput)
	type input struct {
		metric *Metric
		labels []Label
		count  uint64
		scale  float64
	}
	inputs := map[string]*input{}
	collect := func(out *Metric, s *Series, scale float64) {
		if out == nil {
			return
		}
		key := seriesKey(out.Name, s.Labels)
		if in := inputs[key]; in != nil {
			in.count = satAdd(in.count, s.Count)
			return
		}
		inputs[key] = &input{metric: out, labels: s.Labels, count: s.Count, scale: scale}
	}
	for _, s := range src.series {
		switch s.Metric.Name {
		case metricAttempted:
			collect(rate, s, 1)
		case metricBytesTx, metricBytesRx:
			collect(throughput, s, 8)
		}
	}
	for key, in := range inputs {
		now := reading{count: in.count, at: at}
		t := src.tracks[key]
		if t == nil {
			if src.tracks == nil {
				src.tracks = map[string]*track{}
			}
			src.tracks[key] = &track{first: now, prev: now}
			continue
		}
		dt := at.Sub(t.prev.at).Seconds()
		grew := now.count >= t.prev.count
		if dt > 0 && grew && !final {
			t.rate, t.sampled = in.scale*float64(now.count-t.prev.count)/dt, true
		}
		if inLoad && dt > 0 && grew && now.count >= t.first.count && (!final || !t.loaded) {
			t.load, t.loaded = now, true
		}
		t.prev = now
		s := &Series{Metric: in.metric, Labels: in.labels, Gauge: t.rate, n: 1, derived: true, key: key}
		if d := t.load.at.Sub(t.first.at).Seconds(); t.loaded && d > 0 {
			s.Mean, s.hasMean = in.scale*float64(t.load.count-t.first.count)/d, true
		}
		if !t.sampled {
			// The final snapshot was the second reading, so the mean is
			// all that the run has.
			if !s.hasMean {
				continue
			}
			s.Gauge = s.Mean
		}
		put(s)
	}
}
