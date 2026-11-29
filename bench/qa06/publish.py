# SPDX-License-Identifier: GPL-3.0-only
"""Publishes the output of qa06.py as an interim result.

    publish.py OUTDIR [OUTDIR ...] DEST

Copies kernel.json, af_xdp.json, summary.md, summary.json and the agent logs of
the runs into DEST (for example bench/qa06/results/2026-11-30-fps-qa06), takes
every MAC address out of them, and writes a README that says INTERIM, with the
commit, the argv of the run and the caveats. Each backend document comes from
exactly one OUTDIR, so the kernel arm and the AF_XDP arm may come from two runs.
With one OUTDIR the summary files are copied; with more, or when the copied
summary.json differs from the one that the two documents give, they are
recomputed from the stripped documents, so summary.json always equals
`qa06_report.summary` of kernel.json and af_xdp.json.

It commits nothing. A smoke run is refused.
"""

from __future__ import annotations

import argparse
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

sys.path.insert(0, str(Path(__file__).resolve().parent))

import qa06_defs as defs
import qa06_report as report

BACKEND_FILES = {"kernel": "kernel.json", "af_xdp": "af_xdp.json"}
MAC = re.compile(
    r"(?<![0-9A-Fa-f])(?:[0-9A-Fa-f]{2}[:-]){5}[0-9A-Fa-f]{2}(?![0-9A-Fa-f])"
)
MAC_MASK = "xx:xx:xx:xx:xx:xx"


class PublishError(RuntimeError):
    """The input cannot be published, and the message says why."""


def strip_text(text: str) -> str:
    """Masks every MAC address in a text."""
    return MAC.sub(MAC_MASK, text)


def strip_value(value: Any) -> Any:
    """Masks every MAC address in the strings of a JSON value."""
    if isinstance(value, str):
        return strip_text(value)
    if isinstance(value, list):
        return [strip_value(v) for v in value]
    if isinstance(value, dict):
        return {k: strip_value(v) for k, v in value.items()}
    return value


def strip_document(doc: dict[str, Any]) -> dict[str, Any]:
    """Removes `host.ports.*.address` and masks any other MAC in the document."""
    out = strip_value(doc)
    for port in out.get("host", {}).get("ports", {}).values():
        port.pop("address", None)
    return out  # type: ignore[no-any-return]


def read_documents(
    outdirs: list[Path],
) -> tuple[dict[str, dict[str, Any]], dict[str, Path]]:
    docs: dict[str, dict[str, Any]] = {}
    origin: dict[str, Path] = {}
    for outdir in outdirs:
        for backend, name in BACKEND_FILES.items():
            path = outdir / name
            if not path.is_file():
                continue
            if backend in docs:
                raise PublishError(
                    f"{backend} is in both {origin[backend]} and {outdir}"
                )
            doc = json.loads(path.read_text(encoding="utf-8"))
            if doc.get("smoke"):
                raise PublishError(f"{path} is a smoke run, which is not a result")
            docs[backend] = doc
            origin[backend] = outdir
    if not docs:
        raise PublishError("no kernel.json or af_xdp.json in the given directories")
    return docs, origin


def commit_of() -> str:
    try:
        done = subprocess.run(
            ["git", "-C", str(defs.ROOT), "rev-parse", "HEAD"],
            capture_output=True, text=True, timeout=10, check=False,
        )  # fmt: skip
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return done.stdout.strip()


def caveats(docs: dict[str, dict[str, Any]], summ: dict[str, Any]) -> list[str]:
    """The caveats of this result, computed from the documents."""
    host = next(iter(docs.values()))["host"]
    out = [
        "This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.",
        f"Measured on {host['vcpus']} vCPU; tier T1 is defined for {defs.T1_VCPUS} vCPU and nothing is scaled.",
        "Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.",
        "A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.",
    ]
    for backend, items in summ["suspects"].items():
        for it in items:
            out.append(
                f"Suspect level: {backend} {it['bench']} {it['level']:g} ({it['series']}, repeat {it['repeat']}), "
                f"exit codes {it['exit_codes']}, failed {it['failed_reasons']}."
            )
    for backend, doc in docs.items():
        failed = sum(1 for r in doc["runs"] if not r["passed"])
        out.append(f"{backend}: {failed} of {len(doc['runs'])} levels did not pass.")
    if "af_xdp" not in docs:
        out.append(
            "No AF_XDP document: the AF_XDP backend is not measured in this result."
        )
    if "kernel" not in docs:
        out.append(
            "No kernel document: the kernel backend is not measured in this result."
        )
    return out


def readme(label: str, docs: dict[str, dict[str, Any]], summ: dict[str, Any]) -> str:
    lines = [
        f"# {label}: INTERIM QA-06 result",
        "",
        "**INTERIM.** Published by `bench/qa06/publish.py`. Issue #569 stays open.",
        "",
        "## Runs",
        "",
    ]
    for backend, doc in docs.items():
        prov = doc.get("provenance", {})
        argv = " ".join(prov.get("argv", [])) or "unknown"
        lines += [
            f"- {backend}: recorded {doc.get('recorded')}, commit `{prov.get('commit') or 'unknown'}`,",
            f"  argv `{strip_text(argv)}`,",
            f"  host {doc['host'].get('hostname')} ({doc['host'].get('vcpus')} vCPU, kernel {doc['host'].get('kernel')}).",
        ]
    lines += [
        "",
        f"Published at commit `{commit_of() or 'unknown'}` of the checkout.",
        "",
        "## Caveats",
        "",
        *[f"- {c}" for c in caveats(docs, summ)],
        "",
        "## Files",
        "",
        "- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.",
        "- `summary.md`, `summary.json`: the two backends against each other and against tier T1.",
        "- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm).",
        "",
    ]
    return "\n".join(lines)


def publish(outdirs: list[Path], dest: Path, force: bool = False) -> list[Path]:
    """Writes the result directory. Returns the files written."""
    docs, origin = read_documents(outdirs)
    if dest.exists() and any(dest.iterdir()) and not force:
        raise PublishError(
            f"{dest} exists and is not empty; pass --force to write into it"
        )
    docs = {b: strip_document(d) for b, d in docs.items()}
    summ = report.summary(docs)
    dest.mkdir(parents=True, exist_ok=True)
    written: list[Path] = []

    def put(path: Path, text: str) -> None:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        written.append(path)

    for backend, doc in docs.items():
        put(dest / BACKEND_FILES[backend], json.dumps(doc, indent=2) + "\n")
    copied = None
    if len(outdirs) == 1:
        sj, sm = outdirs[0] / "summary.json", outdirs[0] / "summary.md"
        if sj.is_file() and sm.is_file():
            try:
                same = strip_value(json.loads(sj.read_text(encoding="utf-8"))) == summ
            except ValueError:
                same = False
            if same:
                copied = strip_text(sm.read_text(encoding="utf-8"))
    put(dest / "summary.json", json.dumps(summ, indent=2) + "\n")
    put(
        dest / "summary.md",
        copied if copied is not None else report.render_markdown(docs, summ),
    )
    for backend, outdir in origin.items():
        for log in sorted((outdir / backend).glob("*.log")):
            text = log.read_text(encoding="utf-8", errors="replace")
            put(dest / "logs" / backend / log.name, strip_text(text))
    put(dest / "README.md", readme(dest.name, docs, summ))
    for path in written:
        if MAC.search(path.read_text(encoding="utf-8")):
            raise PublishError(f"a MAC address is left in {path}")
    return written


def main(argv: list[str]) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("paths", nargs="+", type=Path, metavar="OUTDIR... DEST")
    p.add_argument(
        "--force", action="store_true", help="write into a DEST that has files"
    )
    args = p.parse_args(argv)
    if len(args.paths) < 2:
        p.error("give at least one OUTDIR and a DEST")
    *outdirs, dest = args.paths
    try:
        written = publish(outdirs, dest, args.force)
    except PublishError as e:
        print(f"publish: {e}", file=sys.stderr)
        return 1
    print(f"publish: {len(written)} files written to {dest}; nothing is committed")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
