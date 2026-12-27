// SPDX-License-Identifier: GPL-3.0-only

package fpscli

// The two units of the permanent install. Their hardening follows the units of
// the VM image (image/files/etc/systemd/system/) without what only that image
// has: /run/fps, /usr/libexec/fps, and the management interface.

import (
	"fmt"
	"strconv"
	"strings"
)

const (
	controllerUnit = "fps-controller.service"
	agentUnit      = "fps-agent.service"
)

// unitMark starts every unit that setup writes, and tells them from the units
// of the VM image, which have the same names.
const unitMark = "# Written by fps setup."

const unitHeader = unitMark + ` An upgrade replaces this file: put your changes in a
# drop-in, which you edit with: sudo systemctl edit %s
[Unit]
Description=FixingPointSystem %s
Documentation=https://github.com/alrawi/FixingPointSystem/wiki/CLI
`

// hardening are the settings that both units share.
const hardening = `NoNewPrivileges=yes
ProtectSystem=strict
ProtectHome=yes
PrivateTmp=yes
PrivateDevices=yes
ProtectKernelTunables=yes
ProtectKernelModules=yes
ProtectKernelLogs=yes
ProtectControlGroups=yes
LockPersonality=yes
`

func controllerUnitText() string {
	return fmt.Sprintf(unitHeader, controllerUnit, "controller") + `After=network-online.target
Wants=network-online.target

[Service]
Type=simple
User=fps
Group=fps
ExecStart=` + currentDir + `/fps-controller -config ` + configPath + `
StateDirectory=fps
StateDirectoryMode=0750
Restart=on-failure
RestartSec=2
CapabilityBoundingSet=
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX
` + hardening + `
[Install]
WantedBy=multi-user.target
`
}

// agentTarget is the controller that an agent connects to, and its name there.
type agentTarget struct {
	controller string // https://host:port
	enroll     string // host:port
	id         string
	// after is the unit of a controller on the same computer, or "".
	after string
}

// agentUnitText is the unit of the agent of the computer with the controller.
func agentUnitText(port int) string {
	return unitForAgent(agentTarget{
		controller: "https://" + loopback(port+1), enroll: loopback(port + 2),
		id: localAgentID, after: controllerUnit,
	})
}

// unitForAgent runs the agent on the kernel backend. The one right that it
// needs beyond those of any user is to listen on ports below 1024, which test
// servers use. The values of t hold no space and no character that systemd
// reads as anything but itself: the caller checked them.
func unitForAgent(t agentTarget) string {
	args := []string{
		currentDir + "/fps-agent", "connect",
		"--controller", t.controller,
		"--enroll-address", t.enroll,
		// fps-agent reads a flag and its value as two words, and takes the
		// word after the flag as the value whatever it starts with.
		"--agent-id", t.id,
		"--modules", modulesDir,
		"--backend", "${FPS_AGENT_BACKEND}",
		"--cert-dir", agentData + "/pki",
		"--tls-ca", caPath,
		"--enroll-token-file", enrollTokenPath,
		"--capture-dir", agentData + "/captures",
	}
	after := "network-online.target"
	if t.after != "" {
		after += " " + t.after
	}
	return fmt.Sprintf(unitHeader, agentUnit, "agent") + `After=` + after + `
Wants=` + after + `

[Service]
Type=simple
User=fps-agent
Group=fps-agent
# AF_XDP: set FPS_AGENT_BACKEND in ` + agentEnvPath + `, which needs
# more capabilities too, see the wiki page CLI.
Environment=FPS_AGENT_BACKEND=kernel
EnvironmentFile=-` + agentEnvPath + `
ExecStart=` + strings.Join(args, " ") + `
StateDirectory=fps-agent
StateDirectoryMode=0700
Restart=on-failure
RestartSec=5
# Exit code 2 is a fault that a restart cannot repair, such as a refused token.
RestartPreventExitStatus=2
LimitNOFILE=4194304
AmbientCapabilities=CAP_NET_BIND_SERVICE
CapabilityBoundingSet=CAP_NET_BIND_SERVICE
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK
` + hardening + `
[Install]
WantedBy=multi-user.target
`
}

// controllerConfig is the controller configuration of the permanent install.
// The API listens on loopback only, because it has no TLS.
func controllerConfig(port int) string {
	return `# Written by fps setup. An upgrade keeps your changes. The agent and the fps
# commands expect these addresses on loopback, so keep them.
# The REST API and the web UI have no TLS: reach them from another computer with
#   ssh -L ` + strconv.Itoa(port) + `:127.0.0.1:` + strconv.Itoa(port) + ` <user>@<this computer>
listen: ` + quote(loopback(port)) + `
grpc_listen: ` + quote(loopback(port+1)) + `
enroll_listen: ` + quote(loopback(port+2)) + `
data_dir: ` + quote(ctlData) + `
tokens:
  - { name: admin, scope: admin, token_file: ` + quote(tokenPath) + ` }
`
}
