// SPDX-License-Identifier: GPL-3.0-only

package captures

import (
	"fmt"
	"strings"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
)

// The sentences of a note that other code compares with.
const (
	noteLost    = "The agent no longer has this capture, so its size and losses are unknown."
	noteRunning = "The capture was still running when this report was made."
)

// note says in plain sentences what happened to the file of one agent: why the
// capture ended and which sessions the file lacks, one sentence per fact. It
// speaks only of what the agent reported, because an absent count is not 0.
// It is nil when there is nothing to say.
func note(f AgentFile, port string, maxBytes uint64) *string {
	var out []string
	switch {
	case !f.Started:
		return nil
	case f.Stopped:
		out = append(endNote(f.EndedBy, maxBytes), lossNotes(f, port)...)
	case f.Lost:
		out = []string{noteLost}
	default:
		out = []string{noteRunning}
	}
	if len(out) == 0 {
		return nil
	}
	s := strings.Join(out, " ")
	return &s
}

// endNote says why the capture ended.
func endNote(cause *api.CaptureFileEndedBy, maxBytes uint64) []string {
	const later = "Later traffic is not in the file."
	if cause == nil {
		return nil
	}
	switch *cause {
	case api.CaptureFileEndedByMaxBytes:
		return []string{"It ended by itself at its size limit of " + byteSize(maxBytes) + ".", later}
	case api.CaptureFileEndedByMaxDuration:
		return []string{"It ended by itself at its time limit.", later}
	case api.CaptureFileEndedByStop:
		return []string{"A user stopped it."}
	case api.CaptureFileEndedByRunEnd:
		return []string{"It ran until the test ended."}
	}
	return nil
}

// lossNotes says which sessions the file lacks, and that it lacks none when
// the agent reported every count as 0. A file without a packet then means that
// the capture saw no session, mostly because the port is another one.
func lossNotes(f AgentFile, port string) []string {
	var out []string
	say := func(n *uint64, one, many string) {
		switch {
		case n == nil || *n == 0:
		case *n == 1:
			out = append(out, one)
		default:
			out = append(out, fmt.Sprintf(many, *n))
		}
	}
	say(f.DroppedOverflow,
		"1 session is missing because the capture could not write as fast as the test ran.",
		"%d sessions are missing because the capture could not write as fast as the test ran.")
	say(f.DroppedOversize,
		"1 session is missing because it was too large for the file.",
		"%d sessions are missing because they were too large for the file.")
	say(f.DroppedMemory,
		"1 session is missing because the capture's memory was full.",
		"%d sessions are missing because the capture's memory was full.")
	say(f.DroppedEvicted,
		"The oldest session was removed to keep the file within its bound.",
		"The %d oldest sessions were removed to keep the file within its bound.")
	say(f.CutAtStop,
		"1 session was still open when the capture ended and is not in the file.",
		"%d sessions were still open when the capture ended and are not in the file.")
	if t := truncationNote(f.SessionsTruncated, f.BytesTruncated, f.SessionLimitBytes); t != nil {
		out = append(out, *t)
	}
	whole := len(out) == 0
	for _, n := range []*uint64{f.DroppedOverflow, f.DroppedOversize, f.DroppedMemory, f.DroppedEvicted, f.CutAtStop, f.SessionsTruncated} {
		whole = whole && n != nil && *n == 0
	}
	switch {
	case whole && f.Packets == 0:
		out = append(out, "The file is empty, because no session on port "+port+" began while the capture ran. Check that the test uses this port.")
	case whole:
		out = append(out, "The file holds every session that began while the capture ran.")
	}
	return out
}
