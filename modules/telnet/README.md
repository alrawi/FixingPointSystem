# telnet module

The `telnet` module generates Telnet sessions on port 23: a user in the shell of a Linux server, an operator on a router, and a program that guesses passwords. Its native crate `fps-module-telnet` implements eight template functions in Rust under decision D10.

## Layout

| Path | Contents |
|---|---|
| `manifest.yaml` | Identity, parameter schema, the function catalog, scenarios, the fixture, and provenance |
| `scenarios/*.yaml` | Three flow programs, listed below |
| `native/` | The crate `fps-module-telnet` with the names, commands, and output in `console.rs`, the `TemplateFn` implementation `Telnet`, and the catalog `FUNCTIONS` |
| `native/examples/fixture_peer.rs` | Runs one side of every scenario over kernel sockets for the fixture capture |
| `tests/` | Catalog, interpreter, and golden transcript tests, with transcripts in `tests/testdata/` |
| `fixtures/` | The capture `telnet.pcapng`, its labels `expected.yaml`, and `capture.sh`, which records it |

## Scenarios

| Scenario | Exchange |
|---|---|
| `shell_session` | Terminal type, window size, speed, and environment negotiation, a login, `commands` (default 4) commands, and Ctrl-D |
| `router_console` | The shorter negotiation of a router, a login, `commands` show and ping commands, and `exit` |
| `login_failed` | A client that refuses every request for its terminal and sends `attempts` (default 3) names and passwords in whole lines, each refused with `Login incorrect` |

In the first two, each keystroke is a packet of its own, and the server echoes it, except for the password. The pauses between keystrokes follow a log-normal distribution with a median of 110 ms, so a session with the defaults lasts about 12 seconds. Keep that in mind for the number of sessions that are open at once: 100 new sessions a second leave about 1,200 open.

## Why the lengths are parameters

A flow cannot end a loop at a byte that it reads, so the server must know how many keystrokes to echo. Both sides therefore read `user_length`, `password_length`, and `lengths`, the list of the lengths of the commands. The content of each line differs from session to session, and its length does not.

## Template functions

| Function | Parameters with defaults | Result |
|---|---|---|
| `credential` | `field`, `length`, `seed=-1` | A `user` of 2 to 16 letters, or a `password` of 8 to 24 characters that starts with `Tst-`. A seed of zero or more fixes it, and -1 draws from the session generator |
| `host` | `system` | A host name such as `srv-kamur` for `unix` and `edge-tolin` for `router` |
| `item` | `list`, `index` | Entry `index` of a list of numbers, which starts again at its end |
| `next` | `value` | The number after `value` |
| `length` | `data` | The number of bytes of `data` |
| `key` | `line`, `index` | The byte at `index`, which is one keystroke |
| `command` | `system`, `length` | A command of exactly `length` characters, 6 to 26 |
| `output` | `system`, `command`, `lines=8` | What the system prints for the command, in lines that end in CRLF. It never holds `$` or `#`, which end a prompt |

## Checks

`make test-mod-telnet` runs the tests and scores the fixture. The tests parse both directions after RFC 854 and check that every option request gets one answer, that each keystroke is one write and comes back, and that the password does not. tshark reads the 12 sessions of the fixture without a malformed packet, and nDPI 4.14.0 classifies 12 of 12 as Telnet. nDPI needs three packets that start with an option command, which is why `login_failed` negotiates in two rounds, as a Linux server does.

## What is left out

The module sends no option of RFC 2941 (authentication) and no RFC 2946 (encryption), no urgent data, and no `IAC AYT` or `IAC IP`. A byte of 255 in the data would need a second one, and the content of the module holds none.
