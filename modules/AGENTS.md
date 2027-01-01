# How to write a FixingPointSystem module

This guide is for authors who have only the download of a release. To develop this repository, read `AGENTS.md` at its root.

A module makes clients and servers speak one protocol. It is a directory of YAML files.

## 1. The loop

Run this in the directory of the download, as a user that is not root:

```bash
./fps up
./fps module new acme_kv
./fps module check ./acme_kv
./fps module test ./acme_kv
./fps module install ./acme_kv
./fps run start "$(./fps config upload acme_kv-test.yaml)" --agent local --watch
```

`new` writes a module that passes as it is. Change it, then repeat from `check`. After a change, install it with a new version, because a version never changes:

```bash
./fps module install ./acme_kv --bump
```

`check` finds what a run would refuse. `test` runs the clients against the servers in memory, with each integer parameter at its minimum, minimum + 1, default, and maximum. Correct every warning too.

## 2. The files

`manifest.yaml` names the module, its parameters, and its scenarios. Its comments explain every field. For a new scenario, add its file under `scenarios`, its settable values under `parameters`, and any number under `expected_bytes`. Delete the scenarios that you do not need there too. Delete `acme_kv-test.yaml` if `install` wrote it before, so that it writes a new one. Let the test write the right number:

```bash
./fps module test ./acme_kv --write-expected-bytes
```

A scenario is one session. This is `scenarios/length_prefix.yaml` of your new module, without its comments. It speaks the ECHO command of redis:

```yaml
scenario: length_prefix
description: A client sends a body after its length, and the server reads by that length and sends the body back.
vars:
  server_port: 9000
  body_size: 64
flows:
  - id: echo
    module: acme_kv
    client:
      - connect: { port: "{{ vars.server_port }}" }
      - send: "*2\r\n$4\r\nECHO\r\n${{ vars.body_size }}\r\n{{ fill(vars.body_size) }}\r\n"
      - expect: { pattern: "$" }
      - expect: { pattern: "\r\n" }
      - set: { reply_line: "{{ last }}" }
      - expect: { bytes: "{{ vars.reply_line }}" }
      - expect: { bytes: 2 }
      - close: fin
    server:
      - accept: { port: "{{ vars.server_port }}" }
      - expect: { pattern: "*2\r\n$4\r\nECHO\r\n$" }
      - expect: { pattern: "\r\n" }
      - set: { size_line: "{{ last }}" }
      - expect: { bytes: "{{ vars.size_line }}" }
      - set: { body: "{{ last }}" }
      - expect: { bytes: 2 }
      - send: "${{ vars.size_line }}{{ vars.body }}\r\n"
      - close: fin
```

Each side runs its actions in order. `expect` with `pattern` reads through the first match, and with `bytes` it reads exactly that many. `last` is what the previous `expect` of this side read. `set` stores it, byte for byte.

A test can set `body_size` because the manifest lists it under `parameters`. Otherwise a run uses `vars`, never the manifest's `default`. Check what the peer answered with `assert: { value: "{{ vars.status }}", equals: "200" }`, or a page that a firewall sends in its place counts as a success. There are also the actions `loop`, `delay`, and `branch` (by chance), and the functions `hex('0d0a')`, `rand_int(a, b)`, `int_bytes(value, width)`, and `now('epoch_s')`. For UDP, add `l4: udp` to the flow: each `send` is one datagram, and each `expect` reads one.

## 3. A length that is right for every size

- **Write** the length and the body from the same variable, as the client does.
- **Read** the length that came, and then read the body by it, as both sides do. A wrong length then fails `module test`. If a side reads by its own parameter, every length passes.
- A stored length still holds its line end. As a count, `64\r\n` reads as 64. In a `send` it writes the line end too.
- **Read what follows the body** with `bytes` and its exact size, not with `pattern`. A pattern skips a body that is too long. Surplus bytes then stay unread, and `module test` fails with `unread-bytes`. A run passes.

If words stand before the length, as in `VALUE key 0 64\r\n`, read each word with `pattern: " "`, and then the length with `pattern: "\r\n"`.

For every other form, borrow functions from the modules of the download. Add to `manifest.yaml`:

```yaml
requires:
  - { module: ftp, version: ">=0.1" }
  - { module: smb2, version: ">=0.1" }
```

| You need | Write |
|---|---|
| The length of a text | `ftp.length(vars.message)` |
| A sum (or a difference: `-5`) | `smb2.add(vars.body_size, 5)` |
| The number in `12:` or `{12}` | `ftp.number(last)` |
| A number as 4 bytes | `int_bytes(vars.total, 4)` |
| One of many names, such as a host | `pick('a.test, www[1-40].b.test')`, bound with `set` |
| The address of the server | `session.server_ip`, after `connect` or `accept` |
| The number in 4 bytes, big endian, below 16 MiB | `smb2.message_length(last)` |
| The number in 2 bytes, big endian | `dns.tcp_length(last)`, with `dns` in `requires` |

`set` each result before you use it as a count or an argument.

**When a message with a length holds a field with a length**, read the field by its own, and then what the outer one leaves, which is 0 bytes when both are right:

```yaml
- set: { used: "-{{ vars.field_size }}" }
- set: { left: "{{ smb2.add(vars.message_size, vars.used) }}" }
- expect: { bytes: "{{ vars.left }}" }
```

Subtract the headers between them too. A length that no side reads by passes every test.

## 4. Rules that no tool decides

- **Take every message from the specification, not from memory.** A pass proves only that your two sides agree.
- **Write `"\r\n"` in double quotes.**
- **Use `fill(n)` for bodies only.** It holds letters, digits, spaces, LF, and `.,;:-_<>/="'`, but no CR, `$`, or backslash. A body that you read up to LF ends too early, and a key with a space breaks the protocol. Write a key as `key{{ rand_int(1, 999999) }}`. Name its type `text/plain`: a decoder marks filler as malformed SDP or JSON.
- **Store a drawn value before you use it twice.** Each `fill` and `rand_int` draws a new value. `set` comes after `connect` or `accept`.
- **Read a fixed reply with its whole text**, such as `pattern: "STORED\r\n"`. Another reply then fails. A pattern cannot hold `{{ }}`.
- **Let the server take from the request what its reply repeats**, with `set` from `last`. The two sides share no variables.

## 5. Prove the protocol

Look for a decoder and its fields:

```bash
tshark -G protocols | grep -i redis
tshark -G fields | grep -P '\tresp\.'
```

The third column is the name for `-d`, here `resp`. Then run each size on a port of its own:

```bash
{ sed '/^  mix:/q' acme_kv-test.yaml
  port=9001
  for size in 1 9 10 99 100 65535 1048576; do
    echo "    - { scenario: acme_kv/length_prefix, weight: 1, params: { server_port: $port, body_size: $size } }"
    port=$((port + 1))
  done
  sed '1,/^  mix:/d; /- { scenario:/d' acme_kv-test.yaml
} > sizes.yaml
```

Capture a run of it. `tcpdump` needs root:

```bash
sudo timeout 15 tcpdump -i lo -B 65536 -U -w run.pcap net 127.94.0.0/24 &
sleep 1
./fps run start "$(./fps config upload sizes.yaml)" --agent local --watch
wait
```

Without root, let the agent capture. It cuts a session after 1 MiB (1.2: `sessions_truncated`), so end the sizes at 500000:

```bash
run=$(./fps run start "$(./fps config upload sizes.yaml)" --agent local)
api() { curl -sSf --retry 9 --retry-all-errors -H @<(printf 'Authorization: Bearer %s' "$(./fps token 2>/dev/null)") "$@"; }
url=http://127.0.0.1:8443/v1/runs/$run/captures
api --json '{"port":"client0"}' "$url"
./fps watch "$run"
api -o run.pcap "$url/$(api "$url" | grep -o 'cap-[0-9a-f]*')"
```

Decode it. The first command must print nothing. The others count each length per server port, in requests and in replies: the size of that port, plus what else your protocol counts. The requests also show the 4 of `ECHO`:

```bash
tshark -r run.pcap -d tcp.port==9001-9007,resp -Y '_ws.malformed || _ws.expert.severity == error'
tshark -r run.pcap -d tcp.port==9001-9007,resp -Y 'resp.bulk_string.length && tcp.dstport in {9001..9007}' -T fields -e tcp.dstport -e resp.bulk_string.length | sort | uniq -c
tshark -r run.pcap -d tcp.port==9001-9007,resp -Y 'resp.bulk_string.length && tcp.srcport in {9001..9007}' -T fields -e tcp.srcport -e resp.bulk_string.length | sort | uniq -c
```

For your protocol, replace `resp`, `resp.bulk_string.length`, and `body_size`. List **every** length field, because the first command misses wrong lengths. Only `module test` finds a body that is longer than its length.

Then prove that your check can fail, with a wrong length in a copy.

If there is no decoder, write the bytes of one session to files, and give them to a real client or server, or compare them with the specification:

```bash
./fps module test ./acme_kv --transcript bytes
```

## 6. What to send back

Send the archive of `./fps module pack ./acme_kv`, `sizes.yaml`, and the output of the decoder. Say which messages of the protocol you left out, and which lengths no decoder proved.

If FixingPointSystem itself is wrong, do not work around it in silence. Open an issue at https://github.com/alrawi/FixingPointSystem/issues with the output of `./fps --version`, the module, the command, and what you expected. Never send the output of `./fps token`.

The [reference](https://github.com/alrawi/FixingPointSystem/wiki/Module-Development) has every field, action, and known problem. You need it only for TLS, for several connections in one session, or for a failure that this page does not explain.
