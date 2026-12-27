// SPDX-License-Identifier: GPL-3.0-only

package pki

import "slices"

// ValidIdentities returns the agent identities that hold at least one
// certificate which the authority can still use, sorted and without
// duplicates. A certificate counts when the CA issued it, Revoke did not end
// its identity, and it is valid or inside its renewal grace. The controller
// seeds the agent inventory with this list at start, because the inventory
// lives in memory and the PKI state on disk. The grace counts so that an agent
// that renews an expired certificate after a restart is still in the
// inventory; until it has renewed, Authorize keeps refusing it. An identity
// with only an unused enrollment token is not listed, because it holds no
// certificate; it joins the inventory when it enrolls (Config.OnEnroll).
func (a *Authority) ValidIdentities() []string {
	a.mu.Lock()
	defer a.mu.Unlock()
	now := a.now()
	seen := map[string]struct{}{}
	for _, c := range a.certs {
		if !now.After(c.NotAfter.Add(a.cfg.RenewGrace)) {
			seen[c.AgentID] = struct{}{}
		}
	}
	out := make([]string, 0, len(seen))
	for id := range seen {
		out = append(out, id)
	}
	slices.Sort(out)
	return out
}
