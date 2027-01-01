## [2027-01-01] ingest | The API and the web page over HTTPS

- `https_listen` of the controller opens a second listener over HTTPS, with a certificate of the controller CA or with files of the operator, which it reads again after a renewal (CTL-64). `listen` and everything that uses it stay as they were.
- `GET /metrics` needs a token there.
- Checked with the binary: `fps --url https://127.0.0.1:9446 --ca-file ca.crt run list` works, without the file the client refuses the certificate and names `--ca-file`, and with `http://` it names the address to use.
- Updated [Controller](../Controller.md), [CLI](../CLI.md), and [Image](../Image.md).
