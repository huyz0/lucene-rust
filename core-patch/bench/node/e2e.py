import sys, json
sys.path.insert(0, "/home/user/lucene-rust/opensearch-plugin/e2e")
import benchhttp as bh
B = "http://localhost:9250"
c = bh.Client(B)
shapes = {
  "sorted size 100": {"size": 100, "sort": ["n"]},
  "sorted size 500": {"size": 500, "sort": ["n"]},
  "match size 100": {"size": 100, "query": {"match": {"title": "alpha"}}},
  "agg + size 100": {"size": 100, "sort": ["n"], "aggs": {"t": {"terms": {"field": "tag"}}}},
}
res = {}
for name, body in shapes.items():
    body = json.dumps(body)
    fn = lambda: c.request("POST", "/ns/_search", body)
    s = bh.summarize(bh.measure(fn, rounds=int(sys.argv[2]), warmup=200, warmup_s=3))
    res[name] = s
    print(sys.argv[1], name, "p50=%.3f p90=%.3f" % (s["median_ms"], s["p90_ms"]), flush=True)
