#!/usr/bin/env python3
"""Engine-level half of the Confluence-style bench: Java Lucene and our engine on one Java-written index.

  python3 run.py engine CORPUS INDEX OUT.json [--rounds 3] [--reps 5] [--shapes a,b]
  python3 run.py report OUT.json [OTHER.json ...]

Both drivers read one query per stdin line and print the result and the time of each repetition:

  REPS TOP LIMIT CLAUSE... | MODE
  CLAUSE  occur:kind:args   occur must|filter|should|must_not; kind term:F:T, tis:F:T1,T2, prefix:F:P, fuzzy:F:T (2 edits),
                            phrase:F:SLOP:T1,T2, dmxor:F1,F2:T1,T2:TIE (multi_match best_fields)  (terms URL-encoded)
  MODE    score | count | sort FIELD asc|desc | terms FIELD SIZE | knn K CANDIDATES QUERY | hybrid K CANDIDATES QUERY
          (knn: the filter clauses are the k-NN filter; hybrid: the other clauses are the text side, summed with the k-NN hits)

Rounds alternate which engine goes first; the warm-up round also checks every result against Java (same
documents and totals; k-NN hits by overlap) and the k-NN recall@10 against an exact search of vec.f32.
The query cache is off on both sides.
"""
import argparse
import json
import math
import os
import statistics as st
import subprocess as sp
import sys
import urllib.parse
from pathlib import Path

HERE = Path(__file__).resolve().parent
LIMIT = 10000   # OpenSearch's default track_total_hits
K, CAND = 10, 100   # k and the lucene engine's default ef_search


def personas(meta):
    return meta["personas"]


def enc(t):
    return urllib.parse.quote_plus(t, safe="")


def line(item, meta):
    """(top, clauses, mode) for one shape instance."""
    P = personas(meta)
    f = []
    p = P.get(item.get("persona"))
    if p:
        f.append("filter:tis:acl:" + ",".join(p["acl"]))
        f.append("filter:tis:space:" + ",".join(p["spaces"]))
    for key, field in (("space", "space"), ("ancestor", "ancestors"), ("type", "type"), ("page", "page"), ("parent", "parent"),
                       ("label", "labels")):
        if key in item:
            f.append("filter:term:%s:%s" % (field, enc(item[key])))
    q = []
    if "text" in item:
        q.append("%s:dmxor:title,body:%s:0.3" % ("should" if "knn" in item else "must", ",".join(map(enc, item["text"]))))
    if "phrase" in item:
        q.append("must:phrase:body:0:" + ",".join(map(enc, item["phrase"])))
    if "prefix" in item:
        q.append("must:prefix:title:" + enc(item["prefix"]))
    if "fuzzy" in item:
        q.append("must:fuzzy:title:" + enc(item["fuzzy"]))
    top = 10
    if "knn" in item:
        mode = "%s %d %d %d" % ("hybrid" if "text" in item else "knn", K, CAND, item["knn"])
    elif item.get("count"):
        mode = "count"
    elif "agg" in item:
        mode = "terms %s 10" % item["agg"]
    elif "sort" in item:
        mode = "sort %s %s" % tuple(item["sort"])
        top = 20
    else:
        mode = "score"
    return top, q + f, mode


def java_cmd(corpus, index):
    cp = os.environ.get("CONF_CP")
    if not cp:
        sys.exit("CONF_CP (classpath with Confluence.class and the Lucene 10.6.1 jars) not set; bench.sh sets it")
    return ["env", "-u", "_JAVA_OPTIONS", "-u", "JAVA_TOOL_OPTIONS", "java", "-Xms1g", "-Xmx4g", "--add-modules", "jdk.incubator.vector",
            "--enable-native-access=ALL-UNNAMED", "-cp", cp, "Confluence", "search", str(index), str(corpus)]


def rust_cmd(corpus, index):
    return [os.environ.get("CONF_RUST", str(HERE / "rust/target/release/confluence")), str(index), str(corpus)]


def parse(out):
    res, times = out.rstrip("\n").split("\t")
    return res, [int(x) for x in times.split()]


def hitset(res):
    p = res.split()
    if p[0] == "agg":
        return ("agg", tuple(p[1:]))
    docs = p[2:]
    if docs and ":" in docs[0]:
        docs = [(int(d), float(s)) for d, s in (x.split(":") for x in docs)]
    else:
        docs = [int(x) for x in docs]
    return (int(p[0]), p[1], docs)


def same(a, b, mode):
    """Equal results: same totals and documents; documents with equal scores may come in either order."""
    if a[0] == "agg" or b[0] == "agg":
        return a == b
    if mode.startswith("knn"):
        return True   # judged by overlap and recall instead
    if a[1] != b[1] or a[1] == "eq" and a[0] != b[0] or min(a[0], b[0]) < LIMIT and a[0] != b[0]:
        return False   # a lower bound past the limit may stop at different counts
    da, db = a[2], b[2]
    if len(da) != len(db):
        return False
    if da and isinstance(da[0], tuple):
        if any(abs(x[1] - y[1]) > 1e-4 * max(1, abs(x[1])) for x, y in zip(da, db)):
            return False
        # ties at the cut-off can pick different documents of equal score
        last = da[-1][1]
        return {d for d, s in da if abs(s - last) > 1e-5} == {d for d, s in db if abs(s - last) > 1e-5}
    return da == db


class Exact:
    """Brute-force k-NN over vec.f32 with the same filters, for recall@k."""

    def __init__(self, corpus):
        import numpy as np
        self.np = np
        self.v = np.fromfile(corpus / "vec.f32", dtype="<f4").reshape(-1, 1024)
        self.q = np.fromfile(corpus / "qvec.f32", dtype="<f4").reshape(-1, 1024)
        self.rows = []
        for l in open(corpus / "docs.tsv", encoding="utf-8"):
            p = l.split("\t", 9)
            self.rows.append((p[1], p[2], p[3], p[4], set(p[5].split(",")) if p[5] else set(), set(p[6].split(",")), set(p[7].split(",")) if p[7] else set()))

    def top(self, item, meta, k):
        np = self.np
        p = meta["personas"].get(item.get("persona"))
        ok = np.ones(len(self.rows), dtype=bool)
        for i, (typ, space, page, parent, anc, acl, labels) in enumerate(self.rows):
            if p and (space not in p["spaces"] or not (acl & set(p["acl"]))):
                ok[i] = False
            elif "space" in item and space != item["space"] or "type" in item and typ != item["type"] \
                    or "ancestor" in item and item["ancestor"] not in anc:
                ok[i] = False
        s = self.v @ self.q[item["knn"]]
        s[~ok] = -9
        idx = np.argsort(-s)[:k]
        return [int(i) for i in idx if ok[i]]


def engine(a):
    corpus, index = Path(a.corpus), Path(a.index)
    meta = json.load(open(corpus / "meta.json"))
    shapes = json.load(open(corpus / "shapes.json"))
    if a.shapes:
        shapes = [s for s in shapes if any(x in s["name"] for x in a.shapes.split(","))]
    plan = []
    for s in shapes:
        for i, it in enumerate(s["items"]):
            top, cl, mode = line(it, meta)
            plan.append((s["name"], i, it, "{n} %d %d %s | %s" % (top, LIMIT, " ".join(cl), mode)))
    procs = {"java": sp.Popen(java_cmd(corpus, index), stdin=sp.PIPE, stdout=sp.PIPE, stderr=sp.DEVNULL, text=True),
             "rust": sp.Popen(rust_cmd(corpus, index), stdin=sp.PIPE, stdout=sp.PIPE, text=True)}

    def ask(side, l):
        p = procs[side]
        p.stdin.write(l + "\n")
        p.stdin.flush()
        out = p.stdout.readline()
        if not out:
            sys.exit("%s driver died on: %s" % (side, l[:300]))
        return parse(out)

    exact = Exact(corpus)
    res, bad, recall = {}, [], {}
    import random
    rng = random.Random(7)
    for r in range(-1, a.rounds):
        rng.shuffle(plan)
        order = ("java", "rust") if r % 2 == 0 else ("rust", "java")
        for name, i, it, l in plan:
            outs = {}
            for side in order:
                out, ts = ask(side, l.format(n=a.warm if r < 0 else a.reps))
                outs[side] = out
                if r >= 0:
                    res.setdefault(name, {}).setdefault(i, {"java": [], "rust": []})[side].append(st.median(ts))
            if r < 0:
                mode = l.split(" | ")[1]
                ja, ru = hitset(outs["java"]), hitset(outs["rust"])
                if not same(ja, ru, mode):
                    bad.append((name, i, outs["java"][:240], outs["rust"][:240]))
                if mode.startswith("knn"):
                    truth = set(exact.top(it, meta, K))
                    jd = {d for d, _ in ja[2]}
                    rd = {d for d, _ in ru[2]}
                    n = max(1, len(truth))
                    x = recall.setdefault(name, {"java": [], "rust": [], "overlap": []})
                    x["java"].append(len(jd & truth) / n)
                    x["rust"].append(len(rd & truth) / n)
                    x["overlap"].append(len(jd & rd) / max(1, len(jd)))
        print("round", r, "done", file=sys.stderr, flush=True)
    for p in procs.values():
        p.stdin.close()
        p.wait()
    out = {"meta": {k: meta[k] for k in ("docs", "total", "queries")}, "index": str(index), "bad": bad,
           "recall": {k: {s: st.mean(v) for s, v in x.items()} for k, x in recall.items()},
           "groups": {s["name"]: s["group"] for s in shapes}, "res": res}
    json.dump(out, open(a.out, "w"))
    print("mismatches:", len(bad))
    for b in bad[:20]:
        print("  ", b)
    report_one(out)


def per_shape(res):
    """Per shape: (java ms, ours ms) = sum over instances of each instance's median round, in ms."""
    t = {}
    for name, inst in res.items():
        j = sum(st.median(v["java"]) for v in inst.values()) / 1e6 / len(inst)
        r = sum(st.median(v["rust"]) for v in inst.values()) / 1e6 / len(inst)
        t[name] = (j, r)
    return t


def gm(xs):
    return math.exp(sum(math.log(x) for x in xs) / len(xs)) if xs else float("nan")


def report_one(o):
    t = per_shape(o["res"])
    print("\n%-22s %-7s %10s %10s %7s %s" % ("shape", "group", "Java ms", "ours ms", "Java/us", "recall@10 Java/ours"))
    groups = {}
    for name, (j, r) in t.items():
        g = o["groups"][name]
        groups.setdefault(g, []).append(j / r)
        rc = o["recall"].get(name)
        print("%-22s %-7s %10.3f %10.3f %6.2fx %s" % (name, g, j, r, j / r, "%.3f / %.3f" % (rc["java"], rc["rust"]) if rc else ""))
    print()
    for g, xs in groups.items():
        print("geomean %-8s %.2fx (%d shapes)" % (g, gm(xs), len(xs)))
    print("geomean all      %.2fx" % gm([j / r for j, r in t.values()]))


def report(a):
    for f in a.files:
        o = json.load(open(f))
        print("==", f, o["index"], o["meta"])
        report_one(o)


def main():
    ap = argparse.ArgumentParser()
    sub = ap.add_subparsers(dest="cmd", required=True)
    e = sub.add_parser("engine")
    e.add_argument("corpus")
    e.add_argument("index")
    e.add_argument("out")
    e.add_argument("--rounds", type=int, default=3)
    e.add_argument("--reps", type=int, default=5)
    e.add_argument("--warm", type=int, default=20)
    e.add_argument("--shapes")
    r = sub.add_parser("report")
    r.add_argument("files", nargs="+")
    a = ap.parse_args()
    engine(a) if a.cmd == "engine" else report(a)


if __name__ == "__main__":
    main()
