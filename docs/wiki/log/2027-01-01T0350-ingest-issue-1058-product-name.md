## [2027-01-01] ingest | Issue 1058, step 1: no first party module names the product on the wire

- The defaults of the modules named us: `FixingPointSystem/0.1` and `fps/0.1` in http1, `fps-origin/0.1` in hls, `fps-h2` in http2, `FixingPointSystem Mail 0.1` and the boundary `=_fps_` in smtp, imap, and pop3, `FixingPoint-SIP/0.1` in sip_rtp, `FixingPoint synthetic directory` in ldap, the topics `fps/site-3/...` in mqtt, the host `fps-files` in smb2, and `fps-part-` in the long TXT record of dns. They take the form of common software now: Chrome 136 and nginx, Outlook, Linphone and Asterisk, and neutral names elsewhere.
- A test that wants another name still sets it: `user_agent`, `server`, and `mailer` are arguments of the module functions, and the topics and the share are parameters.
- The names of the hosts stay under the reserved `.test` domain, so the traffic cannot be taken for that of a real site.
- `tests/golden/rust/tests/golden.rs` fails when a transcript, a scenario, a manifest, or a data file of a module names the product. It does not check the strike module.
- The pcapng fixtures are recordings of earlier versions and keep the old names.
- Open: the certificates of a run name their issuer `FixingPointSystem run authority`, which a TLS 1.2 handshake shows. A change of the name breaks the trust between agents of two versions, so it waits.

### Shared page notes

- None.
