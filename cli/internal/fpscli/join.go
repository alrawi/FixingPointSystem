// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// The join file carries, from the computer with the controller to a second
// computer, everything that its agent needs: where to connect, whom to trust,
// and a token that works once. fps agent add writes it, and fps setup --join
// reads it.

import (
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
)

// Both go into the unit of the agent and into file names on the second
// computer, so they hold no character that means something there.
var (
	agentIDPattern = regexp.MustCompile(`^[A-Za-z0-9_-]{1,64}$`)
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

// parseCA takes certificates only, so that nothing else, such as a private
// key, travels in the file or lands among the files that everyone reads. It
// returns them encoded anew, and the fingerprint of the first.
func parseCA(data []byte) (clean []byte, fingerprint string, err error) {
	rest := data
	for {
		block, after := pem.Decode(rest)
		if block == nil {
			break
		}
		// Decode skips what stands before a block.
		if before := rest[:len(rest)-len(after)]; !strings.HasPrefix(strings.TrimSpace(string(before)), "-----BEGIN ") {
			return nil, "", errors.New("the certificate authority has text that is not a certificate")
		}
		if block.Type != "CERTIFICATE" || len(block.Headers) > 0 {
			return nil, "", errors.New("the certificate authority holds something that is not a certificate")
		}
		if _, err := x509.ParseCertificate(block.Bytes); err != nil {
			return nil, "", fmt.Errorf("the certificate authority is damaged: %w", err)
		}
		if fingerprint == "" {
			sum := sha256.Sum256(block.Bytes)
			fingerprint = hex.EncodeToString(sum[:])
		}
		clean = append(clean, pem.EncodeToMemory(&pem.Block{Type: block.Type, Bytes: block.Bytes})...)
		rest = after
	}
	if fingerprint == "" || strings.TrimSpace(string(rest)) != "" {
		return nil, "", errors.New("the certificate authority is not a certificate")
	}
	return clean, fingerprint, nil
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
		return fmt.Errorf("this is not a join file that this program can read (format %q, not %q). Make both computers use the same download", j.Format, joinFormat)
	}
	bad := func(what string) error {
		return fmt.Errorf("the join file is damaged: %s. Make a new one on computer A", what)
	}
	switch {
	case !agentIDPattern.MatchString(j.AgentID) || j.AgentID == localAgentID:
		return bad("the agent name is not valid")
	case len(j.Addresses) == 0:
		return bad("it has no address")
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
	_, fingerprint, err := parseCA([]byte(j.CAPEM))
	if err != nil {
		return bad(err.Error())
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
	var j joinFile
	if err := json.Unmarshal(data, &j); err != nil {
		return nil, errors.New("this is not a join file, or it was not copied completely. Copy it again from computer A")
	}
	if err := j.validate(); err != nil {
		return nil, err
	}
	return &j, nil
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
	if now.Before(j.Expires) {
		return nil
	}
	const form = "2006-01-02 15:04 MST"
	return fmt.Errorf("the join file expired at %s. The clock here says %s. If that is wrong, set the clock and try again. If it is right, make a new file on computer A with: sudo %s agent add %s --address %s",
		j.Expires.Local().Format(form), now.Local().Format(form), linkPath, j.AgentID, strings.Join(j.Addresses, " --address "))
}
