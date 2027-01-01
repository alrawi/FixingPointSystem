// SPDX-License-Identifier: GPL-3.0-only

package compiler

import (
	"errors"
	"strings"
	"testing"

	"go.yaml.in/yaml/v3"
)

// TestSiteNamesNeedANewAgent checks CON-43: an agent below SiteNamesEngineAPI
// would send the placeholder of a server_name as SNI, so the compiler refuses
// it, and it refuses no scenario that uses none of the new names.
func TestSiteNamesNeedANewAgent(t *testing.T) {
	head := "scenario: s\nvars: { sites: a.test }\nflows:\n  - id: f\n    module: m\n    client:\n      - connect: { port: 1 }\n"
	for _, tc := range []struct{ name, action, want string }{
		{"template", "      - tls_upgrade: { profile: p, server_name: \"{{ vars.sites }}\" }\n", "server_name"},
		{"pick", "      - set: { site: \"x{{ pick(vars.sites) }}\" }\n", "pick()"},
		{"address", "      - send: \"{{ session.server_ip }}\"\n", "session.server_ip"},
		{"alias", "      - set: { a: &n \"{{ vars.sites }}\" }\n      - tls_upgrade: { profile: p, server_name: *n }\n", "server_name"},
		{"after a brace", "      - set: { site: \"{{ m.f('}', pick(vars.sites)) }}\" }\n", "pick()"},
		{"assert", "      - assert: { value: a, equals: a }\n", "the action assert"},
		{"a variable called assert", "      - set: { assert: a }\n", ""},
		{"another function", "      - set: { site: \"{{ x.pick('pick(') }}\" }\n", ""},
		{"text", "      - tls_upgrade: { profile: p, server_name: a.test }\n      - send: \"pick( session.server_ip {{ vars.sites }}\"\n", ""},
		{"comment", "      # {{ pick('a') }}\n      - send: x\n", ""},
	} {
		t.Run(tc.name, func(t *testing.T) {
			if err := yaml.Unmarshal([]byte(head+tc.action), &yaml.Node{}); err != nil {
				t.Fatal(err)
			}
			c := compiled{scenarios: []ScenarioSource{{Ref: "m/s", Source: head + tc.action}}}
			agents := []Agent{{ID: "new", EngineAPI: SiteNamesEngineAPI}, {ID: "unknown"}}
			if err := c.checkSiteNamesSupport(agents); err != nil {
				t.Fatalf("new agents: %v", err)
			}
			err := c.checkSiteNamesSupport(append(agents, Agent{ID: "old", EngineAPI: "0.2.14"}))
			if tc.want == "" {
				if err != nil {
					t.Fatal(err)
				}
				return
			}
			if !errors.Is(err, ErrAgentTooOld) {
				t.Fatalf("error %v, want ErrAgentTooOld", err)
			}
			for _, want := range []string{"m/s", "agent old", "0.2.14", "0.2.15", tc.want} {
				if !strings.Contains(err.Error(), want) {
					t.Errorf("error %q lacks %q", err, want)
				}
			}
		})
	}
}
