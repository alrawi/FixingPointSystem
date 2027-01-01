# SPDX-License-Identifier: GPL-3.0-only
#
# MOD telnet module under modules/telnet/. The Rust tests also run in the rust
# job of ci.yml through cargo test --workspace, and lint-rust covers the crate.

# Scratch files go under the Cargo target directory, which Git ignores.
MOD_TELNET_OUT := $(or $(CARGO_TARGET_DIR),target)/mod-telnet

# validate.py treats each directory under --modules as a module, so the target
# validates the module through a parent directory that holds only links.
LINT_TARGETS += lint-mod-telnet
lint-mod-telnet:
	mkdir -p $(MOD_TELNET_OUT)/modules
	ln -sfn $(CURDIR)/modules/telnet $(MOD_TELNET_OUT)/modules/telnet
	$(PYTHON) tools/contracts/validate.py --modules $(MOD_TELNET_OUT)/modules --tests --no-openapi

# The interpreter, catalog, and golden transcript tests, then the realism score
# of the committed fixture, which needs ndpiReader and tshark. The module has
# no Zeek log check, so the realism job only checks that Zeek parses the
# capture without a parser error.
TEST_TARGETS += test-mod-telnet
test-mod-telnet:
	$(CARGO) test -p fps-module-telnet
	@if command -v ndpiReader >/dev/null 2>&1 && command -v tshark >/dev/null 2>&1; then \
	  mkdir -p $(MOD_TELNET_OUT); \
	  echo "$(PYTHON) -m realism score --pcap modules/telnet/fixtures/telnet.pcapng --labels modules/telnet/fixtures/expected.yaml --parsers tshark"; \
	  $(PYTHON) -m realism score --pcap modules/telnet/fixtures/telnet.pcapng \
	    --labels modules/telnet/fixtures/expected.yaml --parsers tshark \
	    --output $(MOD_TELNET_OUT)/fixture.report.json; \
	else \
	  echo "test-mod-telnet skipped the fixture score because ndpiReader or tshark is not installed"; \
	fi

# Records a fresh capture in the QA-01 harness and scores it. It needs root,
# so make test leaves it out, and it never overwrites the committed fixture.
E2E_TARGETS += e2e-mod-telnet
e2e-mod-telnet:
	modules/telnet/fixtures/capture.sh $(MOD_TELNET_OUT)/capture

.PHONY: lint-mod-telnet test-mod-telnet e2e-mod-telnet
