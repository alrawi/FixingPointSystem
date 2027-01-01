# SPDX-License-Identifier: GPL-3.0-only
#
# The sap module under modules/sap/. It has no native crate. The test of its
# messages is in engine/fps-agent/tests/module_test.rs, which the rust job of
# ci.yml runs.

# validate.py treats each directory under --modules as a module, so the target
# validates the module through a parent directory that holds only a link.
MOD_SAP_OUT := $(or $(CARGO_TARGET_DIR),target)/mod-sap
LINT_TARGETS += lint-mod-sap
lint-mod-sap:
	mkdir -p $(MOD_SAP_OUT)/modules
	ln -sfn $(CURDIR)/modules/sap $(MOD_SAP_OUT)/modules/sap
	$(PYTHON) tools/contracts/validate.py --modules $(MOD_SAP_OUT)/modules --tests --no-openapi

TEST_TARGETS += test-mod-sap
test-mod-sap:
	$(CARGO) test -p fps-agent --test module_test sap

.PHONY: lint-mod-sap test-mod-sap
