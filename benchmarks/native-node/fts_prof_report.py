"""fts_prof_report.py PROF_DIR: per shape, where node CPU goes for stock and plugin (async-profiler collapsed stacks, per-thread roots),
as ms of CPU per request (node CPU per request from the loop file times each bucket's share of samples)."""
import json, re, sys, collections, os
d = sys.argv[1]
B = ["Lucene query/scoring (Java)", "fetch/source (Java)", "highlight (Java)", "native query (Rust)", "native fetch/source (Rust)", "native highlight (Rust)",
     "plugin glue + FFM (Java)", "OpenSearch request path (Java)", "network/HTTP (netty, kernel write)", "GC", "JIT compiler", "other threads"]
def classify(st):
    fr = st.split(";"); root = fr[0]; rest = fr[1:]
    j = " ".join(rest)
    if "GC Thread" in root or "G1 " in root or "VM Thread" in root or "ZGC" in root: return "GC"
    if "Compiler" in root or "Sweeper" in root: return "JIT compiler"
    rust = any(f.startswith("<lucene_") or f.startswith("lucene_") or f.startswith("<<lucene_") or "lucene_" in f.split("::")[0] for f in rest)
    low = j.lower()
    if rust:
        if "highlight" in low: return "native highlight (Rust)"
        if "fetch" in low or "lz4::decompress" in low or "stored" in low: return "native fetch/source (Rust)"
        return "native query (Rust)"
    if "transport_worker" in root or "http_server_worker" in root or "netty" in low and "[search]" not in root and "search][T" not in root:
        return "network/HTTP (netty, kernel write)"
    if "search][T" in root or "[generic]" in root or "[management]" in root:
        if "org/apache/lucene/search/uhighlight" in j or "highlight" in low:
            return "highlight (Java)" if "lucenerust" not in j else "plugin glue + FFM (Java)"
        if "org/lucenerust" in j or "jdk/internal/foreign" in j or "java/lang/foreign" in j: return "plugin glue + FFM (Java)"
        if "org/opensearch/search/fetch" in j or "FetchPhase" in j: return "fetch/source (Java)"
        if "org/apache/lucene" in j: return "Lucene query/scoring (Java)"
        return "OpenSearch request path (Java)"
    return "other threads"
def load(kind):
    out = {}
    loop = [json.loads(l) for l in open(f"{d}/{kind}-loop.jsonl") if l.startswith("{")]
    for i, lp in enumerate(loop, 1):
        f = f"{d}/{kind}-{i}.collapsed"
        if not os.path.exists(f): continue
        c = collections.Counter(); tot = 0
        for l in open(f):
            st, n = l.rsplit(" ", 1); n = int(n); tot += n; c[classify(st)] += n
        out[lp["shape"]] = (lp, {b: c[b] / tot * lp["cpu_ms_per_req"] for b in B}, c)
    return out
S, P = load("stock"), load("plugin")
print("| shape | node | cpu ms/req | " + " | ".join(b for b in B) + " |")
print("|---|---|---|" + "---|" * len(B))
for k in S:
    for n, X in (("stock", S), ("plugin", P)):
        if k not in X: continue
        lp, ms, _ = X[k]
        print(f"| {k} | {n} | {lp['cpu_ms_per_req']:.2f} | " + " | ".join(f"{ms[b]:.2f}" if ms[b] >= 0.005 else "-" for b in B) + " |")
