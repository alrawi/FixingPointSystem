// SPDX-License-Identifier: GPL-3.0-only

package app

import (
	"bytes"
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/tls"
	"crypto/x509"
	"encoding/pem"
	"errors"
	"io"
	"log/slog"
	"math/big"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

// writePair writes a self signed certificate for 127.0.0.1 and its key.
func writePair(t *testing.T, dir string, serial int64) (cert, key string, pool *x509.CertPool) {
	t.Helper()
	priv, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		t.Fatal(err)
	}
	tmpl := &x509.Certificate{
		SerialNumber: big.NewInt(serial), NotBefore: time.Now().Add(-time.Hour), NotAfter: time.Now().Add(time.Hour),
		IPAddresses: []net.IP{net.ParseIP("127.0.0.1")}, IsCA: true, BasicConstraintsValid: true,
	}
	der, err := x509.CreateCertificate(rand.Reader, tmpl, tmpl, &priv.PublicKey, priv)
	if err != nil {
		t.Fatal(err)
	}
	keyDER, err := x509.MarshalPKCS8PrivateKey(priv)
	if err != nil {
		t.Fatal(err)
	}
	cert, key = filepath.Join(dir, "cert.pem"), filepath.Join(dir, "key.pem")
	certPEM := pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: der})
	for path, data := range map[string][]byte{cert: certPEM, key: pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: keyDER})} {
		if err := os.WriteFile(path, data, 0o600); err != nil {
			t.Fatal(err)
		}
	}
	pool = x509.NewCertPool()
	pool.AppendCertsFromPEM(certPEM)
	return cert, key, pool
}

func TestHTTPSServesTheSameHandlers(t *testing.T) {
	cfg := testConfig()
	cfg.HTTPSListen = "127.0.0.1:0"
	dir := t.TempDir()
	var pool *x509.CertPool
	cfg.HTTPSCertFile, cfg.HTTPSKeyFile, pool = writePair(t, dir, 1)
	if err := cfg.Validate(); err != nil {
		t.Fatal(err)
	}
	var logs bytes.Buffer
	a := New(cfg, slog.New(slog.NewJSONHandler(&logs, nil)))
	a.Handle("GET /metrics", http.HandlerFunc(func(w http.ResponseWriter, _ *http.Request) { _, _ = io.WriteString(w, "counters") }))
	ctx, cancel := context.WithCancel(context.Background())
	defer cancel()
	ln, err := a.Listen(ctx)
	if err != nil {
		t.Fatal(err)
	}
	hln, err := a.ListenHTTPS(ctx, nil)
	if err != nil {
		t.Fatal(err)
	}
	done := make(chan error, 1)
	go func() { done <- a.Run(ctx, ln, hln) }()
	get := func(pool *x509.CertPool, url string) (int, string, *tls.ConnectionState, error) {
		tr := &http.Transport{TLSClientConfig: &tls.Config{RootCAs: pool, MinVersion: tls.VersionTLS12}, ForceAttemptHTTP2: true, DisableKeepAlives: true}
		res, err := (&http.Client{Transport: tr, Timeout: 5 * time.Second}).Get(url)
		if err != nil {
			return 0, "", nil, err
		}
		defer func() { _ = res.Body.Close() }()
		body, err := io.ReadAll(res.Body)
		return res.StatusCode, string(body), res.TLS, err
	}
	plain, secure := "http://"+ln.Addr().String(), "https://"+hln.Addr().String()
	code, body, state, err := get(pool, secure+HealthPath)
	if err != nil || code != 200 || !strings.Contains(body, "ok") || state.NegotiatedProtocol != "h2" {
		t.Fatalf("HTTPS: %d %q %v %+v", code, body, err, state)
	}
	if code, _, _, err = get(nil, plain+HealthPath); err != nil || code != 200 {
		t.Errorf("plain: %d %v", code, err)
	}
	// The metrics need no token here, which is for this computer only.
	if code, body, _, _ = get(nil, plain+"/metrics"); code != 200 || body != "counters" {
		t.Errorf("plain metrics: %d %q", code, body)
	}
	if code, body, _, _ = get(pool, secure+"/metrics"); code != 403 || !strings.Contains(body, "metrics_token_file") {
		t.Errorf("metrics over HTTPS without a token: %d %q", code, body)
	}

	// A broken renewal keeps the certificate, and a good one is used at once.
	if err := os.WriteFile(cfg.HTTPSCertFile, []byte("half"), 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, _, err = get(pool, secure+HealthPath); err != nil || code != 200 {
		t.Errorf("after a broken renewal: %d %v", code, err)
	}
	_, _, renewed := writePair(t, dir, 2)
	if _, _, state, err = get(renewed, secure+HealthPath); err != nil || state.PeerCertificates[0].SerialNumber.Int64() != 2 {
		t.Errorf("after a renewal: %v", err)
	}
	cancel()
	if err := waitRun(t, done); err != nil {
		t.Errorf("Run = %v", err)
	}
	if !strings.Contains(logs.String(), `"msg":"HTTPS listening"`) {
		t.Errorf("the log does not name the listener: %s", logs.String())
	}
}

func TestHTTPSSettings(t *testing.T) {
	for name, tc := range map[string]struct {
		yaml, want string
	}{
		"own certificate":   {"https_listen: 0.0.0.0:8446\ntls_names: [fps.example]", ""},
		"files":             {"https_listen: 0.0.0.0:8446\nhttps_cert_file: a\nhttps_key_file: b\ninsecure_plain_grpc: true", ""},
		"one address":       {"https_listen: 10.0.0.1:8446", ""},
		"no names":          {"https_listen: 0.0.0.0:8446", "needs tls_names"},
		"no names, no host": {"https_listen: \":8446\"", "needs tls_names"},
		"no port":           {"https_listen: 0.0.0.0", "https_listen"},
		"one file":          {"https_listen: 0.0.0.0:8446\nhttps_cert_file: a", "go together"},
		"files only":        {"https_cert_file: a\nhttps_key_file: b", "needs https_listen"},
		"no authority":      {"https_listen: 0.0.0.0:8446\ninsecure_plain_grpc: true", "no certificate authority"},
	} {
		_, err := ParseConfig([]byte(tc.yaml))
		if tc.want == "" && err != nil || tc.want != "" && (!errors.Is(err, ErrInvalidConfig) || !strings.Contains(err.Error(), tc.want)) {
			t.Errorf("%s: %v", name, err)
		}
	}
	cfg := testConfig()
	cfg.HTTPSListen, cfg.HTTPSCertFile, cfg.HTTPSKeyFile = "127.0.0.1:0", "/nonexistent/c", "/nonexistent/k"
	if _, err := New(cfg, slog.New(slog.DiscardHandler)).ListenHTTPS(context.Background(), nil); !errors.Is(err, ErrInvalidConfig) {
		t.Errorf("missing files: %v", err)
	}
	cfg.HTTPSListen = "fps.example:8446"
	if names := cfg.ServerNames(); names[len(names)-1] != "fps.example" {
		t.Errorf("names %v", names)
	}
	if ln, err := New(testConfig(), slog.New(slog.DiscardHandler)).ListenHTTPS(context.Background(), nil); ln != nil || err != nil {
		t.Errorf("without the setting: %v %v", ln, err)
	}
}
