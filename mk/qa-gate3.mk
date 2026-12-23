# SPDX-License-Identifier: GPL-3.0-only
#
# QA Gate 3 acceptance suite under tests/gates/gate3/, the stages that need no
# reference host. Every report of the suite says NOT A GATE RESULT.

# shellcheck runs on the suite scripts, and ruff and mypy on the Python files
# when they are installed. CI installs them from tests/gates/gate2/requirements.txt.
LINT_TARGETS += lint-qa-gate3
lint-qa: lint-qa-gate3
lint-qa-gate3:
	shellcheck tests/gates/gate3/*.sh
	@if command -v ruff >/dev/null 2>&1 && command -v mypy >/dev/null 2>&1; then \
	  echo "ruff format --check tests/gates/gate3 && ruff check tests/gates/gate3 && mypy --strict tests/gates/gate3/*.py"; \
	  ruff format --check tests/gates/gate3 && ruff check tests/gates/gate3 && mypy --strict tests/gates/gate3/*.py; \
	else \
	  echo "lint-qa-gate3 skipped ruff and mypy because they are not installed"; \
	fi

# The unit tests of the report and of the decoder, which need no root.
TEST_TARGETS += test-qa-gate3
test-qa: test-qa-gate3
test-qa-gate3:
	$(PYTHON) -m pytest -q tests/gates/gate3

# build-qa-gate3 builds the agent and the controller as the calling user, and
# e2e-qa-gate3 runs the multiagent stage as root with them, writes its report,
# and proves that the gate fails on damaged files. The images and ui stages need
# Packer and QEMU, or Node and a browser, so they have targets of their own that
# make e2e leaves out; the qa-gate3 workflow runs each in a job. The t1 stage of
# QA-07 never runs in a workflow.
QA_GATE3_TARGET_DIR ?= $(if $(CARGO_TARGET_DIR),$(CARGO_TARGET_DIR),target)
QA_GATE3_CONTROLLER ?= $(QA_GATE3_TARGET_DIR)/fps-controller
# The agent that ships: the static musl build of release.yml (QA-17). It needs
# the Rust target x86_64-unknown-linux-musl and musl-gcc (musl-tools).
QA_GATE3_MUSL := x86_64-unknown-linux-musl
QA_GATE3_AGENT ?= $(QA_GATE3_TARGET_DIR)/$(QA_GATE3_MUSL)/release/fps-agent
QA_GATE3_OUT ?= $(QA_GATE3_TARGET_DIR)/gate3
build-qa-gate3:
	$(CARGO) build --release --locked --target $(QA_GATE3_MUSL) -p fps-agent
	cd controller && GOWORK=off $(GO) build -o $(abspath $(QA_GATE3_CONTROLLER)) ./cmd/fps-controller

E2E_TARGETS += e2e-qa-gate3
e2e-qa: e2e-qa-gate3
e2e-qa-gate3:
	tests/gates/gate3/multiagent.sh $(QA_GATE3_CONTROLLER) $(QA_GATE3_AGENT) $(QA_GATE3_OUT)
	FPS_GATE3_STAGES=multiagent tests/gates/gate3/run.sh --report $(QA_GATE3_OUT)
	tests/gates/gate3/prove-failure.sh --only multiagent $(QA_GATE3_OUT)

e2e-qa-gate3-images:
	tests/gates/gate3/images.sh $(QA_GATE3_OUT)

e2e-qa-gate3-ui:
	tests/gates/gate3/ui.sh $(QA_GATE3_OUT)

.PHONY: build-qa-gate3 e2e-qa-gate3-images e2e-qa-gate3-ui
