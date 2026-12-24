# Web UI

The web UI of FixingPointSystem is a static single page application that the controller serves from its own binary, on the address of the API. It talks to the controller only through the REST API in [`contracts/openapi/fps-api-v1.yaml`](../contracts/openapi/fps-api-v1.yaml). The stack and the rules for UI packages are in [docs/README.md](docs/README.md) and decision record [D11](../docs/decisions/0011-web-ui-stack.md).

## Requirements

Building the UI needs Node.js 22.22 or later and npm. Every dependency is pinned to an exact version in `package.json`, and `package-lock.json` locks the whole tree. Install it with `npm ci`, never with `npm install`, unless you change a dependency on purpose.

## Commands

The root Makefile runs the checks through `mk/ui.mk`, and `.github/workflows/ui.yml` runs the same targets in CI.

| Command | Runs |
|---|---|
| `make lint-ui` | Prettier check, ESLint with warnings as errors, `tsc` in strict mode, the client currency check, and the license check |
| `make test-ui` | Vitest unit, component, and contract tests, the production build, and the bundle budget |
| `make e2e-ui` | The Playwright smoke tests with axe-core against the build and the mock server |

The npm scripts behind them work on their own inside `ui/`.

| Script | Purpose |
|---|---|
| `npm run dev` | Vite dev server on port 5173, which forwards `/v1` to `FPS_API_TARGET`, by default the mock server |
| `npm run mock` | The mock controller API on `FPS_MOCK_PORT`, by default 8090 |
| `npm run record:stream` | Records the metrics stream of a mock run into `src/runs/fixtures/run-stream.sse`, which the component tests replay |
| `npm run build` | Type check and production build into `dist/` |
| `npm run preview` | Serves `dist/` and forwards `/v1` like the dev server |
| `npm run gen:api` | Regenerates `src/api/schema.d.ts` from the contract |
| `npm run check:api` | Fails when `src/api/schema.d.ts` differs from a fresh generation |
| `npm run check:licenses` | Fails when a locked package carries a license outside the GPL-3.0 compatible allow list; `-- --list` prints the counts |
| `npm run check:bundle` | Fails when the initial JavaScript of `dist/` passes 250 kB gzip |
| `npm test` | Vitest once |
| `npm run e2e` | Playwright, after `npx playwright install chromium-headless-shell` |
| `npm run e2e:controller` | The Playwright suite against a real `fps-controller` with fake agents (UI-07), after `npm run build`. It builds the Go binaries with `go build`, or takes `FPS_CONTROLLER_BIN` and `FPS_FAKEAGENT_BIN`. With `FPS_E2E_SERVE=controller` it starts no vite process and the controller serves the UI, which needs `controller/build-ui.sh` first |

To try the UI against the mock server, run `npm run mock` and `npm run dev` in two terminals, open http://localhost:5173, and sign in with the token `fps-mock-token`.

## Build it into the controller

```bash
controller/build-ui.sh
cd controller && go build ./cmd/fps-controller
```

The script runs `npm ci` and `npm run build`, and copies `dist/` without its source maps to `controller/internal/webui/dist/`, which git ignores and `go:embed` puts into the binary. Where another stage already built `dist/`, `controller/build-ui.sh --from DIR` only copies it. A controller built without this step answers `/` with a text that says so. The production build calls the API at the relative path `/v1`, so the UI and the API share one origin and need no proxy and no CORS. The [Controller](../docs/wiki/Controller.md) page gives the rules of the file server.

## Layout

| Path | Contents |
|---|---|
| `src/api/schema.d.ts` | Types generated from the contract. Never edit it by hand |
| `src/api/client.ts` | The typed client that every component uses, with the bearer token middleware and `ApiError` |
| `src/api/eventStream.ts` | The `fetch()` reader for `text/event-stream`, with `Last-Event-ID` reconnection and token expiry |
| `src/auth/` | The session that holds the token in `sessionStorage`, and the sign in page |
| `src/layout/` | The page frame with the skip link, banner, main navigation, and main region |
| `src/config/` | The test configuration editor: the YAML text model, the schema check, the editor state, and the form components |
| `src/pages/` | One file per view |
| `mock/` | The mock controller API, built from `contracts/examples/` and the schema examples |
| `scripts/` | The generator, the license check, and the bundle check |
| `e2e/` | Playwright smoke tests against the mock server |
| `e2e-controller/` | Playwright suite against a real controller and fake agents, with its stack setup in `stack.ts` |

## Sign in

The user pastes an API token. The UI checks it with `GET /capabilities` before it keeps it, and keeps it in `sessionStorage`, so the token ends with the browser tab. A 401 or 403 answer to any later call signs the user out with a notice.

## Mock server

`mock/server.ts` serves `GET /capabilities`, `/modules`, `/modules/{name}/{version}`, and `/agents`, the configuration operations `listConfigs`, `createConfig`, `getConfig`, and `validateConfig`, and the run operations `listRuns`, `startRun`, `getRun`, `stopRun`, `getRunMetrics`, `streamRunMetrics`, and `getRunReport` (`mock/runs.ts`, `mock/reports.ts`), over `node:http` and accepts the bearer token `fps-mock-token`. Its data comes from the contract examples. The modules and their scenarios come from `contracts/examples/modules/`, the agent ports from the network of `contracts/examples/tests/http_smoke.yaml`, and the version strings from the `examples` of the `Capabilities` schema. The module list follows the `page_size` and `page_token` parameters of the contract. The `faults` option of `startMockServer` answers matching requests with a problem of a given status, and `withoutModules` in `mock/fixtures.ts` builds an empty registry, so component tests can start a server for each case. The contract tests in `mock/contract.test.ts` validate every response against the response schema of its operation, so the mock cannot drift from the contract. Later packages add routes as their views need them.
