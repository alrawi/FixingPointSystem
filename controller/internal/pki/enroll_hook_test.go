// SPDX-License-Identifier: GPL-3.0-only

package pki

import (
	"errors"
	"testing"
	"time"
)

// OnEnroll runs for a committed enrollment only, and a Revoke of the identity
// waits until it returned, so the caller never acts on a revoked identity
// (bug #1031).
func TestOnEnrollExcludesRevoke(t *testing.T) {
	var a *Authority
	var seen []string
	revoked := make(chan error, 1)
	a, err := Open(Config{OnEnroll: func(id string) {
		seen = append(seen, id)
		go func() {
			_, err := a.Revoke(id)
			revoked <- err
		}()
		select {
		case <-revoked:
			t.Error("Revoke ran while OnEnroll ran")
		case <-time.After(100 * time.Millisecond):
		}
	}})
	if err != nil {
		t.Fatal(err)
	}
	token, _, err := a.NewToken("edge", 0)
	if err != nil {
		t.Fatal(err)
	}
	_, csr, err := NewCSR("edge")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := a.Enroll(token, []byte("no CSR")); !errors.Is(err, ErrInvalidCSR) || len(seen) != 0 {
		t.Fatalf("failed enrollment = %v, OnEnroll saw %v", err, seen)
	}
	if _, err := a.Enroll(token, csr); err != nil {
		t.Fatal(err)
	}
	select {
	case err := <-revoked:
		if err != nil {
			t.Fatal(err)
		}
	case <-time.After(10 * time.Second):
		t.Fatal("Revoke did not finish")
	}
	if _, err := a.Enroll(token, csr); !errors.Is(err, ErrInvalidToken) && !errors.Is(err, ErrTokenUsed) {
		t.Errorf("second use = %v", err)
	}
	if len(seen) != 1 || seen[0] != "edge" {
		t.Errorf("OnEnroll saw %v, want edge once", seen)
	}
}
