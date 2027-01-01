# CLI

The command `fps` is the Go command line client of the controller REST API in `contracts/openapi/fps-api-v1.yaml`. CLI-02 delivered it in [`cli/`](https://github.com/alrawi/FixingPointSystem/tree/main/cli), a Go module `github.com/alrawi/FixingPointSystem/cli` that uses only the standard library (`flag`, `net/http`, `encoding/json`, `text/tabwriter`). The Python client is a separate package, described in [SDK](SDK.md).

```bash
cd cli && go build -o fps ./cmd/fps
export FPS_URL=https://controller.example:8443 FPS_TOKEN_FILE=$HOME/.config/fps/token FPS_CA_FILE=ca.pem
fps config upload smoke.yaml          # prints the configuration id
fps run start cfg_1 --agent a1 --watch
fps report run_1 --format html -o report.html
```

## The local install

A user unpacks one directory, the bundle, and needs three commands, as a user that is not root, with no setting and no file to write:

```bash
./fps up      # start a controller and one agent, which keep running
./fps demo    # run a sample test over loopback and write report.html here
./fps down    # stop both and keep the data
```

The bundle holds `fps`, `fps-controller`, `fps-agent`, one plain tree per module below `modules/<name>/`, and `SHA256SUMS`. Plain trees serve both programs: the agent reads them as they are, and `fps up` packs each one, without `target/` and `__pycache__/`, into the archive that `POST /v1/modules` takes. The sample test is inside `fps`, so the bundle needs no file for it.

| Command | What it does |
|---|---|
| `fps up [--port N]` | Checks x86_64 Linux, kernel 6.3 or newer, the files beside `fps` and their checksums, 500 MB of free space, and the ports 8443 to 8445. Starts the controller on `127.0.0.1` and the agent `local`, installs the modules that the controller lacks, waits until the agent is online, and prints the address of the web UI and the `cd` line of the download for a new terminal. A port other than 8443 is named, as later `up` commands keep it, and so is a permanent install, as `up` then starts a second copy. A second `up` says that everything runs and exits 0, and it starts again what stopped. It refuses to run as root |
| `fps demo` | 100 HTTP fetches a second for 10 seconds between two loopback addresses. Writes `report.html` in the current directory, replacing an earlier one, and prints the verdict. Ctrl-C stops the run. The exit codes are those below. It needs `127.92.0.1:8080` free. On a computer with no network card the agent reports no interface, and the test then names the loopback interface |
| `fps status` | What runs and since when, the agents that are online, the address, the version, and the logs. Exits 1 when a part does not run. When the port that a plain `up` would use is busy, `status` and `demo` name a free one in the command that starts it |
| `fps token` | Prints the API token, which is the password of the web UI |
| `fps down` | Stops the agent and then the controller, waits for their end, and keeps the data |

**State.** Everything is below `$XDG_STATE_HOME/fixingpoint`, by default `~/.local/state/fixingpoint`, mode 0700: `token`, `controller.yaml`, `state.json`, `data/`, `modules/`, `agent-pki/`, `controller.log`, `agent.log`, and the sample test `demo.yaml`. A log above 10 MB moves to `.1` at the next start. A state directory too deep for the path of a unix socket puts the admin socket below `/tmp/fps-<uid>-<hash>`.

**Settings.** After `up`, a command with no `--url` and no `FPS_URL` talks to the local controller and reads its token. Flags and variables win over that, so a `FPS_TOKEN` left in the shell overrides the local token, and the error of the controller says so. Without a local install the default stays `https://localhost:8443`, and a refused connection there says to run `./fps up` or to name a controller.

**Agent of a start.** When `run start` or `preflight` names no agent and none is reserved, `fps` takes the only connected agent if it is online, and says so on standard error. With more agents it lists them and asks for `--agent` (#943).

**The token.** `up` makes 32 random bytes, writes them to `token` with mode 0600, and hands the controller the path with `token_file`. The token is on no command line, in no log, and in no environment, and only `fps token` shows it. The client reads it only while the controller that `up` started is the program that listens on the port, so another user of the host who takes the port after `down` does not receive it.

**Processes.** Each program runs in a session of its own, so it outlives the terminal. `down` signals a recorded process id only after it checked the start time and the command line of that process. A host that ends all processes of a user at logout (`KillUserProcesses=yes` of systemd-logind) ends these too, and neither program starts again after a reboot: run `./fps up` again.

**Two installs** of one user or of two users need different ports and state directories: `XDG_STATE_HOME=$HOME/second ./fps up --port 18443`, and the same variable for the other commands. Both use `127.92.0.1:8080` for `demo`, so run one demo at a time.

**A new download over a running copy** changes nothing until `down` and `up`. `up` and `status` say so when a running program is no longer the file that it was started from.

**Behind SSH.** The web UI listens on loopback only. From another computer, use `ssh -L 8443:127.0.0.1:8443 <host>` and open `http://127.0.0.1:8443/` there.

**Errors.** A busy port names the program that holds it, or its user when the program is not yours. A server that answers without the problem documents of the API is named as not being a controller. `http` to a TLS server and `https` to a plain one give the `--url` to use, and the client never changes the scheme itself. A run that fails for `agent offline` or `no agents for the run` names the log of the local agent and its last error.

## The permanent install

On a Linux host with systemd, an administrator installs from the same unpacked bundle for the whole computer, and the programs start at every boot (CLI-05):

```bash
sudo ./fps setup --dry-run                 # print every step, change nothing
sudo ./fps setup --operator "$USER"        # install, start, and let you use it
sudo /usr/local/bin/fps demo               # or plain `fps demo` after you log in again
sudo /usr/local/bin/fps uninstall          # remove it and keep the data
sudo /usr/local/bin/fps uninstall --purge  # remove it with the data and the users
```

The full path is there because `sudo` does not search `/usr/local/bin` on every system. A host without systemd uses [`fps up`](#the-local-install).

**Tested on Ubuntu 24.04 only**, with the job `permanent-install` on a hosted runner. Hosts with SELinux enforcing and Debian are not tested, and neither is any other distribution.

setup fetches nothing from the network and changes no firewall, sysctl, kernel module, package, or unit of others. It makes these:

| What | Where | Owner and mode |
|---|---|---|
| Programs and modules of the bundle | `/opt/fixingpoint/<version>/`, with `/opt/fixingpoint/current` pointing at it | root, 0755 and 0644 |
| Modules of the agent | `/opt/fixingpoint/modules/<name>/` | root, 0755: only root adds one |
| The command | `/usr/local/bin/fps`, a link | root |
| Settings | `/etc/fps/controller.yaml`, `ca.crt`, `install.json` (the record) | root, 0644 |
| API token | `/etc/fps/admin.token` | root:fps, 0640 |
| Data of the controller | `/var/lib/fps` | fps:fps, 0750 |
| Data of the agent | `/var/lib/fps-agent` | fps-agent, 0700 |
| What `--purge` may delete | `/var/lib/fps-setup` | root |
| Units | `/etc/systemd/system/fps-controller.service`, `fps-agent.service` | root, 0644 |
| Users and groups | `fps` for the controller, `fps-agent` for the agent, no login | |

`/opt` holds one directory per version, so an upgrade switches one link and going back switches it again. Logs are in the journal: `journalctl -u fps-controller -u fps-agent`.

**The bundle must be safe to read as root.** The files of the bundle, its directory, and every directory above it must belong to root or to the user who runs `sudo`, and no other user may write to them. A group may write when its only member is the owner, which is how many systems set up home directories, and a shared directory with the sticky bit, such as `/tmp`, may be above the bundle. A download unpacked in your home directory passes. `SHA256SUMS` must list every installed file. setup copies a file, checks the copy, and only then renames it into place. `SHA256SUMS` finds damage, not forgery: take the download from the release page.

**Who can use it.** setup makes the token and never prints it. `sudo /usr/local/bin/fps token`, or `fps token` of a member, shows it when somebody asks for the password of the web UI. Only `--operator USER` adds a user to the group `fps`, and setup prints who can read the token. A member can do everything that the API allows, including the upload of modules. Since 1.3.0 the agent runs an uploaded module at once when it has no native functions and no `extension.wasm`. Every other module waits until root places it in `/opt/fixingpoint/modules`. A member can also upload a higher version of such a module of the download, for example `web`, and every test then uses it. An agent with a module trust store still asks for a valid signature. The user logs in again before the group applies. Without `--url`, the commands use the `fps up` install of the user while that runs, and otherwise the permanent install. They send the token only when every socket on the port belongs to the user `fps`.

**Installed modules only.** To keep the agent from running uploaded modules that root did not place, give it the flag `--installed-modules-only`. Run this again after an update, because the line of the service can change:

```bash
sudo mkdir -p /etc/systemd/system/fps-agent.service.d
{ echo '[Service]'; echo 'ExecStart='; grep '^ExecStart=' /etc/systemd/system/fps-agent.service | sed 's/$/ --installed-modules-only/'; } | sudo tee /etc/systemd/system/fps-agent.service.d/modules.conf
sudo systemctl daemon-reload
sudo systemctl restart fps-agent
```

**Network.** The controller listens on `127.0.0.1` only, ports 8443 to 8445 (`--port N` moves all three). There is no `--listen`, because this address speaks plain HTTP. From another computer: `ssh -L 8443:127.0.0.1:8443 <host>`, then open `http://127.0.0.1:8443/`. A test can send traffic to other hosts: only the control ports stay local.

**HTTPS for other computers.** Since 1.3.0 the controller can serve the web page and the API on a second address with HTTPS. Add two lines to `/etc/fps/controller.yaml`, with the address under which others reach this computer, and restart the controller:

```yaml
https_listen: 0.0.0.0:8446
tls_names: [localhost, 127.0.0.1, "::1", 10.10.0.1]
```

```bash
sudo systemctl restart fps-controller
sudo cat /var/lib/fps/pki/ca.crt > fps-ca.crt       # public: copy it to the other computer
```

When the file has a line `tls_names` already, add the address to it. Otherwise the line needs every address that the agents on other computers use too, which are the hosts of `grpc_listen` and `enroll_listen` unless they are `localhost` or `0.0.0.0`. On the other computer, with a token that an operator made or `sudo fps token` shows:

```bash
export FPS_URL=https://10.10.0.1:8446 FPS_CA_FILE=fps-ca.crt FPS_TOKEN_FILE=token
fps run list
```

A browser warns about this certificate. To use one that browsers trust, and for what is open then, see [Controller](Controller.md#https-for-other-computers). Setup and upgrades keep the change.

**The agent** runs as `fps-agent` on the kernel backend with one capability, `CAP_NET_BIND_SERVICE`, for test servers on ports below 1024. It cannot read the data of the controller or the token. The pool addresses of a test must be local to the host, as for every agent.

For **AF_XDP** an administrator writes the backend into `/etc/fps/agent.env`, which the unit reads and setup never writes:

```
FPS_AGENT_BACKEND=af_xdp
```

The agent needs more rights for it, which a drop-in gives (`sudo systemctl edit fps-agent`, then `sudo systemctl restart fps-agent`). [Transport](Transport.md) says that this list was only tested as root, so treat it as a starting point and read the journal:

```ini
[Service]
AmbientCapabilities=CAP_NET_BIND_SERVICE CAP_NET_ADMIN CAP_NET_RAW CAP_BPF
CapabilityBoundingSet=CAP_NET_BIND_SERVICE CAP_NET_ADMIN CAP_NET_RAW CAP_BPF
RestrictAddressFamilies=AF_INET AF_INET6 AF_UNIX AF_NETLINK AF_XDP AF_PACKET
LimitMEMLOCK=infinity
```

**Root in the data of the service users.** An account `fps` or `fps-agent` that was taken over must not get root, or a file of root, when an administrator later runs setup or uninstall. setup copies and restores the data by opening every entry from the open handle of its directory, without following a link, leaves links, sockets, and pipes behind, refuses a file with a second name, and sets owners on the open file. It asks the controller for the enrollment token with the rights of the user `fps`.

**A second setup** of the same bundle changes nothing and says so, unless the agent `local` is not online: then it waits for the agent and, if it stays offline, enrolls it again. It can add an operator with `--operator`, and so can the installed program: `sudo /usr/local/bin/fps setup --operator NAME`. An install over the data of an earlier one says that the users who had access must be added again. setup does not install an older version over a newer one, not even over data that `uninstall` kept.

**An upgrade** is `sudo ./fps setup` in the newer bundle. It stops both services and does not start them at boot until the new version runs, copies the data of the controller without the captures, the units, the settings, and the modules to `/var/lib/fps-setup/backup`, switches the version, and starts them. When the new version does not come up, setup puts all of that back, starts it, and says so. A successful upgrade removes the old version and the copy. A `controller.yaml` that you changed is kept, and so are a drop-in and `agent.env`. setup reads the ports from a kept `controller.yaml` and refuses one that the agent and `fps` cannot reach. A module of the same version with other files is not replaced, and setup names it.

**A failure, a kill, or a reboot in the middle.** A failed first install removes what it made, and if something cannot be removed, the message names it. After a setup that was killed or cut off by a reboot, `status`, `token`, and `demo` say that it did not finish: run `sudo ./fps setup` again. An upgrade that was cut off first goes back to the version before, with its data, and then goes on; the download of the version before works too. A dropped ssh session is treated as Ctrl-C.

**The copy of the data.** Before setup changes data or an installed version, it copies the data to `/var/lib/fps-setup/backup`, with the version that wrote it and, for an upgrade, the record that the copy was made from. Every file and directory of the copy is synced to the disk, and so is each rename, before anything relies on it. While the record of the install is not complete, this copy is the truth: the next setup restores it first. setup restores it only over the install that it was made from, and never into an older version; else it changes nothing and says where the copy is and of which version. The way out is then `sudo /usr/local/bin/fps uninstall` without `--purge`, followed by `sudo ./fps setup`. The copy is deleted after a setup that ends well or a restore that went through, by the next setup when a complete record shows that it is left over, and by `uninstall` of a complete install or with `--purge`. An `uninstall` without `--purge` of an incomplete install keeps it and says so.

**A restore deletes nothing.** It moves the data that it replaces, without the captures, to `/var/lib/fps-setup/replaced-<time>`, which only root can read, and names the directory. Delete it when you do not need it; `uninstall --purge` deletes it too, and setup names the directories with their size at its end and when the room is short. A restore that is cut off or fails can be repeated: a marker in `/var/lib/fps` shows that it holds only a half copy, which the next try clears instead of keeping it, and a move aside that was cut off goes on into the same directory. Before an upgrade, setup checks that there is room below `/var/lib` for the copy and for a restore, and else says how many bytes are needed.

**uninstall** stops both services and removes what the record lists. It removes a directory only when it is empty, never follows a link, and keeps a module or a file that you added and a configuration that you changed; it names what a kept directory still holds. It keeps the data and the users who own it, and names the operators who lose their access, with the command that adds them again. It counts the files that it removes below `/opt/fixingpoint` by directory; `--dry-run` names each one, and every file that is kept or could not be removed is named. `--purge` deletes `/var/lib/fps` and `/var/lib/fps-agent` and the users that setup created. It does not delete the personal data of the user who ran it, `~/.local/state/fixingpoint` of `fps up` and `~/.local/state/fps` with the upload history, and names both. When the note about the accounts, `/var/lib/fps-setup/accounts.json`, is damaged, uninstall goes on, removes no user and no group, and says so.

**A damaged or missing record.** `uninstall` then stops both services and removes the fixed paths of what setup writes, and says so. Of the directories below `/opt/fixingpoint` it removes those that setup marked with `.made-by-fps-setup` and names the others. The data stays without `--purge`. setup names this command when it meets such an install.

**An agent that was off** comes back by itself from 1.1.1 on. Its certificate lasts 24 hours, and the controller renews an expired one for 30 days. After more than 30 days, run `sudo ./fps setup` from the download again: it enrolls the agent `local` again and keeps the data. An agent on another computer then needs a new token. A revoked agent stays out. Version 1.1.0 does not renew an expired certificate: there, `sudo /usr/local/bin/fps uninstall` and `sudo ./fps setup` from the download enroll it again and keep the data.

## A second computer

These commands come with version 1.2. They are not in the 1.1 downloads (CLI-08 and CLI-09, [#1021](https://github.com/alrawi/FixingPointSystem/issues/1021)).

Computer A has the permanent install with the controller. On computer A:

```bash
sudo fps agent add agent-b --address 10.10.0.1   # the address under which computer B reaches A
sudo fps agent remove agent-b                    # later, to end its access
```

`add` writes one file, `agent-b.fpsjoin`, and prints what to do with it: copy it to computer B, and run `sudo ./fps setup --join FILE` there, in the unpacked download of the same version. It also prints `Code:` and 32 hex digits, the start of the fingerprint of the certificate authority.

**On computer B**, from the unpacked download:

```bash
sudo ./fps setup --join agent-b.fpsjoin               # asks whether computer A shows the same code
sudo ./fps setup --join agent-b.fpsjoin --code CODE   # compares instead, for a script
sudo ./fps setup                                      # upgrade, or finish a join, without a file
```

`setup --join` installs only the agent: `fps`, `fps-agent`, the modules, the licence and notices, and the unit `fps-agent.service`, which runs as the user `fps-agent` and starts at boot. It shows the address of computer A and the code, and asks `Does computer A show the same code? [y/N]`. Without a terminal it refuses unless `--code` is given; spaces, dashes and case do not matter there. A file on its way could be changed to lead computer B to another controller, and only this comparison finds that. `--dry-run` shows the code and changes nothing. `--code` is also accepted with `--dry-run`, where a wrong code is an error.

It refuses, before it changes anything: a join file that other users can read, that is a link, or that lies in a folder that others can change (such as `/tmp`); an expired file; a file of another version; a computer that has a controller; and a computer A that it cannot reach. It deletes the file after success. A join or an upgrade succeeds only when the agent has a session with computer A. An upgrade that does not get one goes back to the version before.

`sudo fps status` on computer B shows the name, the state of the agent, whether computer A is reachable, and the end of the certificate. `sudo fps uninstall` removes the agent with its key and certificate, and names the `agent remove` command for computer A. Test captures stay until `--purge`.

**What `add` changes.** The controller has to listen for agents on other computers. `add` sets `grpc_listen` and `enroll_listen` in `/etc/fps/controller.yaml` to `0.0.0.0`, adds the addresses to `tls_names`, and restarts the controller. It does not touch `listen`: the web page and the REST API stay on loopback. The ports are then open on every network of computer A, not only on the address that you gave. With a firewall, open TCP 8444 and 8445 only towards computer B. An upgrade keeps the change.

**When it refuses.** The address must be an IPv4 address of computer A. A run must not be active when the controller has to restart. No agent of that name may be online. `add` also leaves a configuration alone that it cannot change for sure, such as `tls_names` as a list over several lines, and prints the lines to write by hand.

**When the controller does not come up** with the change, `add` puts the old file back and restarts. Until the change is checked, the old file is in `/etc/fps/controller.yaml.fps-before`. If `add` was killed in between, run it again: it uses the change if the controller works with it, and else puts the old file back. It does not do that during a run, or when you changed the file yourself since then: it then says what to do. `add` also refuses a controller with `insecure_plain_grpc` on. When the ports are open but the file for computer B could not be made, `add` says how to close them.

**The join file** holds the certificate authority of the controller and a token that works once, for one hour (`--ttl`, up to 7 days). Whoever has it can enroll one agent under that name, and gets no access to the API. Only its owner can read it (mode 0600). `add` writes it only to a folder that only you and root can change, so not to `/tmp`. For a lost or expired file, run `add` again: it makes a new one and restarts nothing. `--dry-run` prints the steps and changes nothing.

**`remove`** ends the certificate of the agent and its session, and the unused tokens of that name. The controller still lists the name, as offline, and the ports stay open.

## Modules

An author of a module needs only the download of a release: no checkout, no Python, and no Rust (CLI-06). The loop is below, after `./fps up` or with the permanent install.

```bash
./fps module guide                  # how to write a module, 1,500 words at most
./fps module new acme_ping          # write ./acme_ping, which passes check and test as it is
./fps module check ./acme_ping      # what a run would refuse or get wrong
./fps module test ./acme_ping       # every scenario in memory, without a controller
./fps module install ./acme_ping    # check, upload, and give it to the local agent
# edit, then
./fps module install ./acme_ping --bump --run   # and run its test
```

Every command ends with the next step, and `fps module --help` shows the loop.

**guide** prints [`modules/AGENTS.md`](https://github.com/alrawi/FixingPointSystem/blob/main/modules/AGENTS.md), of which `fps` holds a copy, so an author with a download reads the guide that belongs to this version.

**new** `NAME [--dir DIR]` writes `DIR/NAME` (default `./NAME`) from a copy of `modules/_template/` that is inside `fps`, without the native Rust crate and the README of the template, which serve a checkout. The name starts with a lower case letter, holds lower case letters, digits, and underscores, and has at most 63 characters. `vars`, `session`, `last`, `profiles`, `dist`, `true`, `false`, and `all` are reserved, and the name of a module that comes with the download is refused. `new` also writes a short `AGENTS.md`, which sends an agent that works on the module to `fps module guide`. `new` never writes into something that exists.

**check** and **test** run `fps-agent module check` and `module test` and pass every option and the exit code through: 0 for clean or warnings, 1 for an error, 2 for a wrong command line. The agent is the one beside `fps`, else `/opt/fixingpoint/current/fps-agent`. The modules of `requires` are found in the modules directory of the `fps up` install while it runs, else of the permanent install, else of a stopped `fps up` install, else of the download, unless `--modules DIR` is given. In the text output, the hints of the agent that name `fps-agent` name `fps`.

**pack** `DIR [--output FILE]` writes `NAME-VERSION.tar.gz` with `manifest.yaml` at its root and prints the tree digest that the controller computes. It leaves out and names files and directories that start with a dot, editor backups (`*~`, `#*#`, `*.bak`, `*.orig`, `*.rej`, `*.swp`, `*.swo`), `target/` and `__pycache__/` directories, the `AGENTS.md` at the root of the module, and earlier archives of the module. It refuses links, special files, and names that the registry refuses. The same tree gives the same bytes.

**install** `DIR [--force] [--bump] [--run]` runs the check first. When the check does not pass, nothing is uploaded and the exit code is that of the check, unless `--force` is given. Then it uploads the archive and places the tree for the agent. The tree is replaced in one step, and its digest is that of the upload.

Since 1.3.0, `--run` then does what the printed command does: it uploads `NAME-test.yaml`, runs it on the agent that the command names, and follows the run. The exit code is 0 when the run met its criteria, and 1 when it did not. When sessions failed, the output ends with why. `--run` needs an agent that has the module at the end of the install: the one on this computer, or one that takes the module from its controller. Where only root can place the tree, the printed `sudo` command has `--run`. With `--json`, the output is that of `run start --watch --json`.

| Controller | Where the tree goes |
|---|---|
| `fps up` | `~/.local/state/fixingpoint/modules/NAME` |
| Permanent install, as root | `/opt/fixingpoint/modules/NAME`, under the lock of `setup` and `uninstall` |
| Permanent install, without root | Nowhere when the agent takes the module from the controller. Otherwise `install` prints the `sudo` command that finishes |
| Another computer (`--url`) | Nowhere for an agent that takes the module from the controller. For any other agent `install` writes the archive here and prints a copy command |

An agent since 1.3.0 takes a module from the controller, unless the module has native functions or an `extension.wasm`, or the agent runs with `--installed-modules-only`. Any other module needs the tree on the computer of every agent. `fps` does not know which modules have native functions, so it prints the copy step for every module with `functions` in its manifest. [Agent](Agent.md#modules-from-the-controller) explains why.

A version in a registry never changes. When the controller has the version with the same files, only the tree is placed. With other files, `install` says to raise `version` in `manifest.yaml`, and `--bump` raises the patch number in the file, changes no other byte of it, and says so. The API of the controller does not say which files a version holds. `fps` reads that from the registry of the `fps up` install, or, as root, of the permanent install, below the `data_dir` of `/etc/fps/controller.yaml` (by default `/var/lib/fps`). For any other controller it remembers its own uploads in `modules.json` beside its history file. When neither tells which files a version holds, `install` places nothing, says so, and names the way on: the `sudo` command on a permanent install, or `--bump`, which sends the files as a new version.

After the upload, `install` writes `NAME-test.yaml` beside the module directory, unless that file exists, and prints the command that uploads and runs it. The test runs every scenario over loopback, 10 sessions a second for 5 seconds. Scenarios with a `server_port` parameter get ports of their own. The test names an online agent and an interface that the agent reports, `lo` when it has it, else its first one, as `fps demo` does. With no agent online, or one that reports no interface, no file is written, and the next `install` writes it. Delete the file to get a new one.

## Layout

| Path | Purpose |
|---|---|
| `cmd/fps/` | The binary, which handles SIGINT, SIGTERM, and SIGHUP (unless ignored, as under `nohup`) and calls `fpscli.Execute` |
| `internal/fpscli/` | The commands, the HTTP client, the output, and their tests against a stub server. `local.go`, `bundle.go`, and `cmd_up.go`, `cmd_local.go`, `cmd_demo.go` are the local install, `system.go`, `setup_files.go`, `units.go`, `cmd_setup.go`, and `cmd_uninstall.go` the permanent one, and `sys_linux.go` holds its system calls, so the client also builds for other systems |
| `e2e/` | End to end tests against a real controller, with fake agents, and with a real agent for the local install |
| `.golangci.yml` | The linter configuration of the controller, unchanged |

## Commands

| Command | API operation | Output |
|---|---|---|
| `fps --version` | none | `fps <version>`. A release build sets the version with `-ldflags "-X main.version=..."`, and another build prints `fps dev` |
| `fps config upload FILE\|-` | `createConfig` | The configuration id on standard output |
| `fps config validate [--id ID] [FILE\|-]` | `createConfig`, then `validateConfig` | The report with its findings. The API has no dry run, so a file is stored first |
| `fps config show ID` | `getConfig` | The stored configuration as JSON |
| `fps config list [--page-size N] [--page-token T] [--all] [--all-controllers]` | `listConfigs` | One line per stored configuration, newest first, see below |
| `fps run start CONFIG_ID [--agent ID]... [--label K=V]... [--watch] [--capture FILE]` | `startRun`, with `--capture` also `getConfig`, `startCapture`, `downloadCapture`, and `listCaptures` | The run id. With `--watch` the command follows the run and exits by its outcome. For `--capture` see [Recording the traffic](#recording-the-traffic-of-a-run) |
| `fps run list [--state S] [--page-size N] [--page-token T] [--all]` | `listRuns` | One line per run, newest first |
| `fps run show ID` | `getRun` | State, reason, totals, and the criteria of the verdict |
| `fps run stop ID [--force]` | `stopRun` | The new state |
| `fps preflight TEST.yaml\|CONFIG_ID [--agent ID]...` | `createConfig`, `getConfig`, `startRun`, `getRun`, `getRunReport`, `getRunMetrics`, `stopRun`, `getModule` | See [Preflight](#preflight) |
| `fps watch RUN_ID` | `getRun`, `streamRunMetrics` or `getRunMetrics` | Live metrics, then the final state and verdict |
| `fps report RUN_ID [--format text\|json\|csv\|html] [-o FILE]` | `getRunReport` | `text` is a summary that the client renders from the JSON report |
| `fps module guide\|new\|check\|test\|pack\|install` | `installModule`, `listAgents` | See [Modules](#modules) |
| `fps up`, `down`, `status`, `demo`, `token` | several | See The local install |
| `fps setup`, `uninstall` | several | See The permanent install, and [A second computer](#a-second-computer) for `--join` |
| `fps agent add NAME --address ADDR`, `agent remove NAME` | `listAgents`, `listRuns` | See [A second computer](#a-second-computer) |

Flags and arguments mix freely, so `fps run stop r1 --force` and `fps run stop --force r1` both work. `fps help` prints the usage, and `fps <command> -h` prints the flags of one command.

`fps config list` asks the controller with `GET /v1/configs` (`listConfigs`, REST 0.7.0, served since CTL-37), so it shows every stored configuration, including those that other people or other machines uploaded, with the columns `ID`, `NAME`, and `CREATED`. `--page-size`, `--page-token`, and `--all` work as in `fps run list`, and `--json` prints `{items, next_page_token}`. Any other failure of the request, such as 401 or 500, is the answer of the command: the history never hides an error.

The local history file is only a fallback. A controller that answers the first request with 501, which means that it does not serve `listConfigs`, makes the command list the uploads of this machine to `--url` from `$XDG_STATE_HOME/fps/configs.json` or `~/.local/state/fps/configs.json` (mode 0600, no secret), with the columns `ID`, `NAME`, `UPLOADED`, and `SOURCE`, and say so on standard error. `fps config upload` keeps writing the file for that purpose. `--all-controllers` is a property of the file and never calls a controller: it lists the uploads of this machine to every controller and adds the column `CONTROLLER`. The end to end test uploads a configuration through the CLI and one through the REST API, and checks with an empty history file that `fps config list` shows both, newest first, and pages through them. The controller serves `listRuns` since CTL-35, so `fps run list` exits with 0 and the end to end test checks that it shows the runs that it started. Against a controller that still answers 501 the command exits with 5 and says that the controller does not implement the operation.

## Global flags and environment

Each global flag works before and after the command name.

| Flag | Environment | Meaning |
|---|---|---|
| `--url URL` | `FPS_URL` | Controller base URL. The default is the controller of `fps up` when it ran for this user, and `https://localhost:8443` otherwise. The client adds `/v1` |
| `--token-file FILE` | `FPS_TOKEN_FILE` | File that holds the API token. The client warns when other users can read it |
| none | `FPS_TOKEN` | The token itself, for a CI secret |
| `--ca-file FILE` | `FPS_CA_FILE` | PEM CA certificates that the client trusts for HTTPS, added to the system roots |
| `--json` | `FPS_JSON` | Print the answer of the controller as JSON |
| `--timeout D` | none | Timeout of one request, default 30s. It does not apply to a metrics stream |
| `--insecure-http` | `FPS_INSECURE_HTTP` | Allow the token over plain `http` to a host that is not loopback |
| `--history-file FILE` | `FPS_HISTORY_FILE` | The list of uploaded configurations, the fallback of `fps config list` for a controller without `listConfigs` |

The token comes from `--token-file`, then `FPS_TOKEN_FILE`, then `FPS_TOKEN`, and for the local install from its token file. There is deliberately no `--token` flag, because a command line shows in the process list. The client sends it as `Authorization: Bearer <token>`, as the contract's `bearerToken` scheme says. Apart from `fps token`, no output, error, or log line shows it, and the client replaces it with `[redacted]` in any text that a server sends back. The client never follows a redirect, so the token reaches the configured host only. It refuses to send the token over `http` to a host other than loopback unless `--insecure-http` is set.

## Output

Without `--json`, results are text: tables for lists, `Key: value` blocks for one object. Data goes to standard output and messages such as "stored configuration" go to standard error, so `id=$(fps config upload smoke.yaml)` works. With `--json` the client prints the controller's answer unchanged, indented. `fps config list --json` and `fps run list --json` print an object with `items`. Errors always go to standard error as text.

## Preflight

`fps preflight TEST.yaml` (or the id of an uploaded configuration) tells a blocked path from a missing setup before a long run. It runs a copy of the test, named `preflight-<name>`, with the same ports, pools, modules, and parameters. Every entry of the mix starts 4 sessions a second for 5 seconds, whatever its weight, with no ramp, warm up, or criteria. The starts are random in time, so an entry gets about 20 sessions, and fewer than 5 in about 2 of 100,000 runs. It waits at most 90 seconds for the end of the run, and a run with long sessions takes about 30. Without `--agent`, it runs on the agents that the ports name, when every port names one, and otherwise on the reserved agents. It uploads the file as well as the copy, so the command of the full run that it prints at the end works as it stands.

It prints one finding for each scenario of the mix (two entries of one scenario share a finding), or the findings of the setup, and one last line. The exit code is the highest of the findings. A wrong setup gives no finding per entry, because the counts would say nothing.

| `finding` in `--json` | Exit | Text |
|---|---|---|
| `ok` | 0 | `All N sessions arrived and came back.` |
| `still_running` | 0 | `Traffic passes in both directions. M of N sessions had not ended when preflight stopped: this scenario takes longer than preflight waits, so their end was not checked.` |
| `nothing_arrives` | 1 | `Blocked. None of N sessions arrived at the servers: the traffic is dropped on the way, or there is no route. If a rule of the device under test blocks this traffic, this is the wanted result.` A connection counts only when the first answer gets back, so the route check follows |
| `data_dropped` | 1 | `Blocked. R of N sessions arrived at the servers and none finished there: the handshake passed and the data was dropped.` For a module whose protocols are all TCP: `The device under test drops or changes the data after the handshake, on the way there or back.`, and no route check, as the handshake proves the way back. Else: the device, then `For UDP, the servers' computer can also have no route back to the clients.` and the route check |
| `no_answers` | 1 | `Blocked. Requests arrive and answers do not come back. M sessions finished on the servers and failed on the clients: the answers did not come back.`, both causes (the device drops the answers, or no route back), and the route check |
| `partly_arrives` | 1 | `Blocked in part. M of N sessions did not arrive at the servers.` |
| `some_fail` | 1 | `Blocked in part. M of N sessions did not succeed.` |
| `local_failure` | 2 | `M of N sessions failed on this computer, without a device in the path. Most frequent reason: R.`, and where to look. It takes the place of every `Blocked` finding on one computer |
| `agent_setup` | 2 | `On the computer of agent A:` and the lines of the agent as they are, for a missing address or route the causes and `run:` with the commands |
| `clocks_apart` | 2 | `The controller refuses the test: agent clock offset above the limit (limit 10ms): ...` |
| `agent_missing`, `agent_busy`, `no_agent`, `interface_missing`, `module_missing`, `refused` | 2 | `The controller refuses the test:`, the cause, and the next step |
| `agent_failed` | 2 | `An agent stopped working during the preflight run, so the counts say nothing.`, the usual cause, a port of the servers that another program holds, and `ss -lntup` on their computer. The API gives no cause; the log of the agent names it |
| `run_failed`, `stopped`, `no_end` | 2 | What happened to the preflight run, and where to look |
| `not_started` | 2 | `No session started, so nothing was tested.` |
| `unsupported` | 2 | A `server_sim` test: its clients are real, so preflight starts nothing |

The route check is `Check on the servers' computer (agent B): ip route get <first client address>`. The last line is `All is well. Start the full run: fps run start ID --agent A --agent B --watch`, `Blocked. If that is not wanted, change the device or the route, then check again: fps preflight TEST.yaml`, or `The setup is not ready. Do what the lines above say, then check again: fps preflight TEST.yaml`. When the run is on one computer, a line before it says that the traffic stays there, and no finding says `Blocked`. A run is on one computer when one agent runs both sides on the kernel backend, or with every port on one interface; one agent with AF_XDP on two interfaces can have a device between them. When nothing is blocked and a scenario is `still_running`, the last line is `Nothing was blocked, but the end of the sessions of SCENARIO was not seen. Start the full run: ...`.

**Long sessions.** When the run is still going 15 seconds after it started running, preflight stops it, and the sessions that stay open for 10 seconds more are cut, which counts them as failed with the reason `aborted`. A scenario is `still_running`, not blocked, when all its sessions arrived, it has no failure with another reason, and both the clients and the servers received bytes. A dropped packet shows as `expect_timeout` or `connect_timeout` when the scenario waits less than that, and else as a side that received no byte. To get the counts by reason, the copy carries the criteria `sessions.failed >= 0` filtered by scenario and reason, which cannot fail.

Exit code 2 also means a command line that `fps` cannot read, as for every command. A script reads `--json`: preflight prints a document for every finding, whatever its exit code, and exit 2 with no document means a command line that `fps` cannot read, which also says `Run 'fps help' for usage.` on standard error. Codes 3 to 6 and 130 keep their meaning, and print no document.

`--json` prints `{result, exit_code, config_id, run_id, one_computer, findings[], summary, next_command}`, where `result` is `ok`, `blocked`, or `setup`. Each finding has `finding`, `exit_code`, `text`, and, where they apply, `failure_reason`, `first_failure` (where the first client session failed for that reason and what it saw, since 1.3.0), `entry`, `agent`, `check`, and `sessions_started`, `sessions_succeeded`, `sessions_arrived`, `sessions_finished`.

The text report of a run on more than one agent (`fps report`) adds the role of each agent, the sessions that arrived and finished at the servers, and the same sentences. Since 1.3.0 the text of a run with failed sessions has the section `Why sessions failed`, with the flow, the action, the reason, and what the session saw, for the first failures of each scenario.

## Recording the traffic of a run

Since 1.3.0, `fps run start` can write the traffic of a run into a file that Wireshark opens:

```bash
fps run start CONFIG_ID --capture run.pcapng
```

The command follows the run as `--watch` does, and writes the file at its end. An older file of that name is replaced. On standard error it says what the file holds, why the recording ended, and what is missing.

| Flag | Meaning |
|---|---|
| `--capture FILE` | The file. Its directory must exist and be writable, which the command checks before the run starts |
| `--capture-port PORT` | The name of a port of the test, or server ports such as `80`, `80,443`, or `8000-8999`. By default the port of the clients, which has both directions of all traffic. A test with clients on more than one port needs the flag |
| `--capture-session-bytes N` | How much of each session to record, 1 to 33554432. The default is 1048576 (1 MiB). It needs a controller with REST 0.21.0 |

- The recording begins as soon as the run is in the state `running`. A session that opened before that moment is not in the file.
- It ends at 100 MiB, and the command says so. A fast test reaches that in a second, so record a slow copy of the test.
- The agent builds the frames from the bytes of the sessions, so the file shows what the test sent and received, and not what a device between them changed in the headers.
- TLS stays encrypted. The keys come only with `export_tls_keys` of the REST API.
- The exit code is that of the run. When the run passed and the file could not be written, it is that of the failed request, or 1 when the run ended before the recording could start.
- Ctrl-C leaves the run running and writes no file. The recording stays on the controller, and the command prints its id.

## Watching a run

`fps watch` reads the Server Sent Events stream of `GET /runs/{id}/metrics:stream`, which sends one event per second per view. It follows the views `application`, `scenario`, and `port` unless `--view` names others, and `--side server` counts the server side.

- On a terminal it redraws a table. Elsewhere, or with `--lines`, it prints one line per sample: `ts view key name=value ...`.
- It shows the headline metrics (session counts and rate, bytes, throughput, port drops), and from 1.2 the response time at p50, p90, and p99 in milliseconds with the answered share. Each value covers the run from its start up to the time of its line. `--metric NAME` shows the named metrics and their statistics, and `--all-metrics` shows everything.
- With `--json` it prints one object per line, `{"event":"sample","sample":{...}}` for each sample and a last `{"event":"end","run":{...}}`.
- When the stream drops before its `end` event and the run still lives, the client reconnects, with a pause of one to five seconds, and gives up after ten failures in a row.
- When the controller answers 501 to the stream, or with `--poll`, the client polls `GET /runs/{id}/metrics` and the run every `--interval` (default 1s).
- When the run already ended, the command prints the final state at once.

From 1.2, `fps run show`, `fps report`, and the end of a watch have a `Response time` block: p50, p90, p99, and `Answered:`, with a note when some request got no answer. Only answered requests count. A stalled device can hold back or drop requests without raising these numbers, so check Answered too. A test without requests says `No requests in this test`, and a run of agents older than 1.2 says `not measured by this agent`.

**Warm up (from 1.2).** When a run left out a warm up (`timeline.warmup_s`), `fps run show`, `fps report`, and the end of a watch say `The first N s were warm up and do not count.` The totals and the verdict cover the time after it. The lines of a watch cover the whole run, and so do the sessions that arrived and finished at the servers, which the report of a run on two agents marks with `warm up included`. [Controller](Controller.md#warm-up) has the rules.

**Captures (from 1.2).** `fps run show` reads the report of the run and prints one line for each file of each capture, with its note: why the capture ended and what the file lacks. See [Controller](Controller.md#what-a-capture-held-from-12).

A watch ends with the final run state, the totals, and the criteria of the verdict, and its exit code follows the outcome. Ctrl-C stops the watch and leaves the run running.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success. A command that waits for a run exits 0 when the run completed and its verdict did not fail |
| 1 | Negative result: an invalid configuration, a run that failed, was aborted, or missed its criteria, or a [preflight](#preflight) that found the traffic blocked |
| 2 | Usage error. `fps preflight` also exits 2 when the setup is missing something |
| 3 | HTTP 401 or 403. The message names the missing scope when the controller does |
| 4 | HTTP 404 |
| 5 | Any other error response, including 422 on an upload and 501 |
| 6 | The controller is unreachable, TLS verification failed, or the request timed out |
| 130 | Interrupted by SIGINT, SIGTERM, or SIGHUP |

`fps run show`, `fps report`, and `fps run list` print what they find and exit 0 even for a failed run, because they describe a run rather than wait for it.

## Tests

| Level | What it checks |
|---|---|
| Unit tests in `internal/fpscli/` | Each command against a stub server that records its requests: the token sources and their precedence, that no output shows a token, TLS with a CA file, every exit code, the upload content types, the pages of `run list`, the event stream with reconnection and the polling fallback, the JSON lines, the report formats, and an interrupt |
| End to end test `TestEndToEnd` in `e2e/` | The real `fps-controller` in plain mode on loopback with a temporary data directory and three tokens, and fake agents. It validates, uploads, lists, and shows a configuration, starts a run, watches it to completion, reads the run and its report in text, JSON, CSV, and HTML, starts a run whose criterion fails and expects exit 1, stops a run, and checks the 401, 403, 404, and unreachable codes |

| End to end tests in `e2e/local_test.go` | A bundle directory with `fps`, the controller of the checkout, an agent, and three modules, run as a user that is not root: `up` in a shell that is then hung up, modes, loopback listeners, no token on a command line or in a log, `demo`, `status`, each error, the repair after a killed program, and `down`. `FPS_E2E_AGENT` names the agent binary, for example that of a release. Without it the tests that need it skip, and with `FPS_REQUIRE_AGENT=1` they fail |
| Unit tests in `internal/fpscli/module_*_test.go` | The module commands with a fake agent and a stub registry. `TestEmbeddedTemplateIsNotStale` compares the copy inside `fps` with `modules/_template/`, and `TestEmbeddedGuideIsNotStale` the guide with `modules/AGENTS.md`; `-run TestEmbedded -update-template` refreshes both |
| End to end tests in `e2e/module_test.go` | `TestLocalInstallModule` installs a new module and runs it, with any agent. `TestModuleLoop` runs new, check, test, install, and a run; it needs an agent with `module test` and skips without one, or fails with `FPS_REQUIRE_MODULE_TEST=1` |
| End to end tests in `e2e/guide_test.go` | Every command block of `modules/AGENTS.md`, as it is written, with the captures decoded by tshark; the functions for lengths that the guide names; and the table of rules and the anchors of [Module Development](Module-Development.md). `FPS_REQUIRE_DECODER=1` makes a missing tshark or a missing right to capture a failure |
| Unit tests in `internal/fpscli/setup_test.go` | setup and uninstall against a directory that stands for `/`, with fakes of `useradd`, `systemctl`, and the controller: dry run, modes, a second run, upgrade, rollback, interrupt, a kill after every step followed by each way forward, a lost record, each refusal, and links |
| End to end test `TestPermanentInstall` in `e2e/setup_test.go` | The same on a real systemd host, as root, with two upgrades killed by `kill -9`, and the module loop of an operator: `new`, `install`, the printed `sudo` command, and the printed test. It installs for the whole machine, so it runs only with `FPS_ALLOW_SETUP_TEST=1`, on a machine that may be thrown away, such as a hosted runner |

`TestMain` builds `fps`, `fps-controller`, and `fps-fakeagent` into a temporary directory. When `../controller` cannot build, for example without access to the Go module proxy, the end to end test skips with the build error, and `-short` skips it on purpose.

### The fake agent helper

`controller/cmd/fps-fakeagent` is a thin wrapper around `controller/internal/fakeagent` that connects fake agents to a controller, because `cli/` cannot import `controller/internal/`. It is a test helper and no product.

```bash
fps-fakeagent -controller 127.0.0.1:8444 -agents local,other -ports lo -finish-after 3s
```

The agents speak plain gRPC, so the controller needs `insecure_plain_grpc: true`. They simulate traffic at the session rate of their plan. With `-finish-after` each agent ends its plan after that time, as an agent does after its last load phase, so a run completes on its own. The command prints `fake agents ready` once every agent registered, and it exits with 0 on SIGINT or SIGTERM.

## Checks

| Command | Runs |
|---|---|
| `make lint-cli` | `gofmt -l`, `go vet ./...`, and `golangci-lint run` in `cli/`, which it skips with a notice when the binary is missing |
| `make test-cli` | `go test -race ./...` in `cli/`, including the end to end test |
| `make test-cli-e2e` | Only the end to end test, verbose |

All of them build with `GOWORK=off`, as the root Makefile exports it.
