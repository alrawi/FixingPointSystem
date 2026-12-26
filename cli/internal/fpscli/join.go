// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// The join file carries, from the computer with the controller to a second
// computer, everything that its agent needs: where to connect, whom to trust,
// and a token that works once. fps agent add writes it, and fps setup --join
// reads it.

import (
	"bytes"
	"crypto/sha256"
	"crypto/x509"
	"encoding/hex"
	"encoding/json"
	"encoding/pem"
	"errors"
	"fmt"
	"net"
	"regexp"
	"strings"
	"time"
)

const (
	joinFormat = "fps-join/1"
	joinSuffix = ".fpsjoin"
	// maxJoinTTL is the longest lifetime that the controller gives a token.
	maxJoinTTL = 7 * 24 * time.Hour
	// maxAddresses bounds the file: the second computer tries one address
	// after the other, and waits for each.
	maxAddresses = 8
)

// Both go into the unit of the agent and into file names on the second
// computer, so they hold no character that means something there.
var (
	agentIDPattern = regexp.MustCompile(`^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$`)
	tokenPattern   = regexp.MustCompile(`^[A-Za-z0-9._-]{1,256}$`)
)

type joinFile struct {
	Format     string   `json:"format"`
	AgentID    string   `json:"agent_id"`
	Addresses  []string `json:"addresses"`
	GRPCPort   int      `json:"grpc_port"`
	EnrollPort int      `json:"enroll_port"`
	CAPEM      string   `json:"ca_pem"`
	// CASHA256 is the fingerprint that the controller logs for its authority.
	CASHA256 string    `json:"ca_sha256"`
	Token    string    `json:"token"`
	Expires  time.Time `json:"expires"`
	Version  string    `json:"version"`
}

// parseCA takes one certificate and nothing after it, so that no private key
// and no second authority travels in the file or lands among the files that
// everyone reads. It returns the certificate encoded anew, without what may
// have stood before it, and its fingerprint.
func parseCA(data []byte) (clean []byte, fingerprint string, err error) {
	block, rest := pem.Decode(data)
	if block == nil || block.Type != "CERTIFICATE" || len(block.Headers) > 0 || strings.TrimSpace(string(rest)) != "" {
		return nil, "", errors.New("the certificate authority is not one certificate")
	}
	cert, err := x509.ParseCertificate(block.Bytes)
	if err != nil {
		return nil, "", fmt.Errorf("the certificate authority is damaged: %w", err)
	}
	if !cert.IsCA || !cert.BasicConstraintsValid {
		return nil, "", errors.New("the certificate authority is a certificate that cannot sign others")
	}
	sum := sha256.Sum256(block.Bytes)
	return pem.EncodeToMemory(&pem.Block{Type: block.Type, Bytes: block.Bytes}), hex.EncodeToString(sum[:]), nil
}

// joinAddress checks an address under which a second computer reaches this one.
func joinAddress(s string) error {
	ip := net.ParseIP(s)
	switch {
	case ip == nil && strings.Contains(s, ":"):
		return fmt.Errorf("%q is not an address this command can use. Give an IPv4 address, such as 10.10.0.1, without a port", s)
	case ip == nil:
		return fmt.Errorf("%q is not an IP address. Give one such as 10.10.0.1, not a name", s)
	case ip.To4() == nil || strings.Contains(s, ":"):
		return fmt.Errorf("%q is an IPv6 address, which does not work here yet. Give an IPv4 address of this computer", s)
	case ip.IsLoopback():
		return fmt.Errorf("%q means \"this computer\", so another computer cannot reach it. Give the address of the network between the two", s)
	case ip.IsUnspecified() || ip.IsMulticast() || ip.Equal(net.IPv4bcast):
		return fmt.Errorf("%q is not the address of one computer", s)
	}
	return nil
}

// validate checks the shape of the file. Whether it fits this program and this
// moment are separate checks, so that each has its own message.
func (j *joinFile) validate() error {
	if j.Format != joinFormat {
		// It goes to the terminal of root, so only a short, plain part.
		shown := []rune(printable(j.Format))
		return fmt.Errorf("this is not a join file that this program can read (format %q, not %q). Make both computers use the same download", string(shown[:min(len(shown), 40)]), joinFormat)
	}
	bad := func(what string) error {
		return fmt.Errorf("the join file is damaged: %s. Make a new one on computer A", what)
	}
	switch {
	case !agentIDPattern.MatchString(j.AgentID) || j.AgentID == localAgentID:
		return bad("the agent name is not valid")
	case len(j.Addresses) == 0:
		return bad("it has no address")
	case len(j.Addresses) > maxAddresses:
		return bad("it has too many addresses")
	case j.GRPCPort < 1 || j.GRPCPort > 65535 || j.EnrollPort < 1 || j.EnrollPort > 65535:
		return bad("a port is not valid")
	case !tokenPattern.MatchString(j.Token):
		return bad("the token is not valid")
	case j.Expires.IsZero():
		return bad("it has no expiry time")
	case !versionPattern.MatchString(j.Version):
		return bad("the version is not valid")
	}
	for _, a := range j.Addresses {
		if err := joinAddress(a); err != nil {
			return bad(err.Error())
		}
	}
	clean, fingerprint, err := parseCA([]byte(j.CAPEM))
	if err != nil {
		return bad(err.Error())
	}
	// pem.Decode skips what it cannot read, so the bytes are compared too.
	if string(clean) != j.CAPEM {
		return bad("the certificate authority has bytes that are not its certificate")
	}
	if fingerprint != j.CASHA256 {
		return bad("the certificate does not match its fingerprint")
	}
	return nil
}

func (j *joinFile) encode() ([]byte, error) {
	if err := j.validate(); err != nil {
		return nil, err
	}
	data, err := json.MarshalIndent(j, "", "  ")
	if err != nil {
		return nil, err
	}
	return append(data, '\n'), nil
}

// decodeJoin reads a join file. Its errors never quote the content, which
// holds the token.
func decodeJoin(data []byte) (*joinFile, error) {
	bad := errors.New("this is not a join file, or it was not copied completely. Copy it again from computer A")
	// The format first: a newer one may have fields that this one refuses.
	var head struct {
		Format string `json:"format"`
	}
	if err := json.Unmarshal(data, &head); err != nil {
		return nil, bad
	}
	var j joinFile
	if head.Format != joinFormat {
		j.Format = head.Format
		return nil, j.validate()
	}
	dec := json.NewDecoder(bytes.NewReader(data))
	dec.DisallowUnknownFields()
	if err := dec.Decode(&j); err != nil {
		return nil, bad
	}
	if err := j.validate(); err != nil {
		return nil, err
	}
	return &j, nil
}

// otherVersion reports a file of another version before its fields are
// checked, which that version may write in another form.
func otherVersion(data []byte, mine string) error {
	var head struct {
		Format  string `json:"format"`
		Version string `json:"version"`
	}
	if json.Unmarshal(data, &head) != nil || head.Format != joinFormat || !versionPattern.MatchString(head.Version) {
		return nil // decodeJoin says what is wrong
	}
	return (&joinFile{Version: head.Version}).checkVersion(mine)
}

// joinCode is the short form of the fingerprint that a person compares: its
// first 128 bits in eight groups.
func joinCode(fingerprint string) string {
	var groups []string
	for i := 0; i+4 <= 32 && i+4 <= len(fingerprint); i += 4 {
		groups = append(groups, fingerprint[i:i+4])
	}
	return strings.Join(groups, "-")
}

// sameCode compares a typed code, in which spaces, dashes, and case do not
// matter.
func sameCode(typed, code string) bool {
	plain := func(s string) string {
		return strings.ToLower(strings.NewReplacer(" ", "", "-", "").Replace(s))
	}
	return plain(typed) == plain(code)
}

// checkVersion keeps the two computers on one version: the agent and the
// controller are only tested together.
func (j *joinFile) checkVersion(mine string) error {
	if j.Version != mine {
		return fmt.Errorf("this download is %s, and computer A runs %s. Use the same download on both computers", mine, j.Version)
	}
	return nil
}

func (j *joinFile) checkExpiry(now time.Time) error {
	const form = "2006-01-02 15:04 MST"
	// No controller gives a token a longer life, so the file or a clock is
	// wrong.
	if j.Expires.After(now.Add(maxJoinTTL)) {
		return fmt.Errorf("the join file says that it works until %s, more than 7 days from now. The clock here says %s. If that is wrong, set the clock and try again. If it is right, do not use this file",
			j.Expires.Local().Format(form), now.Local().Format(form))
	}
	if now.Before(j.Expires) {
		return nil
	}
	return fmt.Errorf("the join file expired at %s. The clock here says %s. If that is wrong, set the clock and try again. If it is right, make a new file on computer A with: sudo %s agent add %s --address %s",
		j.Expires.Local().Format(form), now.Local().Format(form), linkPath, j.AgentID, strings.Join(j.Addresses, " --address "))
}
