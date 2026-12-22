# SPDX-License-Identifier: GPL-3.0-only
"""Prints where a stage of the Gate 3 suite runs, the ran_on field of its context.

In a workflow: the run id, the run attempt and the runner image, from the
environment, and no host name. Outside a workflow: the host name. The
multiagent stage runs under sudo, which drops these variables, so there they
are read from the environment of the nearest ancestor process that has them,
which is sudo itself.
"""

from __future__ import annotations

import json
import os
import re
import socket
import sys
from collections.abc import Iterable, Iterator, Mapping
from pathlib import Path

NAMES = ("GITHUB_RUN_ID", "GITHUB_RUN_ATTEMPT", "ImageOS", "ImageVersion")
NUMBER = re.compile(r"[0-9]{1,20}")
WORD = re.compile(r"[A-Za-z0-9._-]{1,64}")


def ancestors(proc: Path = Path("/proc")) -> Iterator[dict[str, str]]:
    """The environment of each ancestor process, the parent first."""
    pid = os.getppid()
    while pid > 1:
        try:
            raw = (proc / str(pid) / "environ").read_bytes()
            status = (proc / str(pid) / "status").read_text(encoding="ascii")
        except OSError:
            return
        pairs = (e.partition(b"=") for e in raw.split(b"\0") if e)
        yield {
            k.decode(errors="replace"): v.decode(errors="replace") for k, _, v in pairs
        }
        found = re.search(r"^PPid:\s*(\d+)$", status, re.MULTILINE)
        pid = int(found.group(1)) if found else 0


def where(
    env: Mapping[str, str], above: Iterable[Mapping[str, str]], host: str
) -> dict[str, str]:
    """The ran_on field. It is empty in a workflow that names no run."""
    if "GITHUB_RUN_ID" not in env and "SUDO_UID" in env:
        env = next((a for a in above if "GITHUB_RUN_ID" in a), env)
    if "GITHUB_RUN_ID" not in env and env.get("GITHUB_ACTIONS") != "true":
        return {"host": host}
    run_id, attempt, system, version = (env.get(name, "") for name in NAMES)
    if not NUMBER.fullmatch(run_id) or not NUMBER.fullmatch(attempt):
        return {}
    image = " ".join(v for v in (system, version) if WORD.fullmatch(v))
    return {"run_id": run_id, "run_attempt": attempt, "image": image}


if __name__ == "__main__":
    json.dump(where(os.environ, ancestors(), socket.gethostname()), sys.stdout)
