"""Direct search inside the search action (several shards, nodes, the security plugin): same answers as the search action.

  dump BASE OUT [USER ...]   run every shape (as each user, BENCHHTTP-style user:password, or none) on index `bench`
                             and record totals, ids, scores, sort values, sources and whether it was answered directly
  compare A.json B.json      differences between two dumps (a node with search.accelerated.direct.enabled false
                             against one with it on); exits non-zero on any

Load `bench` with bench_nodes.py (any shard count). `ADMIN=user:password` reads the plugin stats when the users
cannot. A user whose role has document- or field-level security or masking must show 0 direct answers."""
import base64, json, os, sys
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "opensearch-plugin", "e2e"))
import benchhttp as bh
import bench_nodes as bn

WANT = ["term, frequent", "term, rare", "match OR, 2 frequent", "match AND, frequent + mid", "match_phrase, 2 frequent",
        "multi_match", "bool match + range", "range on long", "term on keyword", "prefix on title",
        "match_all, sort by num", "match, sort by price", "count, track_total_hits"]


def shapes():
    s = [x for x in bn.shapes() if any(x[0].startswith(w) for w in WANT)]
    return s + [("match OR, size 100", {"size": 100, "query": {"match": {"body": "t1 t2"}}}),
                ("from 20 size 10, _source includes", {"from": 20, "size": 10, "_source": ["title", "num"], "query": {"match": {"body": "t3"}}}),
                ("sort num, search_after", {"query": {"match": {"body": "t4"}}, "sort": [{"num": "asc"}], "search_after": [500000]}),
                ("sort _score then num", {"query": {"match": {"body": "t5 t6"}}, "sort": ["_score", {"num": "desc"}]})]


def call(base, user, method, path, body=None):
    bh._AUTH = ("Authorization: Basic " + base64.b64encode(user.encode()).decode() + "\r\n") if user else ""
    return bh.Client(base).json(method, path, body)


def direct(base):
    stats = call(base, os.environ.get("ADMIN", ""), "GET", "/_plugins/accelerated/stats")
    return stats.get("direct_searches", 0)


def dump(base, out, users):
    res = {}
    for user in users or [""]:
        answered = 0
        for name, body in shapes():
            before = direct(base)
            r = call(base, user, "POST", "/bench/_search?request_cache=false", body)
            answered += direct(base) - before
            res[f"{user.split(':')[0]}|{name}"] = {"total": r["hits"].get("total"), "max_score": r["hits"].get("max_score"),
                                                   "hits": [(h["_id"], h.get("_score"), h.get("sort"), h.get("_source")) for h in r["hits"]["hits"]]}
        print(f"{user.split(':')[0] or '(no user)'}: {answered} of {len(shapes())} answered directly")
    json.dump(res, open(out, "w"), indent=1)


def compare(a, b):
    A, B = json.load(open(a)), json.load(open(b))
    bad = [k for k in A if k in B and A[k] != B[k]]
    for k in bad:
        print("DIFF", k)
    print(f"{len(bad)} of {len(A)} differ")
    return 1 if bad else 0


if __name__ == "__main__":
    if sys.argv[1] == "dump":
        dump(sys.argv[2], sys.argv[3], sys.argv[4:])
    else:
        sys.exit(compare(sys.argv[2], sys.argv[3]))
