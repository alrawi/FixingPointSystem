#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""Write the notices of third party code for the parts of a release.

Usage:
  third_party_notices.py --out DIR --version V agent|controller|cli|ui ...

Each component gives the file DIR/fps-notices-<component>-<V>.txt. The script reads the
lock files and the licence files that the package managers already hold:

  agent       cargo tree and cargo metadata (needs the crate sources), the Rust standard
              library notices of the toolchain, and the musl copyright file of the host
  controller  go list -deps of ./cmd/fps-controller and the Go module cache
  cli         go list -deps of ./cmd/fps and the Go module cache
  ui          the production packages of ui/package-lock.json (needs ui/node_modules)

It fails, and writes nothing for that component, when a dependency has no licence text.
It uses the standard library only.
"""

from __future__ import annotations

import argparse
import html
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUST_TARGET = "x86_64-unknown-linux-musl"
LICENCE_NAME = re.compile(
    r"(?i)^(licen[sc]e|copying|copyright|notice|unlicense|patents)([-_.].*)?$"
)
SKIP_DIRS = {".git", "node_modules", "target", "testdata", "tests", "test", "benches", "examples"}
SOURCE_SUFFIXES = {".rs", ".go", ".js", ".mjs", ".cjs", ".ts", ".c", ".h", ".py", ".json"}
# The SPDX text of the MIT licence, for a package that declares MIT and ships no file.
MIT_BODY = """\
Permission is hereby granted, free of charge, to any person obtaining a copy of this
software and associated documentation files (the "Software"), to deal in the Software
without restriction, including without limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons
to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE
FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""


class NoticeError(Exception):
    """A dependency or a licence text is missing."""


@dataclass
class Component:
    """One piece of third party code and the texts that go with it."""

    name: str
    version: str
    licence: str
    texts: list[tuple[str, str]] = field(default_factory=list)  # (file name, text)
    note: str = ""
    source: str = ""  # where the code comes from, used to find a sibling's texts

    @property
    def label(self) -> str:
        return f"{self.name} {self.version}".strip()


def run(args: list[str], cwd: Path, env: dict[str, str] | None = None) -> str:
    """Run a tool and return its standard output."""
    result = subprocess.run(
        args,
        cwd=cwd,
        env={**os.environ, **(env or {})},
        capture_output=True,
        text=True,
        check=False,
    )
    if result.returncode != 0:
        raise NoticeError(f"{' '.join(args[:3])} failed: {result.stderr.strip()}")
    return result.stdout


def read_text(path: Path) -> str:
    return path.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip() + "\n"


def licence_files(root: Path) -> list[tuple[str, str]]:
    """Return the licence files under root, which includes those of vendored C code."""
    found = []
    for directory, subdirs, names in os.walk(root):
        subdirs[:] = sorted(d for d in subdirs if d not in SKIP_DIRS)
        for name in sorted(names):
            path = Path(directory) / name
            if LICENCE_NAME.match(name) and path.suffix not in SOURCE_SUFFIXES and path.is_file():
                found.append((path.relative_to(root).as_posix(), read_text(path)))
    return found


def allows(expression: str, identifier: str) -> bool:
    """Report whether a licence expression offers identifier as a choice."""
    choices = re.split(r"\s+OR\s+|\s*/\s*", expression.strip().strip("()"))
    return identifier in (c.strip().strip("()") for c in choices)


def fill_missing(
    components: list[Component], standard: dict[str, str], authors: dict[str, str]
) -> None:
    """Give a component without a licence file the text of a sibling or the standard text."""
    for comp in components:
        if comp.texts:
            continue
        sibling = next(
            (
                c
                for c in components
                if c.texts and comp.source and c.source == comp.source and c.licence == comp.licence
            ),
            None,
        )
        if sibling is not None:
            comp.texts = sibling.texts
            comp.note = (
                f"ships no licence file; the files are those of {sibling.label}, same repository"
            )
            continue
        holders = authors.get(comp.label) or f"the authors of {comp.name}"
        if "Apache-2.0 WITH LLVM-exception" in comp.licence and {
            "Apache-2.0",
            "LLVM-exception",
        } <= set(standard):
            comp.texts = [
                ("Apache-2.0.txt", standard["Apache-2.0"]),
                ("LLVM-exception.txt", standard["LLVM-exception"]),
            ]
        elif allows(comp.licence, "Apache-2.0") and "Apache-2.0" in standard:
            comp.texts = [("Apache-2.0.txt", standard["Apache-2.0"])]
        elif allows(comp.licence, "MIT"):
            comp.texts = [("MIT.txt", f"Copyright (c) {holders}\n\n{MIT_BODY}")]
        else:
            raise NoticeError(
                f"{comp.label} ({comp.licence}) has no licence file and no standard text"
            )
        comp.note = f"ships no licence file; standard text, copyright {holders}"


def render(title: str, components: list[Component]) -> str:
    """Render the list of components, then each distinct text once."""
    texts: dict[str, list[str]] = {}
    for comp in components:
        if not comp.texts:
            raise NoticeError(f"{comp.label} has no licence text")
        for name, text in comp.texts:
            texts.setdefault(text, []).append(f"{comp.label} ({name})")
    lines = [
        f"Third party notices of {title}",
        "",
        "FixingPointSystem itself is under GPL-3.0-only. This file names the code of others",
        "that is part of the program, and reproduces their licence texts.",
        "",
        "Components:",
        "",
    ]
    for comp in components:
        note = f" [{comp.note}]" if comp.note else ""
        lines.append(f"- {comp.label}: {comp.licence}{note}")
    for text, users in texts.items():
        lines += ["", "=" * 78, *users, "=" * 78, "", text.rstrip()]
    return "\n".join(lines) + "\n"


def rust_standard(sysroot: Path) -> tuple[Component, dict[str, str]]:
    """The Rust standard library, linked into every Rust program, and the SPDX texts."""
    docs = sysroot / "share" / "doc" / "rust"
    standard = {p.stem: read_text(p) for p in (docs / "licenses").glob("*.txt")}
    page = docs / "COPYRIGHT-library.html"
    if not page.is_file() or not {"MIT", "Apache-2.0"} <= set(standard):
        raise NoticeError(f"the toolchain has no library notices under {docs}")
    plain = html.unescape(re.sub(r"<[^>]+>", "", read_text(page)))
    plain = re.sub(r"\n\s*\n+", "\n\n", plain)
    comp = Component("Rust standard library", "", "MIT OR Apache-2.0")
    comp.texts = [("COPYRIGHT-library", plain), ("Apache-2.0.txt", standard["Apache-2.0"])]
    return comp, standard


def agent(musl_copyright: Path) -> list[Component]:
    """The crates that are linked into the static agent, and what comes with them."""
    tree = run(
        [
            "cargo",
            "tree",
            "--locked",
            "-p",
            "fps-agent",
            "--target",
            RUST_TARGET,
            "-e",
            "normal,no-proc-macro",
            "--prefix",
            "none",
            "--format",
            "{p}",
        ],
        ROOT,
    )
    linked = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= 2:
            linked.add((parts[0], parts[1].removeprefix("v")))
    meta = json.loads(run(["cargo", "metadata", "--locked", "--format-version", "1"], ROOT))
    components, authors = [], {}
    for pkg in meta["packages"]:
        if pkg["source"] is None or (pkg["name"], pkg["version"]) not in linked:
            continue  # not linked, or a crate of this repository
        comp = Component(
            pkg["name"],
            pkg["version"],
            pkg["license"] or "see licence file",
            source=pkg.get("repository") or "",
        )
        comp.texts = licence_files(Path(pkg["manifest_path"]).parent)
        authors[comp.label] = ", ".join(pkg.get("authors") or [])
        components.append(comp)
    if not components:
        raise NoticeError("cargo named no dependency of fps-agent")
    components.sort(key=lambda c: (c.name, c.version))
    std, standard = rust_standard(Path(run(["rustc", "--print", "sysroot"], ROOT).strip()))
    fill_missing(components, standard, authors)

    extra = [std]
    if not musl_copyright.is_file():
        raise NoticeError(
            f"no musl copyright file at {musl_copyright}; install musl-tools or pass --musl-copyright"
        )
    musl = Component("musl libc", "", "MIT", note="the C library of the static agent")
    musl.texts = [("copyright", read_text(musl_copyright))]
    extra.append(musl)
    jemalloc = next((c for c in components if c.name == "tikv-jemalloc-sys"), None)
    if jemalloc is None:
        raise NoticeError("tikv-jemalloc-sys is not among the dependencies of the agent")
    copying = [(n, t) for n, t in jemalloc.texts if n == "jemalloc/COPYING"]
    if not copying:
        raise NoticeError("tikv-jemalloc-sys holds no jemalloc/COPYING")
    allocator = Component(
        "jemalloc",
        jemalloc.version.partition("+")[2],
        "BSD-2-Clause",
        note="the allocator of the agent, built by tikv-jemalloc-sys",
    )
    allocator.texts = copying
    extra.append(allocator)
    return extra + components


def go_program(module_dir: str, package: str) -> list[Component]:
    """The Go standard library and the modules whose packages the program links."""
    env = {"GOWORK": "off", "GOOS": "linux", "GOARCH": "amd64", "CGO_ENABLED": "0"}
    goroot = Path(run(["go", "env", "GOROOT"], ROOT / module_dir, env).strip())
    version = run(["go", "env", "GOVERSION"], ROOT / module_dir, env).strip()
    std = Component("Go standard library and runtime", version, "BSD-3-Clause")
    std.texts = [
        (n, read_text(goroot / n)) for n in ("LICENSE", "PATENTS") if (goroot / n).is_file()
    ]
    listing = run(
        [
            "go",
            "list",
            "-deps",
            "-f",
            "{{with .Module}}{{if not .Main}}{{.Path}}\t{{.Version}}\t{{.Dir}}{{end}}{{end}}",
            package,
        ],
        ROOT / module_dir,
        env,
    )
    components = [std]
    for line in sorted(set(filter(None, listing.splitlines()))):
        path, mod_version, directory = line.split("\t")
        if not directory:
            raise NoticeError(
                f"{path} {mod_version} is not in the module cache; run go mod download"
            )
        comp = Component(path, mod_version, "see licence files")
        comp.texts = licence_files(Path(directory))
        components.append(comp)
    return components


def ui(ui_dir: Path) -> list[Component]:
    """The production packages of the lock file, which the built files can hold."""
    lock = json.loads((ui_dir / "package-lock.json").read_text(encoding="utf-8"))
    components, authors = [], {}
    for key, entry in sorted(lock["packages"].items()):
        # "dev" and "devOptional" packages are build and type tools, not in the bundle.
        if not key or entry.get("dev") or entry.get("devOptional") or entry.get("link"):
            continue
        directory = ui_dir / key
        if not (directory / "package.json").is_file():
            raise NoticeError(f"{key} is not installed; run npm ci in {ui_dir}")
        manifest = json.loads((directory / "package.json").read_text(encoding="utf-8"))
        name = key.rpartition("node_modules/")[2]
        comp = Component(
            name, entry["version"], entry.get("license") or manifest.get("license") or "unknown"
        )
        comp.texts = licence_files(directory)
        author = manifest.get("author")
        authors[comp.label] = author.get("name", "") if isinstance(author, dict) else (author or "")
        components.append(comp)
    if not components:
        raise NoticeError("the lock file names no production package")
    fill_missing(components, {}, authors)
    return components


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=(__doc__ or "").splitlines()[0])
    parser.add_argument("components", nargs="+", choices=["agent", "controller", "cli", "ui"])
    parser.add_argument("--out", type=Path, required=True, help="directory of the notices files")
    parser.add_argument("--version", required=True, help="release version, used in the file name")
    parser.add_argument(
        "--musl-copyright", type=Path, default=Path("/usr/share/doc/musl/copyright")
    )
    parser.add_argument("--ui-dir", type=Path, default=ROOT / "ui")
    args = parser.parse_args(argv)
    producers = {
        "agent": ("the agent (fps-agent)", lambda: agent(args.musl_copyright)),
        "controller": (
            "the controller (fps-controller)",
            lambda: go_program("controller", "./cmd/fps-controller"),
        ),
        "cli": ("the command line tool (fps)", lambda: go_program("cli", "./cmd/fps")),
        "ui": ("the web UI", lambda: ui(args.ui_dir.resolve())),
    }
    args.out.mkdir(parents=True, exist_ok=True)
    try:
        for name in args.components:
            title, produce = producers[name]
            target = args.out / f"fps-notices-{name}-{args.version}.txt"
            components = produce()
            target.write_text(render(f"{title} {args.version}", components), encoding="utf-8")
            print(f"{target}: {len(components)} components")
    except NoticeError as err:
        print(f"third_party_notices: {err}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
