# SPDX-License-Identifier: GPL-3.0-only
"""Tests of module_versions.py, and the check of this repository itself."""

from __future__ import annotations

import json
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

import module_versions as mv


def test_no_module_changed_under_its_released_version() -> None:
    noted = json.loads(mv.RECORD.read_text())
    assert mv.problems(noted["modules"], mv.current(mv.ROOT), noted["release"]) == []


def test_a_change_needs_a_new_version(tmp_path: Path) -> None:
    def run(*args: str) -> None:
        subprocess.run(
            ["git", "-C", str(tmp_path), "-c", "user.name=t", "-c", "user.email=t@example.test", *args],
            check=True,
            capture_output=True,
        )

    run("init", "-q")
    for name, kind in {"a": "app", "b": "app", "c": "strike"}.items():
        tree = tmp_path / "modules" / name
        tree.mkdir(parents=True)
        (tree / "manifest.yaml").write_text(f'name: {name}\nversion: "0.1.0"\ntype: {kind}\n')
        (tree / "data").write_text("one")
    run("add", "-A")
    run("commit", "-qm", "one")
    run("tag", "v1")
    old = mv.at_ref(tmp_path, "v1")
    assert old == mv.current(tmp_path)
    assert sorted(old) == ["a", "b"]

    (tmp_path / "modules/a/untracked").write_text("git does not know this file")
    assert mv.problems(old, mv.current(tmp_path), "1") == []
    (tmp_path / "modules/a/data").write_text("two")
    (tmp_path / "modules/b/data").write_text("two")
    (tmp_path / "modules/b/manifest.yaml").write_text("name: b\nversion: 0.1.1\ntype: app\n")
    found = mv.problems(old, mv.current(tmp_path), "1")
    assert len(found) == 1
    assert found[0].startswith("modules/a: the files differ from those of release 1")

    (tmp_path / "modules/a/manifest.yaml").write_text("name: a\nversion: 0.0.9\ntype: app\n")
    found = mv.problems(old, mv.current(tmp_path), "1")
    assert len(found) == 1
    assert "version 0.0.9 is lower than 0.1.0" in found[0]
