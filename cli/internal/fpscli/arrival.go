// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import "fmt"

// The sentences about sessions that reach the servers, for fps preflight and
// the text report. They mean what the sentences of the HTML and CSV report
// mean (controller/internal/report/split.go), and they are checked in the same
// order.

// sessionCounts are the sessions of a run, or of one scenario, by where they
// were counted.
type sessionCounts struct {
	// Started and Succeeded count on the clients.
	Started, Succeeded uint64
	// Arrived and Finished count on the servers.
	Arrived, Finished uint64
}

// What the counts show.
const (
	arrivalAll       = "" // nothing to report
	arrivalNothing   = "nothing_arrives"
	arrivalNoData    = "data_dropped"
	arrivalNoAnswers = "no_answers"
	arrivalPartly    = "partly_arrives"
)

// arrival names what the counts of an ended run show.
func (n sessionCounts) arrival() string {
	switch {
	case n.Started == 0:
		return arrivalAll
	case n.Arrived == 0:
		return arrivalNothing
	case n.Finished == 0:
		return arrivalNoData
	case n.Finished > n.Succeeded:
		return arrivalNoAnswers
	case n.Arrived < n.Started:
		return arrivalPartly
	}
	return arrivalAll
}

// sentence words the counts of an ended run, or returns "". It names a number
// of sessions before what happened to them.
func (n sessionCounts) sentence() string {
	switch n.arrival() {
	case arrivalNothing:
		return fmt.Sprintf("None of %d sessions arrived at the servers: the traffic is dropped on the way, or there is no route.", n.Started)
	case arrivalNoData:
		return fmt.Sprintf("%d of %d sessions arrived at the servers and none finished there: the handshake passed and the data was dropped.", n.Arrived, n.Started)
	case arrivalNoAnswers:
		return fmt.Sprintf("%d sessions finished on the servers and failed on the clients: the answers did not come back.", n.Finished-n.Succeeded)
	case arrivalPartly:
		return fmt.Sprintf("%d of %d sessions did not arrive at the servers.", n.Started-n.Arrived, n.Started)
	}
	return ""
}

// serversFailed replaces the sentence when an agent failed during the run.
const serversFailed = "An agent failed during the run, so the counts at the servers may be too low."
