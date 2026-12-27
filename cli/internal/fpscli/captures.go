// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"context"
	"errors"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"strconv"
	"strings"
)

// runCapture is one capture of a run, as the report of the run names it (REST
// 0.20.0).
type runCapture struct {
	ID    string `json:"id"`
	Port  string `json:"port"`
	State string `json:"state"`
	Files []struct {
		Agent   string `json:"agent"`
		Packets *int   `json:"packets"`
		Bytes   *int   `json:"bytes"`
		Error   string `json:"error"`
		Note    string `json:"note"`
	} `json:"files"`
}

// writeCaptures writes a line and the note of each capture of the run id. A
// report that cannot be read costs the section and not the command, and only a
// controller that has no report is silent about it.
func (a *app) writeCaptures(ctx context.Context, c *Client, id string) {
	var rep struct {
		Captures []runCapture `json:"captures"`
	}
	if _, err := c.fetchJSON(ctx, request{method: http.MethodGet, path: "/runs/" + url.PathEscape(id) + "/report"}, &rep); err != nil {
		var apiErr *APIError
		if errors.As(err, &apiErr) && (apiErr.Status == http.StatusNotFound || apiErr.Status == http.StatusNotImplemented) {
			return
		}
		a.eprintf("The captures of the run could not be read: %v\n", printableError(err))
		return
	}
	printCaptures(a.env.Stdout, rep.Captures)
}

func printCaptures(w io.Writer, cs []runCapture) {
	if len(cs) == 0 {
		return
	}
	_, _ = fmt.Fprintln(w, "\nCaptures:")
	for _, c := range cs {
		for _, f := range c.Files {
			what := c.State
			if f.Error != "" {
				what = "not started: " + f.Error
			}
			parts := []string{what}
			if f.Packets != nil {
				parts = append(parts, strconv.Itoa(*f.Packets)+" packets")
			}
			if f.Bytes != nil {
				parts = append(parts, strconv.Itoa(*f.Bytes)+" bytes")
			}
			_, _ = fmt.Fprintln(w, "  "+printable(fmt.Sprintf("%s, port %s, agent %s: %s", c.ID, c.Port, f.Agent, strings.Join(parts, ", "))))
			if f.Note != "" {
				_, _ = fmt.Fprintln(w, "    "+printable(f.Note))
			}
		}
	}
}
