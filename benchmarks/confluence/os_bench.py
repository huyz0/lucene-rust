#!/usr/bin/env python3
"""OpenSearch half of the Confluence-style bench: the same corpus and shapes as run.py, as REST requests,
stock OpenSearch against the plugin (os-ab.sh drives the nodes).

  python3 -I os_bench.py bulk CORPUS                      writes CORPUS/bulk/*.ndjson once (vectors as JSON floats)
  python3 -I os_bench.py load BASE CORPUS [accelerated]   creates the index, bulk loads, force merges; prints load stats
  python3 -I os_bench.py time BASE CORPUS LABEL OUT.json  serial latency per shape (+ top hits for the check)
  python3 -I os_bench.py report OUT_DIR                   stock vs each build, best median of the rounds, hit check

Requests are what a wiki search UI sends: search shapes ask for 10 hits with a few source fields and a body
highlight (one 150-char fragment); navigation shapes (comments of a page, children, recent) ask for 20 sorted
hits; facets are size 0 with a terms aggregation; k-NN is the `lucene` engine's HNSW with the permission
filter as its efficient filter; hybrid is the neural-search `hybrid` query with min_max + arithmetic mean.
"""
import glob
import json
import os
import statistics
import sys
import time
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent.parent / "opensearch-plugin" / "e2e"))
import benchhttp as bh  # noqa: E402

INDEX = "conf"
PIPE = "conf-hybrid"
PASSES = int(os.environ.get("PASSES", "5"))
WARMUP_S = float(os.environ.get("WARMUP_S", "3"))
SOURCE = ["title", "space", "type", "page", "updated"]
MAPPING = {"properties": {
    **{f: {"type": "keyword"} for f in ("id", "type", "space", "page", "parent", "ancestors", "acl", "labels", "creator", "title_kw")},
    "created": {"type": "date", "format": "epoch_millis"}, "updated": {"type": "date", "format": "epoch_millis"},
    "title": {"type": "text"}, "body": {"type": "text"},
    "vec": {"type": "knn_vector", "dimension": 1024,
            "method": {"name": "hnsw", "engine": "lucene", "space_type": "cosinesimil", "parameters": {"m": 16, "ef_construction": 100}}}}}
K = 10


def bulk(corpus):
    import numpy as np
    corpus = Path(corpus)
    out = corpus / "bulk"
    if (out / "done").exists():
        return
    out.mkdir(exist_ok=True)
    v = np.fromfile(corpus / "vec.f32", dtype="<f4").reshape(-1, 1024)
    lines, n, files = [], 0, 0
    for i, l in enumerate(open(corpus / "docs.tsv", encoding="utf-8")):
        p = l.rstrip("\n").split("\t")
        d = {"id": p[0], "type": p[1], "space": p[2], "page": p[3] or None, "parent": p[4] or None,
             "ancestors": p[5].split(",") if p[5] else [], "acl": p[6].split(","), "labels": p[7].split(",") if p[7] else [],
             "creator": p[8], "created": int(p[9]), "updated": int(p[10]), "title": p[11] or None,
             "title_kw": p[11][:200] or None, "body": p[12]}
        d = {k: x for k, x in d.items() if x is not None}
        vec = "[" + ",".join(repr(float(x)) for x in v[i]) + "]"
        lines.append('{"index":{"_id":"%s"}}' % p[0])
        lines.append(json.dumps(d, separators=(",", ":"))[:-1] + ',"vec":' + vec + "}")
        n += 1
        if n % 500 == 0:
            open(out / ("%05d.ndjson" % files), "w").write("\n".join(lines) + "\n")
            files, lines = files + 1, []
    if lines:
        open(out / ("%05d.ndjson" % files), "w").write("\n".join(lines) + "\n")
    (out / "done").write_text(str(n))


def node_cpu():
    import subprocess
    try:
        pid = subprocess.check_output(["pgrep", "-f", "org.opensearch.bootstrap.OpenSearch"]).split()[0].decode()
        f = open("/proc/%s/stat" % pid).read().rsplit(")", 1)[1].split()
        return (int(f[11]) + int(f[12])) / os.sysconf("SC_CLK_TCK")
    except Exception:
        return 0.0


def load(base, corpus, accelerated=False):
    import concurrent.futures
    c = bh.Client(base)
    c.request("DELETE", "/" + INDEX)
    settings = {"number_of_shards": 1, "number_of_replicas": 0, "refresh_interval": -1, "knn": True}
    if accelerated:
        settings["engine"] = {"accelerated": True}
    r = c.json("PUT", "/" + INDEX, {"settings": {"index": settings}, "mappings": MAPPING})
    assert r.get("acknowledged"), r
    c.json("PUT", "/_search/pipeline/" + PIPE, {"phase_results_processors": [{"normalization-processor": {
        "normalization": {"technique": "min_max"}, "combination": {"technique": "arithmetic_mean", "parameters": {"weights": [0.5, 0.5]}}}}]})
    files = sorted(glob.glob(str(Path(corpus) / "bulk" / "*.ndjson")))
    t0, cpu0 = time.perf_counter(), node_cpu()

    def send(p):
        r = bh.Client(base).json("POST", "/%s/_bulk" % INDEX, open(p, "rb").read(), ndjson=True)
        if r.get("errors"):
            raise RuntimeError("bulk errors: %s" % json.dumps(r)[:500])

    with concurrent.futures.ThreadPoolExecutor(3) as ex:
        list(ex.map(send, files))
    bulk_s, cpu1 = time.perf_counter() - t0, node_cpu()
    c.json("POST", "/%s/_refresh" % INDEX)
    t2 = time.perf_counter()
    c.json("POST", "/%s/_forcemerge?max_num_segments=1" % INDEX, timeout=3600)
    c.json("POST", "/%s/_refresh" % INDEX)
    merge_s, cpu2 = time.perf_counter() - t2, node_cpu()
    idx = c.json("GET", "/_cat/indices/%s?format=json&bytes=b" % INDEX)[0]
    n = c.json("GET", "/%s/_count" % INDEX)["count"]
    print(json.dumps({"load": {"docs": n, "bulk_s": round(bulk_s, 1), "docs_per_s": round(n / bulk_s), "merge_s": round(merge_s, 1),
                               "store_mib": round(int(idx["store.size"]) / 2**20), "cpu_bulk_s": round(cpu1 - cpu0, 1),
                               "cpu_merge_s": round(cpu2 - cpu1, 1)}}))


def filters(item, meta):
    f = []
    p = meta["personas"].get(item.get("persona"))
    if p:
        f += [{"terms": {"acl": p["acl"]}}, {"terms": {"space": p["spaces"]}}]
    for key, field in (("space", "space"), ("ancestor", "ancestors"), ("type", "type"), ("page", "page"), ("parent", "parent"),
                       ("label", "labels")):
        if key in item:
            f.append({"term": {field: item[key]}})
    return f


def request(item, meta, qv):
    """(path suffix, body) for one shape instance."""
    f = filters(item, meta)
    hl = {"fields": {"body": {"fragment_size": 150, "number_of_fragments": 1}}}
    mm = lambda ws: {"multi_match": {"query": " ".join(ws), "fields": ["title", "body"], "type": "best_fields", "tie_breaker": 0.3}}
    if "knn" in item:
        knn = {"vector": [float(x) for x in qv[item["knn"]]], "k": K}
        if f:
            knn["filter"] = {"bool": {"filter": f}}
        kq = {"knn": {"vec": knn}}
        if "text" in item:
            tq = {"bool": {"must": [mm(item["text"])], "filter": f}}
            return "?search_pipeline=" + PIPE, {"size": 10, "_source": SOURCE, "query": {"hybrid": {"queries": [tq, kq]}}}
        return "", {"size": 10, "_source": SOURCE, "query": kq}
    must = []
    if "text" in item:
        must.append(mm(item["text"]))
    if "phrase" in item:
        must.append({"match_phrase": {"body": " ".join(item["phrase"])}})
    if "prefix" in item:
        must.append({"prefix": {"title": item["prefix"]}})
    if "fuzzy" in item:
        must.append({"fuzzy": {"title": {"value": item["fuzzy"], "fuzziness": 2, "prefix_length": 0, "max_expansions": 50}}})
    q = {"bool": {"must": must, "filter": f}}
    if item.get("count"):
        return "", {"size": 0, "track_total_hits": True, "query": q}
    if "agg" in item:
        return "", {"size": 0, "query": q, "aggs": {"a": {"terms": {"field": item["agg"], "size": 10}}}}
    if "sort" in item:
        return "", {"size": 20, "_source": SOURCE, "query": q, "sort": [{item["sort"][0]: item["sort"][1]}]}
    return "", {"size": 10, "_source": SOURCE, "query": q, "highlight": hl}


def summary(r):
    if "aggregations" in r:
        return ["%s=%s" % (b["key"], b["doc_count"]) for b in r["aggregations"]["a"]["buckets"]]
    h = r["hits"]
    return [h["total"]["value"], h["total"]["relation"]] + [x["_id"] for x in h["hits"]]


def time_all(base, corpus, label, outf):
    import numpy as np
    corpus = Path(corpus)
    meta = json.load(open(corpus / "meta.json"))
    shapes = json.load(open(corpus / "shapes.json"))
    qv = np.fromfile(corpus / "qvec.f32", dtype="<f4").reshape(-1, 1024)
    want = [w for w in os.environ.get("SHAPES", "").split(",") if w]
    c = bh.Client(base)
    res = {}
    for s in shapes:
        if want and not any(w in s["name"] for w in want):
            continue
        reqs = []
        for it in s["items"]:
            suffix, body = request(it, meta, qv)
            reqs.append(("/%s/_search?request_cache=false%s" % (INDEX, suffix.replace("?", "&")), json.dumps(body).encode()))
        hits = []
        for path, body in reqs:
            r = c.json("POST", path, body)
            if "error" in r:
                raise RuntimeError("%s: %s" % (s["name"], json.dumps(r)[:400]))
            hits.append(summary(r))
        it = iter(range(10**9))
        bh.warm(lambda: c.request("POST", *reqs[next(it) % len(reqs)]), len(reqs) * 2, WARMUP_S)
        wall, took, cpu0 = [], [], node_cpu()
        for _ in range(PASSES):
            for path, body in reqs:
                t = time.perf_counter()
                r = c.json("POST", path, body)
                wall.append((time.perf_counter() - t) * 1000)
                took.append(r["took"])
        cpu = (node_cpu() - cpu0) * 1000 / len(wall)
        wall.sort()
        res[s["name"]] = {"group": s["group"], "median_ms": round(statistics.median(wall), 3), "p90_ms": round(wall[int(len(wall) * 0.9) - 1], 3),
                          "p99_ms": round(bh.pct(wall, 0.99), 3), "cpu_ms": round(cpu, 3), "took_mean": round(statistics.mean(took), 2),
                          "n": len(wall), "hits": hits}
        print("%-22s %8.2f ms  cpu %6.2f ms" % (s["name"], res[s["name"]]["median_ms"], cpu), flush=True)
    json.dump({"label": label, "res": res}, open(outf, "w"))


def report(d):
    import math
    runs = {}
    for f in sorted(glob.glob(os.path.join(d, "time-*.json"))):
        o = json.load(open(f))
        runs.setdefault(o["label"], []).append(o["res"])
    loads = {}
    for f in sorted(glob.glob(os.path.join(d, "load-*.json"))):
        loads[Path(f).stem[5:]] = json.load(open(f))["load"]
    if "stock" not in runs:
        sys.exit("no stock runs in " + d)
    best = {lab: {n: min(r[n]["median_ms"] for r in rs if n in r) for n in rs[0]} for lab, rs in runs.items()}
    cpu = {lab: {n: min(r[n]["cpu_ms"] for r in rs if n in r) for n in rs[0]} for lab, rs in runs.items()}
    groups = {n: runs["stock"][0][n]["group"] for n in best["stock"]}
    for lab in [x for x in runs if x != "stock"]:
        print("\n== stock vs %s (best median of %d rounds; CPU = node CPU per request)" % (lab, len(runs[lab])))
        print("%-22s %-7s %9s %9s %7s %9s %9s %s" % ("shape", "group", "stock ms", "ours ms", "ratio", "stock cpu", "ours cpu", "hits"))
        rg = {}
        for n in best["stock"]:
            if n not in best[lab]:
                continue
            a, b = best["stock"][n], best[lab][n]
            h1, h2 = runs["stock"][0][n]["hits"], runs[lab][0][n]["hits"]
            if groups[n] in ("vector", "hybrid"):
                ov = [len(set(x[2:]) & set(y[2:])) / max(1, len(x[2:])) for x, y in zip(h1, h2)]
                chk = "overlap %.2f" % (sum(ov) / len(ov))
            else:
                diff = sum(1 for x, y in zip(h1, h2) if x != y)
                chk = "same" if not diff else "%d/%d differ" % (diff, len(h1))
            rg.setdefault(groups[n], []).append(a / b)
            print("%-22s %-7s %9.2f %9.2f %6.2fx %9.2f %9.2f %s" % (n, groups[n], a, b, a / b, cpu["stock"][n], cpu[lab][n], chk))
        gm = lambda xs: math.exp(sum(map(math.log, xs)) / len(xs))
        for g, xs in rg.items():
            print("geomean %-8s %.2fx" % (g, gm(xs)))
        print("geomean all      %.2fx" % gm([x for xs in rg.values() for x in xs]))
    for lab, l in loads.items():
        print("load %-8s %s" % (lab, json.dumps(l)))


if __name__ == "__main__":
    cmd, a = sys.argv[1], sys.argv[2:]
    if cmd == "bulk":
        bulk(a[0])
    elif cmd == "load":
        load(a[0], a[1], len(a) > 2 and a[2] == "accelerated")
    elif cmd == "time":
        time_all(*a)
    elif cmd == "report":
        report(a[0])
    else:
        sys.exit(__doc__)
