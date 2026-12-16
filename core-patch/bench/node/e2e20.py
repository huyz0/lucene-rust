import sys, json
sys.path.insert(0, "/home/user/lucene-rust/opensearch-plugin/e2e")
import benchhttp as bh
c = bh.Client("http://localhost:9250")
for name, body in {"20KB sorted size 100": {"size": 100, "sort": ["n"]}, "20KB sorted size 20": {"size": 20, "sort": ["n"]}, "20KB random page 50": {"size": 50, "query": {"range": {"n": {"gte": 1200}}}, "sort": ["n"]}}.items():
    b = json.dumps(body)
    s = bh.summarize(bh.measure(lambda: c.request("POST", "/big/_search", b), rounds=300, warmup=100, warmup_s=3))
    print(sys.argv[1], name, "p50=%.3f p90=%.3f" % (s["median_ms"], s["p90_ms"]), flush=True)
