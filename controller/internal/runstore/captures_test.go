// SPDX-License-Identifier: GPL-3.0-only

package runstore_test

import (
	"context"
	"database/sql"
	"path/filepath"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
	"github.com/alrawi/FixingPointSystem/controller/internal/runstore"
)

func open(t *testing.T, path string) *runstore.Store {
	t.Helper()
	s, err := runstore.Open(context.Background(), path, nil)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = s.Close() })
	return s
}

// The captures of a run outlive the process, and a later save of the run keeps
// them (issue #1023).
func TestCapturesAreKept(t *testing.T) {
	path := filepath.Join(t.TempDir(), "runs.db")
	s := open(t, path)
	st := runs.Stored{Seq: 1, Run: runs.Run{ID: "run-1", State: runs.Running}}
	if err := s.Save(st); err != nil {
		t.Fatal(err)
	}
	s.SetCaptures("run-1", []api.Capture{{Id: "cap-1", Port: "p", State: api.CaptureStateCompleted}})
	st.Run.State = runs.Completed
	if err := s.Save(st); err != nil {
		t.Fatal(err)
	}
	if err := s.Close(); err != nil {
		t.Fatal(err)
	}
	s = open(t, path)
	if got := s.Captures("run-1"); len(got) != 1 || got[0].Id != "cap-1" {
		t.Fatalf("captures %+v", got)
	}
	if err := s.Delete([]string{"run-1"}); err != nil || s.Captures("run-1") != nil {
		t.Fatalf("after delete: %v %+v", err, s.Captures("run-1"))
	}
	// A run that the file does not hold keeps its captures until the process ends.
	s.SetCaptures("run-2", []api.Capture{{Id: "cap-2"}})
	if got := s.Captures("run-2"); len(got) != 1 {
		t.Fatalf("unsaved captures %+v", got)
	}
}

// A file that 1.1 wrote opens, holds no captures, takes new ones, and keeps the
// version that 1.1 accepts.
func TestAStoreOf11Opens(t *testing.T) {
	path := filepath.Join(t.TempDir(), "runs.db")
	db, err := sql.Open("sqlite", path)
	if err != nil {
		t.Fatal(err)
	}
	for _, q := range []string{
		`CREATE TABLE runs (seq INTEGER PRIMARY KEY AUTOINCREMENT, id TEXT NOT NULL UNIQUE, record BLOB NOT NULL, metrics BLOB, realism BLOB) STRICT`,
		`PRAGMA user_version = 1`,
		`INSERT INTO runs (seq, id, record) VALUES (1, 'run-old', CAST('{"ID":"run-old"}' AS BLOB))`,
	} {
		if _, err := db.Exec(q); err != nil {
			t.Fatal(err)
		}
	}
	s := open(t, path)
	if got := s.Captures("run-old"); got != nil {
		t.Fatalf("an old run has captures %+v", got)
	}
	s.SetCaptures("run-old", []api.Capture{{Id: "cap-1"}})
	var version, n int
	if err := db.QueryRow(`PRAGMA user_version`).Scan(&version); err != nil {
		t.Fatal(err)
	}
	if err := db.QueryRow(`SELECT count(*) FROM runs WHERE captures IS NOT NULL`).Scan(&n); err != nil {
		t.Fatal(err)
	}
	if version != 1 || n != 1 {
		t.Fatalf("user_version %d, %d rows with captures, want 1 and 1", version, n)
	}
	// The statement by which 1.1 writes a run still works.
	if _, err := db.Exec(`INSERT INTO runs (seq, id, record, metrics) VALUES (2, 'run-x', x'7b7d', NULL)`); err != nil {
		t.Fatal(err)
	}
	if err := db.Close(); err != nil {
		t.Fatal(err)
	}
}
