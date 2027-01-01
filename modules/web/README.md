# web module

The `web` module visits web sites the way a browser does. A visit looks up the name of one site over DNS, connects to the server, and asks for the same name in the TLS handshake and in the request. The other web modules, `http1` and `http2`, ask for one fixed name and do no lookup, which suits a test of one protocol.

| Scenario | Visit |
|---|---|
| `visit` | DNS, then HTTP/2 over TLS 1.3: the page, and six objects that the browser asks for at once |
| `visit_http1` | DNS, then HTTP/1.1 over TLS 1.3: the page, and `objects` images one after the other |
| `visit_plain` | DNS, then HTTP/1.1 without TLS, with the same exchange as `visit_http1` |

**What differs from visit to visit.** The site, which the visit draws from the list `sites`. The browser: Chrome 136 in 70% of the visits, Edge 134 in 15%, and Firefox 139 in 15%, each with its own TLS profile, HTTP/2 settings, and order of headers. The sizes of the page and of each object, which follow a Pareto distribution: most are near the smallest size, and a few are large. The paths of the objects, and the pauses.

**What counts as a success.** The browser checks the status of every response. A visit fails with the reason `pattern_mismatch` when a device under test answers with a page of its own, such as a 403, and with `peer_closed`, `unexpected_reset`, or `connect_timeout` when it cuts the visit off. Over HTTP/2 a reset of one stream in place of an answer shows as `template_error`, because the browser then reads no status.

**The list of sites.** Commas separate the names, and a name may hold one range of numbers:

```yaml
params:
  sites: "intranet.example.test, www[1-500].shop.test"
```

Each of the 501 names has the same chance. The certificate of the servers carries every name, with `*.shop.test` for the range, so clients that check it accept it. One test can need 100 certificate names at most. A range needs one when it stands in the first label and two labels follow, as here. A device under test that inspects TLS sees the certificates of the authority of the run.

**Ports.** The three scenarios use UDP port 53 for the lookup. When two of them share a server pool, give one of them another `dns_port`, and another `web_port` where those are equal too:

```yaml
mix:
  - { scenario: web/visit, weight: 0.7 }
  - { scenario: web/visit_plain, weight: 0.3, params: { dns_port: 5353 } }
```

**IPv6.** The answer of the DNS server holds its own address. With an IPv6 server pool, set `qtype: AAAA`, because the record in the answer has the type of that address and must match the question.

**Limits.**

- The client connects to the server of the test and not to the address in the answer. The two are the same address unless a device between them translates addresses.
- `visit` always fetches six objects. The agents refuse a test that sets `objects` for it.
- A browser asks for an A, an AAAA, and often an HTTPS record. A visit asks for one.
- A session counts one visit, with both connections. Its response time is that of the lookup, the first flow.
- The module needs agents of `engine_api` 0.2.15 or later. The controller refuses the test with an older one.
- The three browsers offer the same cipher suites in the TLS handshake, so a fingerprint of the handshake, such as JA4, does not tell Edge from Chrome.

The module has no native crate and no capture of its own. `dns`, `http1`, and `http2` have the captures of these protocols. The test `a_web_visit_asks_everywhere_for_the_site_that_it_looked_up` in `engine/fps-agent/tests/module_test.rs` checks that the lookup and the requests name one site.
