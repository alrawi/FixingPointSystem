// SPDX-License-Identifier: GPL-3.0-only

package captures

import (
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
)

// TestNoteSaysEveryFactInPlainSentences checks the note of a capture file
// (issue #1023): one sentence per fact, only for what the agent reported.
func TestNoteSaysEveryFactInPlainSentences(t *testing.T) {
	u := func(n uint64) *uint64 { return &n }
	cause := func(c api.CaptureFileEndedBy) *api.CaptureFileEndedBy { return &c }
	all := func(f AgentFile) AgentFile {
		for _, p := range []**uint64{&f.DroppedOverflow, &f.DroppedOversize, &f.CutAtStop, &f.DroppedMemory, &f.DroppedEvicted, &f.SessionsTruncated, &f.BytesTruncated} {
			if *p == nil {
				*p = u(0)
			}
		}
		f.SessionLimitBytes = u(1 << 20)
		f.Started, f.Stopped, f.Packets = true, true, 9
		return f
	}
	empty := func(f AgentFile) AgentFile {
		f.Packets = 0
		return f
	}
	const whole = "The file holds every session that began while the capture ran."
	for name, tc := range map[string]struct {
		file AgentFile
		want string
	}{
		"size limit": {all(AgentFile{EndedBy: cause(api.CaptureFileEndedByMaxBytes)}),
			"It ended by itself at its size limit of 100 MiB. Later traffic is not in the file. " + whole},
		"time limit": {all(AgentFile{EndedBy: cause(api.CaptureFileEndedByMaxDuration)}),
			"It ended by itself at its time limit. Later traffic is not in the file. " + whole},
		"user": {all(AgentFile{EndedBy: cause(api.CaptureFileEndedByStop)}), "A user stopped it. " + whole},
		"no session": {empty(all(AgentFile{EndedBy: cause(api.CaptureFileEndedByStop)})),
			"A user stopped it. The file is empty, because no session on port 80 began while the capture ran. Check that the test uses this port."},
		"empty with a loss": {empty(all(AgentFile{EndedBy: cause(api.CaptureFileEndedByStop), CutAtStop: u(1)})),
			"A user stopped it. 1 session was still open when the capture ended and is not in the file."},
		"run end": {all(AgentFile{EndedBy: cause(api.CaptureFileEndedByRunEnd)}), "It ran until the test ended. " + whole},
		"many losses": {all(AgentFile{DroppedOverflow: u(2), DroppedOversize: u(3), DroppedMemory: u(4), DroppedEvicted: u(5), CutAtStop: u(6)}),
			"2 sessions are missing because the capture could not write as fast as the test ran. " +
				"3 sessions are missing because they were too large for the file. " +
				"4 sessions are missing because the capture's memory was full. " +
				"The 5 oldest sessions were removed to keep the file within its bound. " +
				"6 sessions were still open when the capture ended and are not in the file."},
		"one of each": {all(AgentFile{DroppedOverflow: u(1), DroppedOversize: u(1), DroppedMemory: u(1), DroppedEvicted: u(1), CutAtStop: u(1)}),
			"1 session is missing because the capture could not write as fast as the test ran. " +
				"1 session is missing because it was too large for the file. " +
				"1 session is missing because the capture's memory was full. " +
				"The oldest session was removed to keep the file within its bound. " +
				"1 session was still open when the capture ended and is not in the file."},
		"truncated": {all(AgentFile{SessionsTruncated: u(1), BytesTruncated: u(7)}),
			"1 session carried more than 1 MiB of data. The file holds only the first 1 MiB of it, and 7 bytes are missing."},
		// An agent of protocol 0.2.12 says neither the cause nor the two new
		// losses, so nothing claims that the file is whole.
		"older agent": {AgentFile{Started: true, Stopped: true, DroppedOverflow: u(0), DroppedOversize: u(0), CutAtStop: u(0),
			SessionsTruncated: u(0), BytesTruncated: u(0), SessionLimitBytes: u(1 << 20)}, ""},
		"lost":        {AgentFile{Started: true, Lost: true}, "The agent no longer has this capture, so its size and losses are unknown."},
		"running":     {AgentFile{Started: true}, "The capture was still running when this report was made."},
		"not started": {AgentFile{StartError: "no such port"}, ""},
	} {
		got := ""
		if n := fileToAPI(tc.file, "80", 100<<20).Note; n != nil {
			got = *n
		}
		if got != tc.want {
			t.Errorf("%s:\n got %q\nwant %q", name, got, tc.want)
		}
	}
	older := fileToAPI(AgentFile{Agent: "a", Started: true, Stopped: true}, "80", 1)
	if older.EndedBy != nil || older.DroppedMemory != nil || older.DroppedEvicted != nil {
		t.Errorf("an older agent gave %v %v %v", older.EndedBy, older.DroppedMemory, older.DroppedEvicted)
	}
}
