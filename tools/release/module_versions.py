#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""The versions of the modules that the last release holds.

A controller keeps the files of a module version for ever, so an update installs
a changed module only when its version changed too. This script fails when a
module has other files than the last release under the same version.

    tools/release/module_versions.py            check
    tools/release/module_versions.py --write V  note the modules of release V
    tools/release/module_versions.py --ref TAG  check against a tag of git

The pull request that makes a release runs --write.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RECORD = Path(__file__).with_name("module_versions.json")
VERSION = re.compile(r"^version: *[\"']?([0-9A-Za-z.+-]+)", re.MULTILINE)


def git(root: Path, *args: str) -> bytes:
    return subprocess.run(["git", "-C", str(root), *args], check=True, capture_output=True).stdout


def names(root: Path) -> list[str]:
    """The modules of a release, as release.yml reads them."""
    out = subprocess.run(
        [str(ROOT / "tools/release/modules.sh"), str(root)], check=True, capture_output=True, text=True
    )
    return out.stdout.split()


def describe(files: dict[str, bytes]) -> dict[str, str]:
    """The version of a module and a digest of its files."""
    found = VERSION.search(files["manifest.yaml"].decode())
    if not found:
        raise ValueError("manifest.yaml has no version")
    lines = "".join(f"{hashlib.sha256(files[p]).hexdigest()}  {p}\n" for p in sorted(files, key=str.encode))
    return {"version": found[1], "digest": "sha256:" + hashlib.sha256(lines.encode()).hexdigest()}


def current(root: Path) -> dict[str, dict[str, str]]:
    """The modules of the working tree, without files that git does not know."""
    out = {}
    for name in names(root):
        prefix = f"modules/{name}/"
        tracked = git(root, "ls-files", "-z", "--", prefix).decode().split("\0")
        out[name] = describe(
            {p.removeprefix(prefix): (root / p).read_bytes() for p in tracked if p and (root / p).is_file()}
        )
    return out


def at_ref(root: Path, ref: str) -> dict[str, dict[str, str]]:
    """The modules of the working tree as they were at ref."""
    out = {}
    for name in names(root):
        prefix = f"modules/{name}/"
        paths = [p for p in git(root, "ls-tree", "-r", "-z", "--name-only", ref, "--", prefix).decode().split("\0") if p]
        if paths:
            out[name] = describe({p.removeprefix(prefix): git(root, "show", f"{ref}:{p}") for p in paths})
    return out


def key(version: str) -> list[int]:
    """The numbers of a version, without a suffix."""
    return [int(part) for part in re.split(r"[-+]", version)[0].split(".")]


def problems(released: dict[str, dict[str, str]], now: dict[str, dict[str, str]], release: str) -> list[str]:
    """What an update from the release would not install."""
    lower = [
        f"modules/{name}: version {now[name]['version']} is lower than {old['version']} of release {release}. "
        "A test uses the highest version, so an update would keep the old one."
        for name, old in sorted(released.items())
        if name in now and key(now[name]["version"]) < key(old["version"])
    ]
    return lower + [
        f"modules/{name}: the files differ from those of release {release}, and the version is still "
        f"{now[name]['version']}. An update would keep the old files: raise `version` in its manifest.yaml."
        for name, old in sorted(released.items())
        if name in now and now[name]["version"] == old["version"] and now[name]["digest"] != old["digest"]
    ]


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Check the versions of the modules against the last release.")
    parser.add_argument("--write", metavar="VERSION", help="note the modules of this release")
    parser.add_argument("--ref", help="compare with a tag of git in place of the noted release")
    args = parser.parse_args(argv)
    now = current(ROOT)
    if args.write:
        RECORD.write_text(json.dumps({"release": args.write, "modules": now}, indent=2, sort_keys=True) + "\n")
        return 0
    if args.ref:
        release, old = args.ref, at_ref(ROOT, args.ref)
    else:
        noted = json.loads(RECORD.read_text())
        release, old = noted["release"], noted["modules"]
    found = problems(old, now, release)
    print("\n".join(found) or f"module_versions.py: {len(now)} modules, every change since {release} has a new version")
    return 1 if found else 0


if __name__ == "__main__":
    sys.exit(main())
