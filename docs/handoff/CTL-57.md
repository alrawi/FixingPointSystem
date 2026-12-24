# Handoff CTL-57 The controller serves the web UI

| Field | Value |
|---|---|
| Issue | none yet: the package comes with plan pull request #933, so no status card was claimed |
| Branch | `wp/CTL-57` |
| Pull request | see the branch |
| Status | ready for review |
| Progress | 100% (3 of 3 plan steps) |
| Current holder | coordinator worker, no lease |
| Last verified commit | the head of the branch |

## Goal

`fps-controller` serves the built files of `ui/` on the address of the API, from its own binary. A build without them works as before. One command builds them in.

## Plan

- [x] 1. `internal/webui` with the embed, the handler, and its wiring, with tests
- [x] 2. `controller/build-ui.sh` and the option of the end to end suite
- [x] 3. Docs, checks, pull request

## Done and verified

- `cd controller && NO_PROXY=localhost,127.0.0.1 go test -race ./...`: all packages pass.
- `gofmt -l .` is empty, `go vet ./...` passes, `golangci-lint run` (2.5.0) on `internal/webui`, `internal/app`, and `cmd` reports 0 issues. On `./...` it reports one gosec finding in `internal/fakeagent/capture.go:190`, a file that this package does not change.
- `controller/build-ui.sh`, then `FPS_E2E_SERVE=controller FPS_E2E_CHROMIUM=/opt/pw-browsers/chromium npm run e2e:controller`: 14 of 14 pass with no vite process. The default mode passes 14 of 14 too.
- Release flags: 20,357,304 bytes before, 21,110,968 after, and `-version` prints `fps-controller 1.0.0`.

## Remaining

Changes outside the paths of this package, for the coordinator:

1. `.github/workflows/release.yml`, job `controller`: add `actions/setup-node@v4` (node 22, npm cache of `ui/package-lock.json`) and, before the `Build` step, `controller/build-ui.sh` and `cd controller && FPS_REQUIRE_UI=1 go test ./internal/webui/`. The `-version` check stays.
2. `image/containers/Dockerfile.controller`: add a Node 22.22 stage, pinned by digest, that copies `ui/` and `contracts/schemas/` (the UI imports `test-config.schema.json`) and runs `npm ci && npm run build` in `ui/`. In the `build` stage, after `COPY controller/ ./`: `COPY --from=<stage> /src/ui/dist /ui-dist` and `RUN ./build-ui.sh --from /ui-dist`.
3. `image/containers/Dockerfile.controller.dockerignore`: remove the line `ui`.
4. `image/build.sh`: run `"$root/controller/build-ui.sh"` before "Build the controller", and name Node.js 22.22 and npm in `image/README.md`, Prerequisites (IMG-11 may take this).
5. `tests/gates/gate3/ui.sh`: replace `npm run build` with `"$root/controller/build-ui.sh"` and `export FPS_E2E_SERVE=controller`, so the stage proves the served UI. Its README says the same.
6. `.github/workflows/ui.yml`, job `controller-browser`: replace the step `npm run build` with `controller/build-ui.sh` and set `FPS_E2E_SERVE: controller` on the run step. This gives the CI evidence with the right Chromium revision.
7. `mk/ui.mk`, `e2e-ui-controller`: `controller/build-ui.sh && cd ui && FPS_E2E_SERVE=controller npm run e2e:controller`.

Not verified: the container build, the image build, the release workflow, and the suite with the Chromium revision that Playwright 1.64.1 names (the workspace has another one).

## Next action

Review the pull request, then make the changes above.

## Blockers and open questions

none

## Decisions taken in this package

- Embed directory `internal/webui/dist` with one tracked `.gitignore` that ignores the rest: a plain `go build` compiles, and a UI build leaves git clean.
- A wrapper around the router instead of a `/` pattern, which would turn the 405 answers of the routes into pages.
- "A file extension" means one of the content type table, because `/modules/:name/:version` ends in a version such as `1.0.0`.
- A page is a request with `text/html` in `Accept`, so probes of wrong addresses keep their 404.
- Source maps are not embedded.
- No change to the UI code: the production build already calls `/v1` on its own origin. Only the end to end suite and `ui/README.md` changed.

## Pitfalls

`npm ci` in `build-ui.sh` replaces `ui/node_modules`.

## Verify the current state

```bash
controller/build-ui.sh
cd controller && FPS_REQUIRE_UI=1 NO_PROXY=localhost,127.0.0.1 go test -race ./internal/webui/ ./cmd/...
```

## Session log

| Time (UTC) | Agent | Event | Commit | Note |
|---|---|---|---|---|
| 2026-12-24 | worker | finish | branch head | Built and verified |
