// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"context"
	"encoding/json"
	"errors"
	"net/http"
	"strings"
)

// noAgents is the cause with which the controller refuses a start that names
// no agent while none is reserved.
const noAgents = "no agents for the run"

// startOnAgents starts the run of body. A start that names no agent and finds
// none reserved is repeated on the only connected agent when that one is
// online, which it says on standard error. With more agents, or none, the
// error says what to do. The last result is the agent that it chose, or "".
func (a *app) startOnAgents(ctx context.Context, c *Client, body map[string]any) (Run, []byte, string, error) {
	var run Run
	start := func() ([]byte, error) {
		data, err := json.Marshal(body)
		if err != nil {
			return nil, err
		}
		return c.fetchJSON(ctx, request{method: http.MethodPost, path: "/runs", body: data, ctype: "application/json"}, &run)
	}
	raw, err := start()
	var refused *APIError
	if body["agents"] != nil || !errors.As(err, &refused) || !strings.Contains(refused.Detail, noAgents) {
		return run, raw, "", err
	}
	var list []struct {
		ID    string `json:"id"`
		State string `json:"state"`
	}
	if _, listErr := c.fetchJSON(ctx, request{method: http.MethodGet, path: "/agents"}, &list); listErr != nil {
		return run, raw, "", err
	}
	var ids []string
	online := false
	for _, ag := range list {
		if ag.State != "offline" && idPattern.MatchString(ag.ID) {
			ids = append(ids, ag.ID)
			online = ag.State == "online"
		}
	}
	switch {
	case len(ids) == 0:
		refused.advice = "No agent is online. Start an agent, then try again.\nfps: " + a.agentHint()
	case len(ids) == 1 && online:
		a.eprintf("fps: no --agent given, using the only online agent: %s\n", ids[0])
		body["agents"] = ids
		raw, err = start()
		return run, raw, ids[0], err
	default:
		refused.advice = "Add --agent ID. Connected agents: " + strings.Join(ids, ", ")
	}
	return run, raw, "", err
}
