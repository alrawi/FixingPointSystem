// SPDX-License-Identifier: GPL-3.0-only

package pki

// Renewal of an expired certificate (bug #1015): an agent that was off comes
// back by itself. /renew accepts more than the gRPC port, so every way to
// misuse that is tried here over a real TLS connection.

import (
	"bytes"
	"crypto"
	"crypto/rand"
	"crypto/tls"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/json"
	"errors"
	"math/big"
	"os"
	"path/filepath"
	"slices"
	"sync"
	"testing"
	"time"
)

const (
	day   = 24 * time.Hour
	grace = 30 * day // the documented grace for an expired certificate
)

// present builds a client configuration that sends cert whatever the server
// asks for, so a refusal is always the server's and never the client's.
func present(t *testing.T, a *Authority, clk *clock, cert *tls.Certificate) *tls.Config {
	t.Helper()
	cfg := clientCfg(t, a, nil)
	cfg.Time = clk.Now
	if cert != nil {
		cfg.GetClientCertificate = func(*tls.CertificateRequestInfo) (*tls.Certificate, error) { return cert, nil }
	}
	return cfg
}

// renewWith calls POST /renew with cert and a new CSR for id.
func renewWith(t *testing.T, base string, a *Authority, clk *clock, cert *tls.Certificate, id string) (int, IssuedResponse) {
	t.Helper()
	_, csr := csrPEM(t, id)
	return post(t, base, "/renew", present(t, a, clk, cert), RenewRequest{CSRPEM: csr})
}

func wantRenew(t *testing.T, base string, a *Authority, clk *clock, cert *tls.Certificate, id string, want int) {
	t.Helper()
	if code, _ := renewWith(t, base, a, clk, cert, id); code != want {
		t.Errorf("/renew answered %d, want %d", code, want)
	}
}

// forge signs a certificate with the given CA and returns it with its key.
// mod changes the template.
func forge(t *testing.T, ca *x509.Certificate, caKey crypto.Signer, clk *clock, mod func(*x509.Certificate)) *tls.Certificate {
	t.Helper()
	key := mustKey(t)
	tmpl := &x509.Certificate{
		SerialNumber: big.NewInt(424242),
		Subject:      pkix.Name{CommonName: "agent-a"},
		NotBefore:    clk.Now().Add(-time.Minute),
		NotAfter:     clk.Now().Add(day),
		KeyUsage:     x509.KeyUsageDigitalSignature,
		ExtKeyUsage:  []x509.ExtKeyUsage{x509.ExtKeyUsageClientAuth},
	}
	mod(tmpl)
	parent := ca
	signer := caKey
	if parent == nil { // self-signed
		parent, signer = tmpl, key
	}
	der, err := x509.CreateCertificate(rand.Reader, tmpl, parent, &key.PublicKey, signer)
	if err != nil {
		t.Fatal(err)
	}
	return &tls.Certificate{Certificate: [][]byte{der}, PrivateKey: key}
}

// record puts a record for the certificate into the state, so that a test
// shows that another check refuses it.
func record(t *testing.T, a *Authority, c *tls.Certificate) {
	t.Helper()
	leaf := leafOf(t, c)
	a.mu.Lock()
	defer a.mu.Unlock()
	a.certs[serialHex(leaf)] = certRec{Serial: serialHex(leaf), AgentID: AgentID(leaf), NotAfter: leaf.NotAfter}
}

func TestRenewAnExpiredCertificate(t *testing.T) {
	for _, tc := range []struct {
		name  string
		after time.Duration // from NotAfter
		want  int
	}{
		{"two days", 2 * day, 200},
		{"the last second of the grace", grace, 200},
		{"one second past the grace", grace + time.Second, 401},
		{"31 days", 31 * day, 401},
	} {
		t.Run(tc.name, func(t *testing.T) {
			clk := newClock()
			a := newAuthority(t, clk)
			base := enrollServer(t, a)
			kp, iss := enrollAgent(t, a, "agent-a")
			clk.Advance(iss.NotAfter.Add(tc.after).Sub(clk.Now()))
			code, got := renewWith(t, base, a, clk, kp, "agent-a")
			if code != tc.want {
				t.Fatalf("/renew answered %d, want %d", code, tc.want)
			}
			if code == 200 {
				if err := a.Authorize(parseCert(t, []byte(got.CertificatePEM))); err != nil {
					t.Fatalf("the renewed certificate: %v", err)
				}
			}
		})
	}
}

// The gRPC port refuses the certificate that /renew still accepts.
func TestExpiredCertificateOnlyRenews(t *testing.T) {
	clk := newClock()
	a := newAuthority(t, clk)
	grpc := startServer(t, mustServerCfg(t, a))
	base := enrollServer(t, a)
	kp, _ := enrollAgent(t, a, "agent-a")
	clk.Advance(2 * day)
	if err := probe(grpc, present(t, a, clk, kp)); err == nil {
		t.Error("the gRPC config accepted an expired certificate")
	}
	wantRenew(t, base, a, clk, kp, "agent-a", 200)
}

func TestRenewAttacks(t *testing.T) {
	// Each case starts with an enrolled agent-a.
	setup := func(t *testing.T) (*clock, *Authority, string, *tls.Certificate, *x509.Certificate) {
		t.Helper()
		clk := newClock()
		a := newAuthority(t, clk)
		base := enrollServer(t, a)
		kp, iss := enrollAgent(t, a, "agent-a")
		return clk, a, base, kp, parseCert(t, iss.CertPEM)
	}

	t.Run("revoked, then expired", func(t *testing.T) {
		clk, a, base, kp, _ := setup(t)
		if _, err := a.Revoke("agent-a"); err != nil {
			t.Fatal(err)
		}
		wantRenew(t, base, a, clk, kp, "agent-a", 401)
		clk.Advance(2 * day)
		wantRenew(t, base, a, clk, kp, "agent-a", 401)
		// A new enrollment does not bring the revoked certificate back.
		enrollAgent(t, a, "agent-a")
		wantRenew(t, base, a, clk, kp, "agent-a", 401)
	})

	t.Run("another CA with the same serial and name", func(t *testing.T) {
		clk, a, base, _, issued := setup(t)
		caKey := mustKey(t)
		ca := &x509.Certificate{
			SerialNumber: a.caCert.SerialNumber, Subject: a.caCert.Subject,
			NotBefore: a.caCert.NotBefore, NotAfter: a.caCert.NotAfter,
			IsCA: true, BasicConstraintsValid: true, KeyUsage: x509.KeyUsageCertSign,
		}
		der, err := x509.CreateCertificate(rand.Reader, ca, ca, &caKey.PublicKey, caKey)
		if err != nil {
			t.Fatal(err)
		}
		if ca, err = x509.ParseCertificate(der); err != nil {
			t.Fatal(err)
		}
		fake := forge(t, ca, caKey, clk, func(c *x509.Certificate) {
			c.SerialNumber, c.NotBefore, c.NotAfter = issued.SerialNumber, issued.NotBefore, issued.NotAfter
		})
		wantRenew(t, base, a, clk, fake, "agent-a", 401)
		clk.Advance(2 * day)
		wantRenew(t, base, a, clk, fake, "agent-a", 401)
	})

	t.Run("a serial with no record", func(t *testing.T) {
		clk, a, base, _, _ := setup(t)
		c := forge(t, a.caCert, a.caKey, clk, func(*x509.Certificate) {})
		wantRenew(t, base, a, clk, c, "agent-a", 401)
		clk.Advance(2 * day)
		wantRenew(t, base, a, clk, c, "agent-a", 401)
	})

	t.Run("a serial of a record with another expiry", func(t *testing.T) {
		clk, a, base, _, issued := setup(t)
		c := forge(t, a.caCert, a.caKey, clk, func(c *x509.Certificate) {
			c.SerialNumber, c.NotAfter = issued.SerialNumber, issued.NotAfter.Add(time.Hour)
		})
		wantRenew(t, base, a, clk, c, "agent-a", 401)
	})

	t.Run("the server certificate of the controller", func(t *testing.T) {
		clk, a, base, _, _ := setup(t)
		srv, err := a.serverCertificate([]string{"127.0.0.1"})
		if err != nil {
			t.Fatal(err)
		}
		record(t, a, srv) // the worst case: the state knows its serial
		wantRenew(t, base, a, clk, srv, "fps-controller", 401)
		clk.Advance(leafOf(t, srv).NotAfter.Add(day).Sub(clk.Now()))
		wantRenew(t, base, a, clk, srv, "fps-controller", 401)
	})

	t.Run("not yet valid", func(t *testing.T) {
		clk, a, base, _, _ := setup(t)
		c := forge(t, a.caCert, a.caKey, clk, func(c *x509.Certificate) {
			c.NotBefore, c.NotAfter = clk.Now().Add(time.Hour), clk.Now().Add(day)
		})
		record(t, a, c)
		wantRenew(t, base, a, clk, c, "agent-a", 401)
	})

	t.Run("expired and not the newest", func(t *testing.T) {
		clk, a, base, stale, _ := setup(t)
		clk.Advance(17 * time.Hour)
		code, _ := renewWith(t, base, a, clk, stale, "agent-a") // the real agent renews
		if code != 200 {
			t.Fatalf("/renew = %d", code)
		}
		clk.Advance(2 * day)
		wantRenew(t, base, a, clk, stale, "agent-a", 401)
	})

	// The reply of a renewal can get lost, so the expired certificate works
	// again for 10 minutes. It is also what limits two agents with one
	// identity: the second is refused after that. Retries do not slide the
	// window, because every newer certificate must be that young.
	t.Run("a lost reply", func(t *testing.T) {
		clk, a, base, kp, _ := setup(t)
		clk.Advance(2 * day)
		wantRenew(t, base, a, clk, kp, "agent-a", 200)
		clk.Advance(9 * time.Minute)
		wantRenew(t, base, a, clk, kp, "agent-a", 200)
		clk.Advance(2 * time.Minute)
		wantRenew(t, base, a, clk, kp, "agent-a", 401)
	})

	t.Run("expired and replaced by a new enrollment", func(t *testing.T) {
		clk, a, base, kp, _ := setup(t)
		clk.Advance(2 * day)
		enrollAgent(t, a, "agent-a")
		clk.Advance(11 * time.Minute)
		wantRenew(t, base, a, clk, kp, "agent-a", 401)
	})

	t.Run("a CSR for another identity", func(t *testing.T) {
		clk, a, base, kp, _ := setup(t)
		clk.Advance(2 * day)
		wantRenew(t, base, a, clk, kp, "agent-b", 400)
	})

	t.Run("a revocation racing the renewal", func(t *testing.T) {
		clk, a, base, kp, _ := setup(t)
		clk.Advance(2 * day)
		renewHook = func() {
			if _, err := a.Revoke("agent-a"); err != nil {
				t.Error(err)
			}
		}
		t.Cleanup(func() { renewHook = nil })
		wantRenew(t, base, a, clk, kp, "agent-a", 401)
		if n := a.certCount("agent-a"); n != 0 {
			t.Errorf("%d certificates of the revoked identity remain", n)
		}
	})

	t.Run("the certificate without its key", func(t *testing.T) {
		clk, a, base, kp, _ := setup(t)
		clk.Advance(2 * day)
		stolen := &tls.Certificate{Certificate: kp.Certificate, PrivateKey: mustKey(t)}
		body, _ := json.Marshal(RenewRequest{CSRPEM: "x"})
		cl := httpClient(present(t, a, clk, stolen))
		defer cl.CloseIdleConnections()
		resp, err := cl.Post(base+"/renew", "application/json", bytes.NewReader(body))
		if err == nil {
			_ = resp.Body.Close()
			t.Fatalf("a handshake signed by another key answered %d", resp.StatusCode)
		}
		if n := a.certCount("agent-a"); n != 1 {
			t.Errorf("%d certificates, want the one of the enrollment", n)
		}
	})

	// The listener takes any client certificate since #1015, so /enroll must
	// not gain anything from one.
	t.Run("enroll with a junk client certificate", func(t *testing.T) {
		clk, a, base, _, _ := setup(t)
		junk := forge(t, nil, nil, clk, func(*x509.Certificate) {})
		cfg := present(t, a, clk, junk)
		_, csr := csrPEM(t, "agent-a")
		for _, token := range []string{"", "x.y"} {
			if code, _ := post(t, base, "/enroll", cfg, EnrollRequest{Token: token, CSRPEM: csr}); code != 401 {
				t.Errorf("/enroll with the token %q answered %d, want 401", token, code)
			}
		}
		// The identity comes from the token and never from the certificate.
		tok, _, err := a.NewToken("agent-b", time.Minute)
		if err != nil {
			t.Fatal(err)
		}
		if code, _ := post(t, base, "/enroll", cfg, EnrollRequest{Token: tok, CSRPEM: csr}); code != 400 {
			t.Errorf("a CSR for agent-a on a token of agent-b answered %d, want 400", code)
		}
		wantRenew(t, base, a, clk, junk, "agent-a", 401)
	})
}

// An agent that renews again and again, for example because it cannot store
// the answer, leaves no more records than are still of use.
func TestReplacedExpiredRecordsAreDropped(t *testing.T) {
	clk := newClock()
	a, err := Open(Config{Dir: t.TempDir(), Now: clk.Now})
	if err != nil {
		t.Fatal(err)
	}
	_, iss := enrollAgent(t, a, "agent-a")
	enrollAgent(t, a, "agent-off") // expires and is not replaced, so it stays
	cert := parseCert(t, iss.CertPEM)
	_, csr, err := NewCSR("agent-a")
	if err != nil {
		t.Fatal(err)
	}
	for range 10 * 24 { // ten days, a renewal every hour
		clk.Advance(time.Hour)
		next, err := a.Renew(cert, csr)
		if err != nil {
			t.Fatal(err)
		}
		cert = parseCert(t, next.CertPEM)
	}
	// Those of the last 24 hours are not expired, and one more may be kept.
	if n := a.certCount("agent-a"); n > 26 {
		t.Fatalf("%d records of one agent", n)
	}
	if n := a.certCount("agent-off"); n != 1 {
		t.Fatalf("%d records of the agent that was off, want 1", n)
	}
}

// A clock that was set back makes a newer certificate look as if it came from
// the future. It must still end the use of the expired one.
func TestRenewAfterTheClockWasSetBack(t *testing.T) {
	clk := newClock()
	a := newAuthority(t, clk)
	_, iss := enrollAgent(t, a, "agent-a")
	old := parseCert(t, iss.CertPEM)
	_, csr, err := NewCSR("agent-a")
	if err != nil {
		t.Fatal(err)
	}
	clk.Advance(3 * day)
	if _, err := a.Renew(old, csr); err != nil {
		t.Fatal(err)
	}
	clk.Advance(-time.Hour)
	if _, err := a.Renew(old, csr); !errors.Is(err, ErrCertificateInvalid) {
		t.Fatalf("Renew with a newer certificate from the future = %v", err)
	}
}

// The grace does not stretch the CA.
func TestRenewAfterTheCAExpired(t *testing.T) {
	clk := newClock()
	a := newAuthority(t, clk)
	clk.Advance(a.caCert.NotAfter.Sub(clk.Now()) - time.Hour)
	_, iss := enrollAgent(t, a, "agent-a") // capped at the end of the CA
	_, csr, err := NewCSR("agent-a")
	if err != nil {
		t.Fatal(err)
	}
	clk.Advance(2 * time.Hour)
	if _, err := a.Renew(parseCert(t, iss.CertPEM), csr); !errors.Is(err, ErrCertificateInvalid) {
		t.Fatalf("Renew under an expired CA = %v", err)
	}
}

// Two renewals of one expired certificate at the same time both pass the first
// check, and both fall in the window of a lost reply. After it the certificate
// is refused.
func TestConcurrentRenewalsOfAnExpiredCertificate(t *testing.T) {
	clk := newClock()
	a := newAuthority(t, clk)
	_, iss := enrollAgent(t, a, "agent-a")
	old := parseCert(t, iss.CertPEM)
	_, csr, err := NewCSR("agent-a")
	if err != nil {
		t.Fatal(err)
	}
	clk.Advance(2 * day)
	var both sync.WaitGroup
	both.Add(2)
	renewHook = func() { both.Done(); both.Wait() }
	t.Cleanup(func() { renewHook = nil })
	errs := make(chan error, 2)
	for range 2 {
		go func() {
			_, err := a.Renew(old, csr)
			errs <- err
		}()
	}
	for range 2 {
		if err := <-errs; err != nil {
			t.Error(err)
		}
	}
	if n := a.certCount("agent-a"); n != 3 {
		t.Errorf("%d records, want 3", n)
	}
	renewHook = nil
	clk.Advance(11 * time.Minute)
	if _, err := a.Renew(old, csr); !errors.Is(err, ErrCertificateInvalid) {
		t.Errorf("Renew after the window = %v", err)
	}
}

// An authority that restarts after the expiry still knows the certificate,
// also from a state file of 1.0 or 1.1, which holds no not_before.
func TestExpiredRecordSurvivesARestart(t *testing.T) {
	clk := newClock()
	dir := t.TempDir()
	cfg := Config{Dir: dir, Now: clk.Now}
	a, err := Open(cfg)
	if err != nil {
		t.Fatal(err)
	}
	kp, iss := enrollAgent(t, a, "agent-a")

	path := filepath.Join(dir, StateFile)
	data, err := os.ReadFile(path) //nolint:gosec // G304: the test's own temporary directory
	if err != nil {
		t.Fatal(err)
	}
	var st struct {
		Version int              `json:"version"`
		Tokens  []tokenRec       `json:"tokens"`
		Certs   []map[string]any `json:"certs"`
	}
	if err := json.Unmarshal(data, &st); err != nil {
		t.Fatal(err)
	}
	for _, c := range st.Certs {
		delete(c, "not_before")
	}
	if data, err = json.Marshal(st); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(path, data, 0o600); err != nil {
		t.Fatal(err)
	}

	clk.Advance(iss.NotAfter.Add(10 * day).Sub(clk.Now()))
	if a, err = Open(cfg); err != nil {
		t.Fatal(err)
	}
	enrollAgent(t, a, "agent-b") // a write prunes the state
	if a, err = Open(cfg); err != nil {
		t.Fatal(err)
	}
	if got, want := a.ValidIdentities(), []string{"agent-a", "agent-b"}; !slices.Equal(got, want) {
		t.Fatalf("ValidIdentities = %v, want %v", got, want)
	}
	if err := a.Authorize(leafOf(t, kp)); !errors.Is(err, ErrCertificateInvalid) {
		t.Fatalf("Authorize of the expired certificate = %v", err)
	}
	_, csr, err := NewCSR("agent-a")
	if err != nil {
		t.Fatal(err)
	}
	if _, err := a.Renew(leafOf(t, kp), csr); err != nil {
		t.Fatalf("Renew after the restart: %v", err)
	}

	// Past the grace the record is gone.
	clk.Advance(grace)
	enrollAgent(t, a, "agent-c")
	if n := a.certCount("agent-a"); n != 1 { // only the renewed one, still in its grace
		t.Fatalf("%d records of agent-a, want 1", n)
	}
}
