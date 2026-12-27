// SPDX-License-Identifier: GPL-3.0-only

package captures_test

import (
	"fmt"
	"net/http"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
)

// TestCaptureReportsTruncatedSessions is bug #986: what the agent says about
// truncated sessions reaches the client, and an agent that says nothing gives
// no property at all, which is not the same as 0.
func TestCaptureReportsTruncatedSessions(t *testing.T) {
	for _, tc := range []struct {
		name string
		says *fakeagent.Truncation
		note string
	}{
		{name: "an older agent"},
		{name: "nothing truncated", says: &fakeagent.Truncation{LimitBytes: 1 << 20}},
		{name: "one session", says: &fakeagent.Truncation{Sessions: 1, Bytes: 1, LimitBytes: 1 << 20},
			note: "1 session carried more than 1 MiB of data. The file holds only the first 1 MiB of it, and 1 byte is missing."},
		{name: "three sessions", says: &fakeagent.Truncation{Sessions: 3, Bytes: 4064, LimitBytes: 1000},
			note: "3 sessions carried more than 1000 bytes of data. The file holds only the first 1000 bytes of each, and 4064 bytes are missing."},
	} {
		t.Run(tc.name, func(t *testing.T) {
			r := newRig(t, []string{"agent-a"}, rigOptions{})
			r.agents["agent-a"].SetCaptureOptions(fakeagent.CaptureOptions{Truncation: tc.says})
			c := r.start(`{"port":"eth1"}`)
			// The rig checks the answer against the contract.
			rec := r.call(http.MethodPost, "/runs/{id}/captures/{capture_id}:stop", map[string]string{"id": "run-1", "capture_id": c.Id}, "")
			if rec.Code != http.StatusOK {
				t.Fatalf("stop: %d %s", rec.Code, rec.Body)
			}
			got := (*r.list()[0].Files)[0]
			if tc.says == nil {
				if got.SessionsTruncated != nil || got.BytesTruncated != nil || got.SessionLimitBytes != nil || got.Note != nil {
					t.Fatalf("an agent without the fields gave %+v", got)
				}
				return
			}
			is := func(got *int, want uint64) bool { return got != nil && fmt.Sprint(*got) == fmt.Sprint(want) }
			if !is(got.SessionsTruncated, tc.says.Sessions) || !is(got.BytesTruncated, tc.says.Bytes) ||
				!is(got.SessionLimitBytes, tc.says.LimitBytes) {
				t.Fatalf("truncation %s", rec.Body)
			}
			switch {
			case tc.note == "" && got.Note != nil:
				t.Fatalf("note %q for nothing truncated", *got.Note)
			case tc.note != "" && (got.Note == nil || *got.Note != tc.note):
				t.Fatalf("note %v, want %q: %s", got.Note, tc.note, rec.Body)
			}
		})
	}
}
