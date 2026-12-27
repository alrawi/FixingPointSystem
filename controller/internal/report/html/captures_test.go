// SPDX-License-Identifier: GPL-3.0-only

package html

import (
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/report"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// The page names each file of each capture with its note, and a run without
// captures gets no section (issue #1023).
func TestCapturesSection(t *testing.T) {
	packets, size := 40, 5300
	note, bad := "A user stopped it.", "no <b>port</b>"
	rep := report.Report{Run: runs.Run{ID: "r"}, Captures: []api.Capture{{Id: "cap-1", Port: "18681", State: api.CaptureStateCompleted,
		Files: &[]api.CaptureFile{{Agent: "local", Packets: &packets, Bytes: &size, Note: &note}, {Agent: "b", Error: &bad}}}}}
	out, err := Renderer(rep, report.HTMLInput{})
	if err != nil {
		t.Fatal(err)
	}
	page := string(out)
	for _, want := range []string{">Captures</h2>", "cap-1", "local", "18681", ">40<", "5300 bytes", note, "Not started: no &lt;b&gt;port&lt;/b&gt;"} {
		if !strings.Contains(page, want) {
			t.Errorf("no %q in the page", want)
		}
	}
	rep.Captures = nil
	if out, err = Renderer(rep, report.HTMLInput{}); err != nil || strings.Contains(string(out), "Captures") {
		t.Errorf("a run without captures: %v", err)
	}
}
