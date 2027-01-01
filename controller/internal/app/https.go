// SPDX-License-Identifier: GPL-3.0-only

package app

import (
	"context"
	"crypto/tls"
	"fmt"
	"log/slog"
	"net"
	"net/http"
	"os"
	"sync"
	"time"

	"golang.org/x/net/netutil"
)

const (
	// metricsPath is the path of the Prometheus exposition.
	metricsPath = "/metrics"
	// idleTimeout is how long a connection may wait for its next request.
	idleTimeout = 2 * time.Minute
	// maxHTTPSConns bounds the connections of https_listen, so that they never
	// use up the descriptors that the services for the agents need.
	maxHTTPSConns = 512
)

// ListenHTTPS opens the listener of https_listen, or returns nil without an
// error when the setting is empty. The certificate comes from https_cert_file
// and https_key_file, or from own when they are not set, which is the
// certificate authority of the controller.
func (a *App) ListenHTTPS(ctx context.Context, own func() (*tls.Config, error)) (net.Listener, error) {
	if a.cfg.HTTPSListen == "" {
		return nil, nil
	}
	var cfg *tls.Config
	if a.cfg.HTTPSCertFile != "" {
		files := &certFiles{cert: a.cfg.HTTPSCertFile, key: a.cfg.HTTPSKeyFile, logger: a.logger}
		if _, err := files.get(nil); err != nil {
			return nil, err
		}
		cfg = &tls.Config{MinVersion: tls.VersionTLS12, NextProtos: []string{"h2", "http/1.1"}, GetCertificate: files.get}
	} else {
		var err error
		if cfg, err = own(); err != nil {
			return nil, fmt.Errorf("the certificate for https_listen: %w", err)
		}
	}
	var lc net.ListenConfig
	ln, err := lc.Listen(ctx, "tcp", a.cfg.HTTPSListen)
	if err != nil {
		return nil, fmt.Errorf("listen on %s: %w", a.cfg.HTTPSListen, err)
	}
	return tls.NewListener(netutil.LimitListener(ln, maxHTTPSConns), cfg), nil
}

// certFiles reads a certificate and its key again when one of the files
// changed, so a renewed certificate needs no restart.
type certFiles struct {
	cert, key string
	logger    *slog.Logger

	mu     sync.Mutex
	loaded *tls.Certificate
	seen   [2]stamp
}

// stamp tells one content of a file from the next.
type stamp struct {
	mod  time.Time
	size int64
}

// get returns the certificate. When the files changed and do not hold a pair,
// for example in the middle of a renewal, it keeps the one before.
func (c *certFiles) get(*tls.ClientHelloInfo) (*tls.Certificate, error) {
	c.mu.Lock()
	defer c.mu.Unlock()
	var now [2]stamp
	for i, path := range []string{c.cert, c.key} {
		if st, err := os.Stat(path); err == nil {
			now[i] = stamp{st.ModTime(), st.Size()}
		}
	}
	if c.loaded != nil && now == c.seen {
		return c.loaded, nil
	}
	pair, err := tls.LoadX509KeyPair(c.cert, c.key)
	switch {
	case err == nil:
		c.loaded = &pair
		c.logger.Info("HTTPS certificate read", "file", c.cert, "valid_until", pair.Leaf.NotAfter.UTC().Format(time.RFC3339))
	case c.loaded == nil:
		return nil, fmt.Errorf("%w: https_cert_file and https_key_file: %w", ErrInvalidConfig, err)
	default:
		c.logger.Warn("the changed HTTPS certificate cannot be used, the one before stays", "error", err)
	}
	c.seen = now
	return c.loaded, nil
}

// guardMetrics refuses GET /metrics on a connection with TLS unless the endpoint
// has a token. The plain listener is meant for this computer and its endpoint
// may be open, and https_listen is meant for others.
func (a *App) guardMetrics(next http.Handler) http.Handler {
	if a.cfg.HTTPSListen == "" || a.cfg.MetricsTokenFile != "" {
		return next
	}
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.TLS != nil && r.URL.Path == metricsPath {
			http.Error(w, "set metrics_token_file to serve the metrics over HTTPS", http.StatusForbidden)
			return
		}
		next.ServeHTTP(w, r)
	})
}
