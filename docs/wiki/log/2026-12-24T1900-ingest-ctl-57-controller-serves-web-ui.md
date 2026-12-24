## [2026-12-24] ingest | The controller serves the web UI (CTL-57)

- `fps-controller` serves the built files of `ui/` on the address of the API, from its own binary. `controller/build-ui.sh` builds them in. A build without that step compiles as before, says at `/` and in its log that it has no UI, and prints the same version line.
- The 14 tests of `ui/e2e-controller` passed against a controller that served the UI itself, with no vite process (`FPS_E2E_SERVE=controller`), and passed again in the default mode. The run was in a cloud workspace with the Chromium that it had, not the revision that the Playwright package names, so it is no gate result.
- The release binary (`CGO_ENABLED=0`, `-s -w`) grows from 20,357,304 to 21,110,968 bytes.

## Shared page notes

- Until the callers of `build-ui.sh` change (`release.yml`, `Dockerfile.controller` and its `.dockerignore`, `image/build.sh`, `tests/gates/gate3/ui.sh`, `ui.yml`), the release, the containers, and the image still ship without the UI. The list is in `docs/handoff/CTL-57.md`.
- The minified UI bundle carries no license notices of its npm dependencies, and from this package on a release can distribute it inside the binary. A follow up package should ship a notices file.
