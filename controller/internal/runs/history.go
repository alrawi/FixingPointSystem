// SPDX-License-Identifier: GPL-3.0-only

package runs

import (
	"cmp"
	"context"
	"fmt"
	"slices"
	"time"
)

// ReasonControllerStopped is the reason of a run that New finds open in the
// history, because the process before it ended without ending the run, as
// after a crash. A run that Close aborts is not open.
const ReasonControllerStopped = "the controller stopped before the run ended"

// History keeps the runs beyond the life of the process. The orchestrator
// saves a run when it creates it, when every agent of it started, and when it
// ends, one call at a time for one run. It is safe for concurrent use.
type History interface {
	// Load returns every stored run and the highest sequence that was ever
	// stored, so that new runs sort after old ones.
	Load() ([]Stored, uint64, error)
	// Save stores the run or replaces what was stored of it.
	Save(s Stored) error
	// Delete removes runs.
	Delete(ids []string) error
}

// Stored is one run as a History keeps it.
type Stored struct {
	// Seq is the creation sequence that List orders and pages by.
	Seq uint64
	Run Run
}

// load takes the runs of the history. A run that is not final was open when
// the process before this one stopped, so it ends as failed. It holds no
// agent, because reservations do not outlive a process. New calls load before
// the orchestrator is shared.
func (o *Orchestrator) load() error {
	stored, last, err := o.cfg.History.Load()
	if err != nil {
		return fmt.Errorf("load runs: %w", err)
	}
	o.lastSeq = last
	for _, s := range stored {
		open := !Final(s.Run.State)
		if open {
			// The time of the stop is unknown, so EndedAt stays unset.
			s.Run.State, s.Run.Reason = Failed, ReasonControllerStopped
		}
		done := make(chan struct{})
		close(done)
		ctx, cancel := context.WithCancel(o.ctx)
		cancel()
		o.runs[s.Run.ID] = &run{Run: s.Run, seq: s.Seq, saved: true, force: ctx, forceCancel: cancel, done: done}
		o.lastSeq = max(o.lastSeq, s.Seq)
		if open {
			o.log.Warn("run was open when the controller stopped", "run_id", s.Run.ID)
			o.save(o.runs[s.Run.ID])
		}
	}
	o.prune()
	return nil
}

// save writes r to the history. A failed write is logged and changes nothing
// else. The caller holds no lock.
func (o *Orchestrator) save(r *run) {
	if o.cfg.History == nil {
		return
	}
	o.mu.Lock()
	s := Stored{Seq: r.seq, Run: r.copy()}
	o.mu.Unlock()
	if err := o.cfg.History.Save(s); err != nil {
		o.log.Error("run not saved", "run_id", s.Run.ID, "state", s.Run.State, "error", err)
	}
	if Final(s.Run.State) {
		o.mu.Lock()
		r.saved = true
		o.mu.Unlock()
	}
}

// prune drops the finished runs beyond Config.KeptRuns, the one that ended
// first before the others, from memory and from the history.
func (o *Orchestrator) prune() {
	if o.cfg.History == nil || o.cfg.KeptRuns <= 0 {
		return
	}
	o.mu.Lock()
	var done []*run
	for _, r := range o.runs {
		if r.saved {
			done = append(done, r)
		}
	}
	var ids []string
	if n := len(done) - o.cfg.KeptRuns; n > 0 {
		// A run that was open at a stop has no end time.
		end := func(r *run) time.Time {
			if r.EndedAt.IsZero() {
				return r.CreatedAt
			}
			return r.EndedAt
		}
		slices.SortFunc(done, func(a, b *run) int {
			return cmp.Or(end(a).Compare(end(b)), cmp.Compare(a.seq, b.seq))
		})
		for _, r := range done[:n] {
			delete(o.runs, r.ID)
			ids = append(ids, r.ID)
		}
	}
	o.mu.Unlock()
	if len(ids) == 0 {
		return
	}
	o.log.Info("old runs deleted", "count", len(ids), "kept_runs", o.cfg.KeptRuns)
	if err := o.cfg.History.Delete(ids); err != nil {
		o.log.Error("old runs not deleted", "error", err)
	}
}
