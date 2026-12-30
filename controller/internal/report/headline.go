// SPDX-License-Identifier: GPL-3.0-only

package report

import (
	"fmt"

	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// Headline says in one or two plain sentences how the test ended, for a reader
// who does not know the metrics. It leaves out what the report does not hold.
func (r Report) Headline() string {
	switch r.Run.State {
	case runs.Completed, runs.Failed, runs.Aborted:
	default:
		return "The test has not ended yet."
	}
	return r.ending() + r.sessionsSentence()
}

// ending is the part of the headline about the end and the rules.
func (r Report) ending() string {
	below := ""
	if r.Run.Reason != "" {
		below = " The reason is below."
	}
	var rules, broken, unchecked int
	if r.Evaluation != nil {
		rules = len(r.Evaluation.Results)
		for _, res := range r.Evaluation.Results {
			switch res.Status {
			case Fail, Invalid:
				broken++
			case Missing:
				unchecked++
			}
		}
	}
	switch {
	case r.Run.State == runs.Aborted:
		return "The test was stopped before its end, so it has no result."
	case broken == 1 && rules == 1:
		return "The test did not pass: its rule was not met."
	case broken > 0:
		verb := "were"
		if broken == 1 {
			verb = "was"
		}
		return fmt.Sprintf("The test did not pass: %d of its %d rules %s not met.", broken, rules, verb)
	case r.Run.State == runs.Failed && r.Evaluation == nil:
		return "The test failed before its rules could be checked." + below
	case r.Run.State == runs.Failed || (rules > 0 && !r.Passed):
		if rules == 0 || unchecked > 0 {
			return "The test did not pass, although no rule was broken." + below
		}
		return "The test did not pass, although its rules were met." + below
	case rules == 0 && r.Passed:
		return "The test ran to its end. It has no rules to meet, so it counts as passed."
	case rules == 0:
		return "The test ran to its end. It has no rules, so nothing decides whether it passed."
	case unchecked > 0:
		return fmt.Sprintf("The test passed, but %d of its %d rules could not be checked.", unchecked, rules)
	case rules == 1:
		return "The test passed: its rule was met."
	}
	return fmt.Sprintf("The test passed: all %d rules were met.", rules)
}

// sessionsSentence counts the sessions, or is empty when a count is missing.
func (r Report) sessionsSentence() string {
	ok, has := r.Totals["sessions.succeeded"]
	failed, hasFailed := r.Totals[runs.MetricSessionsFailed]
	if !has || !hasFailed {
		return ""
	}
	what, lost := "sessions", "none"
	if ok == 1 {
		what = "session"
	}
	if failed > 0 {
		lost = Readable(failed)
	}
	return fmt.Sprintf(" %s %s succeeded, and %s failed.", Readable(ok), what, lost)
}
