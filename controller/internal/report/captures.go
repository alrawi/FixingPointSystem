// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"strconv"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
)

// CaptureSource tells which captures a run has on record, or nil for none.
// *captures.Service satisfies it.
type CaptureSource interface {
	Recorded(runID string) []api.Capture
}

// UseCaptures makes s the source of the captures that the report names.
func (a *API) UseCaptures(s CaptureSource) { a.captures = s }

// CaptureLine is one file of a capture, as the report shows it.
type CaptureLine struct {
	// Capture, Port, and State name the capture, and Agent the file.
	Capture, Port, State, Agent string
	// Packets and Bytes are empty while the agent has not reported an end.
	Packets, Bytes string
	// Size is Bytes for people, such as "12.4 MB".
	Size string
	// Note says why the capture ended and what the file lacks, and Error why
	// the agent did not start it. Either may be empty.
	Note, Error string
}

// CaptureLines returns one line for each file of each capture of r, in order.
func (r Report) CaptureLines() []CaptureLine {
	var out []CaptureLine
	for _, c := range r.Captures {
		if c.Files == nil {
			continue
		}
		for _, f := range *c.Files {
			l := CaptureLine{Capture: c.Id, Port: c.Port, State: string(c.State), Agent: f.Agent}
			if f.Packets != nil {
				l.Packets = strconv.Itoa(*f.Packets)
			}
			if f.Bytes != nil {
				l.Bytes, l.Size = strconv.Itoa(*f.Bytes), size(*f.Bytes)
			}
			if f.Note != nil {
				l.Note = *f.Note
			}
			if f.Error != nil {
				l.Error = *f.Error
			}
			out = append(out, l)
		}
	}
	return out
}

// captureRows returns the CSV rows of the captures.
func (r Report) captureRows() [][]string {
	var rows [][]string
	for _, l := range r.CaptureLines() {
		detail := "port " + l.Port
		if l.Bytes != "" {
			detail += ", " + l.Bytes + " bytes"
		}
		if l.Error != "" {
			detail += ". Not started: " + l.Error
		}
		if l.Note != "" {
			detail += ". " + l.Note
		}
		rows = append(rows, []string{"capture", cellText(l.Capture + " " + l.Agent), "", "", l.Packets, l.State, cellText(detail)})
	}
	return rows
}

// size renders a number of bytes with one decimal and decimal units, as the
// web UI does.
func size(n int) string {
	units := []string{"bytes", "kB", "MB", "GB", "TB"}
	v, i := float64(n), 0
	for v >= 999.95 && i < len(units)-1 {
		v, i = v/1000, i+1
	}
	if i == 0 {
		return strconv.Itoa(n) + " bytes"
	}
	return strconv.FormatFloat(v, 'f', 1, 64) + " " + units[i]
}
