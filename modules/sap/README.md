# sap module

The `sap` module sends session announcements (RFC 2974) over UDP port 9875. Broadcast encoders and studio equipment use them to tell receivers which audio and video streams are on air. Each announcement carries an SDP description (RFC 8866).

| Scenario | Exchange |
|---|---|
| `announce_audio` | `repeats` (default 3) announcements of a stream of uncompressed audio, `interval_ms` (default 1,000) apart, and the message that withdraws it |
| `announce_video` | The same for a channel with H.264 video and AAC audio |

The receiver never answers. The address of the sender in the header equals that in the `o=` line, and every announcement of a session has the same hash, as the RFC asks. The title, the addresses, the ports, and the bit rate differ from session to session. No other protocol follows the announcements: the module does not send the streams.

**Two differences from a real network.** Real senders use a multicast address, such as 224.2.127.254, and the module sends to the address of a server. Real senders wait at least five minutes between two announcements. Set `interval_ms` to 300000 for that, and give the test a longer duration.

The module has no native crate. Its messages are plain text and the core function `int_bytes`, so it also serves as an example of a binary protocol without code. The test `sap_messages_follow_rfc_2974` in `engine/fps-agent/tests/module_test.rs` checks each field.
