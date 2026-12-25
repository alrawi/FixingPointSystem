# Test a firewall with two computers

This page takes you from two computers and one firewall to a report. One computer plays the clients, the other plays the servers, and the firewall that you test stands between them. You type commands, and you need no programming.

The test of QA-19 runs the command blocks of this page on every change to them, so they work as written with the names and addresses of the drawing.

## What you need

- Two computers with Linux (kernel 6.3 or later, for example Ubuntu 24.04), each with two network ports.
- The download of a release, unpacked on both computers.
- A right to run `sudo` on both.

## The drawing

```text
                 management network (your normal network)
          10.10.0.1 ----------------------------------- 10.10.0.2
              |                                             |
      +---------------+        +----------+        +---------------+
      |  computer A   |        | firewall |        |  computer B   |
      |  the clients  | eth1 --| under    |-- eth1 |  the servers  |
      |  and the      |        | test     |        |               |
      |  controller   |        |          |        |               |
      +---------------+        +----------+        +---------------+
          10.1.0.2          10.1.0.1  10.2.0.1         10.2.0.2

      test addresses of the clients:  198.18.0.0/24  (on computer A)
      test addresses of the servers:  198.19.0.0/24  (on computer B)
```

Each computer has two ports:

- The **management port** is how you reach the computer. The two computers talk to each other over it to run the test. It never carries test traffic.
- The **test port**, `eth1` here, is plugged into the firewall.

The names of your ports may differ. `ip link` lists them. Use your names and your addresses in place of those of the drawing, in every command.

## Which addresses to choose

| What | Drawing | What to choose |
|---|---|---|
| Management addresses | 10.10.0.1 and 10.10.0.2 | The addresses that the computers already have |
| Test ports | 10.1.0.2 and 10.2.0.2 | One free address in the network of each side of the firewall |
| The firewall | 10.1.0.1 and 10.2.0.1 | The addresses of the firewall's own ports |
| Test addresses | 198.18.0.0/24 and 198.19.0.0/24 | Two ranges that nothing in your network uses. 198.18.0.0/15 is reserved for tests, so keep these unless you have a reason |

The firewall must have these two routes: `198.18.0.0/24` goes to 10.1.0.2, and `198.19.0.0/24` goes to 10.2.0.2. Set them in the firewall the way its manual says. It must also allow the traffic that you want to see pass.

## Step 1: the test ports

On computer A:

<!-- split:a-address -->
```bash
sudo ip addr add 10.1.0.2/24 dev eth1
sudo ip link set eth1 up
```

On computer B:

<!-- split:b-address -->
```bash
sudo ip addr add 10.2.0.2/24 dev eth1
sudo ip link set eth1 up
```

## Step 2: the routes

Each computer must hold its own test addresses and send the other range to the firewall. On computer A:

<!-- split:a-route -->
```bash
sudo ip route add local 198.18.0.0/24 dev lo
sudo ip route add 198.19.0.0/24 via 10.1.0.1 dev eth1
```

On computer B:

<!-- split:b-route -->
```bash
sudo ip route add local 198.19.0.0/24 dev lo
sudo ip route add 198.18.0.0/24 via 10.2.0.1 dev eth1
```

**Do not leave out a line.** Without the second route, computer B would send its answers over the management network, around the firewall. The program then refuses to run the test, and prints the command that repairs it.

Addresses and routes are gone after a restart of the computer. Run steps 1 and 2 again then.

## Step 3: install on computer A

Go to the directory of the unpacked download and run:

<!-- split:a-setup -->
```bash
sudo ./fps setup
```

This installs the controller, which runs the tests, and the first agent, which is named `local`. An agent is the program that sends and receives the test traffic.

As installed, the controller listens to its own computer only. Open the two ports that the second agent needs, and tell the controller the address that the second computer dials. Run this block **once**: a second `tls_names` line stops the controller from starting.

<!-- split:a-open -->
```bash
sudo sed -i -e 's/^grpc_listen:.*/grpc_listen: "0.0.0.0:8444"/' -e 's/^enroll_listen:.*/enroll_listen: "0.0.0.0:8445"/' /etc/fps/controller.yaml
echo 'tls_names: [localhost, 127.0.0.1, 10.10.0.1]' | sudo tee -a /etc/fps/controller.yaml
sudo systemctl restart fps-controller
until sudo curl -s -o /dev/null --unix-socket /var/lib/fps/pki/admin.sock http://localhost/; do sleep 1; done
```

The last line waits until the restarted controller answers. If it still waits after a minute, press Ctrl-C and look at `sudo systemctl status fps-controller`.

Both ports demand a certificate or a one time token. The web page and the API stay closed to other computers. If computer A runs its own firewall, allow TCP 8444 and 8445 from 10.10.0.2.

## Step 4: the second agent on computer B

Computer B needs two files from computer A: a token, which lets the new agent join once within an hour, and the certificate by which it recognizes the controller. On computer A, in the directory of the download:

<!-- split:a-token -->
```bash
(umask 077; sudo -u fps /opt/fixingpoint/current/fps-controller token -admin-socket /var/lib/fps/pki/admin.sock -agent-id agent-b > agent-b.token)
cp /etc/fps/ca.crt ca.crt
```

Copy both files into the directory of the download on computer B. With `ssh` this is one command (use your user name, and the directory where you unpacked it). A USB stick does the same.

<!-- split:copy -->
```bash
scp agent-b.token ca.crt user@10.10.0.2:fixingpoint/
```

On computer B, in the directory of the download, start the agent:

<!-- split:b-agent -->
```bash
sudo ./fps-agent connect --controller https://10.10.0.1:8444 --enroll-address 10.10.0.1:8445 --agent-id agent-b --modules ./modules --backend kernel --cert-dir ./agent-pki --tls-ca ./ca.crt --enroll-token-file ./agent-b.token
```

The command keeps running and prints what it does. Leave its window open while you test. Ctrl-C stops it. The same command starts it again later, also without the token file, which the agent deletes after it joined. It is not started at boot.

## Step 5: the test file

On computer A, this writes the test to the file `two-machines.yaml`:

<!-- split:a-testfile -->
```bash
cat > two-machines.yaml <<'EOF'
apiVersion: fixingpoint.dev/v1alpha1
kind: Test
metadata: { name: two-machines }
topology: app_sim
network:
  ports:
    - { name: client0, location: local/eth1 }
    - { name: server0, location: agent-b/eth1 }
  host_pools:
    - { name: clients, port: client0, role: client, ipv4: 198.18.0.0/24, count: 16 }
    - { name: servers, port: server0, role: server, ipv4: 198.19.0.0/24, count: 1 }
profile:
  basis: sessions
  mix:
    - { scenario: http1/single_fetch, weight: 1 }
    - { scenario: dns/lookup_a, weight: 1 }
load:
  objective: { type: sessions_per_second, value: 10 }
  phases:
    - { name: steady, duration_s: 10, shape: hold }
timeline: { seed: 7 }
criteria:
  - { metric: sessions.failed_ratio, op: "==", value: 0 }
EOF
```

The two lines under `ports` say where each side runs: `local/eth1` is port `eth1` of computer A, and `agent-b/eth1` that of computer B. This test fetches web pages (TCP port 8080) and looks up names (UDP port 53), 10 sessions a second for 10 seconds. A *session* is one such exchange from start to end.

## Step 6: check the setup with preflight

On computer A:

<!-- split:a-preflight -->
```bash
sudo fps preflight two-machines.yaml
```

Preflight runs the test for a few seconds and tells you one of three things:

| Its last line starts with | Meaning | What to do |
|---|---|---|
| `All is well` | Every session arrived and came back | Start the full run |
| `Blocked` | Some traffic did not get through. If your firewall should block it, this is the result that you wanted | Otherwise change the firewall or the route, and run preflight again |
| `The setup is not ready` | Something is wrong on a computer, for example a missing address | Do what the lines above it say |

For each scenario it prints what happened. When a line starts with `Blocked. None of` or says that answers do not come back, it also prints a command to check the way back on computer B. A scenario with long sessions, such as `ntp/poll_cycle`, ends with `Nothing was blocked, but the end of the sessions ... was not seen`, which is not a fault.

## Servers on more than one port

The program checks that computer B sends its answers through the test port. It does not check this when the servers of one test are on several ports of computer B. Check it yourself then. Run this on computer B, once for each pool of clients:

<!-- split:b-guard -->
```bash
ip route get 198.18.0.1
```

The answer must name a test port, here `dev eth1`. If it names your management port, the answers go around the firewall and the test can pass although the firewall never saw them.

## Step 7: run it

Preflight prints the command of the full run, with an identifier that starts with `cfg_`. Run it on computer A with `sudo` in front, or type it with that identifier in place of `CONFIG_ID`:

<!-- split:a-run -->
```bash
sudo fps run start CONFIG_ID --agent local --agent agent-b --watch
```

The command prints an identifier that starts with `run_`, follows the run, and ends when the run ends.

## Step 8: read the result

Write the report as a web page, with the identifier of the run in place of `RUN_ID`, and open the file in a browser:

<!-- split:a-report -->
```bash
sudo fps report RUN_ID --format html > report.html
```

Without `--format html`, `fps report` prints a short text with the same sentences.

Look at three things:

1. **Verdict.** `passed` or `failed`. It follows the `criteria` of the test file: here, no session may fail.
2. **Arrived at the servers** and **Finished at the servers.** How many of the sessions that the clients started reached computer B, and how many were completed there.
3. **The sentence below them**, when something is wrong.

| The report says | What it means | Where to look |
|---|---|---|
| Arrived and finished equal the sessions started, verdict `passed` | The firewall let everything pass | |
| Nothing arrived at the servers | The traffic is dropped on the way, or a route is missing | The firewall's rules and routes, then step 2 on both computers |
| Some of the sessions did not arrive | Part of the traffic is blocked, often one port | The table of scenarios in the report shows which one failed |
| Sessions arrived and none finished | The connection opened, and the data was dropped | A firewall that inspects content. For voice calls and other traffic over UDP, it can also mean that the answers were dropped |
| More finished on the servers than succeeded on the clients | The answers did not come back | The return direction in the firewall |

A report that says **Degraded** means that the test itself had a fault, for example an agent that stopped. Its result says nothing about the firewall.

### What a blocked port looks like

With a firewall that drops TCP port 8080, the web fetches fail and the name lookups pass. The run is `failed` and not degraded. The report says that some sessions did not arrive at the servers, and its table of scenarios shows `single_fetch` with every session failed and `lookup_a` with none.

## A transparent firewall

A transparent firewall (a bridge) has no addresses of its own. The two test ports are then on one link, and the routes of step 2 have no `via`. Change the second route on both computers. On computer A:

<!-- split:a-transparent -->
```bash
sudo ip route replace 198.19.0.0/24 dev eth1
```

On computer B:

<!-- split:b-transparent -->
```bash
sudo ip route replace 198.18.0.0/24 dev eth1
```

Everything else stays. The firewall needs no routes.

## Address translation

A firewall that translates the source address of the clients (NAT, masquerade) needs nothing special: the servers answer the address that they see. If that address is not in the network of the test port of computer B, computer B needs a route to it through the firewall. If the program refuses to start because of the route to the clients, add the route that it prints: with address translation the route is not used, and adding it does no harm. A firewall that translates the address of the servers does not work with this test, because the clients dial the test addresses of the servers.

## If the run does not start

| Message | What to do |
|---|---|
| `no agents for the run` | Name both agents: `--agent local --agent agent-b` |
| A missing address or route, with a line that starts with `run:` | Run the commands of that line on the computer that the message names |
| `the answers would pass by the device under test` | Run the command of the `run:` line on computer B, with the address of your firewall in it |
| An agent is offline or unknown | Start the command of step 4 again, and look at what it prints |
| A clock offset | The clocks of the two computers differ by more than 10 milliseconds. Turn on time synchronization on both: `timedatectl set-ntp true`, or install `chrony` |

## Limits

- **The kernel backend only.** An agent that was started with `--backend af_xdp` refuses a test on two computers.
- **A full run cuts long sessions off.** When the load ends, the controller waits 10 seconds for the sessions that are still open, and counts those that are not done as failed. You cannot change the wait. These scenarios last longer as they are, on one computer too. Make them shorter with `params` in the mix, for example `- { scenario: hls/vod_segments, weight: 1, params: { segment_ms: 250 } }`:

| Scenario | Length of a session as it is | `params` that pass |
|---|---|---|
| `hls/vod_segments`, `hls/vod_ladder` | about 72 seconds | `{ segment_ms: 250 }` |
| `hls/live_refresh` | about 48 seconds | `{ segment_ms: 250 }` |
| `mqtt/keepalive` | about 3 minutes | `{ keepalive: 2, pings: 2 }` |
| `ntp/kod_rate`, `ntp/symmetric_peer` | about 64 seconds | `{ poll_interval_ms: 1000 }` |
| `ntp/poll_cycle` | about 3 minutes | `{ poll_interval_ms: 1000, poll_interval_long_ms: 2000 }` |

- **One scenario fails sometimes:** `hls/vod_segments` can end with one failed session although the firewall blocked nothing, mostly with many sessions at once. This is a known fault of the program. Run it again, and look whether the same happens with the firewall open.
- **One scenario does not work:** `strike/conn_churn` fails, on two computers and on one. It is not part of the download.
- Every other scenario of the modules of this release passes on two computers, including FTP transfers and voice calls (SIP and RTP), with a small load and an open path.
- The test of QA-19 uses IPv4. IPv6 on two computers is not tested.

## Undo

On computer A, `sudo fps uninstall` removes the installation. On computer B, stop the agent with Ctrl-C and delete the directory. A restart removes the addresses and routes.
