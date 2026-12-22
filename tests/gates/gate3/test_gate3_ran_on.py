# SPDX-License-Identifier: GPL-3.0-only
"""Unit tests of the ran_on field. They need no root and no network."""

from __future__ import annotations

from pathlib import Path

import pytest
import ran_on as r

WORKFLOW = {
    "GITHUB_ACTIONS": "true",
    "GITHUB_RUN_ID": "123",
    "GITHUB_RUN_ATTEMPT": "2",
    "ImageOS": "ubuntu24",
    "ImageVersion": "20261215.1",
}
FIELD = {"run_id": "123", "run_attempt": "2", "image": "ubuntu24 20261215.1"}


def test_in_a_workflow_no_host_name() -> None:
    assert r.where(WORKFLOW, [], "runner-7") == FIELD


def test_under_sudo_the_environment_of_an_ancestor() -> None:
    above = [{"SHELL": "/bin/bash"}, WORKFLOW]
    assert r.where({"SUDO_UID": "1001"}, above, "runner-7") == FIELD


def test_without_sudo_no_ancestor_is_read() -> None:
    assert r.where({}, [WORKFLOW], "box") == {"host": "box"}


def test_outside_a_workflow_the_host_name() -> None:
    assert r.where({"SUDO_UID": "1001"}, [{}], "box") == {"host": "box"}


@pytest.mark.parametrize(
    "env",
    [
        {"GITHUB_ACTIONS": "true"},
        {**WORKFLOW, "GITHUB_RUN_ID": "1; true"},
        {**WORKFLOW, "GITHUB_RUN_ATTEMPT": ""},
    ],
)
def test_a_workflow_that_names_no_run(env: dict[str, str]) -> None:
    assert r.where(env, [], "runner-7") == {}


def test_the_image_takes_only_plain_words() -> None:
    env = {**WORKFLOW, "ImageVersion": "a b|c"}
    assert r.where(env, [], "x")["image"] == "ubuntu24"


def test_ancestors_of_this_process(tmp_path: Path) -> None:
    assert next(iter(r.ancestors()), None) is not None
    assert list(r.ancestors(tmp_path)) == []
