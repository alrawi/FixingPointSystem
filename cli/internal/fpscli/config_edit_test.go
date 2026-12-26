// SPDX-License-Identifier: GPL-3.0-only

package fpscli

import (
	"slices"
	"strings"
	"testing"
)

const (
	closedServices = "listen: \"127.0.0.1:9000\"\ngrpc_listen: \"127.0.0.1:9001\"\nenroll_listen: \"127.0.0.1:9002\"\n"
	openServices   = "listen: \"127.0.0.1:9000\"\ngrpc_listen: \"0.0.0.0:9001\"\nenroll_listen: \"0.0.0.0:9002\"\n"
)

func TestOpenConfig(t *testing.T) {
	const made = "tls_names: [localhost, 127.0.0.1, \"::1\", 10.0.0.5]\n"
	for name, c := range map[string]struct {
		in, want string
		addrs    []string
	}{
		"the default":   {closedServices + "data_dir: /x\n", openServices + "data_dir: /x\n" + made, nil},
		"no newline":    {strings.TrimSuffix(closedServices, "\n"), openServices + made, nil},
		"a repeat":      {openServices + made, openServices + made, nil},
		"two addresses": {closedServices, openServices + "tls_names: [localhost, 127.0.0.1, \"::1\", 10.0.0.5, 10.0.1.5]\n", []string{"10.0.0.5", "10.0.1.5"}},
		"the owner's list": {
			"tls_names: [ctl.lab, \"127.0.0.1\"]  # ours\n" + closedServices,
			"tls_names: [ctl.lab, \"127.0.0.1\", 10.0.0.5]  # ours\n" + openServices, nil,
		},
		"listed already":   {openServices + "tls_names: ['10.0.0.5']\n", openServices + "tls_names: ['10.0.0.5']\n", nil},
		"an empty list":    {openServices + "tls_names: []\n", openServices + made, nil},
		"unquoted, one up": {"grpc_listen: :9001 # agents\nenroll_listen: localhost:9002\n" + made, "grpc_listen: \"0.0.0.0:9001\" # agents\nenroll_listen: \"0.0.0.0:9002\"\n" + made, nil},
		"a host of its own": {
			"grpc_listen: \"10.0.0.9:9001\"\nenroll_listen: \"[fd00::9]:9002\"\n",
			"grpc_listen: \"0.0.0.0:9001\"\nenroll_listen: \"0.0.0.0:9002\"\ntls_names: [localhost, 127.0.0.1, \"::1\", 10.0.0.5, 10.0.0.9, \"fd00::9\"]\n", nil,
		},
		"plain gRPC off": {openServices + made + "insecure_plain_grpc: false\n", openServices + made + "insecure_plain_grpc: false\n", nil},
		"Windows lines":  {strings.ReplaceAll(openServices+made, "\n", "\r\n"), strings.ReplaceAll(openServices+made, "\n", "\r\n"), nil},
	} {
		t.Run(name, func(t *testing.T) {
			addrs := c.addrs
			if addrs == nil {
				addrs = []string{"10.0.0.5"}
			}
			got, err := openConfig([]byte(c.in), addrs)
			if err != nil {
				t.Fatal(err)
			}
			if string(got.data) != c.want || got.grpcPort != 9001 || got.enrollPort != 9002 {
				t.Errorf("ports %d %d\n%q\nwant\n%q", got.grpcPort, got.enrollPort, got.data, c.want)
			}
		})
	}
}

func TestOpenConfigRefuses(t *testing.T) {
	for name, in := range map[string]string{
		"a block list":        closedServices + "tls_names:\n  - a\n",
		"a block list, flat":  closedServices + "tls_names:\n- a\n",
		"a list on two lines": closedServices + "tls_names: [a,\n  b]\n",
		"plain gRPC":          closedServices + "insecure_plain_grpc: true\n",
		"plain gRPC, quoted":  closedServices + "\"insecure_plain_grpc\": false\n",
		"a double key":        closedServices + "grpc_listen: \"127.0.0.1:9001\"\n",
		"a quoted key":        closedServices + "\"tls_names\": [a]\n",
		"a space before :":    closedServices + "tls_names : [a]\n",
		"an anchor":           closedServices + "tls_names: &n [a]\n",
		"a missing key":       "listen: \"127.0.0.1:9000\"\n",
		"two documents":       closedServices + "---\nlog_level: debug\n",
		"an end marker":       closedServices + "...\n",
		"braces":              "{grpc_listen: \"127.0.0.1:9001\"}\n",
		"no port":             "grpc_listen: localhost\nenroll_listen: \"127.0.0.1:9002\"\n",
		"a block value":       "grpc_listen: >\n  127.0.0.1:9001\nenroll_listen: \"127.0.0.1:9002\"\n",
	} {
		if got, err := openConfig([]byte(in), []string{"10.0.0.5"}); err == nil {
			t.Errorf("%s was changed:\n%s", name, got.data)
		}
	}
}

func TestSameButOpened(t *testing.T) {
	const old = closedServices + "data_dir: /x"
	opened, err := openConfig([]byte(old), []string{"10.0.0.5"})
	if err != nil {
		t.Fatal(err)
	}
	if !sameButOpened([]byte(old), opened.data) {
		t.Errorf("what add writes counts as a change:\n%s", opened.data)
	}
	for _, edit := range []string{"log_level: debug\n", "insecure_plain_grpc: false\n", "  - a\n"} {
		if sameButOpened([]byte(old), append(slices.Clone(opened.data), edit...)) {
			t.Errorf("%q does not count as a change", edit)
		}
	}
}
