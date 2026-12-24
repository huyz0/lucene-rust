"""Run structured patterns on Java and Rust drivers; verify and time."""
import sys, subprocess as sp, os, random, statistics as st, json, urllib.parse
from pathlib import Path
CP = open('/tmp/scripts/cp.txt').read().strip()
JAVA = ["env", "-u", "_JAVA_OPTIONS", "java", "-Xms256m", "-Xmx2g", "--add-modules", "jdk.incubator.vector",
        "--enable-native-access=ALL-UNNAMED", "-cp", "/home/user/lucene-rust/benchmarks/on-demand/patterns/classes:" + CP, "Patterns"]
RUST = [os.environ.get("RUST_BIN", "/home/user/lucene-rust/benchmarks/on-demand/patterns/target/release/patterns")]
EXACT_R, EXACT_J = str(2**64 - 1), str(2**31 - 1)

def stats(idx):
    terms, vals = {}, {}
    for l in open(idx / "stats.txt"):
        p = l.split()
        if p[0] == "terms": terms[p[1]] = [(t.rsplit(":", 1)[0], int(t.rsplit(":", 1)[1])) for t in p[3:]]
        elif p[0] == "values": vals[p[1]] = list(map(int, p[2:]))
    return terms, vals

def patterns(idx):
    t, v = stats(idx); ts, num = v["ts"], v["num"]
    kw, kw2 = t["kw"][0][0], t["kw2"][0][0]
    body = [w for w, _ in t["body"]]
    w1, w2 = body[min(10, len(body) - 1)], body[min(20, len(body) - 1)]
    span = ts[100] - ts[0]
    iv = 3600000 if 10 <= span / 3600000 <= 5000 else max(1, span // 100)
    rb = f"range:ts:{ts[25]}:{ts[75]}"; rs = f"range:ts:{ts[50]}:{ts[51]}"
    P = {
        "match_all": ("must:all", "score"), "count_all": ("must:all", "count"),
        "term_kw": (f"must:term:kw:{kw}", "score"), "term_kw2": (f"must:term:kw2:{kw2}", "score"),
        "range_ts_big": (f"must:{rb}", "score"), "range_ts_small": (f"must:{rs}", "score"),
        "range_num": (f"must:range:num:{num[10]}:{num[90]}", "score"),
        "count_range": (f"must:{rb}", "count"),
        "kw_in_range": (f"filter:{rb} must:term:kw2:{kw2}", "score"),
        "conj_bigrange_bigterm": (f"must:range:num:{num[5]}:{num[95]} must:term:kw2:{kw2}", "score"),
        "conj_smallrange_smallterm": (f"must:range:num:{num[50]}:{num[52]} must:term:kw:{kw}", "score"),
        "disj_bigrange_smallterm": (f"should:range:num:{num[5]}:{num[95]} should:term:kw:{kw}", "score"),
        "sort_ts_desc": ("must:all", "sort ts desc"), "sort_ts_asc": ("must:all", "sort ts asc"),
        "sort_ts_desc_after": ("must:all", "sort ts desc after"), "sort_ts_asc_after": ("must:all", "sort ts asc after"),
        "sort_num_desc": ("must:all", "sort num desc"), "sort_num_asc": ("must:all", "sort num asc"),
        "sort_num_desc_match": (f"must:term:kw2:{kw2}", "sort num desc"),
        "sort_kw_asc": ("must:all", "sort kw asc"),
        "range_sort_ts_asc": (f"must:{rb}", "sort ts asc"), "range_sort_ts_desc": (f"must:{rb}", "sort ts desc"),
        "qs_filtered": (f"should:term:body:{w1} should:term:body:{w2} filter:{rb}", "score"),
        "qs_filtered_sorted": (f"should:term:body:{w1} should:term:body:{w2} filter:{rb}", "sort num desc"),
        "agg_terms_kw": ("must:all", "agg terms kw 10"), "agg_terms_kw2": ("must:all", "agg terms kw2 10"),
        "agg_terms_kw_filtered": (f"filter:{rb}", "agg terms kw 10"),
        "agg_datehist": ("must:all", f"agg datehist ts {iv}"),
        "agg_datehist_filtered": (f"filter:{rb}", f"agg datehist ts {iv}"),
        "agg_datehist_metrics": ("must:all", f"agg datehist ts {iv} num"),
        "agg_range": ("must:all", f"agg range num {num[25]} {num[50]} {num[75]}"),
        "agg_range_filtered": (f"filter:{rb}", f"agg range num {num[25]} {num[50]} {num[75]}"),
        "agg_stats": ("must:all", "agg stats num"), "agg_stats_filtered": (f"filter:{rb}", "agg stats num"),
    }
    return P, {"kw": kw, "kw2": kw2, "w1": w1, "w2": w2, "iv": iv}

def norm(out):
    head, _, times = out.partition("\t")
    p = head.split()
    if p[0] == "agg": return " ".join(p), list(map(int, times.split()))
    total, rel, hits = p[0], p[1], p[2:]
    hs = []
    for h in hits:
        if ":" in h: d, s = h.split(":"); hs.append((int(d), round(float(s), 4)))
        else: hs.append((int(h),))
    return (total, rel, hs), list(map(int, times.split()))

def same(a, b, exact):
    if isinstance(a, str): return a == b
    if exact and (a[0], a[1]) != (b[0], b[1]): return False
    if not exact:
        ta, tb = int(a[0]), int(b[0])
        if a[1] == "eq" and b[1] == "eq" and ta != tb: return False
    if len(a[2]) != len(b[2]): return False
    return all(x[0] == y[0] and (len(x) == 1 or abs(x[1] - y[1]) <= 1e-3 * max(1, abs(x[1]))) for x, y in zip(a[2], b[2]))

def main(name, idx, rounds, reps, out):
    P, meta = patterns(idx)
    plan = []
    for key, (q, mode) in P.items():
        enc = q  # stats values are already URL-encoded
        lims = [("exact", EXACT_J, EXACT_R), ("10000", "10000", "10000")] if mode.split()[0] in ("score", "sort") else [("exact", EXACT_J, EXACT_R)]
        for lab, lj, lr in lims:
            top = "10"
            plan.append((key, lab, f"{{n}} {top} {lj} {enc} | {mode}", f"{{n}} {top} {lr} {enc} | {mode}"))
    jp = sp.Popen(JAVA + [str(idx / "index")], stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.DEVNULL, text=True)
    rp = sp.Popen(RUST + [str(idx / "index")], stdin=sp.PIPE, stdout=sp.PIPE, text=True)
    def ask(p, line):
        p.stdin.write(line + "\n"); p.stdin.flush(); return norm(p.stdout.readline())
    rng = random.Random(7); res = {}; bad = []
    for r in range(-1, rounds):
        rng.shuffle(plan)
        for key, lab, lj, lr in plan:
            n = (40 if r < 0 else reps)
            a, tj = ask(jp, lj.format(n=n)); b, tr = ask(rp, lr.format(n=(3 if r < 0 else reps)))
            if r < 0:
                if not same(a, b, lab == "exact"): bad.append((key, lab, str(a)[:300], str(b)[:300]))
                continue
            res.setdefault((key, lab), {"java": [], "rust": []})
            res[(key, lab)]["java"].append(st.median(tj)); res[(key, lab)]["rust"].append(st.median(tr))
    jp.stdin.close(); rp.stdin.close(); jp.wait(); rp.wait()
    with open(out, "w") as f:
        json.dump({"meta": meta, "bad": bad, "res": {f"{k}|{l}": v for (k, l), v in res.items()}}, f)
    print(name, "mismatches:", len(bad))
    for b in bad: print("  MISMATCH", b)

main(sys.argv[1], Path(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4]), sys.argv[5])
