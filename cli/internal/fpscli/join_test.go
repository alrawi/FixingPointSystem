// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"strings"
	"testing"
	"time"
)

func testJoin(t *testing.T) *joinFile {
	t.Helper()
	ca, fingerprint, err := parseCA(testCA(t))
	if err != nil {
		t.Fatal(err)
	}
	return &joinFile{
		Format: joinFormat, AgentID: "agent-b", Addresses: []string{"10.10.0.1"}, GRPCPort: 8444, EnrollPort: 8445,
		CAPEM: string(ca), CASHA256: fingerprint, Token: "0123.abc-_", Expires: time.Unix(2000000000, 0).UTC(), Version: "1.2.0",
	}
}

func TestJoinFile(t *testing.T) {
	data, err := testJoin(t).encode()
	if err != nil {
		t.Fatal(err)
	}
	j, err := decodeJoin(data)
	if err != nil {
		t.Fatal(err)
	}
	if err := j.checkVersion("1.2.0"); err != nil {
		t.Error(err)
	}
	if err := j.checkVersion("1.3.0"); err == nil || !strings.Contains(err.Error(), "this download is 1.3.0, and computer A runs 1.2.0") {
		t.Error(err)
	}
	if err := j.checkExpiry(j.Expires.Add(-time.Second)); err != nil {
		t.Error(err)
	}
	if err := j.checkExpiry(j.Expires); err == nil || !strings.Contains(err.Error(), "clock") ||
		!strings.Contains(err.Error(), "agent add agent-b --address 10.10.0.1") {
		t.Error(err)
	}
	if _, err := decodeJoin(data[:len(data)/2]); err == nil || strings.Contains(err.Error(), j.Token) {
		t.Errorf("half a file: %v", err)
	}
}

func TestJoinFileRefuses(t *testing.T) {
	const key = "-----BEGIN PRIVATE KEY-----\nAAAA\n-----END PRIVATE KEY-----\n"
	for name, change := range map[string]func(*joinFile){
		"another format":   func(j *joinFile) { j.Format = "fps-join/2" },
		"a unit in a name": func(j *joinFile) { j.AgentID = "a\nExecStart=/x" },
		"the local name":   func(j *joinFile) { j.AgentID = localAgentID },
		"no address":       func(j *joinFile) { j.Addresses = nil },
		"a host name":      func(j *joinFile) { j.Addresses = []string{"a.example"} },
		"a port":           func(j *joinFile) { j.EnrollPort = 0 },
		"no token":         func(j *joinFile) { j.Token = "" },
		"no expiry":        func(j *joinFile) { j.Expires = time.Time{} },
		"a key after":      func(j *joinFile) { j.CAPEM += key },
		"a key before":     func(j *joinFile) { j.CAPEM = key + j.CAPEM },
		"text before":      func(j *joinFile) { j.CAPEM = "hello\n" + j.CAPEM },
		"text after":       func(j *joinFile) { j.CAPEM += "hello\n" },
		"another CA":       func(j *joinFile) { j.CAPEM = string(testCA(t)) },
		"a second CA":      func(j *joinFile) { j.CAPEM += string(testCA(t)) },
		"a broken block":   func(j *joinFile) { j.CAPEM = "-----BEGIN X-----\nanything\n" + j.CAPEM },
		"a leading -":      func(j *joinFile) { j.AgentID = "-x" },
	} {
		j := testJoin(t)
		change(j)
		if _, err := j.encode(); err == nil {
			t.Errorf("%s passed", name)
		}
	}
}
