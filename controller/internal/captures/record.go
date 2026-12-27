// SPDX-License-Identifier: GPL-3.0-only

package captures

import (
	"context"
	"slices"
	"sync"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
)

// Records keeps what the captures of each run were, for the report of the run.
// *runstore.Store satisfies it, and keeps them over a restart.
type Records interface {
	SetCaptures(runID string, cs []api.Capture)
	Captures(runID string) []api.Capture
}

// MemoryRecords keeps the records until the process ends.
type MemoryRecords struct {
	mu   sync.Mutex
	runs map[string][]api.Capture
}

// NewMemoryRecords returns empty records.
func NewMemoryRecords() *MemoryRecords { return &MemoryRecords{runs: map[string][]api.Capture{}} }

// SetCaptures implements Records.
func (m *MemoryRecords) SetCaptures(runID string, cs []api.Capture) {
	m.mu.Lock()
	defer m.mu.Unlock()
	m.runs[runID] = slices.Clone(cs)
}

// Captures implements Records.
func (m *MemoryRecords) Captures(runID string) []api.Capture {
	m.mu.Lock()
	defer m.mu.Unlock()
	return slices.Clone(m.runs[runID])
}

// record writes the state of c into the records of its run. The other captures
// of the run stay, also one that the retention sweep has deleted since.
func (s *Service) record(c *capture) {
	s.recording.Lock()
	defer s.recording.Unlock()
	v := ToAPI(c.view())
	cs := s.cfg.Records.Captures(c.runID)
	if i := slices.IndexFunc(cs, func(x api.Capture) bool { return x.Id == c.id }); i >= 0 {
		cs[i] = v
	} else {
		cs = append(cs, v)
	}
	s.cfg.Records.SetCaptures(c.runID, cs)
}

// Recorded returns the captures that are on record for run runID, or nil. A
// capture that the record calls running and that this process does not hold is
// of an earlier process, so its end is unknown.
func (s *Service) Recorded(runID string) []api.Capture {
	cs := s.cfg.Records.Captures(runID)
	for i := range cs {
		if cs[i].State != api.CaptureStateRunning || s.find(runID, cs[i].Id) != nil {
			continue
		}
		cs[i].State = api.CaptureStateFailed
		if cs[i].Files == nil {
			continue
		}
		files := slices.Clone(*cs[i].Files)
		for j := range files {
			if files[j].Note != nil && *files[j].Note == noteRunning {
				lost := noteLost
				files[j].Note = &lost
			}
		}
		cs[i].Files = &files
	}
	return cs
}

// settle ends a capture that still runs, because its run ends. The agents are
// still held by the run here, so no other run has made them forget it.
func (s *Service) settle(c *capture) {
	if c.view().State != api.CaptureStateRunning {
		// A download of the ended capture may hold work for long, and the end
		// of the run must not wait for it.
		return
	}
	c.work.Lock()
	defer c.work.Unlock()
	if c.view().State == api.CaptureStateRunning {
		s.stopAll(context.Background(), c, true)
	}
}
