// SPDX-License-Identifier: GPL-3.0-only

package captures

import (
	"bytes"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"net/http"
	"strconv"
	"strings"

	"github.com/alrawi/FixingPointSystem/controller/internal/agents"
	"github.com/alrawi/FixingPointSystem/controller/internal/api"
	"github.com/alrawi/FixingPointSystem/controller/internal/runs"
)

// maxBody bounds the request body of the start operation.
const maxBody = 1 << 20

// API serves the four capture operations of the REST contract from a
// Service and answers every other operation with the 501 problem of
// api.Unimplemented.
type API struct {
	api.Unimplemented
	svc *Service
}

var _ api.ServerInterface = (*API)(nil)

// NewAPI returns the REST operations of s.
func NewAPI(s *Service) *API { return &API{svc: s} }

// ListCaptures answers GET /v1/runs/{id}/captures.
func (a *API) ListCaptures(w http.ResponseWriter, r *http.Request, id api.Id) {
	cs, err := a.svc.List(r.Context(), id)
	if err != nil {
		writeError(w, r, err)
		return
	}
	out := make([]api.Capture, len(cs))
	for i, c := range cs {
		out[i] = ToAPI(c)
	}
	writeJSON(w, http.StatusOK, out)
}

// StartCapture answers POST /v1/runs/{id}/captures with 202 and the capture.
func (a *API) StartCapture(w http.ResponseWriter, r *http.Request, id api.Id) {
	var body api.StartCaptureJSONRequestBody
	if err := decodeBody(r, &body); err != nil {
		writeError(w, r, err)
		return
	}
	req := StartRequest{Port: body.Port, BPF: deref(body.Bpf)}
	if body.MaxBytes != nil {
		if *body.MaxBytes < 1 {
			writeError(w, r, fmt.Errorf("%w: max_bytes must be at least 1", ErrInvalidRequest))
			return
		}
		req.MaxBytes = uint64(*body.MaxBytes)
	}
	if body.MaxSessionBytes != nil {
		if *body.MaxSessionBytes < 1 {
			writeError(w, r, fmt.Errorf("%w: max_session_bytes must be at least 1", ErrInvalidRequest))
			return
		}
		req.MaxSessionBytes = uint64(*body.MaxSessionBytes)
	}
	req.ExportTLSKeys = body.ExportTlsKeys != nil && *body.ExportTlsKeys
	c, err := a.svc.Start(r.Context(), id, req)
	if err != nil {
		writeError(w, r, err)
		return
	}
	w.Header().Set("Location", api.BasePath+"/runs/"+id+"/captures/"+c.ID)
	writeJSON(w, http.StatusAccepted, ToAPI(c))
}

// StopCapture answers POST /v1/runs/{id}/captures/{capture_id}:stop with 200
// and the capture. It ends the capture on every agent without downloading it,
// and a capture that already ended answers with its state.
func (a *API) StopCapture(w http.ResponseWriter, r *http.Request, id api.Id, captureID string) {
	c, err := a.svc.Stop(r.Context(), id, captureID)
	if err != nil {
		writeError(w, r, err)
		return
	}
	writeJSON(w, http.StatusOK, ToAPI(c))
}

// DownloadCapture answers GET /v1/runs/{id}/captures/{capture_id} with the
// pcapng file of the capture. A capture that still runs ends first, but only
// for a caller with scope run: the route needs only scope read, and a reader
// must not end a capture that an operator runs (issue #452), so a read-scoped
// caller gets 409 until the capture stops or its run ends. The
// headers X-FPS-Capture-Agents and X-FPS-Capture-Missing name the agents whose
// files the body holds and the agents whose files are missing.
func (a *API) DownloadCapture(w http.ResponseWriter, r *http.Request, id api.Id, captureID string) {
	scope, _ := api.ScopeFromContext(r.Context())
	d, err := a.svc.Prepare(r.Context(), id, captureID, scope.Allows(api.ScopeRun))
	if err != nil {
		writeError(w, r, err)
		return
	}
	defer d.Close()
	h := w.Header()
	h.Set("Content-Type", ContentType)
	h.Set("Content-Length", strconv.FormatInt(d.Size, 10))
	h.Set("Content-Disposition", `attachment; filename="capture-`+id+`-`+captureID+`.pcapng"`)
	h.Set("Cache-Control", "no-store")
	h.Set("X-Content-Type-Options", "nosniff")
	h.Set("X-FPS-Capture-Agents", strings.Join(d.Agents, ","))
	if len(d.Missing) > 0 {
		h.Set("X-FPS-Capture-Missing", strings.Join(d.Missing, ","))
	}
	w.WriteHeader(http.StatusOK)
	// The status is sent, so a failure now can only cut the body short, and
	// the Content-Length tells the client.
	_, _ = d.WriteTo(w)
}

// ToAPI returns the Capture schema of the REST contract for c. The bytes
// appear once the capture completed. Files lists every agent that was asked,
// in the order of c.Agents, which is the order of the agent identities.
func ToAPI(c Capture) api.Capture {
	out := api.Capture{Id: c.ID, Port: c.Port, State: c.State}
	if c.State == api.CaptureStateCompleted {
		n := int(c.Bytes) //nolint:gosec // G115: bounded by MaxFileBytes per agent
		out.Bytes = &n
	}
	files := make([]api.CaptureFile, len(c.Agents))
	for i, f := range c.Agents {
		files[i] = fileToAPI(f, c.Port, c.MaxBytes)
	}
	out.Files = &files
	return out
}

// fileToAPI returns the CaptureFile schema for f. The numbers and the digest
// are known once the agent reported its end, and the error says why the agent
// did not start.
func fileToAPI(f AgentFile, port string, maxBytes uint64) api.CaptureFile {
	out := api.CaptureFile{Agent: f.Agent, Started: &f.Started}
	if f.StartError != "" {
		e := f.StartError
		out.Error = &e
	}
	if f.Started && f.Stopped {
		packets, size, dropped := int(f.Packets), int(f.Bytes), int(f.Dropped) //nolint:gosec // G115: bounded by MaxFileBytes per agent
		out.Packets, out.Bytes, out.Dropped = &packets, &size, &dropped
		out.DroppedOverflow, out.DroppedOversize, out.CutAtStop = count(f.DroppedOverflow), count(f.DroppedOversize), count(f.CutAtStop)
		out.SessionsTruncated, out.BytesTruncated, out.SessionLimitBytes = count(f.SessionsTruncated), count(f.BytesTruncated), count(f.SessionLimitBytes)
		out.DroppedMemory, out.DroppedEvicted, out.EndedBy = count(f.DroppedMemory), count(f.DroppedEvicted), f.EndedBy
		if f.Digest != "" {
			digest := f.Digest
			out.Digest = &digest
		}
	}
	out.Note = note(f, port, maxBytes)
	return out
}

// truncationNote says in words what the file lacks of its sessions, or nil
// when it lacks nothing or the agent did not say.
func truncationNote(sessions, missing, limit *uint64) *string {
	if sessions == nil || missing == nil || limit == nil || *sessions == 0 {
		return nil
	}
	size := byteSize(*limit)
	held := "each"
	noun := "sessions"
	if *sessions == 1 {
		held, noun = "it", "session"
	}
	lack := "bytes are"
	if *missing == 1 {
		lack = "byte is"
	}
	note := fmt.Sprintf("%d %s carried more than %s of data. The file holds only the first %s of %s, and %d %s missing.",
		*sessions, noun, size, size, held, *missing, lack)
	return &note
}

// byteSize writes n in MiB or KiB when it is a whole number of them.
func byteSize(n uint64) string {
	switch {
	case n >= 1<<20 && n%(1<<20) == 0:
		return fmt.Sprintf("%d MiB", n>>20)
	case n >= 1<<10 && n%(1<<10) == 0:
		return fmt.Sprintf("%d KiB", n>>10)
	default:
		return fmt.Sprintf("%d bytes", n)
	}
}

func deref(s *string) string {
	if s == nil {
		return ""
	}
	return *s
}

// errBadBody reports a request body that is not the JSON of the operation.
var errBadBody = errors.New("bad request body")

func decodeBody(r *http.Request, v any) error {
	data, err := io.ReadAll(io.LimitReader(r.Body, maxBody+1))
	if err != nil {
		return fmt.Errorf("%w: %w", errBadBody, err)
	}
	if len(data) > maxBody {
		return fmt.Errorf("%w: larger than %d bytes", errBadBody, maxBody)
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	if err := dec.Decode(v); err != nil {
		return fmt.Errorf("%w: %w", errBadBody, err)
	}
	if dec.More() {
		return fmt.Errorf("%w: trailing data", errBadBody)
	}
	return nil
}

// writeError maps the errors of the service to problems.
func writeError(w http.ResponseWriter, r *http.Request, err error) {
	status := http.StatusInternalServerError
	switch {
	case errors.Is(err, errBadBody):
		status = http.StatusBadRequest
	case errors.Is(err, runs.ErrRunNotFound), errors.Is(err, ErrCaptureNotFound):
		status = http.StatusNotFound
	case errors.Is(err, ErrInvalidRequest):
		status = http.StatusUnprocessableEntity
	case errors.Is(err, ErrRunNotRunning), errors.Is(err, ErrStartFailed), errors.Is(err, ErrStopIncomplete), errors.Is(err, ErrCaptureRunning),
		errors.Is(err, agents.ErrAgentOffline), errors.Is(err, agents.ErrSessionLost):
		status = http.StatusConflict
	case errors.Is(err, agents.ErrCaptureUnsupported):
		status = http.StatusNotImplemented
	case errors.Is(err, ErrNoFile), errors.Is(err, ErrDigestMismatch):
		status = http.StatusBadGateway
	}
	api.WriteProblem(w, r, api.NewProblem(status, problemDetail(err)))
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	body, err := json.Marshal(v)
	if err != nil {
		api.WriteProblem(w, nil, api.Problemf(http.StatusInternalServerError, "encode response: %v", err))
		return
	}
	h := w.Header()
	h.Set("Content-Type", "application/json")
	h.Set("Cache-Control", "no-store")
	w.WriteHeader(status)
	_, _ = w.Write(append(body, '\n'))
}

// count turns a count an agent may not report into the REST form: absent
// stays absent, so an agent older than protocol 0.2.4 gives no zeros.
func count(v *uint64) *int {
	if v == nil {
		return nil
	}
	n := int(*v) //nolint:gosec // G115: a session count
	return &n
}
