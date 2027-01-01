// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"cmp"
	"slices"
	"strings"

	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// Failure is one kind of failure of a run, for a person who asks why sessions
// failed.
type Failure struct {
	Agent, Scenario, Side string
	// Where is the flow and the action, such as "flow page, action 5: assert".
	Where          string
	Reason, Detail string
	Count          uint32
}

// FailuresNote says what the list of Failures is and what it is not.
const FailuresNote = "Each worker of an agent looked at the first 32 failures of its side. The counts divide those and are not the number of failed sessions."

// Failures lists what the first failed sessions of run saw. The side of the
// clients comes first, because the servers often see only what follows from
// it, and then the most frequent kind.
func Failures(run runs.Run) []Failure {
	var out []Failure
	for _, a := range run.AgentRuns {
		for _, f := range a.Failures {
			scenario := f.Scenario
			if f.MixEntry != "" && f.MixEntry != scenario[strings.LastIndex(scenario, "/")+1:] {
				// Another entry of the mix runs the same scenario.
				scenario += " (" + f.MixEntry + ")"
			}
			out = append(out, Failure{
				Agent: a.Agent, Scenario: scenario, Side: f.Side,
				Where: "flow " + f.Flow + ", " + f.Action, Reason: f.Reason, Detail: f.Detail, Count: f.Count,
			})
		}
	}
	slices.SortStableFunc(out, func(a, b Failure) int {
		return cmp.Or(cmp.Compare(a.Side, b.Side), cmp.Compare(b.Count, a.Count))
	})
	return out
}
