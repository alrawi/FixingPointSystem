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
    out = []
    for l in open(path):
        x = json.loads(l)
        if not x.get("aggregate"): continue
        c = {}; h = {}
        for e in x["counters"]:
            lb = e["labels"]
            if lb.get("reason"): continue
            c[(e["metric"], lb.get("side"))] = int(e.get("count", e.get("value", 0)) or 0)
        for e in x["histograms"]:
            h[e["labels"].get("side")] = e["hdrV2"]
        out.append((c, h))
    return out

def hsub(a, b):
    return {k: b.get(k, 0) - a.get(k, 0) for k in b}

def one(log, jl, a, b):
    r = logrows(log); ts = sorted(r)
    a = min(ts, key=lambda t: abs(t - a)); b = min(ts, key=lambda t: abs(t - b)); dt = b - a
    R = lambda k: (r[b].get(k, 0) - r[a].get(k, 0)) / dt
    J = jrows(jl)
    # jsonl lines are about one per second; align to the same window by index from the end of warm-up
    n = len(J); ja = min(a, n - 1); jb = min(b, n - 1)
    rate = [(J[i + 1][0].get(("sessions.succeeded", "client"), 0) - J[i][0].get(("sessions.succeeded", "client"), 0)) for i in range(ja, jb)]
    done = (J[jb][0][("sessions.succeeded", "client")] - J[ja][0][("sessions.succeeded", "client")]) / max(jb - ja, 1)
    fail = sum(J[-1][0].get(k, 0) for k in J[-1][0] if k[0] == "sessions.failed")
    med = sorted(rate)[len(rate) // 2] if rate else 0
    falls = sum(1 for x in rate if x < 0.9 * med)
    d = {}
    for side in ("client", "server"):
        try:
            d[side] = stats(hsub(hdr(J[ja][1][side]), hdr(J[jb][1][side])))
        except Exception as e:
            d[side] = str(e)
    sess = done
    return dict(win=(a, b), pass_hold=R("lk_pass_hold_ns") / 1e9, pass_wait=R("lk_pass_wait_ns") / 1e9,
                pass_calls=R("lk_pass_calls") / 1e6, lock_wait=R("lock_wait_ns") / 1e9, hub_busy=R("hub_busy_ns") / 1e9,
                send=R("send_ns") / 1e9 if "send_ns" in r[b] else None,
                slices_per_sess=(R("sworker_slices") + R("cworker_slices")) / max(sess, 1),
                done=done, falls=falls, minrate=min(rate) if rate else 0, failed=fail,
                passmax=max(r[t].get("pass_max_second_us", 0) for t in ts if a <= t <= b), dur=d)

def fmt(name, x):
    s = "%-28s hold %.3f wait %.3f calls %.2fM lockwait %.2f hub %.2f sl/s %.2f done %.0f falls %d min %d fail %d pmax %d" % (
        name, x["pass_hold"], x["pass_wait"], x["pass_calls"], x["lock_wait"], x["hub_busy"], x["slices_per_sess"], x["done"], x["falls"], x["minrate"], x["failed"], x["passmax"])
    for side in ("client", "server"):
        v = x["dur"][side]
        s += "\n   %s " % side + (("n %d mean %.0f p50 %d p99 %d p999 %d" % v) if isinstance(v, tuple) else str(v))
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
