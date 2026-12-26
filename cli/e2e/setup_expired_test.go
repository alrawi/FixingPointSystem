// SPDX-License-Identifier: GPL-3.0-only

//go:build linux

//nolint:gosec // G204, G304, G306: the test works on the files of a throwaway install.
package e2e

// Bug #1015 on a real install: the computer was off for longer than the agent
// certificate lives. TestPermanentInstall calls this at its end, on a machine
// that holds no install.

import (
	"crypto/ecdsa"
	"crypto/rand"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/json"
	"encoding/pem"
	"math/big"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

const (
	ctlPKI   = "/var/lib/fps/pki"
	agentPKI = "/var/lib/fps-agent/pki"
)

// newAgentBinary names an agent built from this tree. The released agent of
// FPS_E2E_AGENT does not renew an expired certificate.
func newAgentBinary(t *testing.T) string {
	t.Helper()
	p := os.Getenv("FPS_E2E_NEW_AGENT")
	if _, err := os.Stat(p); err != nil {
		if os.Getenv("FPS_REQUIRE_AGENT") == "1" {
			t.Fatalf("FPS_E2E_NEW_AGENT must name an fps-agent built from this tree: %v", err)
		}
		return ""
	}
	return p
}

func readPEM(t *testing.T, path string) []byte {
	t.Helper()
	data, err := os.ReadFile(path)
	if err != nil {
		t.Fatal(err)
	}
	b, _ := pem.Decode(data)
	if b == nil {
		t.Fatalf("%s holds no PEM", path)
	}
	return b.Bytes
}

// rewrite replaces the content of a file and keeps its owner and mode.
func rewrite(t *testing.T, path string, data []byte) {
	t.Helper()
	if err := os.WriteFile(path, data, 0o600); err != nil {
		t.Fatal(err)
	}
}

// expireAgent gives the stopped install an agent certificate that expired 10
// seconds ago, signed by its CA, and leaves it as the only record of the
// agent in state.json, or none with record false. The times are close to now,
// because the CA of this install is only minutes old.
func expireAgent(t *testing.T, record bool) {
	t.Helper()
	ca, err := x509.ParseCertificate(readPEM(t, ctlPKI+"/ca.crt"))
	if err != nil {
		t.Fatal(err)
	}
	key, err := x509.ParsePKCS8PrivateKey(readPEM(t, ctlPKI+"/ca.key"))
	if err != nil {
		t.Fatal(err)
	}
	old, err := x509.ParseCertificate(readPEM(t, agentPKI+"/agent.crt"))
	if err != nil {
		t.Fatal(err)
	}
	now := time.Now().UTC().Truncate(time.Second)
	serial := big.NewInt(now.UnixNano())
	tmpl := &x509.Certificate{
		SerialNumber: serial,
		Subject:      pkix.Name{CommonName: "local"},
		NotBefore:    now.Add(-40 * time.Second),
		NotAfter:     now.Add(-10 * time.Second),
		KeyUsage:     x509.KeyUsageDigitalSignature,
		ExtKeyUsage:  []x509.ExtKeyUsage{x509.ExtKeyUsageClientAuth},
	}
	caKey, ok := key.(*ecdsa.PrivateKey)
	if !ok {
		t.Fatal("the CA key is not ECDSA")
	}
	der, err := x509.CreateCertificate(rand.Reader, tmpl, ca, old.PublicKey, caKey)
	if err != nil {
		t.Fatal(err)
	}
	rewrite(t, agentPKI+"/agent.crt", pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der}))
	meta, err := json.Marshal(map[string]int64{"not_after": tmpl.NotAfter.Unix(), "renew_at": tmpl.NotBefore.Unix()})
	if err != nil {
		t.Fatal(err)
	}
	rewrite(t, agentPKI+"/identity.json", meta)

	var state struct {
		Version int              `json:"version"`
		Tokens  []map[string]any `json:"tokens"`
		Certs   []map[string]any `json:"certs"`
	}
	data, err := os.ReadFile(ctlPKI + "/state.json")
	if err != nil {
		t.Fatal(err)
	}
	if err := json.Unmarshal(data, &state); err != nil {
		t.Fatal(err)
	}
	certs := []map[string]any{}
	for _, c := range state.Certs {
		if c["agent_id"] != "local" {
			certs = append(certs, c)
		}
	}
	if record {
		certs = append(certs, map[string]any{"serial": serial.Text(16), "agent_id": "local", "not_after": tmpl.NotAfter})
	}
	state.Certs = certs
	if data, err = json.Marshal(state); err != nil {
		t.Fatal(err)
	}
	rewrite(t, ctlPKI+"/state.json", data)
}

func localOnline(t *testing.T, fps string) {
	t.Helper()
	waitFor(t, "the agent local online", func() string {
		out, code := sh(t, "/", fps, "status")
		if code == 0 && strings.Contains(out, "local") && !strings.Contains(out, "offline") {
			return out
		}
		return ""
	})
}

func testLockedOutAgent(t *testing.T, fps, newAgent string) {
	t.Helper()
	bundle := sysBundle(t, newAgent, "1.1.1")
	setup := func() string {
		t.Helper()
		return okay(t, bundle, filepath.Join(bundle, "fps"), "setup")
	}
	setup()
	t.Cleanup(func() { sh(t, bundle, filepath.Join(bundle, "fps"), "uninstall", "--purge") })
	demo(t, fps)
	stop := func() {
		t.Helper()
		okay(t, "/", "systemctl", "stop", sysUnits[1], sysUnits[0])
	}
	start := func() {
		t.Helper()
		okay(t, "/", "systemctl", "start", sysUnits[0], sysUnits[1])
	}

	// The agent comes back by itself.
	stop()
	expireAgent(t, true)
	start()
	localOnline(t, fps)
	demo(t, fps)

	// Without a record it is refused and ends for good, and a second setup of
	// the same version repairs it.
	stop()
	expireAgent(t, false)
	start()
	waitFor(t, "the end of the refused agent with exit code 2", func() string {
		out, _ := sh(t, "/", "systemctl", "show", "-p", "ExecMainStatus", "--value", sysUnits[1])
		if _, code := sh(t, "/", "systemctl", "is-active", "--quiet", sysUnits[1]); code != 0 && strings.TrimSpace(out) == "2" {
			return out
		}
		return ""
	})
	if said := setup(); !strings.Contains(said, "enroll the agent local") {
		t.Errorf("the second setup did not enroll the agent:\n%s", said)
	}
	localOnline(t, fps)
	demo(t, fps)
}
