// SPDX-License-Identifier: GPL-3.0-only

package multiagent_test

import (
	"os"
	"testing"

	"go.yaml.in/yaml/v3"

	"github.com/alrawi/FixingPointSystem/controller/internal/multiagent"
)

func TestHasSideMatchesTheCatalog(t *testing.T) {
	data, err := os.ReadFile("../../../contracts/metrics/catalog.yaml")
	if err != nil {
		t.Fatal(err)
	}
	var cat struct {
		Metrics []struct {
			Name   string   `yaml:"name"`
			Labels []string `yaml:"labels"`
		} `yaml:"metrics"`
	}
	if err := yaml.Unmarshal(data, &cat); err != nil {
		t.Fatal(err)
	}
	if len(cat.Metrics) == 0 {
		t.Fatal("no metrics read")
	}
	for _, m := range cat.Metrics {
		side := false
		for _, l := range m.Labels {
			// realism.transport_deviations uses side for the sender of a
			// handshake packet and is not a counter of an agent.
			side = side || (l == "side" && m.Name != "realism.transport_deviations")
		}
		if multiagent.HasSide(m.Name) != side {
			t.Errorf("HasSide(%s) = %t, the catalog says %t", m.Name, !side, side)
		}
	}
}
