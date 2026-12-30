// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// The sentence at the top of a report says how the test ended, and never more
// than the report knows.
func TestHeadline(t *testing.T) {
	rules := func(st ...Status) *Evaluation {
		ev := &Evaluation{}
		for _, s := range st {
			ev.Results = append(ev.Results, Result{Status: s})
		}
		return ev
	}
	counts := func(ok, failed float64) map[string]float64 {
		return map[string]float64{"sessions.succeeded": ok, "sessions.failed": failed}
	}
	for name, tc := range map[string]struct {
		state  runs.State
		ev     *Evaluation
		passed bool
		totals map[string]float64
		want   string
	}{
		"passed":         {runs.Completed, rules(Pass), true, counts(1048, 0), "The test passed: its rule was met. 1048 sessions succeeded, and none failed."},
		"passed, two":    {runs.Completed, rules(Pass, Pass), true, counts(1, 2), "The test passed: all 2 rules were met. 1 session succeeded, and 2 failed."},
		"not checked":    {runs.Completed, rules(Pass, Missing), true, nil, "The test passed, but 1 of its 2 rules could not be checked."},
		"no rules":       {runs.Completed, rules(), true, counts(5, 0), "The test ran to its end. It has no rules to meet, so it counts as passed. 5 sessions succeeded, and none failed."},
		"no evaluation":  {runs.Completed, nil, false, nil, "The test ran to its end. It has no rules, so nothing decides whether it passed."},
		"rule not met":   {runs.Completed, rules(Fail), false, counts(995, 5), "The test did not pass: its rule was not met. 995 sessions succeeded, and 5 failed."},
		"rules not met":  {runs.Failed, rules(Fail, Pass, Invalid), false, nil, "The test did not pass: 2 of its 3 rules were not met."},
		"the run failed": {runs.Failed, rules(Pass), true, counts(7, 0), "The test did not pass, although its rules were met. The reason is below. 7 sessions succeeded, and none failed."},
		"all agents":     {runs.Failed, rules(Pass, Missing), false, nil, "The test did not pass, although no rule was broken. The reason is below."},
		"never judged":   {runs.Failed, nil, false, nil, "The test failed before its rules could be checked. The reason is below."},
		"aborted":        {runs.Aborted, nil, false, counts(3, 0), "The test was stopped before its end, so it has no result. 3 sessions succeeded, and none failed."},
		"running":        {runs.Running, nil, false, counts(3, 0), "The test has not ended yet."},
	} {
		r := Report{Run: runs.Run{State: tc.state, Reason: "why"}, Evaluation: tc.ev, Passed: tc.passed, Totals: tc.totals}
		if got := r.Headline(); got != tc.want {
			t.Errorf("%s:\n got %q\nwant %q", name, got, tc.want)
		}
	}
	silent := Report{Run: runs.Run{State: runs.Failed}}
	if got, want := silent.Headline(), "The test failed before its rules could be checked."; got != want {
		t.Errorf("without a reason: %q", got)
	}
}
