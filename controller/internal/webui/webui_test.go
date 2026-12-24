// SPDX-License-Identifier: GPL-3.0-only

package webui_test

import (
	"io"
	"io/fs"
	"log/slog"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"sync"
	"testing"
	"testing/fstest"

	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/app"
	"github.com/alrawi/FixingPointSystem/controller/internal/webui"
)

const (
	indexBody = `<!doctype html><div id="root"></div>`
	jsBody    = `console.log("fps")`
	htmlType  = "text/html; charset=utf-8"
	browser   = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8"
)

func builtUI() fstest.MapFS {
	file := func(s string) *fstest.MapFile { return &fstest.MapFile{Data: []byte(s)} }
	return fstest.MapFS{
		".gitignore":             file("*"),
		"index.html":             file(indexBody),
		"favicon.svg":            file("<svg/>"),
		"assets/index-Ab12.js":   file(jsBody),
		"assets/index-Cd34.css":  file("body{}"),
		"assets/font-Ef56.woff2": file("font"),
		"assets/blob-Gh78.bin":   file("blob"),
	}
}

// newServer serves the routes of a controller, with every API operation
// unimplemented, and the UI in files.
func newServer(t *testing.T, files fs.FS) *httptest.Server {
	t.Helper()
	logger := slog.New(slog.NewTextHandler(io.Discard, nil))
	a := app.New(app.DefaultConfig(), logger)
	tokens, err := api.NewStaticTokens(map[string]api.Scope{"read-token": api.ScopeRead})
	if err != nil {
		t.Fatal(err)
	}
	api.New(api.Unimplemented{}, tokens, logger).Mount(a)
	a.HandleUnrouted(func(next http.Handler) http.Handler { return webui.New(files, next) })
	srv := httptest.NewServer(a.Handler())
	t.Cleanup(srv.Close)
	return srv
}

type answer struct {
	status int
	header http.Header
	body   string
}

// send writes the request line as given, so that no client cleans the path.
func send(t *testing.T, srv *httptest.Server, method, target, accept string) answer {
	t.Helper()
	req, err := http.NewRequestWithContext(t.Context(), method, srv.URL, nil)
	if err != nil {
		t.Fatal(err)
	}
	req.URL.Opaque = target
	if accept != "" {
		req.Header.Set("Accept", accept)
	}
	client := &http.Client{CheckRedirect: func(*http.Request, []*http.Request) error { return http.ErrUseLastResponse }}
	resp, err := client.Do(req)
	if err != nil {
		t.Fatal(err)
	}
	defer func() { _ = resp.Body.Close() }()
	body, err := io.ReadAll(resp.Body)
	if err != nil {
		t.Fatal(err)
	}
	return answer{resp.StatusCode, resp.Header, string(body)}
}

func TestFilesAndFallback(t *testing.T) {
	srv := newServer(t, builtUI())
	const long, check = "public, max-age=31536000, immutable", "no-cache"
	for _, tc := range []struct {
		method, path, accept string
		status               int
		contentType, cache   string
		body                 string
	}{
		{"GET", "/", "", 200, htmlType, check, indexBody},
		{"GET", "/?x=1", browser, 200, htmlType, check, indexBody},
		{"GET", "/index.html", "", 200, htmlType, check, indexBody},
		{"HEAD", "/", "", 200, htmlType, check, ""},
		{"GET", "/favicon.svg", "", 200, "image/svg+xml", check, "<svg/>"},
		{"GET", "/assets/index-Ab12.js", "*/*", 200, "text/javascript; charset=utf-8", long, jsBody},
		{"HEAD", "/assets/index-Ab12.js", "*/*", 200, "text/javascript; charset=utf-8", long, ""},
		{"GET", "/assets/index-Cd34.css", "", 200, "text/css; charset=utf-8", long, "body{}"},
		{"GET", "/assets/font-Ef56.woff2", "", 200, "font/woff2", long, "font"},
		{"GET", "/assets/blob-Gh78.bin", "", 200, "application/octet-stream", long, "blob"},
		// Pages of the application, among them one that ends in a module version.
		{"GET", "/runs", browser, 200, htmlType, check, indexBody},
		{"GET", "/runs/run_1/report", browser, 200, htmlType, check, indexBody},
		{"GET", "/configs/new/", browser, 200, htmlType, check, indexBody},
		{"GET", "/modules/http1/1.0.0", browser, 200, htmlType, check, indexBody},
		{"GET", "/modules/http1/1.0.0-rc.1", browser, 200, htmlType, check, indexBody},
		{"HEAD", "/agents", browser, 200, htmlType, check, ""},
		{"GET", "/v1x", browser, 200, htmlType, check, indexBody},
	} {
		got := send(t, srv, tc.method, tc.path, tc.accept)
		if got.status != tc.status || got.body != tc.body ||
			got.header.Get("Content-Type") != tc.contentType || got.header.Get("Cache-Control") != tc.cache {
			t.Errorf("%s %s = %d %q %q %q", tc.method, tc.path, got.status,
				got.header.Get("Content-Type"), got.header.Get("Cache-Control"), got.body)
		}
		checkSecurityHeaders(t, tc.path, got.header)
	}
}

func checkSecurityHeaders(t *testing.T, path string, h http.Header) {
	t.Helper()
	for name, want := range map[string]string{
		"X-Content-Type-Options": "nosniff",
		"Referrer-Policy":        "no-referrer",
		"X-Frame-Options":        "DENY",
	} {
		if got := h.Get(name); got != want {
			t.Errorf("%s: %s = %q, want %q", path, name, got, want)
		}
	}
}

func TestMissingFilesAndDirectories(t *testing.T) {
	srv := newServer(t, builtUI())
	for _, tc := range []struct{ path, accept string }{
		{"/assets/gone.js", browser},
		{"/assets/gone", browser},
		{"/assets", browser},
		{"/assets/", browser},
		{"/favicon.ico", browser},
		{"/runs/app.JS", browser},
		{"/.gitignore", browser},
		{"/runs", ""},
		{"/runs", "*/*"},
		{"/runs", "application/json"},
	} {
		got := send(t, srv, http.MethodGet, tc.path, tc.accept)
		if got.status != http.StatusNotFound || got.body != "404 page not found\n" {
			t.Errorf("GET %s (Accept %q) = %d %q", tc.path, tc.accept, got.status, got.body)
		}
		checkSecurityHeaders(t, tc.path, got.header)
	}
}

func TestNoWayOutOfTheDirectory(t *testing.T) {
	srv := newServer(t, builtUI())
	for _, path := range []string{
		"/%2e%2e/secret",
		"/assets/%2e%2e/index.html",
		"/assets/%2E%2E%2F%2E%2E%2Fetc/passwd",
		"/assets/..%2findex.html",
		"/assets/..%5c..%5cetc",
		"/assets%5cindex-Ab12.js",
		"/%2e/index.html",
		"/%2f/index.html",
		"/assets/index-Ab12.js%00",
		"/../etc/passwd",
		"//index.html",
	} {
		got := send(t, srv, http.MethodGet, path, browser)
		if got.status != http.StatusNotFound {
			t.Errorf("GET %s = %d %q, want 404", path, got.status, got.body)
		}
	}
}

func TestAPIAndRoutesAreUnchanged(t *testing.T) {
	with, without := newServer(t, builtUI()), newServer(t, fstest.MapFS{})
	// The answers of a controller with a UI and of one without it are the same.
	for _, tc := range []struct {
		method, path string
		status       int
	}{
		{"GET", "/v1/unknown", 404},
		{"HEAD", "/v1/unknown", 404},
		{"GET", "/v1/", 404},
		{"GET", "/v1", 301},
		{"GET", "/v1%2Fcapabilities", 404},
		{"GET", "/v1/%2e%2e/x", 404},
		{"GET", "/v1/capabilities", 401},
		{"PATCH", "/v1/capabilities", 405},
		{"GET", "/healthz", 200},
		{"POST", "/healthz", 405},
		{"POST", "/runs", 404},
	} {
		got, plain := send(t, with, tc.method, tc.path, browser), send(t, without, tc.method, tc.path, browser)
		if got.status != tc.status || got.status != plain.status || got.body != plain.body ||
			got.header.Get("Content-Type") != plain.header.Get("Content-Type") {
			t.Errorf("%s %s = %d %q, without a UI %d %q, want %d",
				tc.method, tc.path, got.status, got.body, plain.status, plain.body, tc.status)
		}
	}
	got := send(t, with, http.MethodGet, "/v1/unknown", browser)
	if got.header.Get("Content-Type") != api.ProblemContentType || !strings.Contains(got.body, "no operation matches GET /v1/unknown") {
		t.Errorf("GET /v1/unknown = %q %q, want the problem of the API", got.header.Get("Content-Type"), got.body)
	}
}

func TestBuildWithoutUI(t *testing.T) {
	srv := newServer(t, fstest.MapFS{".gitignore": &fstest.MapFile{Data: []byte("*")}})
	got := send(t, srv, http.MethodGet, "/", browser)
	if got.status != http.StatusOK || got.body != webui.NotBuiltText ||
		got.header.Get("Content-Type") != "text/plain; charset=utf-8" {
		t.Errorf("GET / = %d %q %q", got.status, got.header.Get("Content-Type"), got.body)
	}
	checkSecurityHeaders(t, "/", got.header)
	for _, path := range []string{"/runs", "/index.html", "/.gitignore"} {
		if got := send(t, srv, http.MethodGet, path, browser); got.status != http.StatusNotFound {
			t.Errorf("GET %s = %d, want 404", path, got.status)
		}
	}
}

func TestConcurrentRequests(t *testing.T) {
	srv := newServer(t, builtUI())
	var wg sync.WaitGroup
	for range 8 {
		wg.Add(1)
		go func() {
			defer wg.Done()
			for _, path := range []string{"/", "/assets/index-Ab12.js", "/v1/unknown"} {
				resp, err := http.Get(srv.URL + path)
				if err != nil {
					t.Error(err)
					return
				}
				_ = resp.Body.Close()
			}
		}()
	}
	wg.Wait()
}

// The UI that this test binary embeds is what a controller built from this
// checkout serves. A release sets FPS_REQUIRE_UI=1 after controller/build-ui.sh,
// so that it cannot ship a controller without the UI.
func TestEmbeddedFiles(t *testing.T) {
	files := webui.Files()
	if !webui.Available(files) {
		if os.Getenv("FPS_REQUIRE_UI") == "1" {
			t.Fatal("FPS_REQUIRE_UI=1, and no UI is embedded: run controller/build-ui.sh first")
		}
		return
	}
	index, err := fs.ReadFile(files, "index.html")
	if err != nil {
		t.Fatal(err)
	}
	// Every file that the page names is in the build.
	for _, part := range strings.Split(string(index), `"`) {
		if name, ok := strings.CutPrefix(part, "/assets/"); ok {
			if _, err := fs.Stat(files, "assets/"+name); err != nil {
				t.Errorf("index.html names %s: %v", part, err)
			}
		}
	}
}
