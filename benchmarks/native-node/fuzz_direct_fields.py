"""Compare searches with an independent STOCK_BASE on disposable nodes."""
import json, os, random, sys
here = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, here + "/../../opensearch-plugin/e2e")
import bench_nodes as bn
from search_pair import accelerated, stock

bn.BASE = sys.argv[1]
rnd = random.Random(int(sys.argv[2])); N = int(sys.argv[3])
def safe(request, *a):
    try: return request(*a)
    except RuntimeError as e: return {"error": str(e)[:160].split(" {")[0]}
fields = ["n", "price", "f", "i", "ts", "sc", "h", "tag", "tags", "body", "nothing", "flag", "ip", "loc", "ts2", "flag", "ip"]
def dv():
    out = []
    for _ in range(rnd.randint(1, 4)):
        f = rnd.choice(fields)
        k = rnd.random()
        if k < .7: out.append(f)
        elif f == "ts": out.append({"field": f, "format": rnd.choice(["epoch_millis", "yyyy-MM-dd", "strict_date_optional_time"])})
        elif f in ("n", "price", "f", "i", "sc", "h"): out.append({"field": f, "format": rnd.choice(["#.0", "0.00", "#"])})
        else: out.append({"field": f})
    return out
bad = used = 0
for t in range(N):
    body = {"query": rnd.choice([{"match_all": {}}, {"term": {"tag": rnd.choice(["a", "b"])}}, {"match": {"body": rnd.choice(["alpha", "fox"])}}]), "size": rnd.choice([1, 5, 20, 100])}
    if rnd.random() < .85: body["docvalue_fields"] = dv()
    r = rnd.random()
    if r < .35: body["stored_fields"] = "_none_"
    elif r < .5: body["stored_fields"] = ["nothing"]
    elif r < .6: body["stored_fields"] = ["_source", "tag"]
    if rnd.random() < .2: body["sort"] = [{rnd.choice(["n", "price", "ts"]): rnd.choice(["asc", "desc"])}]
    if rnd.random() < .1 and "stored_fields" in body: body["_source"] = rnd.choice([True, ["tag"]])
    before = accelerated()
    a = safe(bn.req, "POST", "/da/_search?request_cache=false", body)
    used += accelerated() - before
    b = safe(stock, "POST", "/da/_search?request_cache=false", body)
    def key(r):
        if "error" in r: return ("error", str(r["error"])[:60])
        return ([(h.get("_id"), h.get("fields"), json.dumps(h.get("_source"), sort_keys=True), h.get("sort"), sorted(h)) for h in r["hits"]["hits"]], r["hits"].get("total"))
    if key(a) != key(b):
        bad += 1; print("DIFF", json.dumps(body)[:300]); print("  candidate", str(key(a))[:300]); print("  std   ", str(key(b))[:300])
print("requests", N, "accelerated shards", used, "diffs", bad)

sys.exit(1 if bad or not used else 0)
