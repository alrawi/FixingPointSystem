// SPDX-License-Identifier: GPL-3.0-only

package wiring

import (
	"context"
	"testing"
	"time"

	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
)

// TestARevokedAgentStaysOutOnAnOpenConnection: the handshake checks a
// certificate once, so each call on a connection that was open before the
// revocation must be refused by itself, also when the name enrolls again.
func TestARevokedAgentStaysOutOnAnOpenConnection(t *testing.T) {
	h := startTLS(t, nil)
	if _, err := h.Agents.Enroll("edge", nil); err != nil {
		t.Fatal(err)
	}
	ctx := context.Background()
	conn, err := h.dialer(h.caPEM, h.enrolled(t, "edge"))(ctx)
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = conn.Close() })
	client := agentpb.NewControllerServiceClient(conn)
	var token string
	register := func() error {
		reg, err := client.Register(ctx, &agentpb.RegisterRequest{AgentId: "edge", Capabilities: fakeagent.DefaultCapabilities()})
		if err == nil {
			token = reg.GetSessionToken()
		}
		return err
	}
	if err := register(); err != nil {
		t.Fatalf("Register before the revocation: %v", err)
	}
	if _, err := h.RevokeIdentity("edge"); err != nil {
		t.Fatal(err)
	}
	refused := func(when string) {
		t.Helper()
		if err := register(); status.Code(err) != codes.Unauthenticated {
			t.Errorf("%s: Register = %v, want Unauthenticated", when, err)
		}
		// Without the refusal the session opens and stays silent.
		short, cancel := context.WithTimeout(ctx, 5*time.Second)
		defer cancel()
		session, err := client.Session(short)
		if err == nil {
			_ = session.Send(&agentpb.SessionRequest{Body: &agentpb.SessionRequest_Open{Open: &agentpb.SessionOpen{AgentId: "edge", SessionToken: token}}})
			_, err = session.Recv()
		}
		if status.Code(err) != codes.Unauthenticated {
			t.Errorf("%s: Session = %v, want Unauthenticated", when, err)
		}
	}
	refused("after the revocation")
	fresh := h.enrolled(t, "edge")
	refused("after a new enrollment of the name")
	if _, err := startAgentTLS(t, h, "edge", fresh); err != nil {
		t.Errorf("the new certificate: %v", err)
	}
}
