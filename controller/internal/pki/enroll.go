// SPDX-License-Identifier: GPL-3.0-only

package pki

import (
	"crypto"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/sha256"
	"crypto/subtle"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"encoding/pem"
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"strings"
	"time"
)

// Limits of enrollment tokens.
const (
	// DefaultTokenTTL is the lifetime of a token when NewToken gets 0.
	DefaultTokenTTL = time.Hour
	// MaxTokenTTL caps the lifetime of a token.
	MaxTokenTTL = 7 * 24 * time.Hour
	// tokenKeep is how long an expired token stays in the state, so that a
	// late reuse reports expiry and not an unknown token.
	tokenKeep = 24 * time.Hour
)

// tokenRec is one enrollment token. The state keeps the SHA-256 digest of the
// secret and never the secret.
type tokenRec struct {
	ID      string    `json:"id"`
	Hash    string    `json:"hash"`
	AgentID string    `json:"agent_id"`
	Expires time.Time `json:"expires"`
	Used    time.Time `json:"used,omitzero"`
}

// certRec is a certificate that was issued and not revoked. NotBefore is
// zero in a record that 1.0 or 1.1 wrote.
type certRec struct {
	Serial    string    `json:"serial"`
	AgentID   string    `json:"agent_id"`
	NotBefore time.Time `json:"not_before,omitzero"`
	NotAfter  time.Time `json:"not_after"`
}

type stateFile struct {
	Version int        `json:"version"`
	Tokens  []tokenRec `json:"tokens"`
	Certs   []certRec  `json:"certs"`
}

// Issued is the result of Enroll and Renew.
type Issued struct {
	// AgentID is the identity in the certificate subject.
	AgentID string `json:"agent_id"`
	// CertPEM is the client certificate.
	CertPEM []byte `json:"-"`
	// CAPEM is the CA certificate that the agent trusts for the controller.
	CAPEM []byte `json:"-"`
	// NotBefore and NotAfter bound the validity of the certificate.
	NotBefore time.Time `json:"not_before"`
	NotAfter  time.Time `json:"not_after"`
	// Serial is the certificate serial number in hex.
	Serial string `json:"serial"`
}

// RenewAt returns the time from which an agent should renew, which is when a
// third of the lifetime remains.
func (i *Issued) RenewAt() time.Time { return RenewAt(i.NotBefore, i.NotAfter) }

// RenewAt returns the time from which an agent should renew a certificate
// with the given validity, which is when a third of the lifetime remains.
func RenewAt(notBefore, notAfter time.Time) time.Time {
	return notAfter.Add(-notAfter.Sub(notBefore) / 3)
}

// NewToken creates a single use enrollment token for agentID that expires after
// ttl, which defaults to DefaultTokenTTL and has the cap MaxTokenTTL. The
// token has the form id.secret. The controller stores only a digest of the
// secret, so this return value is the only copy; the operator hands it to the
// agent once. A token for a revoked identity is allowed, and it re-enrolls the
// agent.
func (a *Authority) NewToken(agentID string, ttl time.Duration) (string, time.Time, error) {
	if !ValidID(agentID) {
		return "", time.Time{}, ErrInvalidID
	}
	if ttl <= 0 {
		ttl = DefaultTokenTTL
	}
	if ttl > MaxTokenTTL {
		return "", time.Time{}, fmt.Errorf("pki: token lifetime %s exceeds the maximum %s", ttl, MaxTokenTTL)
	}
	var idb [8]byte
	var sec [32]byte
	if _, err := rand.Read(idb[:]); err != nil {
		return "", time.Time{}, fmt.Errorf("pki: token: %w", err)
	}
	if _, err := rand.Read(sec[:]); err != nil {
		return "", time.Time{}, fmt.Errorf("pki: token: %w", err)
	}
	id := hex.EncodeToString(idb[:])
	secret := base64.RawURLEncoding.EncodeToString(sec[:])
	digest := sha256.Sum256([]byte(secret))

	a.mu.Lock()
	defer a.mu.Unlock()
	now := a.now()
	rec := &tokenRec{ID: id, Hash: hex.EncodeToString(digest[:]), AgentID: agentID, Expires: now.Add(ttl)}
	a.tokens[id] = rec
	if err := a.saveLocked(); err != nil {
		delete(a.tokens, id)
		return "", time.Time{}, err
	}
	return id + "." + secret, rec.Expires, nil
}

// Enroll exchanges a token for a client certificate. It checks the token, the
// CSR, and the expiry, marks the token used, and issues a certificate for the
// agent identity that the token names. The CSR must hold a P-256 or P-384
// ECDSA key and a valid signature, and its subject must be empty or name the
// same identity. The CSR fields other than the public key are never copied.
//
// A token fails with ErrInvalidToken when it is unknown or wrong, with
// ErrTokenUsed or ErrTokenExpired when its secret matched but it cannot be
// used, and a token that fails never reveals which identity it was for.
func (a *Authority) Enroll(token string, csrDER []byte) (*Issued, error) {
	id, secret, wellFormed := splitToken(token)
	a.mu.Lock()
	defer a.mu.Unlock()
	now := a.now()

	rec := a.tokens[id]
	// Compare digests of equal length in constant time. An unknown id is
	// compared against a zero digest, so the work does not depend on whether
	// the id exists.
	var want [sha256.Size]byte
	known := rec != nil
	if known {
		if b, err := hex.DecodeString(rec.Hash); err == nil && len(b) == sha256.Size {
			copy(want[:], b)
		} else {
			known = false
		}
	}
	got := sha256.Sum256([]byte(secret))
	match := subtle.ConstantTimeCompare(got[:], want[:]) == 1
	if !wellFormed || !known || !match {
		return nil, ErrInvalidToken
	}
	if !rec.Used.IsZero() {
		return nil, ErrTokenUsed
	}
	if !now.Before(rec.Expires) {
		return nil, ErrTokenExpired
	}
	pub, err := checkCSR(csrDER, rec.AgentID)
	if err != nil {
		return nil, err // the token stays unused
	}
	rec.Used = now
	issued, cert, err := a.issueLocked(rec.AgentID, pub)
	if err == nil {
		err = a.saveLocked()
	}
	if err != nil {
		rec.Used = time.Time{}
		if cert != nil {
			delete(a.certs, serialHex(cert))
		}
		return nil, err
	}
	if a.cfg.OnEnroll != nil {
		a.cfg.OnEnroll(rec.AgentID)
	}
	return issued, nil
}

// lostReply is how long after a renewal the expired certificate that asked for
// it may ask again, because the answer can get lost on the way.
const lostReply = 10 * time.Minute

// settled reports that a certificate was issued too long ago for an older,
// expired one of the identity to renew as the retry of a lost reply.
func settled(r certRec, now time.Time) bool {
	return r.NotBefore.IsZero() || now.Sub(r.NotBefore.Add(clockSkew)) >= lostReply
}

// renewHook runs in Renew between the authorization of the presented
// certificate and issuance. Only tests set it, to run a revocation in that gap.
var renewHook func()

// Renew issues a new certificate for the identity of a certificate that the
// agent presented on a TLS connection. It verifies the presented certificate
// itself against the CA, because the enrollment listener verifies no chain.
// The certificate may have expired at most Config.RenewGrace ago, so an agent
// that was off or asleep comes back by itself (bug #1015). A foreign, revoked,
// or older than that certificate fails; the agent then enrolls again with a
// new token. An expired certificate also fails once a newer one of the same
// identity is older than 10 minutes. The old certificate stays valid until it
// expires or Revoke ends the identity, which lets an agent that lost the reply
// retry.
func (a *Authority) Renew(presented *x509.Certificate, csrDER []byte) (*Issued, error) {
	if presented == nil {
		return nil, ErrCertificateInvalid
	}
	if err := a.verifyForRenew(presented); err != nil {
		return nil, err
	}
	a.mu.Lock()
	err := a.renewableLocked(presented)
	a.mu.Unlock()
	if err != nil {
		return nil, err
	}
	pub, err := checkCSR(csrDER, AgentID(presented))
	if err != nil {
		return nil, err
	}
	if renewHook != nil {
		renewHook()
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	// The lock was released, so Revoke may have ended the identity since
	// (issue #450). Check the record again under the lock that issuance
	// holds, or the replacement would outlive the revocation.
	if err := a.renewableLocked(presented); err != nil {
		return nil, err
	}
	issued, cert, err := a.issueLocked(AgentID(presented), pub)
	if err == nil {
		err = a.saveLocked()
	}
	if err != nil {
		if cert != nil {
			delete(a.certs, serialHex(cert))
		}
		return nil, err
	}
	return issued, nil
}

// verifyForRenew checks that the CA signed the certificate for client
// authentication and that the time allows a renewal. It is Authorize with one
// check relaxed, and only /renew uses it.
func (a *Authority) verifyForRenew(c *x509.Certificate) error {
	now := a.now()
	// Relaxed: the chain is verified at the last second of the certificate
	// when that lies in the past, so an expiry alone does not fail it. The
	// signature, the CA, and the usage are checked as always, and the grace
	// below bounds how long ago the expiry may be.
	at := c.NotAfter.Add(-time.Second)
	if now.Before(at) {
		at = now
	}
	_, err := c.Verify(x509.VerifyOptions{
		Roots:       a.pool,
		CurrentTime: at,
		KeyUsages:   []x509.ExtKeyUsage{x509.ExtKeyUsageClientAuth},
	})
	switch {
	case err != nil:
		return fmt.Errorf("%w: %w", ErrCertificateInvalid, err)
	case now.Before(c.NotBefore):
		return fmt.Errorf("%w: not valid yet", ErrCertificateInvalid)
	case now.After(c.NotAfter.Add(a.cfg.RenewGrace)):
		return fmt.Errorf("%w: expired too long ago to renew", ErrCertificateInvalid)
	case !now.Before(a.caCert.NotAfter):
		// The past CurrentTime above must not stretch the CA itself.
		return fmt.Errorf("%w: the CA expired", ErrCertificateInvalid)
	}
	return nil
}

// renewableLocked checks the presented certificate against the records. The
// caller holds a.mu.
func (a *Authority) renewableLocked(c *x509.Certificate) error {
	serial := serialHex(c)
	rec, ok := a.certs[serial]
	// Revoke deletes the records, so this refuses a revoked identity whether
	// or not its certificate also expired. The expiry must match too: it ties
	// the record to this certificate and not only to its serial number.
	if !ok || rec.AgentID != AgentID(c) || !rec.NotAfter.Equal(c.NotAfter) {
		return ErrRevoked
	}
	now := a.now()
	if !now.After(c.NotAfter) {
		return nil
	}
	// An expired certificate is accepted only while the identity has not
	// moved on. A newer certificate means that somebody else renewed with it
	// or that this is an old copy, unless the answer was lost a moment ago.
	// Every newer one must be that young, so retries do not extend the window.
	for s, other := range a.certs {
		if s == serial || other.AgentID != rec.AgentID || !other.NotAfter.After(rec.NotAfter) {
			continue
		}
		// A certificate from the future, on a clock that was set back, is
		// not young either: its negative age would pass for ever.
		age := now.Sub(other.NotBefore.Add(clockSkew))
		if settled(other, now) || age < -clockSkew {
			return fmt.Errorf("%w: expired, and a newer certificate of this identity exists", ErrCertificateInvalid)
		}
	}
	return nil
}

// Authorize reports whether the controller accepts a client certificate. The
// certificate must chain to the CA with the client authentication usage and be
// inside its validity, and the CA must have issued it and not revoked its
// identity. The TLS configs call it for every handshake, and the agent manager
// may call it again for long lived streams.
func (a *Authority) Authorize(c *x509.Certificate) error {
	if c == nil {
		return ErrCertificateInvalid
	}
	_, err := c.Verify(x509.VerifyOptions{
		Roots:       a.pool,
		CurrentTime: a.now(),
		KeyUsages:   []x509.ExtKeyUsage{x509.ExtKeyUsageClientAuth},
	})
	if err != nil {
		return fmt.Errorf("%w: %w", ErrCertificateInvalid, err)
	}
	a.mu.Lock()
	defer a.mu.Unlock()
	rec, ok := a.certs[serialHex(c)]
	if !ok || rec.AgentID != AgentID(c) {
		return ErrRevoked
	}
	return nil
}

// Revoked reports whether a revocation ended the certificate c of a connection
// that is open. The handshake checks a certificate once, so each call of an
// agent asks again. It does not look at the validity, which is the matter of
// the caller. saveLocked forgets an expired certificate that a newer one
// replaced, and a long run can still use its connection, so an expired one that
// is not on record is revoked only when its identity has no certificate left.
func (a *Authority) Revoked(c *x509.Certificate) bool {
	id := AgentID(c)
	a.mu.Lock()
	defer a.mu.Unlock()
	if rec, ok := a.certs[serialHex(c)]; ok {
		return rec.AgentID != id
	}
	if !a.now().After(c.NotAfter) {
		return true
	}
	for _, rec := range a.certs {
		if rec.AgentID == id {
			return false
		}
	}
	return true
}

// Revoke ends an agent identity. Every certificate of the identity stops being
// accepted at once, its unused tokens are deleted, and it cannot renew. The
// agent can enroll again only with a token that NewToken creates afterwards.
// Revoke returns the number of certificates that it ended and runs
// Config.OnRevoke, so the caller can close the open session, because a
// certificate is checked at the handshake only.
func (a *Authority) Revoke(agentID string) (int, error) {
	a.mu.Lock()
	n := 0
	for s, r := range a.certs {
		if r.AgentID == agentID {
			delete(a.certs, s)
			n++
		}
	}
	for id, t := range a.tokens {
		if t.AgentID == agentID && t.Used.IsZero() {
			delete(a.tokens, id)
		}
	}
	err := a.saveLocked()
	a.mu.Unlock()
	if err != nil {
		return n, err
	}
	if a.cfg.OnRevoke != nil {
		a.cfg.OnRevoke(agentID)
	}
	return n, nil
}

// issueLocked signs a client certificate and records its serial. The caller
// holds a.mu and saves the state.
func (a *Authority) issueLocked(agentID string, pub crypto.PublicKey) (*Issued, *x509.Certificate, error) {
	serial, err := newSerial()
	if err != nil {
		return nil, nil, err
	}
	now := a.now()
	tmpl := &x509.Certificate{
		SerialNumber:          serial,
		Subject:               pkix.Name{CommonName: agentID},
		NotBefore:             now.Add(-clockSkew),
		NotAfter:              now.Add(a.cfg.ClientLifetime),
		KeyUsage:              x509.KeyUsageDigitalSignature,
		ExtKeyUsage:           []x509.ExtKeyUsage{x509.ExtKeyUsageClientAuth},
		BasicConstraintsValid: true,
	}
	// The leaf may not outlive the CA.
	if tmpl.NotAfter.After(a.caCert.NotAfter) {
		tmpl.NotAfter = a.caCert.NotAfter
	}
	der, err := x509.CreateCertificate(rand.Reader, tmpl, a.caCert, pub, a.caKey)
	if err != nil {
		return nil, nil, fmt.Errorf("pki: sign certificate: %w", err)
	}
	cert, err := x509.ParseCertificate(der)
	if err != nil {
		return nil, nil, err
	}
	a.certs[serialHex(cert)] = certRec{Serial: serialHex(cert), AgentID: agentID, NotBefore: cert.NotBefore, NotAfter: cert.NotAfter}
	return &Issued{
		AgentID:   agentID,
		CertPEM:   pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der}),
		CAPEM:     a.CACertPEM(),
		NotBefore: cert.NotBefore,
		NotAfter:  cert.NotAfter,
		Serial:    serialHex(cert),
	}, cert, nil
}

// checkCSR validates a CSR and returns its public key.
func checkCSR(der []byte, agentID string) (crypto.PublicKey, error) {
	csr, err := x509.ParseCertificateRequest(der)
	if err != nil {
		return nil, fmt.Errorf("%w: %w", ErrInvalidCSR, err)
	}
	if err := csr.CheckSignature(); err != nil {
		return nil, fmt.Errorf("%w: signature: %w", ErrInvalidCSR, err)
	}
	pub, ok := csr.PublicKey.(*ecdsa.PublicKey)
	if !ok || (pub.Curve != elliptic.P256() && pub.Curve != elliptic.P384()) {
		return nil, fmt.Errorf("%w: the key must be ECDSA on P-256 or P-384", ErrInvalidCSR)
	}
	if cn := csr.Subject.CommonName; cn != "" && cn != agentID {
		return nil, fmt.Errorf("%w: the subject names a different identity", ErrInvalidCSR)
	}
	return pub, nil
}

// NewCSR generates a P-256 key and a CSR for agentID. It serves Go clients and
// tests; the agent does the same with its own library. The key is returned as
// PEM (PKCS#8) and the CSR as DER.
func NewCSR(agentID string) (keyPEM, csrDER []byte, err error) {
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		return nil, nil, err
	}
	csrDER, err = x509.CreateCertificateRequest(rand.Reader, &x509.CertificateRequest{
		Subject: pkix.Name{CommonName: agentID},
	}, key)
	if err != nil {
		return nil, nil, err
	}
	kd, err := x509.MarshalPKCS8PrivateKey(key)
	if err != nil {
		return nil, nil, err
	}
	return pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: kd}), csrDER, nil
}

// splitToken splits id.secret. A malformed token yields empty parts.
func splitToken(token string) (id, secret string, ok bool) {
	id, secret, ok = strings.Cut(token, ".")
	if !ok || id == "" || secret == "" || strings.Contains(secret, ".") || len(token) > 256 {
		return "", "", false
	}
	return id, secret, true
}

// loadState reads state.json. A damaged file ends Open, because dropping it
// would silently revoke or resurrect identities.
func (a *Authority) loadState() error {
	data, err := os.ReadFile(filepath.Join(a.cfg.Dir, StateFile))
	if errors.Is(err, fs.ErrNotExist) {
		return nil
	}
	if err != nil {
		return fmt.Errorf("pki: read state: %w", err)
	}
	var st stateFile
	if err := json.Unmarshal(data, &st); err != nil {
		return fmt.Errorf("pki: parse %s: %w", StateFile, err)
	}
	if st.Version != 1 {
		return fmt.Errorf("pki: %s has version %d, want 1", StateFile, st.Version)
	}
	for i := range st.Tokens {
		t := st.Tokens[i]
		if b, err := hex.DecodeString(t.Hash); err != nil || len(b) != sha256.Size || t.ID == "" || !ValidID(t.AgentID) {
			return fmt.Errorf("pki: %s holds a damaged token entry", StateFile)
		}
		a.tokens[t.ID] = &t
	}
	for _, c := range st.Certs {
		a.certs[c.Serial] = c
	}
	return nil
}

// saveLocked prunes the state and writes it with mode 0600 through a rename,
// so a crash leaves either the old file or the new one. The caller holds a.mu.
func (a *Authority) saveLocked() error {
	if a.cfg.Dir == "" {
		return nil
	}
	now := a.now()
	st := stateFile{Version: 1, Tokens: []tokenRec{}, Certs: []certRec{}}
	for id, t := range a.tokens {
		if now.After(t.Expires.Add(tokenKeep)) {
			delete(a.tokens, id)
			continue
		}
		st.Tokens = append(st.Tokens, *t)
	}
	// The latest expiry of the settled certificates of each identity.
	newest := map[string]time.Time{}
	for _, c := range a.certs {
		if settled(c, now) && c.NotAfter.After(newest[c.AgentID]) {
			newest[c.AgentID] = c.NotAfter
		}
	}
	for s, c := range a.certs {
		// Kept past the expiry, because /renew needs the record. An expired
		// one that a settled certificate replaced never renews again
		// (renewableLocked), so it goes, or an agent that renews often would
		// leave a month of records.
		replaced := now.After(c.NotAfter) && newest[c.AgentID].After(c.NotAfter)
		if replaced || now.After(c.NotAfter.Add(a.cfg.RenewGrace)) {
			delete(a.certs, s)
			continue
		}
		st.Certs = append(st.Certs, c)
	}
	data, err := json.MarshalIndent(st, "", "  ")
	if err != nil {
		return err
	}
	tmp, err := os.CreateTemp(a.cfg.Dir, StateFile+".tmp-*")
	if err != nil {
		return fmt.Errorf("pki: save state: %w", err)
	}
	defer func() { _ = os.Remove(tmp.Name()) }()
	if err := tmp.Chmod(0o600); err != nil {
		_ = tmp.Close()
		return fmt.Errorf("pki: save state: %w", err)
	}
	if _, err := tmp.Write(data); err != nil {
		_ = tmp.Close()
		return fmt.Errorf("pki: save state: %w", err)
	}
	if err := tmp.Sync(); err != nil {
		_ = tmp.Close()
		return fmt.Errorf("pki: save state: %w", err)
	}
	if err := tmp.Close(); err != nil {
		return fmt.Errorf("pki: save state: %w", err)
	}
	if err := os.Rename(tmp.Name(), filepath.Join(a.cfg.Dir, StateFile)); err != nil {
		return fmt.Errorf("pki: save state: %w", err)
	}
	return nil
}
