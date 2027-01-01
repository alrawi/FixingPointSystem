// SPDX-License-Identifier: GPL-3.0-only

package agents_test

import (
	"context"
	"errors"
	"strings"
	"testing"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/agents/agentpb"
	"github.com/alrawi/FixingPointSystem/controller/internal/fakeagent"
)

// Prepare sends the manifests of the modules to an agent that takes modules,
// and to no other one (CON-46).
func TestPrepareSendsModulesToAgentsThatTakeThem(t *testing.T) {
	trees := map[string][2]string{
		"plain":    {"name: plain\n", "aa  manifest.yaml\n"},
		"extended": {"name: extended\n", "aa  extension.wasm\nbb  manifest.yaml\n"},
		"large":    {strings.Repeat("x", 1<<20), "aa  manifest.yaml\n"},
		"last":     {"name: last\n", "bb  manifest.yaml\n"},
	}
	h := newHarness(t, func(c *agents.Config) {
		c.AutoEnroll = true
		c.Module = func(_ context.Context, name, version string) ([]byte, string, error) {
			tree, ok := trees[name]
			if !ok || version != "1.0.0" {
				return nil, "", errors.New("not installed")
			}
			return []byte(tree[0]), tree[1], nil
		}
	})
	plan := &agentpb.Plan{PlanId: "p", RunId: "r", EngineApi: "0.1.0"}
	for _, name := range []string{"plain", "extended", "missing", "large", "last"} {
		plan.Modules = append(plan.Modules, &agentpb.ModuleRef{Name: name, Version: "1.0.0", Digest: "sha256:" + name})
	}
	for id, takes := range map[string]bool{"takes": true, "installed-only": false} {
		caps := fakeagent.DefaultCapabilities()
		caps.EngineApi, caps.TakesModules = "0.2.17", takes
		a := h.start(t, fakeagent.Options{ID: id, Capabilities: caps})
		if _, err := h.mgr.Prepare(testContext(t), id, &agentpb.PrepareCommand{Plan: plan, PerWorker: true}); err != nil {
			t.Fatal(err)
		}
		cmd := a.Commands()[0].GetPrepare()
		if !cmd.GetPerWorker() || cmd.GetPlan().GetPlanId() != "p" {
			t.Errorf("%s: the command lost a field: %v", id, cmd)
		}
		var got []string
		for _, tree := range cmd.GetModuleTrees() {
			got = append(got, tree.GetDigest())
			name := strings.TrimPrefix(tree.GetDigest(), "sha256:")
			if string(tree.GetManifest()) != trees[name][0] || tree.GetFiles() != trees[name][1] {
				t.Errorf("%s: wrong entry %v", id, tree)
			}
		}
		want := ""
		if takes {
			want = "sha256:plain sha256:last"
		}
		if strings.Join(got, " ") != want {
			t.Errorf("%s: sent %q, want %q", id, got, want)
		}
		if out := agents.ToAPI(h.state(t, id)); out.TakesModules == nil || *out.TakesModules != takes {
			t.Errorf("%s: takes_modules %v", id, out.TakesModules)
		}
	}
	h.start(t, fakeagent.Options{ID: "old"})
	if out := agents.ToAPI(h.state(t, "old")); out.TakesModules != nil {
		t.Errorf("an agent that does not say: %v", *out.TakesModules)
	}
}
