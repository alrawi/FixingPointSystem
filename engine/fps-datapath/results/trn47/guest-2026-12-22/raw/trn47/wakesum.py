# SPDX-License-Identifier: GPL-3.0-only
"""Sum the maps of wake.bt (bpftrace -f json) by class of thread."""
import collections, json, re, sys

def cls(comm):
    if comm == "fps-dp-hub": return "hub"
    if comm.startswith("fps-dp"): return "lane"
    m = re.match(r"fps-worker-(\d+)$", comm)
    if m: return "worker-even" if int(m.group(1)) % 2 == 0 else "worker-odd"
    return "other"

seconds = float(sys.argv[2])
for line in open(sys.argv[1]):
    try: d = json.loads(line)
    except ValueError: continue
    for name, m in d.get("data", {}).items() if isinstance(d.get("data"), dict) else ():
        c = collections.Counter()
        if d["type"] == "map" and isinstance(m, dict):
            for k, v in m.items(): c[k if "cpu" in name else cls(k)] += v
            print(name, {k: round(v / seconds, 2) for k, v in sorted(c.items(), key=lambda x: (len(x[0]), x[0]))})
        elif d["type"] == "hist" and isinstance(m, dict):
            for k, bs in m.items():
                for b in bs: c[cls(k), b.get("min", -1)] += b["count"]
            for q in sorted({k for k, _ in c}):
                print(name, q, " ".join(f"{b}:{n / seconds:.1f}" for (k, b), n in sorted(c.items()) if k == q and n))
        if name == "@start200_behind":
            c = collections.Counter()
            for k, v in m.items():
                a, b, st = k.rsplit(",", 2) if isinstance(k, str) else k
                c[cls(a), cls(b) if b.startswith("fps") else re.sub(r"[\d:/].*", "", b), "runnable" if int(st) == 0 or int(st) >= 256 else "slept"] += v
            for k, v in c.most_common(14): print("   behind", k, round(v / seconds, 2))
