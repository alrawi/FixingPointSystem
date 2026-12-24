// SPDX-License-Identifier: GPL-3.0-only

// Package webui serves the built web UI of ui/ from the controller binary.
//
// controller/build-ui.sh copies ui/dist into the dist directory of this package
// before go build. A checkout without that step holds only dist/.gitignore, so
// it compiles, and the controller then says that the UI is not in the build.
//
// The files are public. They hold no data: the UI reads everything through the
// /v1 API, which checks the token of each request.
package webui

import (
	"bytes"
	"embed"
	"io"
	"io/fs"
	"net/http"
	"path"
	"strings"
	"time"
)

//go:embed all:dist
var embedded embed.FS

// Files returns the UI files that this binary holds. In a build without the UI
// there is no index.html among them.
func Files() fs.FS {
	sub, err := fs.Sub(embedded, "dist")
	if err != nil {
		panic(err) // "dist" is a valid path, so fs.Sub cannot fail
	}
	return sub
}

const (
	indexFile = "index.html"
	// assetsDir holds the files whose names carry a hash of their content.
	assetsDir = "assets"

	// NotBuiltText is the answer to GET / in a build without the UI.
	NotBuiltText = "The web UI is not in this build of fps-controller. The API is under /v1.\n" +
		"Run controller/build-ui.sh and build the controller again to include the UI.\n"

	cacheAsset = "public, max-age=31536000, immutable"
	cacheCheck = "no-cache"
)

// contentTypes maps the extension of a UI file to its Content-Type. The table
// is fixed, so the answer does not depend on the mime files of the host. It is
// also the list of extensions that mark a request as one for a file.
var contentTypes = map[string]string{
	".css":         "text/css; charset=utf-8",
	".gif":         "image/gif",
	".html":        "text/html; charset=utf-8",
	".ico":         "image/x-icon",
	".jpeg":        "image/jpeg",
	".jpg":         "image/jpeg",
	".js":          "text/javascript; charset=utf-8",
	".json":        "application/json",
	".map":         "application/json",
	".mjs":         "text/javascript; charset=utf-8",
	".png":         "image/png",
	".svg":         "image/svg+xml",
	".ttf":         "font/ttf",
	".txt":         "text/plain; charset=utf-8",
	".wasm":        "application/wasm",
	".webmanifest": "application/manifest+json",
	".webp":        "image/webp",
	".woff":        "font/woff",
	".woff2":       "font/woff2",
	".xml":         "application/xml",
}

// Available reports whether files hold a built UI.
func Available(files fs.FS) bool {
	info, err := fs.Stat(files, indexFile)
	return err == nil && info.Mode().IsRegular()
}

// New returns the handler for the GET and HEAD requests that no route of the
// controller matches. It must not see paths of the API.
//
// With a built UI in files, it serves a file that exists, answers a request for
// a page with index.html, so that the application can route the path, and
// answers everything else with 404. Without a UI, it says so at / and leaves
// every other request to next.
func New(files fs.FS, next http.Handler) http.Handler {
	if !Available(files) {
		return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
			if r.URL.Path != "/" {
				next.ServeHTTP(w, r)
				return
			}
			setSecurityHeaders(w.Header())
			serve(w, r, "text/plain; charset=utf-8", cacheCheck, strings.NewReader(NotBuiltText))
		})
	}
	return &handler{files: files}
}

type handler struct{ files fs.FS }

func (h *handler) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	setSecurityHeaders(w.Header())
	name, ok := fileName(r.URL.Path)
	if !ok {
		notFound(w, r)
		return
	}
	if name == "" {
		name = indexFile
	}
	if h.serveFile(w, r, name) {
		return
	}
	if isAsset(name) || !wantsPage(r) || !h.serveFile(w, r, indexFile) {
		notFound(w, r)
	}
}

// serveFile serves the regular file name and reports whether there is one. A
// directory is not a file, so nothing lists one.
func (h *handler) serveFile(w http.ResponseWriter, r *http.Request, name string) bool {
	info, err := fs.Stat(h.files, name)
	if err != nil || !info.Mode().IsRegular() {
		return false
	}
	data, err := fs.ReadFile(h.files, name)
	if err != nil {
		return false
	}
	contentType, known := contentTypes[path.Ext(name)]
	if !known {
		contentType = "application/octet-stream"
	}
	cache := cacheCheck
	if strings.HasPrefix(name, assetsDir+"/") {
		cache = cacheAsset
	}
	serve(w, r, contentType, cache, bytes.NewReader(data))
	return true
}

func serve(w http.ResponseWriter, r *http.Request, contentType, cache string, content io.ReadSeeker) {
	w.Header().Set("Content-Type", contentType)
	w.Header().Set("Cache-Control", cache)
	// The zero time sends no Last-Modified: embedded files have none.
	http.ServeContent(w, r, "", time.Time{}, content)
}

// fileName turns a decoded request path into the name of a file in the UI
// directory, without the leading and a trailing slash. It refuses every path
// with a backslash, a NUL, an empty segment, or a segment that starts with a
// dot, which covers "..", its encoded forms, and hidden files.
func fileName(urlPath string) (string, bool) {
	rest, rooted := strings.CutPrefix(urlPath, "/")
	if !rooted || strings.ContainsAny(rest, "\\\x00") {
		return "", false
	}
	if rest == "" {
		return "", true
	}
	rest = strings.TrimSuffix(rest, "/")
	for _, segment := range strings.Split(rest, "/") {
		if segment == "" || strings.HasPrefix(segment, ".") {
			return "", false
		}
	}
	return rest, fs.ValidPath(rest)
}

// isAsset reports whether name asks for a file and not for a page: it is under
// the assets directory, or it has the extension of a kind of file that the UI
// can hold. Other dots do not count, because a route of the UI can end in a
// module version, as in /modules/http1/1.0.0.
func isAsset(name string) bool {
	if name == assetsDir || strings.HasPrefix(name, assetsDir+"/") {
		return true
	}
	_, known := contentTypes[strings.ToLower(path.Ext(name))]
	return known
}

// wantsPage reports whether the client asks for HTML, as a browser does when it
// opens an address. A script or a probe that asks for another type, or for any
// type, keeps the 404 of a path that does not exist.
func wantsPage(r *http.Request) bool {
	for _, value := range r.Header.Values("Accept") {
		if strings.Contains(value, "text/html") {
			return true
		}
	}
	return false
}

func setSecurityHeaders(h http.Header) {
	h.Set("X-Content-Type-Options", "nosniff")
	h.Set("Referrer-Policy", "no-referrer")
	h.Set("X-Frame-Options", "DENY")
}

func notFound(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Cache-Control", "no-store")
	http.NotFound(w, r)
}
