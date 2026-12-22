# SPDX-License-Identifier: GPL-3.0-only
"""Publishes the output of qa06.py as an interim result.

    publish.py OUTDIR [OUTDIR ...] DEST

Copies kernel.json, af_xdp.json, summary.md, summary.json and the agent logs of
the runs into DEST (for example bench/qa06/results/2026-11-30-fps-qa06), takes
every MAC address out of them, and writes a README that says INTERIM, with the
commit, the argv of the run and the caveats. The kernel arm and the AF_XDP arm may
come from two runs. The records of one backend that come from two runs of the same
commit (a first pass and a refining pass, or a supplementary ladder) are joined
into one document: a level that both measured is kept once when one of them is a
copy that a refining pass carried, and is refused when they differ. With one
OUTDIR the summary files are copied; with more, or when the copied summary.json
differs from the one that the documents give, they are recomputed from the
stripped documents, so summary.json always equals `qa06_report.summary` of
kernel.json and af_xdp.json.

The agent logs of every level are published under logs/<backend>/, including the
levels that a refining pass carried from its first pass (it finds them in the
`carried_from` directory of the record, or in any given OUTDIR). The hold runs (three
of 120 s and one of 600 s with the preset trn31, or the one 120 s run of a run from
before round 5) also go to hold/<backend>/, and the runs with the overload step to
overload/<backend>/, each with its plan and its snapshot lines, gzipped.

It commits nothing. A smoke run and a diagnostic run (agent flags, AGT-32) are refused.
"""

from __future__ import annotations

import argparse
import gzip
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
# The folders of the runs whose snapshot lines are published, by series.
HOLD_DIR = "hold"
OVERLOAD_DIR = "overload"
SNAPSHOT_DIRS = {"steady": HOLD_DIR, "overload": OVERLOAD_DIR}
# The facts of the guest that two documents of one backend must share to be joined.
SAME_HOST_KEYS = ("hostname", "vcpus", "kernel", "memory_gib")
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


def run_key(r: dict[str, Any]) -> tuple[Any, ...]:
    """What identifies a record of a result document.

    Series, benchmark, level, repeat, workers, and the number of a hold run: the
    hold runs of one level differ only in it.
    """
    return (
        r.get("series", "vcpu"),
        r["bench"],
        r["level"],
        int(r.get("repeat", 1)),
        r.get("workers"),
        int(r.get("hold_run", 1)),
    )


def commit_of_doc(doc: dict[str, Any]) -> str:
    return str(doc.get("provenance", {}).get("commit") or "")


def join_documents(
    backend: str, parts: list[tuple[dict[str, Any], Path]]
) -> dict[str, Any]:
    """One document from the records of one backend in two or more runs of the same commit.

    The levels keep the order of the runs. A level in two runs is kept once: a copy
    that a refining pass carried (`carried_from`) gives way to the original. Two
    different measurements of one level are refused, because the join must not choose.
    """
    first = parts[0][0]
    if len({d for _, d in parts}) != len(parts):
        raise PublishError(f"{backend}: the same directory is given twice")
    commits = {commit_of_doc(d) for d, _ in parts}
    if len(commits) != 1 or "" in commits:
        raise PublishError(
            f"{backend}: the runs to join are not of one known commit ({sorted(commits)})"
        )
    for key in SAME_HOST_KEYS:
        values = {d["host"].get(key) for d, _ in parts}
        if len(values) != 1:
            raise PublishError(
                f"{backend}: the runs to join are not of one guest ({key}: {sorted(map(str, values))})"
            )
    runs: list[dict[str, Any]] = []
    index: dict[tuple[Any, ...], int] = {}
    for doc, _ in parts:
        for r in doc["runs"]:
            k = run_key(r)
            if k not in index:
                index[k] = len(runs)
                runs.append(r)
                continue
            have = runs[index[k]]
            if "carried_from" in have and "carried_from" not in r:
                runs[index[k]] = r
            elif "carried_from" in have or "carried_from" in r:
                continue
            else:
                raise PublishError(
                    f"{backend}: level {k[1]} {k[2]:g} ({k[0]}, repeat {k[3]}) was measured in two runs; "
                    "the join does not choose between them"
                )
    bound: dict[str, dict[str, Any]] = {}
    for doc, _ in parts:
        for b in doc.get("bound_modes", []):
            bound.setdefault(json.dumps(b, sort_keys=True), b)
    refinements = [p for d, _ in parts for p in (d.get("refinements") or [])]
    extra = {
        k: v
        for k, v in first.items()
        if k
        not in (
            "format",
            "suite",
            "recorded",
            "source",
            "backend",
            "host",
            "metrics",
            "runs",
        )
    }
    extra.update(
        bound_modes=list(bound.values()),
        refinements=refinements or None,
        provenance={
            **first.get("provenance", {}),
            "joined": [
                {
                    "directory": outdir.name,
                    "recorded": doc.get("recorded"),
                    "argv": doc.get("provenance", {}).get("argv", []),
                }
                for doc, outdir in parts
            ],
        },
    )
    return report.result_document(
        backend,
        first["host"],
        runs,
        max(str(d.get("recorded", "")) for d, _ in parts),
        str(first.get("source", "")),
        extra,
    )


def read_documents(
    outdirs: list[Path],
) -> tuple[dict[str, dict[str, Any]], dict[str, list[Path]]]:
    """The document of each backend, and the directories that it came from (in the order given)."""
    parts: dict[str, list[tuple[dict[str, Any], Path]]] = {}
    for outdir in outdirs:
        for backend, name in BACKEND_FILES.items():
            path = outdir / name
            if not path.is_file():
                continue
            doc = json.loads(path.read_text(encoding="utf-8"))
            if doc.get("smoke"):
                raise PublishError(f"{path} is a smoke run, which is not a result")
            if doc.get("diagnostic"):
                raise PublishError(
                    f"{path} is a diagnostic run (agent flags or --concurrency-open-rate), "
                    "which is never published"
                )
            parts.setdefault(backend, []).append((doc, outdir))
    if not parts:
        raise PublishError("no kernel.json or af_xdp.json in the given directories")
    docs = {
        b: p[0][0] if len(p) == 1 else join_documents(b, p) for b, p in parts.items()
    }
    return docs, {b: [d for _, d in p] for b, p in parts.items()}


def commit_of() -> str:
    try:
        done = subprocess.run(
            ["git", "-C", str(defs.ROOT), "rev-parse", "HEAD"],
            capture_output=True, text=True, timeout=10, check=False,
        )  # fmt: skip
    except (OSError, subprocess.TimeoutExpired):
        return ""
    return done.stdout.strip()


def caveats(
    docs: dict[str, dict[str, Any]],
    summ: dict[str, Any],
    missing: list[str] | None = None,
    killed_bug: str = "",
) -> list[str]:
    """The caveats of this result, computed from the documents.

    `killed_bug` is the bug that tracks the kills (--killed-bug): it is named at every
    level whose process died from a signal.
    """
    host = next(iter(docs.values()))["host"]
    out = [
        "This is an interim result. It is not the QA-06 acceptance result and not input to the TRN-31 review until the vetting agent says so.",
        f"Measured on {host['vcpus']} vCPU; tier T1 is defined for {defs.T1_VCPUS} vCPU and nothing is scaled.",
        "Another workload shares the physical host without a cpuset, so read steal time and the load lines of summary.md as noise.",
        "A level is a result only when it failed for no reason of the setup. The levels listed under suspects below, and every level with an exit code outside 0 and 1, are not results.",
    ]
    for backend, items in summ["suspects"].items():
        for it in items:
            killed = killed_bug and any(
                c < 0 or c > 128 for c in it["bad_exits"].values()
            )
            out.append(
                f"Suspect level: {backend} {it['bench']} {it['level']:g} ({it['series']}, repeat {it['repeat']}), "
                f"exit codes {it['exit_codes']}, failed {it['failed_reasons']}."
                + (f" Killed: bug #{killed_bug}." if killed else "")
            )
    for row in [*summ["rows"], *summ.get("one_worker_rows", [])]:
        for backend in docs:
            if row.get(backend, {}).get("top_of_ladder"):
                out.append(
                    f"{backend} {row['benchmark']} ({row['series']}) is still the top of its ladder: "
                    "the compared level is no limit, and the row has no ratio and no verdict."
                )
    for backend, held in (summ.get("held_120s") or {}).items():
        if held is not None and held["level"] is None:
            out.append(
                f"{backend}: no level held in its hold runs, so it has no session rate verdict."
            )
    for o in summ.get("offer", []):
        if o["offer_bound"]:
            out.append(
                f"{o['backend']} {o['tag']} is offer bound: the client started "
                f"{100 * (o['offered_share'] or 0):.1f}% of the planned sessions."
            )
    for c in summ.get("concurrency", []):
        if c["offer_bound"]:
            out.append(
                f"{c['backend']} {c['tag']} is offer bound: the client had started "
                f"{100 * (c['offered_share'] or 0):.1f}% of the level at the end of the ramp."
            )
    for ov in summ.get("overload", []):
        if not ov["returned"]:
            out.append(
                f"{ov['backend']}: the run with the overload step at {ov['level']:,.0f} did not return."
            )
    for name in missing or []:
        out.append(f"Agent log not found among the given directories: {name}.")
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


def readme(
    label: str,
    docs: dict[str, dict[str, Any]],
    summ: dict[str, Any],
    missing: list[str] | None = None,
    killed_bug: str = "",
) -> str:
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
        host = f"host {doc['host'].get('hostname')} ({doc['host'].get('vcpus')} vCPU, kernel {doc['host'].get('kernel')})"
        if prov.get("joined"):
            lines.append(
                f"- {backend}: joined from {len(prov['joined'])} runs of commit `{prov.get('commit') or 'unknown'}`, {host}:"
            )
            for part in prov["joined"]:
                argv = " ".join(part.get("argv", [])) or "unknown"
                lines.append(
                    f"  - `{part['directory']}`, recorded {part.get('recorded')}, argv `{strip_text(argv)}`"
                )
            continue
        argv = " ".join(prov.get("argv", [])) or "unknown"
        lines += [
            f"- {backend}: recorded {doc.get('recorded')}, commit `{prov.get('commit') or 'unknown'}`,",
            f"  argv `{strip_text(argv)}`,",
            f"  {host}.",
        ]
    lines += [
        "",
        f"Published at commit `{commit_of() or 'unknown'}` of the checkout.",
        "",
        "## Caveats",
        "",
        *[f"- {c}" for c in caveats(docs, summ, missing, killed_bug)],
        "",
        "## Files",
        "",
        "- `kernel.json`, `af_xdp.json`: the fps-bench/v1 documents, with every MAC address removed.",
        "- `summary.md`, `summary.json`: the two backends against each other and against tier T1.",
        "- `logs/<backend>/`: the agent logs of every level (server and client side of the kernel arm), the levels that a refining pass carried from its first pass included.",
        f"- `{HOLD_DIR}/<backend>/`: the hold runs at the compared session rate level, with their plans, their agent logs and their snapshot lines (`.jsonl.gz`).",
        f"- `{OVERLOAD_DIR}/<backend>/`: the runs with the overload step, if any, in the same form.",
        "",
    ]
    return "\n".join(lines)


def find_file(
    name: str, backend: str, run: dict[str, Any], outdirs: list[Path]
) -> Path | None:
    """A file of a level: in the directory that a refining pass carried it from, or in a given one."""
    dirs = [Path(run["carried_from"]) / backend] if run.get("carried_from") else []
    dirs += [d / backend for d in outdirs]
    return next((d / name for d in dirs if (d / name).is_file()), None)


def plan_name(log: str, side: str) -> str:
    """The plan file of a level, from the name of one of its agent logs."""
    return log.removesuffix(f".{side}.log") + ".plan.json"


def publish(
    outdirs: list[Path], dest: Path, force: bool = False, killed_bug: str = ""
) -> list[Path]:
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
        if path in written:
            return
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        written.append(path)

    def put_gz(path: Path, text: str) -> None:
        if path in written:
            return
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(gzip.compress(text.encode(), mtime=0))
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
    missing: list[str] = []
    for backend, dirs in origin.items():
        for outdir in dirs:
            for log in sorted((outdir / backend).glob("*.log")):
                text = log.read_text(encoding="utf-8", errors="replace")
                put(dest / "logs" / backend / log.name, strip_text(text))
        # The levels of the records: a refining pass carries records whose logs are
        # in the directory of its first pass. The hold runs and the runs with the
        # overload step go to folders of their own too, with their snapshot lines.
        for run in docs[backend]["runs"]:
            kept = SNAPSHOT_DIRS.get(report.series_of(run))
            for side, (jsonl, log) in (run.get("files") or {}).items():
                src = find_file(log, backend, run, dirs)
                if src is None:
                    missing.append(f"{backend}/{log}")
                    continue
                text = strip_text(src.read_text(encoding="utf-8", errors="replace"))
                put(dest / "logs" / backend / log, text)
                if kept is None:
                    continue
                folder = dest / kept / backend
                put(folder / log, text)
                snap = find_file(jsonl, backend, run, dirs)
                if snap is None:
                    missing.append(f"{backend}/{jsonl}")
                else:
                    put_gz(
                        folder / f"{jsonl}.gz",
                        strip_text(snap.read_text(encoding="utf-8", errors="replace")),
                    )
                plan = find_file(plan_name(log, side), backend, run, dirs)
                if plan is None:
                    missing.append(f"{backend}/{plan_name(log, side)}")
                else:
                    put(
                        folder / plan.name, strip_text(plan.read_text(encoding="utf-8"))
                    )
    put(
        dest / "README.md",
        readme(dest.name, docs, summ, sorted(set(missing)), killed_bug),
    )
    for path in written:
        text = (
            gzip.decompress(path.read_bytes()).decode()
            if path.suffix == ".gz"
            else path.read_text(encoding="utf-8")
        )
        if MAC.search(text):
            raise PublishError(f"a MAC address is left in {path}")
    return written


def main(argv: list[str]) -> int:
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("paths", nargs="+", type=Path, metavar="OUTDIR... DEST")
    p.add_argument(
        "--force", action="store_true", help="write into a DEST that has files"
    )
    p.add_argument(
        "--killed-bug",
        default="",
        metavar="N",
        help="the bug that tracks the agents killed in this result; the README names it at every killed level",
    )
    args = p.parse_args(argv)
    if len(args.paths) < 2:
        p.error("give at least one OUTDIR and a DEST")
    *outdirs, dest = args.paths
    try:
        written = publish(outdirs, dest, args.force, args.killed_bug.lstrip("#"))
    except PublishError as e:
        print(f"publish: {e}", file=sys.stderr)
        return 1
    print(f"publish: {len(written)} files written to {dest}; nothing is committed")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
