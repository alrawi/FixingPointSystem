// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// The CLI has no YAML library, so fps agent add changes the configuration of
// the controller line by line. It changes only forms that it can read for
// sure, and refuses the others: a wrong guess would stop the controller or
// open something that the owner of the file did not mean to open.

import (
	"errors"
	"fmt"
	"net"
	"regexp"
	"slices"
	"strconv"
	"strings"
)

var (
	// scalarLine is "key: value" with an optional comment.
	scalarLine = regexp.MustCompile(`^([a-z_]+:[ \t]+)("[^"\\]*"|'[^']*'|[^"'\s#\[\]{}&*!|>,]+)([ \t]*|[ \t]+#.*)$`)
	// listLine is a whole list on one line.
	listLine = regexp.MustCompile(`^(tls_names:[ \t]+)\[([^\[\]{}#&*]*)\]([ \t]*|[ \t]+#.*)$`)
	tlsName  = regexp.MustCompile(`^("[A-Za-z0-9._:-]+"|'[A-Za-z0-9._:-]+'|[A-Za-z0-9._-]+)$`)
)

// plainKey is read and never changed.
const plainKey = "insecure_plain_grpc"

var editedKeys = []string{"grpc_listen", "enroll_listen", "tls_names", plainKey}

// errPlainGRPC: without TLS the controller believes the name that an agent
// gives, so it must not listen for other computers.
var errPlainGRPC = errors.New(plainKey + " is on")

// openedConfig is the configuration that lets another computer in.
type openedConfig struct {
	data                 []byte
	grpcPort, enrollPort int
}

// openConfig puts the two services of the agents on every interface and adds
// addrs to the names of the certificate. It never touches "listen": the web
// page and the REST API have no TLS and stay on loopback. A file that is open
// already comes back byte for byte.
func openConfig(cfg []byte, addrs []string) (*openedConfig, error) {
	lines := strings.Split(string(cfg), "\n")
	at, err := findKeys(lines)
	if err != nil {
		return nil, err
	}
	if i, ok := at[plainKey]; ok {
		line, _ := cutCR(lines[i])
		if m := scalarLine.FindStringSubmatch(line); m == nil || !slices.Contains([]string{"false", "False", "FALSE"}, m[2]) {
			return nil, errPlainGRPC
		}
	}
	out := &openedConfig{}
	var own []string // hosts that only grpc_listen or enroll_listen name
	for _, k := range []struct {
		key  string
		port *int
	}{{"grpc_listen", &out.grpcPort}, {"enroll_listen", &out.enrollPort}} {
		i, ok := at[k.key]
		if !ok {
			return nil, fmt.Errorf("it has no line %q", k.key+": ...")
		}
		line, end := cutCR(lines[i])
		m := scalarLine.FindStringSubmatch(line)
		if m == nil {
			return nil, fmt.Errorf("line %d (%s) is written in a way that fps does not change", i+1, k.key)
		}
		host, port, err := net.SplitHostPort(unquote(m[2]))
		n, errPort := strconv.Atoi(port)
		if err != nil || errPort != nil || n < 1 || n > 65535 {
			return nil, fmt.Errorf("line %d (%s) has no address with a port", i+1, k.key)
		}
		*k.port = n
		if ip := net.ParseIP(host); host != "" && host != "localhost" && (ip == nil || !ip.IsUnspecified() && !ip.IsLoopback()) {
			own = append(own, host)
		}
		if host != "0.0.0.0" {
			lines[i] = m[1] + quote(net.JoinHostPort("0.0.0.0", port)) + m[3] + end
		}
	}

	// Without a list, the certificate also carries the host that a service
	// listens on. It keeps that name when the host becomes 0.0.0.0.
	standard := append([]string{"localhost", "127.0.0.1", `"::1"`}, addrs...)
	for _, host := range own {
		item := host
		if strings.Contains(host, ":") {
			item = quote(host)
		}
		if !tlsName.MatchString(item) {
			return nil, fmt.Errorf("the host %q of grpc_listen or enroll_listen cannot be kept as a name of the certificate", host)
		}
		if !slices.Contains(standard, item) {
			standard = append(standard, item)
		}
	}
	i, ok := at["tls_names"]
	if !ok {
		text := strings.Join(lines, "\n")
		if !strings.HasSuffix(text, "\n") {
			text += "\n"
		}
		out.data = []byte(text + "tls_names: [" + strings.Join(standard, ", ") + "]\n")
		return out, nil
	}
	line, end := cutCR(lines[i])
	m := listLine.FindStringSubmatch(line)
	if m == nil {
		return nil, fmt.Errorf("line %d (tls_names) is not a list on one line, such as [a, b]", i+1)
	}
	// An indented line after it would belong to the same value.
	if i+1 < len(lines) && strings.TrimSpace(lines[i+1]) != "" && strings.TrimLeft(lines[i+1], " \t") != lines[i+1] {
		return nil, fmt.Errorf("line %d (tls_names) goes on in the next line", i+1)
	}
	var items, names []string
	if strings.TrimSpace(m[2]) != "" {
		for _, it := range strings.Split(m[2], ",") {
			it = strings.TrimSpace(it)
			if !tlsName.MatchString(it) {
				return nil, fmt.Errorf("line %d (tls_names) has an entry that fps does not read", i+1)
			}
			items, names = append(items, it), append(names, unquote(it))
		}
	}
	had := len(items)
	if had == 0 {
		items = standard // an empty list means the names of the default
	} else {
		for _, addr := range addrs {
			if !slices.Contains(names, addr) {
				items = append(items, addr)
			}
		}
	}
	if len(items) != had {
		lines[i] = m[1] + "[" + strings.Join(items, ", ") + "]" + m[3] + end
	}
	out.data = []byte(strings.Join(lines, "\n"))
	return out, nil
}

// sameButOpened reports whether two configurations differ at most in the
// lines that openConfig writes. Anything else was changed by somebody.
func sameButOpened(a, b []byte) bool {
	rest := func(cfg []byte) string {
		lines := slices.DeleteFunc(strings.Split(string(cfg), "\n"), func(line string) bool {
			key, _, found := strings.Cut(line, ":")
			return found && key != plainKey && slices.Contains(editedKeys, key)
		})
		// A list that was added at the end brought a newline with it.
		return strings.TrimRight(strings.Join(lines, "\n"), "\r\n")
	}
	return rest(a) == rest(b)
}

// findKeys returns the line of each edited key that stands at the top level. It
// refuses what would make "the line of a key" mean something else.
func findKeys(lines []string) (map[string]int, error) {
	at := map[string]int{}
	content := false
	for i, raw := range lines {
		line, _ := cutCR(raw)
		trimmed := strings.TrimSpace(line)
		if trimmed == "" || strings.HasPrefix(trimmed, "#") {
			continue
		}
		if strings.HasPrefix(line, "---") && content || strings.HasPrefix(line, "...") {
			return nil, fmt.Errorf("line %d starts or ends a second document", i+1)
		}
		if !content && strings.HasPrefix(trimmed, "{") {
			return nil, fmt.Errorf("the whole file is written in braces")
		}
		if !strings.HasPrefix(line, "---") {
			content = true
		}
		if strings.TrimLeft(line, " \t") != line {
			continue // part of the value of a key above
		}
		name, _, found := strings.Cut(line, ":")
		name = strings.Trim(strings.TrimSpace(strings.TrimPrefix(name, "?")), `"'`)
		if !found && !strings.HasPrefix(line, "?") || !slices.Contains(editedKeys, name) {
			continue
		}
		if !strings.HasPrefix(line, name+":") {
			return nil, fmt.Errorf("line %d (%s) is written in a way that fps does not change", i+1, name)
		}
		if _, twice := at[name]; twice {
			return nil, fmt.Errorf("%s is there twice", name)
		}
		at[name] = i
	}
	return at, nil
}

func cutCR(line string) (string, string) {
	if s, ok := strings.CutSuffix(line, "\r"); ok {
		return s, "\r"
	}
	return line, ""
}

func unquote(s string) string {
	if len(s) > 1 && (s[0] == '"' || s[0] == '\'') {
		return s[1 : len(s)-1]
	}
	return s
}

// byHand is what to write when fps does not change the file.
func byHand(port int, addrs []string) string {
	return fmt.Sprintf("  grpc_listen: %s\n  enroll_listen: %s\n  tls_names: [localhost, 127.0.0.1, \"::1\", %s]",
		quote("0.0.0.0:"+strconv.Itoa(port+1)), quote("0.0.0.0:"+strconv.Itoa(port+2)), strings.Join(addrs, ", "))
}
