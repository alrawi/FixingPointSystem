# SPDX-License-Identifier: GPL-3.0-only
"""Tests of third_party_notices.py."""

from __future__ import annotations

import json
import shutil
from pathlib import Path

import pytest
import third_party_notices as notices

STANDARD = {"Apache-2.0": "apache text\n", "LLVM-exception": "llvm text\n", "MIT": "mit text\n"}


def component(name: str, licence: str, text: str = "", source: str = "") -> notices.Component:
    comp = notices.Component(name, "1.0.0", licence, source=source)
    comp.texts = [("LICENSE", text)] if text else []
    return comp


def fake_ui(root: Path, licence_file: bool) -> None:
    packages = {
        "": {},
        "node_modules/kept": {"version": "2.0.0", "license": "MIT"},
        "node_modules/tool": {"version": "1.0.0", "license": "MIT", "dev": True},
    }
    (root / "package-lock.json").write_text(json.dumps({"packages": packages}), encoding="utf-8")
    directory = root / "node_modules" / "kept"
    directory.mkdir(parents=True)
    (directory / "package.json").write_text(json.dumps({"author": "A. Writer"}), encoding="utf-8")
    if licence_file:
        (directory / "LICENSE").write_text("the licence of kept\n", encoding="utf-8")


def test_ui_holds_production_packages_only(tmp_path: Path) -> None:
    fake_ui(tmp_path, licence_file=True)
    out = tmp_path / "out"
    assert (
        notices.main(["ui", "--ui-dir", str(tmp_path), "--out", str(out), "--version", "9.9.9"])
        == 0
    )
    text = (out / "fps-notices-ui-9.9.9.txt").read_text(encoding="utf-8")
    assert "- kept 2.0.0: MIT" in text
    assert "the licence of kept" in text
    assert "tool 1.0.0" not in text


def test_a_package_without_a_file_gets_the_mit_text(tmp_path: Path) -> None:
    fake_ui(tmp_path, licence_file=False)
    (found,) = notices.ui(tmp_path)
    assert "Copyright (c) A. Writer" in found.texts[0][1]
    assert "ships no licence file" in found.note


def test_a_missing_install_fails(tmp_path: Path, capsys: pytest.CaptureFixture[str]) -> None:
    fake_ui(tmp_path, licence_file=True)
    shutil.rmtree(tmp_path / "node_modules")
    out = tmp_path / "out"
    assert notices.main(["ui", "--ui-dir", str(tmp_path), "--out", str(out), "--version", "1"]) == 1
    assert "npm ci" in capsys.readouterr().err
    assert list(out.iterdir()) == []


def test_missing_texts_come_from_a_sibling_or_the_standard() -> None:
    parts = [
        component("a", "MIT", "text of a\n", source="repo"),
        component("b", "MIT", source="repo"),
        component("c", "MIT OR Apache-2.0"),
        component("d", "Apache-2.0 WITH LLVM-exception"),
    ]
    notices.fill_missing(parts, STANDARD, {})
    assert parts[1].texts == parts[0].texts
    assert parts[2].texts == [("Apache-2.0.txt", "apache text\n")]
    assert [name for name, _ in parts[3].texts] == ["Apache-2.0.txt", "LLVM-exception.txt"]


def test_an_unknown_licence_without_a_file_fails() -> None:
    with pytest.raises(notices.NoticeError, match="no licence file"):
        notices.fill_missing([component("x", "Zlib")], STANDARD, {})


def test_each_text_appears_once() -> None:
    text = notices.render("it", [component("a", "MIT", "same\n"), component("b", "MIT", "same\n")])
    assert text.count("same") == 1
    assert "a 1.0.0 (LICENSE)" in text
    assert "b 1.0.0 (LICENSE)" in text


def test_licence_files_include_vendored_code_and_skip_sources(tmp_path: Path) -> None:
    for name in ("LICENSE-MIT", "vendor/COPYING", "license.rs", "tests/LICENSE", "README.md"):
        path = tmp_path / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text("x\n", encoding="utf-8")
    assert [name for name, _ in notices.licence_files(tmp_path)] == [
        "LICENSE-MIT",
        "vendor/COPYING",
    ]


@pytest.mark.skipif(shutil.which("go") is None, reason="needs go")
def test_the_command_line_tool(tmp_path: Path) -> None:
    assert notices.main(["cli", "--out", str(tmp_path), "--version", "1.0.0"]) == 0
    text = (tmp_path / "fps-notices-cli-1.0.0.txt").read_text(encoding="utf-8")
    assert "Go standard library and runtime" in text
    assert "The Go Authors" in text


@pytest.mark.skipif(shutil.which("cargo") is None, reason="needs cargo")
def test_the_agent_names_its_c_code(tmp_path: Path) -> None:
    musl = tmp_path / "musl-copyright"
    musl.write_text("the musl notice\n", encoding="utf-8")
    parts = {c.name: c for c in notices.agent(musl)}
    assert parts["jemalloc"].licence == "BSD-2-Clause"
    assert parts["jemalloc"].version.startswith("5.")
    assert parts["musl libc"].texts == [("copyright", "the musl notice\n")]
    assert {"Rust standard library", "tokio", "wasmtime", "tikv-jemalloc-sys"} <= set(parts)
    assert not [name for name in parts if name.startswith("fps-")]
    assert all(c.texts for c in parts.values())
