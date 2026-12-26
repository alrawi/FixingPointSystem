// SPDX-License-Identifier: GPL-3.0-only

package wiring

import (
	"context"
	"errors"
	"net/http"
	"reflect"
	"sync"
	"testing"

	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
	"github.com/alrawi/FixingPointSystem/controller/internal/pki"
)

// A token that the authority minted and the inventory does not know stands for
// one that a restart came between (bug #1031): MintToken would add the
// identity, and Authority.NewToken does not.

// TestEnrollmentLeavesAKnownAgentAlone enrolls an online, reserved agent with
// operator labels again.
func TestEnrollmentLeavesAKnownAgentAlone(t *testing.T) {
	h := startTLS(t, nil)
	if _, err := h.Agents.Enroll("edge", map[string]string{"site": "lab"}); err != nil {
		t.Fatal(err)
	}
	if _, err := startAgentTLS(t, h, "edge", h.enrolled(t, "edge")); err != nil {
		t.Fatal(err)
	}
	if _, err := h.Agents.Reserve("edge", "run-1"); err != nil {
		t.Fatal(err)
	}
	before, err := h.Agents.Get("edge")
	if err != nil {
		t.Fatal(err)
	}
	h.enrolled(t, "edge")
	after, err := h.Agents.Get("edge")
	if err != nil {
		t.Fatal(err)
	}
	// The heartbeat fields may move; what an operator and a run set may not.
	if !reflect.DeepEqual(after.Labels, before.Labels) || after.ReservedBy != "run-1" || after.State != before.State {
		t.Errorf("after a second enrollment: %v labels %v, want %v labels %v", after, after.Labels, before, before.Labels)
	}
}

// TestARevokedTokenAddsNoAgent: a revocation deletes the unused token.
func TestARevokedTokenAddsNoAgent(t *testing.T) {
	h := startTLS(t, nil)
	token, _, err := h.PKI.NewToken("edge", 0)
	if err != nil {
		t.Fatal(err)
	}
	if _, err := h.RevokeIdentity("edge"); err != nil {
		t.Fatal(err)
	}
	if _, code := h.enroll(t, token, "edge"); code != http.StatusUnauthorized {
		t.Errorf("enrollment with a revoked token = %d, want 401", code)
	}
	if _, err := h.Agents.Get("edge"); !errors.Is(err, agents.ErrUnknownAgent) {
		t.Errorf("Get = %v, want ErrUnknownAgent", err)
	}
}

// TestRevokeRacesEnrollment runs both at once. Whichever wins, no certificate
// of the identity is accepted afterwards, and an enrollment that lost adds no
// agent. It also looks for a deadlock between the two locks.
func TestRevokeRacesEnrollment(t *testing.T) {
	h := startTLS(t, nil)
	for i := range 100 {
		id := "edge-" + string(rune('a'+i%26)) + string(rune('a'+i/26))
		token, _, err := h.PKI.NewToken(id, 0)
		if err != nil {
			t.Fatal(err)
		}
		keyPEM, csr, err := pki.NewCSR(id)
		if err != nil {
			t.Fatal(err)
		}
		var issued *pki.Issued
		var enrollErr error
		var wg sync.WaitGroup
		wg.Add(3)
		go func() { defer wg.Done(); issued, enrollErr = h.PKI.Enroll(token, csr) }()
		go func() {
			defer wg.Done()
			if _, err := h.RevokeIdentity(id); err != nil {
				t.Error(err)
			}
		}()
		go func() { defer wg.Done(); h.Agents.List() }()
		wg.Wait()
		if enrollErr != nil {
			if _, err := h.Agents.Get(id); !errors.Is(err, agents.ErrUnknownAgent) {
				t.Fatalf("%s: enrollment failed with %v, Get = %v", id, enrollErr, err)
			}
			continue
		}
		cert, err := pki.KeyPair(issued.CertPEM, keyPEM)
		if err != nil {
			t.Fatal(err)
		}
		if err := h.PKI.Authorize(cert.Leaf); !errors.Is(err, pki.ErrRevoked) {
			t.Fatalf("%s: Authorize = %v, want ErrRevoked", id, err)
		}
	}
}

// TestARevokedAgentStaysOutOnAnOpenConnection: the handshake checks a
// certificate once, so a connection that was open before the revocation must
// be refused by the call itself.
func TestARevokedAgentStaysOutOnAnOpenConnection(t *testing.T) {
	h := startTLS(t, nil)
	conn, err := h.dialer(h.caPEM, h.enrolled(t, "edge"))(context.Background())
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = conn.Close() })
	client := agentpb.NewControllerServiceClient(conn)
	req := &agentpb.RegisterRequest{AgentId: "edge", Capabilities: fakeagent.DefaultCapabilities()}
	if _, err := client.Register(context.Background(), req); err != nil {
		t.Fatalf("Register before the revocation: %v", err)
	}
	if _, err := h.RevokeIdentity("edge"); err != nil {
		t.Fatal(err)
	}
	if _, err := client.Register(context.Background(), req); status.Code(err) != codes.Unauthenticated {
		t.Errorf("Register on the open connection = %v, want Unauthenticated", err)
	}
}
