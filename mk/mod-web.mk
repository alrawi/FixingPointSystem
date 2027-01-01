# SPDX-License-Identifier: GPL-3.0-only
#
# The web module under modules/web/. It has no native crate. The test of its
# visits is in engine/fps-agent/tests/module_test.rs, which the rust job of
# ci.yml runs.

# validate.py treats each directory under --modules as a module, so the target
# validates the module through a parent directory that holds only a link.
MOD_WEB_OUT := $(or $(CARGO_TARGET_DIR),target)/mod-web
LINT_TARGETS += lint-mod-web
lint-mod-web:
	mkdir -p $(MOD_WEB_OUT)/modules
	ln -sfn $(CURDIR)/modules/web $(MOD_WEB_OUT)/modules/web
	$(PYTHON) tools/contracts/validate.py --modules $(MOD_WEB_OUT)/modules --tests --no-openapi

TEST_TARGETS += test-mod-web
test-mod-web:
	$(CARGO) test -p fps-agent --test module_test web

.PHONY: lint-mod-web test-mod-web
