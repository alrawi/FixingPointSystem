// SPDX-License-Identifier: GPL-3.0-only

package pki

import (
	"crypto/x509"
	"testing"
	"time"
)

// TestRevokedOnAnOpenConnection tells a revoked certificate from one that is
// only old: a run of more than a day still uses the connection of a
// certificate that expired, was renewed, and is forgotten.
func TestRevokedOnAnOpenConnection(t *testing.T) {
	clk := newClock()
	a, err := Open(Config{Now: clk.Now, Dir: t.TempDir()}) // only a save forgets
	if err != nil {
		t.Fatal(err)
	}
	want := func(when string, c *x509.Certificate, revoked bool) {
		t.Helper()
		if got := a.Revoked(c); got != revoked {
			t.Errorf("%s: revoked = %v, want %v", when, got, revoked)
		}
	}
	first, _ := enrollAgent(t, a, "agent-a")
	other, _ := enrollAgent(t, a, "agent-b")
	want("a valid certificate", first.Leaf, false)

	clk.Advance(20 * time.Hour)
	second, _ := enrollAgent(t, a, "agent-a") // stands for the renewal
	clk.Advance(10 * time.Hour)               // the first one is expired, the second is not
	enrollAgent(t, a, "agent-c")              // any save forgets the first one
	a.mu.Lock()
	_, kept := a.certs[serialHex(first.Leaf)]
	a.mu.Unlock()
	if kept {
		t.Fatal("the replaced certificate is still on record, so this test does not see the case")
	}
	want("a certificate that expired in a long run", first.Leaf, false)

	if _, err := a.Revoke("agent-a"); err != nil {
		t.Fatal(err)
	}
	want("the expired certificate after the revocation", first.Leaf, true)
	want("the newer certificate after the revocation", second.Leaf, true)
	enrollAgent(t, a, "agent-a")
	want("the revoked certificate after a new enrollment", second.Leaf, true)
	want("the certificate of another agent that expired on record", other.Leaf, false)
}
