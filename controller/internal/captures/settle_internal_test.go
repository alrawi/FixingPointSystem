// SPDX-License-Identifier: GPL-3.0-only

package captures

import (
	"testing"
	"time"
)

// A download holds the work lock of a capture that ended while it fetches the
// file. The end of the run must not wait for that.
func TestSettleDoesNotWaitForADownload(t *testing.T) {
	c := &capture{files: []*AgentFile{{Agent: "a", Started: true, Stopped: true}}}
	c.work.Lock()
	defer c.work.Unlock()
	done := make(chan struct{})
	go func() {
		(&Service{}).settle(c)
		close(done)
	}()
	select {
	case <-done:
	case <-time.After(5 * time.Second):
		t.Fatal("settle waits for the download")
	}
}
