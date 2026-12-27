# SPDX-License-Identifier: GPL-3.0-only
"""The sentence of contracts/README.md names each contract version as the table below it does."""

from __future__ import annotations

import re
from pathlib import Path

import pytest

CONTRACTS = Path(__file__).resolve().parents[2] / "contracts"
README = (CONTRACTS / "README.md").read_text(encoding="utf-8")

# The words of the sentence, and the words of the table row that names the same version.
PAIRS = [
    ("the REST API ", r"openapi/fps-api-v1\.yaml.*?version "),
    ("the agent protocol ", r"Agent control protocol "),
    ("the module manifest v", r"Module manifest \(v"),
    ("the scenario contract v", r"scenario contract v"),
    ("the test configuration v", r"Test configuration \(v"),
    ("the extension interface ", r"fps:extension@"),
    ("the metric catalog ", r"\(catalog "),
]


def version_after(prefix: str, text: str) -> str:
    found = re.search(prefix + r"(\d+(?:\.\d+)+)", text)
    assert found, f"no version after {prefix!r}"
    return found.group(1)


@pytest.mark.parametrize("sentence_words,row_words", PAIRS)
def test_sentence_equals_table(sentence_words: str, row_words: str) -> None:
    sentence = next(line for line in README.splitlines() if line.startswith("The heading names"))
    table = "\n".join(line for line in README.splitlines() if line.startswith("|"))
    assert version_after(re.escape(sentence_words), sentence) == version_after(row_words, table)


def test_rest_row_equals_the_document() -> None:
    document = (CONTRACTS / "openapi" / "fps-api-v1.yaml").read_text(encoding="utf-8")
    assert version_after(PAIRS[0][1], README) == version_after(r"\n  version: ", document)
