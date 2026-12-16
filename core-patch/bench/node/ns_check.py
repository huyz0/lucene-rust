import json, sys, random, urllib.request
U = "http://localhost:9250"
def req(method, path, body=None, nd=False):
    data = None
    if body is not None:
        data = (body if isinstance(body, str) else json.dumps(body)).encode()
    r = urllib.request.Request(U + path, data=data, method=method,
        headers={"Content-Type": "application/x-ndjson" if nd else "application/json"})
    try:
        with urllib.request.urlopen(r) as f: return json.loads(f.read())
    except urllib.error.HTTPError as e:
        return {"__error": e.code, "body": json.loads(e.read() or b"{}")}

def load():
    req("DELETE", "/ns,jn,ns2,ns3")
    req("PUT", "/ns", {"settings": {"number_of_shards": 3, "number_of_replicas": 0},
        "mappings": {"properties": {"title": {"type": "text"}, "n": {"type": "integer"}, "tag": {"type": "keyword"},
                     "comments": {"type": "nested", "properties": {"who": {"type": "keyword"}, "text": {"type": "text"}}}}}})
    req("PUT", "/jn", {"settings": {"number_of_shards": 2, "number_of_replicas": 0},
        "mappings": {"properties": {"rel": {"type": "join", "relations": {"q": "a"}}, "body": {"type": "text"}, "n": {"type": "integer"}}}})
    rnd = random.Random(5)
    words = ["alpha", "beta", "gamma", "delta", "eps", "zeta", "eta", "theta", "iota", "kappa"]
    lines = []
    for i in range(4000):
        lines.append(json.dumps({"index": {"_index": "ns", "_id": str(i)}}))
        title = " ".join(rnd.choice(words) for _ in range(rnd.randint(20, 400)))
        lines.append(json.dumps({"title": title, "n": i, "tag": "t%d" % (i % 13),
            "comments": [{"who": "u%d" % rnd.randint(0, 9), "text": " ".join(rnd.choice(words) for _ in range(8))} for _ in range(rnd.randint(0, 4))]}))
    for i in range(300):
        lines.append(json.dumps({"index": {"_index": "jn", "_id": "q%d" % i, "routing": "r%d" % i}}))
        lines.append(json.dumps({"rel": "q", "body": "question %d %s" % (i, rnd.choice(words)), "n": i}))
        for j in range(3):
            lines.append(json.dumps({"index": {"_index": "jn", "_id": "a%d_%d" % (i, j), "routing": "r%d" % i}}))
            lines.append(json.dumps({"rel": {"name": "a", "parent": "q%d" % i}, "body": "answer %d %s" % (j, rnd.choice(words)), "n": j}))
    for k in range(0, len(lines), 2000):
        r = req("POST", "/_bulk", "\n".join(lines[k:k + 2000]) + "\n", nd=True)
        assert not r.get("errors"), r
    req("POST", "/ns,jn/_refresh"); req("POST", "/ns,jn/_forcemerge?max_num_segments=1"); req("POST", "/ns,jn/_refresh")

def strip(r):
    if isinstance(r, dict):
        return {k: strip(v) for k, v in r.items() if k not in ("took", "_scroll_id", "pit_id", "id")}
    if isinstance(r, list): return [strip(x) for x in r]
    return r

def run():
    out = {}
    only = [a[7:] for a in sys.argv if a.startswith("--only=")]
    def q(name, path, body, method="POST"):
        if not only or name in only: out[name] = strip(req(method, path, body))
    q("match100", "/ns/_search", {"size": 100, "query": {"match": {"title": "alpha beta"}}})
    q("sorted500", "/ns/_search", {"size": 500, "sort": [{"n": "asc"}]})
    q("filtered_src", "/ns/_search", {"size": 50, "_source": ["tag", "n"], "sort": ["n"]})
    q("src_excl", "/ns/_search", {"size": 50, "_source": {"excludes": ["title"]}, "sort": ["n"]})
    q("highlight", "/ns/_search", {"size": 20, "query": {"match": {"title": "gamma"}}, "highlight": {"fields": {"title": {}}}, "sort": ["n"]})
    if "--no-internal" not in sys.argv: q("aggs_hits", "/ns/_search", {"size": 30, "sort": ["n"], "aggs": {"t": {"terms": {"field": "tag"}, "aggs": {"top": {"top_hits": {"size": 3, "sort": [{"n": "desc"}]}}}}}})
    q("nested_inner", "/ns/_search", {"size": 30, "sort": ["n"], "query": {"nested": {"path": "comments", "query": {"term": {"comments.who": "u3"}}, "inner_hits": {"size": 2}}}})
    q("collapse_inner", "/ns/_search", {"size": 13, "sort": ["n"], "collapse": {"field": "tag", "inner_hits": {"name": "more", "size": 3, "sort": [{"n": "desc"}]}}})
    q("has_child_inner", "/jn/_search", {"size": 20, "sort": ["n"], "query": {"has_child": {"type": "a", "query": {"match_all": {}}, "inner_hits": {"size": 3, "sort": ["n"]}}}})
    q("has_parent_inner", "/jn/_search", {"size": 20, "sort": ["n", {"_id": "asc"}], "query": {"has_parent": {"parent_type": "q", "query": {"range": {"n": {"lt": 5}}}, "inner_hits": {}}}})
    q("get", "/ns/_doc/17", None, "GET")
    q("mget", "/ns/_mget", {"ids": ["1", "2", "3"]})
    if only and "scroll" not in only and "msearch" not in only and "pit" not in only: return out
    # scroll
    r = req("POST", "/ns/_search?scroll=1m", {"size": 400, "sort": ["n"]})
    pages = [strip(r)]
    while r.get("hits", {}).get("hits"):
        r = req("POST", "/_search/scroll", {"scroll": "1m", "scroll_id": r["_scroll_id"]})
        pages.append(strip(r))
    out["scroll"] = pages
    # msearch
    body = ""
    for i in range(6):
        body += json.dumps({"index": "ns"}) + "\n" + json.dumps({"size": 60, "sort": ["n"], "query": {"range": {"n": {"gte": i * 500}}}}) + "\n"
    r = req("POST", "/_msearch", body, nd=True); out["msearch"] = strip(r)
    # PIT + search_after
    pit = req("POST", "/ns/_search/point_in_time?keep_alive=1m")
    pit_id = pit.get("pit_id")
    pages, after = [], None
    for _ in range(5):
        b = {"size": 300, "sort": [{"n": "asc"}], "pit": {"id": pit_id, "keep_alive": "1m"}}
        if after: b["search_after"] = after
        r = req("POST", "/_search", b)
        hs = r.get("hits", {}).get("hits", [])
        pages.append(strip(r)); 
        if not hs: break
        after = hs[-1]["sort"]
    out["pit"] = pages
    req("DELETE", "/_search/point_in_time", {"pit_id": [pit_id]})
    if "--no-internal" in sys.argv:
        return out
    # reindex / update_by_query (internal clients, no release hook)
    req("DELETE", "/ns2")
    out["reindex"] = strip({k: v for k, v in req("POST", "/_reindex?refresh=true", {"source": {"index": "ns", "size": 200}, "dest": {"index": "ns2"}}).items() if k in ("total", "created", "failures")})
    out["ns2"] = strip(req("POST", "/ns2/_search", {"size": 100, "sort": ["n"]}))
    out["ubq"] = strip({k: v for k, v in req("POST", "/ns2/_update_by_query?refresh=true", {"script": {"source": "ctx._source.n2 = ctx._source.n * 2"}, "query": {"range": {"n": {"lt": 1000}}}}).items() if k in ("total", "updated", "failures")})
    out["ns2b"] = strip(req("POST", "/ns2/_search", {"size": 100, "sort": ["n"], "query": {"range": {"n": {"lt": 1000}}}}))
    return out

if __name__ == "__main__":
    if sys.argv[1] == "load": load()
    else:
        o = run(); json.dump(o, open(sys.argv[2], "w"), sort_keys=True)
        errs = [k for k, v in o.items() if "__error" in json.dumps(v)[:200] or "failures\": [{" in json.dumps(v)]
        print("cases", len(o), "errors", errs)
