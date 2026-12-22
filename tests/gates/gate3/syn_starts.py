# SPDX-License-Identifier: GPL-3.0-only
"""Write when one capture of the multiagent stage opened its TCP connections.

multiagent.sh takes the times of the connection requests (SYN without ACK, and
not one that was sent again) with tshark and pipes them, one epoch time a line, to this script:

    tshark -r PCAP \\
        -Y 'tcp.flags.syn == 1 && tcp.flags.ack == 0 && !tcp.analysis.retransmission' \\
        -T fields -e frame.time_epoch | python3 -I syn_starts.py PCAP OUT_FILE

OUT_FILE holds the SHA-256 of PCAP and the times as seconds since the first one,
so it holds no address and gate3_report.py can tell a file of another capture.
"""

from __future__ import annotations

import hashlib
import json
import sys
from collections.abc import Iterable
from decimal import Decimal, InvalidOperation
from pathlib import Path


def offsets(lines: Iterable[str]) -> list[float]:
    """The times as seconds since the first one, in order."""
    # Decimal keeps the microseconds of an epoch time exactly.
    times = sorted(Decimal(line.strip()) for line in lines if line.strip())
    return [round(float(t - times[0]), 6) for t in times]


def main(argv: list[str]) -> int:
    """Run the command line interface."""
    if len(argv) != 2:
        print("usage: syn_starts.py PCAP OUT_FILE", file=sys.stderr)
        return 2
    pcap, out = Path(argv[0]), Path(argv[1])
    try:
        starts = offsets(sys.stdin)
        with pcap.open("rb") as f:
            digest = hashlib.file_digest(f, "sha256").hexdigest()
    except (OSError, InvalidOperation) as e:
        print(f"syn_starts.py: {e!r}", file=sys.stderr)
        return 1
    doc = {"capture_sha256": digest, "starts_s": starts}
    out.write_text(json.dumps(doc) + "\n", encoding="utf-8")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
