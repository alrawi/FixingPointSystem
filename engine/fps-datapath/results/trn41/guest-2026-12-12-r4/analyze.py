import sys, re, json, glob, base64, zlib, struct, math, os

def leb(buf, i):
    r = s = 0
    while True:
        b = buf[i]; i += 1
        r |= (b & 0x7f) << s; s += 7
        if not b & 0x80 or s >= 63:
            if s >= 63 and b & 0x80:
                b = buf[i]; i += 1; r |= b << 63
            break
    return (r >> 1) ^ -(r & 1), i

def hdr(s):
    raw = base64.b64decode(s)
    ck, ln = struct.unpack(">ii", raw[:8])
    body = zlib.decompress(raw[8:8 + ln])
    ck, plen, norm, sig, lo, hi, ratio = struct.unpack(">iiiiqqd", body[:40])
    sbc = 2 ** math.ceil(math.log2(2 * 10 ** sig))
    half = sbc // 2; hmag = int(math.log2(sbc)) - 1
    um = int(math.floor(math.log2(max(lo, 1))))
    p = body[40:40 + plen]; i = 0; idx = 0; out = {}
    while i < len(p):
        v, i = leb(p, i)
        if v < 0: idx += -v
        else:
            if v:
                bi = (idx >> hmag) - 1; sbi = (idx & (half - 1)) + half
                if bi < 0: sbi -= half; bi = 0
                val = sbi << (bi + um)
                out[val] = out.get(val, 0) + v
            idx += 1
    return out

def stats(h):
    n = sum(h.values())
    if n <= 0: return None
    ks = sorted(h); mean = sum(k * h[k] for k in ks) / n
    def q(f):
        c = 0
        for k in ks:
            c += h[k]
            if c >= f * n: return k
    return n, mean, q(.5), q(.99), q(.999)

def logrows(path):
    rows = {}
    for l in open(path):
        m = re.match(r"fps-agent: stack second ([\d.]+) (.*)", l)
        if m:
            kv = m.group(2).split()
            rows[round(float(m.group(1)))] = {kv[i]: int(kv[i + 1]) for i in range(0, len(kv) - 1, 2)}
    return rows

def jrows(path):
    """Aggregate jsonl lines: (counters by (metric, side), failed total, histograms by side)."""
    out = []
    for l in open(path):
        x = json.loads(l)
        if not x.get("aggregate"): continue
        c = {}; h = {}; failed = 0
        for e in x["counters"]:
            lb = e["labels"]; v = int(e.get("count", e.get("value", 0)) or 0)
            if e["metric"] == "sessions.failed":
                failed += v  # every failed counter carries a reason label
                continue
            c[(e["metric"], lb.get("side"))] = v
        for e in x["histograms"]:
            h[e["labels"].get("side")] = e["hdrV2"]
        out.append((c, h, failed))
    return out

def hsub(a, b):
    return {k: b.get(k, 0) - a.get(k, 0) for k in b}

def per_second(J, side, i0, i1):
    k = ("sessions.succeeded", side)
    return [J[i + 1][0].get(k, 0) - J[i][0].get(k, 0) for i in range(i0, i1)]

def one(log, jl, a, b):
    r = logrows(log); ts = sorted(r)
    a = min(ts, key=lambda t: abs(t - a)); b = min(ts, key=lambda t: abs(t - b)); dt = b - a
    R = lambda k: (r[b].get(k, 0) - r[a].get(k, 0)) / dt
    J = jrows(jl)
    # The jsonl has about one aggregate line a second and runs about one second behind the log's second.
    n = len(J); ja = min(a, n - 1); jb = min(b, n - 1)
    done = (J[jb][0][("sessions.succeeded", "client")] - J[ja][0][("sessions.succeeded", "client")]) / max(jb - ja, 1)
    d = {}
    for side in ("client", "server"):
        try:
            d[side] = stats(hsub(hdr(J[ja][1][side]), hdr(J[jb][1][side])))
        except Exception as e:
            d[side] = str(e)
    # Seconds below 85% of the median completed rate, each side, from jsonl line 15 to 8 lines before the end.
    # A client second at k/8 of the rate is a snapshot second: a client worker's snapshot arrived late and is
    # counted in the next second. A fall shows on the server side too.
    low = {}
    for side in ("client", "server"):
        v = per_second(J, side, 15, n - 8)
        med = sorted(v)[len(v) // 2] if v else 0
        low[side] = (sum(1 for x in v if x < 0.85 * med), sum(1 for x in v if x < 0.5 * med), sorted(v)[:5], med)
    return dict(win=(a, b), pass_hold=R("lk_pass_hold_ns") / 1e9, pass_wait=R("lk_pass_wait_ns") / 1e9,
                pass_calls=R("lk_pass_calls") / 1e6, passes=R("passes") / 1e6, lane_cpu=R("lane_cpu_ns") / 1e9,
                lock_wait=R("lock_wait_ns") / 1e9, contended=R("lock_contended") / 1e3, hub_busy=R("hub_busy_ns") / 1e9,
                hub_slices=R("hub_slices") / max(done, 1),
                send=R("send_ns") / 1e9 if "send_ns" in r[b] else None,
                slices_per_sess=(R("sworker_slices") + R("cworker_slices")) / max(done, 1),
                done=done, failed=J[-1][2], low=low,
                by_kind={k: (R("lk_%s_wait_ns" % k) / 1e9, R("lk_%s_hold_ns" % k) / 1e9) for k in ("pass", "accept", "connect", "session", "monitor")},
                passmax=max(r[t].get("pass_max_second_us", 0) for t in ts if a <= t <= b),
                holdmax=max(r[t].get("lk_pass_hold_max_ns", 0) for t in ts if a <= t <= b), dur=d)

def fmt(name, x):
    s = "%-34s hold %.3f wait %.3f calls %.2fM passes %.2fM lanecpu %.2f lockwait %.2f contended %.0fk hub %.2f send %s" % (
        name, x["pass_hold"], x["pass_wait"], x["pass_calls"], x["passes"], x["lane_cpu"], x["lock_wait"], x["contended"], x["hub_busy"],
        "%.3f" % x["send"] if x["send"] is not None else "n/a")
    s += "\n   done %.0f failed %d worker slices/session %.2f hub slices/session %.4f longest pass %d us longest pass hold %d us" % (
        x["done"], x["failed"], x["slices_per_sess"], x["hub_slices"], x["passmax"], x["holdmax"] // 1000)
    s += "\n   wait/hold by kind " + " ".join("%s %.2f/%.2f" % (k, w, h) for k, (w, h) in x["by_kind"].items())
    for side in ("client", "server"):
        v = x["dur"][side]
        s += "\n   %s " % side + (("n %d mean %.0f p50 %d p99 %d p999 %d" % v) if isinstance(v, tuple) else str(v))
        lo = x["low"][side]
        s += "\n     %s seconds <85%% %d <50%% %d lowest %s median %d" % (side, lo[0], lo[1], lo[2], lo[3])
    return s

root = sys.argv[1]
for d in sorted(glob.glob(root + "/*")):
    for log in sorted(glob.glob(d + "/af_xdp/*.both.log")):
        jl = log[:-4] + ".jsonl"
        n = sum(1 for l in open(log) if "stack second" in l)
        a, b = (20, 115) if n > 100 else (15, 58)
        try:
            print(fmt(os.path.basename(d) + "/" + os.path.basename(log)[:-9], one(log, jl, a, b)))
        except Exception as e:
            print(d, log, "ERR", repr(e))
