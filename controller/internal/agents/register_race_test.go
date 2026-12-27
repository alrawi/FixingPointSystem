// SPDX-License-Identifier: GPL-3.0-only

package agents_test

import (
	"context"
	"errors"
	"testing"

	"google.golang.org/grpc/codes"
	"google.golang.org/grpc/status"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
)

// TestRegisterThatMeetsARevocation: a revocation can fall between the check of
// the identity and the registration, when there is no token to forget yet. The
// call must be refused, and nobody may hear that the agent registered.
func TestRegisterThatMeetsARevocation(t *testing.T) {
	calls := 0
	var events []agents.Event
	m, err := agents.New(agents.Config{
		AutoEnroll: true,
		Observer:   func(e agents.Event) { events = append(events, e) },
		Identity: func(_ context.Context, claimed string) (string, error) {
			if calls++; calls > 1 {
				return "", errors.New("the certificate is revoked")
			}
			return claimed, nil
		},
	})
	if err != nil {
		t.Fatal(err)
	}
	_, err = m.Register(context.Background(), &agentpb.RegisterRequest{AgentId: "edge", Capabilities: fakeagent.DefaultCapabilities()})
	if status.Code(err) != codes.Unauthenticated {
		t.Errorf("Register = %v, want Unauthenticated", err)
	}
	for _, e := range events {
		if e.Kind == agents.EventRegistered {
			t.Error("the refused registration was announced")
		}
	}
}
