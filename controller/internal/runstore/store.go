// SPDX-License-Identifier: GPL-3.0-only

// Package runstore keeps finished runs on disk, in a SQLite file of its own
// below the data directory, so that they outlive the controller process. Each
// run is one row with its record, its metrics, and its realism report. Store
// is the runs.History of the orchestrator, the report.RealismStore of the
// report API, and the metrics.Loader of the aggregator.
package runstore

import (
	"bytes"
	"compress/gzip"
	"context"
	"database/sql"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"log/slog"
	"maps"
	"math"
	"slices"
	"strings"
	"sync"
	"time"

	_ "modernc.org/sqlite" // the SQLite driver

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/metrics"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// schemaVersion is the user_version of the table layout.
const schemaVersion = 1

// DefaultRewriteDelay is how long the store waits after a snapshot of an ended
// run before it writes the metrics of the run again.
const DefaultRewriteDelay = time.Second

// Metrics is the source of the metrics of a run. *metrics.Aggregator
// satisfies it.
type Metrics interface {
	Export(runID string, w io.Writer) error
	Forget(runID string)
}

var (
	_ runs.History        = (*Store)(nil)
	_ report.RealismStore = (*Store)(nil)
	_ Metrics             = (*metrics.Aggregator)(nil)
)

// Store is the run store on a SQLite file. It is safe for concurrent use.
type Store struct {
	db    *sql.DB
	log   *slog.Logger
	delay time.Duration

	mu      sync.Mutex
	source  Metrics
	ended   map[string]bool // runs whose final record was saved
	stored  map[string]bool // runs with metrics on disk
	dirty   map[string]bool // runs whose metrics changed after the end
	timer   *time.Timer
	closed  bool
	unsaved map[string]realism // realism reports that could not be written
	// unsavedCaptures holds the captures that could not be written.
	unsavedCaptures map[string][]api.Capture
	// flushing serializes the writes of metrics, and Close.
	flushing sync.Mutex
}

// Open opens or creates the run store at path. A file that is no database, or
// one that a newer controller wrote, is an error. The caller closes the store.
func Open(ctx context.Context, path string, log *slog.Logger) (*Store, error) {
	if path == "" || strings.ContainsAny(path, "?#") {
		return nil, fmt.Errorf("open run store %q: path is empty or contains ? or #", path)
	}
	if log == nil {
		log = slog.New(slog.DiscardHandler)
	}
	db, err := sql.Open("sqlite", "file:"+path+"?_pragma=busy_timeout(5000)&_pragma=journal_mode(WAL)&_pragma=synchronous(NORMAL)")
	if err != nil {
		return nil, fmt.Errorf("open run store %s: %w", path, err)
	}
	db.SetMaxOpenConns(1)
	s := &Store{
		db: db, log: log, delay: DefaultRewriteDelay,
		ended: map[string]bool{}, stored: map[string]bool{}, dirty: map[string]bool{}, unsaved: map[string]realism{},
		unsavedCaptures: map[string][]api.Capture{},
	}
	if err := s.migrate(ctx); err != nil {
		_ = db.Close()
		return nil, fmt.Errorf("open run store %s: %w", path, err)
	}
	return s, nil
}

// migrate creates the table in an empty file, and adds the captures column to
// a file that lacks it. The version stays 1, because a controller of 1.1
// refuses a file of a higher one and can use the table with the new column.
func (s *Store) migrate(ctx context.Context) error {
	tx, err := s.db.BeginTx(ctx, nil)
	if err != nil {
		return fmt.Errorf("begin migration: %w", err)
	}
	defer func() { _ = tx.Rollback() }()
	var version int
	if err := tx.QueryRowContext(ctx, `PRAGMA user_version`).Scan(&version); err != nil {
		return fmt.Errorf("read schema version: %w", err)
	}
	switch {
	case version > schemaVersion:
		return fmt.Errorf("schema version %d is newer than %d", version, schemaVersion)
	}
	var create []string
	if version < schemaVersion {
		create = []string{
			// AUTOINCREMENT remembers the highest seq that was ever stored.
			`CREATE TABLE runs (
			seq     INTEGER PRIMARY KEY AUTOINCREMENT,
			id      TEXT NOT NULL UNIQUE,
			record  BLOB NOT NULL,
			metrics BLOB,
			realism BLOB
		) STRICT`,
			// PRAGMA takes no bound parameters, and the value is a constant.
			fmt.Sprintf(`PRAGMA user_version = %d`, schemaVersion),
		}
	}
	for _, stmt := range create {
		if _, err := tx.ExecContext(ctx, stmt); err != nil {
			return fmt.Errorf("create run table: %w", err)
		}
	}
	var captures int
	if err := tx.QueryRowContext(ctx, `SELECT count(*) FROM pragma_table_info('runs') WHERE name = 'captures'`).Scan(&captures); err != nil {
		return fmt.Errorf("read run table: %w", err)
	}
	if captures == 0 {
		if _, err := tx.ExecContext(ctx, `ALTER TABLE runs ADD COLUMN captures BLOB`); err != nil {
			return fmt.Errorf("add captures to the run table: %w", err)
		}
	}
	if err := tx.Commit(); err != nil {
		return fmt.Errorf("commit migration: %w", err)
	}
	return nil
}

// SetMetrics makes m the source of the metrics that are saved with a run.
func (s *Store) SetMetrics(m Metrics) {
	s.mu.Lock()
	defer s.mu.Unlock()
	s.source = m
}

// Load implements runs.History.
func (s *Store) Load() ([]runs.Stored, uint64, error) {
	ctx := context.Background()
	rows, err := s.db.QueryContext(ctx, `SELECT seq, id, record, metrics IS NOT NULL FROM runs ORDER BY seq`)
	if err != nil {
		return nil, 0, fmt.Errorf("read run store: %w", err)
	}
	defer func() { _ = rows.Close() }()
	var out []runs.Stored
	s.mu.Lock()
	defer s.mu.Unlock()
	for rows.Next() {
		var st runs.Stored
		var id string
		var record []byte
		var hasMetrics bool
		if err := rows.Scan(&st.Seq, &id, &record, &hasMetrics); err != nil {
			return nil, 0, fmt.Errorf("read run store: %w", err)
		}
		if err := json.Unmarshal(record, &st.Run); err != nil {
			return nil, 0, fmt.Errorf("read run store: run %s: %w", id, err)
		}
		if st.Run.ID != id {
			return nil, 0, fmt.Errorf("read run store: run %s holds the record of %q", id, st.Run.ID)
		}
		s.ended[id] = runs.Final(st.Run.State)
		s.stored[id] = hasMetrics
		out = append(out, st)
	}
	if err := rows.Err(); err != nil {
		return nil, 0, fmt.Errorf("read run store: %w", err)
	}
	if err := rows.Close(); err != nil {
		return nil, 0, fmt.Errorf("read run store: %w", err)
	}
	var last uint64
	err = s.db.QueryRowContext(ctx, `SELECT seq FROM sqlite_sequence WHERE name = 'runs'`).Scan(&last)
	if err != nil && !errors.Is(err, sql.ErrNoRows) {
		return nil, 0, fmt.Errorf("read run store: %w", err)
	}
	return out, last, nil
}

// Save implements runs.History. The record of an ended run is written together
// with its metrics.
func (s *Store) Save(st runs.Stored) error {
	id := st.Run.ID
	record, err := json.Marshal(finite(st.Run))
	if err != nil {
		return fmt.Errorf("encode run %s: %w", id, err)
	}
	var blob []byte
	var metricsErr error
	if runs.Final(st.Run.State) {
		// Marked before the export, so a snapshot during the export leads to
		// another write.
		s.mu.Lock()
		s.ended[id] = true
		s.mu.Unlock()
		// No rewrite may overtake this write with an older export.
		s.flushing.Lock()
		defer s.flushing.Unlock()
		blob, metricsErr = s.export(id)
	}
	write := func(blob []byte) error {
		_, err := s.db.ExecContext(context.Background(),
			`INSERT INTO runs (seq, id, record, metrics) VALUES (?, ?, ?, ?)
			 ON CONFLICT (id) DO UPDATE SET record = excluded.record, metrics = COALESCE(excluded.metrics, metrics)`,
			st.Seq, id, record, blob)
		return err
	}
	// Metrics that cannot be written do not cost the record.
	if err = write(blob); err != nil && blob != nil {
		blob, metricsErr = nil, err
		err = write(nil)
	}
	if err != nil {
		return fmt.Errorf("write run %s: %w", id, errors.Join(err, metricsErr))
	}
	if blob != nil {
		s.mu.Lock()
		s.stored[id] = true
		s.mu.Unlock()
	}
	if metricsErr != nil {
		return fmt.Errorf("write metrics of run %s: %w", id, metricsErr)
	}
	return nil
}

// export returns the compressed metrics of a run, or nil when it has none.
func (s *Store) export(id string) ([]byte, error) {
	s.mu.Lock()
	source := s.source
	s.mu.Unlock()
	if source == nil {
		return nil, nil
	}
	var buf bytes.Buffer
	zw, err := gzip.NewWriterLevel(&buf, gzip.BestSpeed)
	if err != nil {
		return nil, err
	}
	err = source.Export(id, zw)
	if errors.Is(err, metrics.ErrRunUnknown) {
		return nil, nil
	}
	if err := errors.Join(err, zw.Close()); err != nil {
		return nil, err
	}
	return buf.Bytes(), nil
}

// finite drops the values that JSON cannot hold, which only a gauge of a
// broken agent can bring. st is a copy of the run.
func finite(r runs.Run) runs.Run {
	bad := func(v float64) bool { return math.IsNaN(v) || math.IsInf(v, 0) }
	r.Totals = maps.Clone(r.Totals)
	maps.DeleteFunc(r.Totals, func(_ string, v float64) bool { return bad(v) })
	r.Series = slices.DeleteFunc(slices.Clone(r.Series), func(s runs.Series) bool { return bad(s.Value) })
	if r.Verdict != nil {
		v := *r.Verdict
		v.Criteria = slices.Clone(v.Criteria)
		for i := range v.Criteria {
			if bad(v.Criteria[i].Observed) {
				v.Criteria[i].Observed = 0
			}
		}
		r.Verdict = &v
	}
	return r
}

// Delete implements runs.History.
func (s *Store) Delete(ids []string) error {
	var errs []error
	for _, id := range ids {
		if _, err := s.db.ExecContext(context.Background(), `DELETE FROM runs WHERE id = ?`, id); err != nil {
			errs = append(errs, fmt.Errorf("delete run %s: %w", id, err))
		}
		s.mu.Lock()
		source := s.source
		delete(s.ended, id)
		delete(s.stored, id)
		delete(s.dirty, id)
		delete(s.unsaved, id)
		delete(s.unsavedCaptures, id)
		s.mu.Unlock()
		if source != nil {
			source.Forget(id)
		}
	}
	return errors.Join(errs...)
}

// Metrics opens the stored metrics of a run, as a metrics.Loader.
func (s *Store) Metrics(runID string) (io.ReadCloser, error) {
	s.mu.Lock()
	has := s.stored[runID]
	s.mu.Unlock()
	if !has {
		return nil, nil
	}
	var blob []byte
	err := s.db.QueryRowContext(context.Background(), `SELECT metrics FROM runs WHERE id = ?`, runID).Scan(&blob)
	if errors.Is(err, sql.ErrNoRows) {
		return nil, nil
	}
	if err != nil {
		return nil, fmt.Errorf("read metrics of run %s: %w", runID, err)
	}
	zr, err := gzip.NewReader(bytes.NewReader(blob))
	if err != nil {
		return nil, fmt.Errorf("read metrics of run %s: %w", runID, err)
	}
	return zr, nil
}

// Observe takes one event of the agent manager. A snapshot of an ended run,
// which the aggregator takes too, has its metrics written again after a delay.
// It returns quickly, as agents.Config.Observer requires.
func (s *Store) Observe(ev agents.Event) {
	if ev.Kind != agents.EventSnapshot || ev.Snapshot == nil {
		return
	}
	id := metrics.RunOfPlan(ev.AgentID, ev.Snapshot.GetPlanId())
	s.mu.Lock()
	defer s.mu.Unlock()
	if !s.ended[id] || s.closed {
		return
	}
	s.dirty[id] = true
	if s.timer == nil {
		s.timer = time.AfterFunc(s.delay, s.flush)
	}
}

// flush writes the metrics of the dirty runs.
func (s *Store) flush() {
	s.flushing.Lock()
	defer s.flushing.Unlock()
	s.mu.Lock()
	ids := slices.Sorted(maps.Keys(s.dirty))
	clear(s.dirty)
	s.timer = nil
	s.mu.Unlock()
	for _, id := range ids {
		blob, err := s.export(id)
		if err == nil && blob != nil {
			_, err = s.db.ExecContext(context.Background(), `UPDATE runs SET metrics = ? WHERE id = ?`, blob, id)
		}
		if err != nil {
			s.log.Error("run metrics not saved", "run_id", id, "error", err)
			continue
		}
		if blob != nil {
			s.mu.Lock()
			s.stored[id] = true
			s.mu.Unlock()
		}
	}
}

// Close writes what is still to be written and closes the database.
func (s *Store) Close() error {
	s.mu.Lock()
	closed := s.closed
	s.closed = true
	if s.timer != nil {
		s.timer.Stop()
	}
	s.mu.Unlock()
	if closed {
		return nil
	}
	s.flush()
	if err := s.db.Close(); err != nil {
		return fmt.Errorf("close run store: %w", err)
	}
	return nil
}

// realism is the stored form of a realism report.
type realism struct {
	Document []byte              `json:"document"`
	Results  []api.RealismResult `json:"results"`
}

// Replace implements report.RealismStore. A report that cannot be written is
// logged and held in memory until the process ends.
func (s *Store) Replace(runID string, doc []byte, results []api.RealismResult) bool {
	_, replaced := s.realism(runID)
	rec := realism{Document: slices.Clone(doc), Results: slices.Clone(results)}
	err := s.writeRealism(runID, rec)
	s.mu.Lock()
	defer s.mu.Unlock()
	if err != nil {
		s.log.Error("realism report not saved", "run_id", runID, "error", err)
		s.unsaved[runID] = rec
	} else {
		delete(s.unsaved, runID)
	}
	return replaced
}

func (s *Store) writeRealism(runID string, rec realism) error {
	data, err := json.Marshal(rec)
	if err != nil {
		return err
	}
	res, err := s.db.ExecContext(context.Background(), `UPDATE runs SET realism = ? WHERE id = ?`, data, runID)
	if err != nil {
		return err
	}
	if n, err := res.RowsAffected(); err != nil || n == 0 {
		return errors.Join(err, errors.New("the run is not in the run store"))
	}
	return nil
}

// Results implements report.RealismStore.
func (s *Store) Results(runID string) []api.RealismResult {
	rec, _ := s.realism(runID)
	return slices.Clone(rec.Results)
}

// realism returns the report of a run and whether it holds one.
func (s *Store) realism(runID string) (realism, bool) {
	s.mu.Lock()
	rec, ok := s.unsaved[runID]
	s.mu.Unlock()
	if ok {
		return rec, true
	}
	var data []byte
	err := s.db.QueryRowContext(context.Background(), `SELECT realism FROM runs WHERE id = ?`, runID).Scan(&data)
	if err == nil && data != nil {
		err = json.Unmarshal(data, &rec)
		ok = err == nil
	}
	if err != nil && !errors.Is(err, sql.ErrNoRows) {
		s.log.Warn("stored realism report cannot be read", "run_id", runID, "error", err)
	}
	return rec, ok
}

// SetCaptures implements captures.Records. Captures that cannot be written are
// logged and held in memory until the process ends.
func (s *Store) SetCaptures(runID string, cs []api.Capture) {
	err := s.writeCaptures(runID, cs)
	s.mu.Lock()
	defer s.mu.Unlock()
	if err != nil {
		s.log.Error("captures not saved", "run_id", runID, "error", err)
		s.unsavedCaptures[runID] = slices.Clone(cs)
	} else {
		delete(s.unsavedCaptures, runID)
	}
}

func (s *Store) writeCaptures(runID string, cs []api.Capture) error {
	data, err := json.Marshal(cs)
	if err != nil {
		return err
	}
	res, err := s.db.ExecContext(context.Background(), `UPDATE runs SET captures = ? WHERE id = ?`, data, runID)
	if err != nil {
		return err
	}
	if n, err := res.RowsAffected(); err != nil || n == 0 {
		return errors.Join(err, errors.New("the run is not in the run store"))
	}
	return nil
}

// Captures implements captures.Records.
func (s *Store) Captures(runID string) []api.Capture {
	s.mu.Lock()
	cs, ok := s.unsavedCaptures[runID]
	s.mu.Unlock()
	if ok {
		return slices.Clone(cs)
	}
	var data []byte
	err := s.db.QueryRowContext(context.Background(), `SELECT captures FROM runs WHERE id = ?`, runID).Scan(&data)
	if err == nil && data != nil {
		err = json.Unmarshal(data, &cs)
	}
	if err != nil && !errors.Is(err, sql.ErrNoRows) {
		s.log.Warn("stored captures cannot be read", "run_id", runID, "error", err)
		return nil
	}
	return cs
}
